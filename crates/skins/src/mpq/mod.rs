//! mpq 풀기. 읽기만 한다.
//!
//! 표 읽기와 암호 풀기는 `wow-mpq` 0.7.0 (MIT, `LICENSE-wow-mpq`) 에서 가져와 고쳤다. 못 푼 조각을 0 으로 채우지 않고 그 파일을 빼며,
//! 압축하지 않은 암호 파일과 조각 검사(CRC)를 StormLib 과 같게 읽는다.

mod adpcm;
mod explode;
mod het;
mod huffman;

use crate::{
  archive::{MAX_TOTAL, safe_path},
  error::{IoContext, Result, err},
  text,
};
use serde::Serialize;
use std::{
  borrow::Cow,
  collections::{HashMap, HashSet},
  fs::{self, File},
  io::{self, BufWriter, Read, Seek, SeekFrom, Write},
  path::{Path, PathBuf},
  sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
  },
  thread,
};

/// 풀지 못해 뺀 파일
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Skipped {
  pub name: String,
  pub reason: String,
  /// 이 줄에 해당하는 파일 수. 이름을 모르는 파일은 한 줄에 모은다
  pub files: usize,
}

impl Skipped {
  pub(crate) fn one(name: String, reason: String) -> Self {
    Skipped { name, reason, files: 1 }
  }
}

/// 표 하나가 이보다 크면 깨진 것으로 본다
const MAX_TABLE: u64 = 1 << 28;

const IMPLODE: u32 = 0x100;
const COMPRESS: u32 = 0x200;
const ENCRYPTED: u32 = 0x1_0000;
const FIX_KEY: u32 = 0x2_0000;
const PATCH: u32 = 0x10_0000;
const SINGLE: u32 = 0x100_0000;
const DELETED: u32 = 0x200_0000;
const SECTOR_CRC: u32 = 0x400_0000;
const EXISTS: u32 = 0x8000_0000;

/// 이름 해시의 종류
const NAME_A: usize = 0x100;
const NAME_B: usize = 0x200;
const FILE_KEY: usize = 0x300;

/// 다른 방식과 달리 비트를 합친 값이 아니다
const LZMA: u8 = 0x12;

const LISTFILE: &str = "(listfile)";
const INTERNAL: [&str; 4] = [LISTFILE, "(attributes)", "(signature)", "(user data)"];

const TABLE: [u32; 0x500] = {
  let mut table = [0; 0x500];
  let (mut seed, mut i) = (0x0010_0001u32, 0);
  while i < 0x100 {
    let mut j = 0;
    while j < 5 {
      seed = (seed * 125 + 3) % 0x2A_AAAB;
      let high = (seed & 0xffff) << 16;
      seed = (seed * 125 + 3) % 0x2A_AAAB;
      table[i + j * 0x100] = high | (seed & 0xffff);
      j += 1;
    }
    i += 1;
  }
  table
};

fn hash(name: &[u8], kind: usize) -> u32 {
  let (mut a, mut b) = (0x7FED_7FEDu32, 0xEEEE_EEEEu32);
  for c in name {
    let c = if *c == b'/' { b'\\' } else { c.to_ascii_uppercase() };
    a = TABLE[kind + usize::from(c)] ^ a.wrapping_add(b);
    b = u32::from(c).wrapping_add(a).wrapping_add(b).wrapping_add(b << 5).wrapping_add(3);
  }
  a
}

/// 4바이트씩 푼다. 끝에 남는 1~3바이트는 암호가 걸려 있지 않다
fn decrypt(data: &mut [u8], mut key: u32) {
  let mut seed = 0xEEEE_EEEEu32;
  for word in data.chunks_exact_mut(4) {
    seed = seed.wrapping_add(TABLE[0x400 + (key & 0xff) as usize]);
    let v = le32(word) ^ key.wrapping_add(seed);
    word.copy_from_slice(&v.to_le_bytes());
    key = (!key << 21).wrapping_add(0x1111_1111) | (key >> 11);
    seed = v.wrapping_add(seed).wrapping_add(seed << 5).wrapping_add(3);
  }
}

fn le(b: &[u8]) -> u64 {
  b.iter().rev().fold(0, |n, x| n << 8 | u64::from(*x))
}

fn le32(b: &[u8]) -> u32 {
  le(&b[..4]) as u32
}

/// StormLib 처럼 0 에서 시작한다
fn adler(data: &[u8]) -> u32 {
  let (mut a, mut b) = (0u32, 0u32);
  for chunk in data.chunks(5000) {
    for x in chunk {
      a += u32::from(*x);
      b += a;
    }
    (a, b) = (a % 65521, b % 65521);
  }
  b << 16 | a
}

fn bounded(r: impl Read, limit: usize) -> std::result::Result<Vec<u8>, String> {
  let mut out = Vec::new();
  r.take(limit as u64 + 1).read_to_end(&mut out).map_err(|e| format!("압축을 풀지 못함: {e}"))?;
  Ok(out)
}

/// 0 이 이어지는 곳만 줄인 압축
fn sparse(data: &[u8], limit: usize) -> Option<Vec<u8>> {
  let size = u32::from_be_bytes(data.get(..4)?.try_into().ok()?) as usize;
  let (mut out, mut at) = (Vec::new(), 4);
  while out.len() < size && size <= limit {
    let n = usize::from(*data.get(at)?);
    at += 1;
    if n & 0x80 != 0 {
      let part = data.get(at..at + (n & 0x7f) + 1)?;
      at += part.len();
      out.extend_from_slice(part);
    } else {
      out.resize(out.len() + n + 3, 0);
    }
  }
  out.truncate(size);
  (size <= limit).then_some(out)
}

/// 크기와 설정이 앞에 붙은 LZMA. 첫 바이트(필터)는 늘 0 이다
fn unlzma(data: &[u8], limit: usize) -> Option<Vec<u8>> {
  let (head, body) = data.split_at_checked(14)?;
  let size = le(&head[6..]);
  if head[0] != 0 || size > limit as u64 {
    return None;
  }
  // 사전이 결과보다 클 필요는 없다. 적힌 대로 잡으면 조각마다 수십 MB 를 쓴다
  let dict = le32(&head[2..]).min(limit as u32).max(4096);
  let mut out = Vec::new();
  lzma_rust2::LzmaReader::new_with_props(body, size, head[1], dict, None).ok()?.read_to_end(&mut out).ok()?;
  Some(out)
}

/// 첫 바이트가 압축 방식이다. 여러 개면 정해진 순서대로 푼다. `size` 와 다르게 풀리면 깨진 것이다
fn decompress(data: &[u8], flags: u32, size: usize) -> std::result::Result<Vec<u8>, String> {
  let broken = || "압축을 풀지 못함".to_string();
  if flags & COMPRESS == 0 {
    return explode::explode(data, size).filter(|b| b.len() == size).ok_or_else(broken);
  }
  let (kind, data) = data.split_first().ok_or_else(broken)?;
  if *kind == LZMA {
    return unlzma(data, size).filter(|b| b.len() == size).ok_or_else(broken);
  }
  if *kind == 0 || kind & 0x04 != 0 {
    return Err(format!("지원하지 않는 압축 방식 {kind:#04x}"));
  }
  // 두 번 압축했으면 중간 결과가 원래보다 조금 클 수 있다
  let limit = size + size / 8 + 64;
  let mut now = Cow::Borrowed(data);
  for bit in [0x10, 0x08, 0x02, 0x01, 0x80, 0x40, 0x20].into_iter().filter(|b| kind & b != 0) {
    now = Cow::Owned(match bit {
      0x10 => bounded(bzip2::read::BzDecoder::new(&now[..]), limit)?,
      0x08 => explode::explode(&now, limit).ok_or_else(broken)?,
      0x02 => bounded(flate2::read::ZlibDecoder::new(&now[..]), limit)?,
      0x01 => huffman::unhuff(&now, limit).ok_or_else(broken)?,
      0x80 => adpcm::unadpcm(&now, 2, limit).ok_or_else(broken)?,
      0x40 => adpcm::unadpcm(&now, 1, limit).ok_or_else(broken)?,
      _ => sparse(&now, limit).ok_or_else(broken)?,
    });
  }
  if now.len() == size { Ok(now.into_owned()) } else { Err("푼 크기가 적힌 크기와 다름".into()) }
}

#[derive(Clone, Copy)]
struct Block {
  /// mpq 가 시작하는 곳부터
  at: u64,
  packed: u64,
  size: u64,
  flags: u32,
}

impl Block {
  fn live(&self) -> bool {
    self.flags & EXISTS != 0 && self.flags & DELETED == 0
  }
}

struct Mpq {
  start: u64,
  sector: usize,
  len: u64,
  blocks: Vec<Block>,
  /// 이름 해시 → 블록 번호
  names: HashMap<u64, usize>,
  /// 새 방식의 표를 읽었으면 이름 해시의 비트 수
  het: Option<u32>,
}

fn read_at(f: &mut File, at: u64, len: usize) -> io::Result<Vec<u8>> {
  let mut out = vec![0; len];
  f.seek(SeekFrom::Start(at))?;
  f.read_exact(&mut out)?;
  Ok(out)
}

fn pair(a: u32, b: u32) -> u64 {
  u64::from(a) << 32 | u64::from(b)
}

/// 파일 끝을 넘거나 너무 크면 None. `size` 는 압축을 푼 크기
fn read_table(f: &mut File, at: u64, stored: u64, size: u64, len: u64) -> io::Result<Option<Vec<u8>>> {
  if at.saturating_add(stored) > len || size > MAX_TABLE {
    return Ok(None);
  }
  read_at(f, at, stored as usize).map(Some)
}

/// 예전 방식의 두 표. `high` 는 4GB 를 넘는 mpq 의 자리 윗부분
fn classic(hashes: &[u8], blocks: &[u8], high: Option<&[u8]>) -> (Vec<Block>, HashMap<u64, usize>) {
  let mut list: Vec<Block> = blocks
    .chunks_exact(16)
    .map(|e| Block { at: u64::from(le32(e)), packed: u64::from(le32(&e[4..])), size: u64::from(le32(&e[8..])), flags: le32(&e[12..]) })
    .collect();
  for (b, h) in list.iter_mut().zip(high.unwrap_or_default().chunks_exact(2)) {
    b.at |= le(h) << 32;
  }
  let mut names = HashMap::new();
  for e in hashes.chunks_exact(16) {
    let (locale, block) = (le(&e[8..10]), le32(&e[12..]) as usize);
    if list.get(block).is_some_and(Block::live) {
      // 같은 이름이 언어별로 있으면 공용(0)을 쓴다
      let slot = names.entry(pair(le32(e), le32(&e[4..]))).or_insert(block);
      if locale == 0 {
        *slot = block;
      }
    }
  }
  (list, names)
}

impl Mpq {
  /// 형식이 다르면 이유를 돌려준다
  fn open(f: &mut File) -> io::Result<std::result::Result<Self, &'static str>> {
    let len = f.metadata()?.len();
    let mut start = 0;
    let mut head = vec![0; 0x20];
    f.read_exact(&mut head)?;
    if head.starts_with(b"MPQ\x1b") {
      start = u64::from(le32(&head[8..]));
      f.seek(SeekFrom::Start(start))?;
      f.read_exact(&mut head)?;
    }
    if !head.starts_with(b"MPQ\x1a") {
      return Ok(Err("mpq 의 머리가 없음"));
    }
    let (version, shift) = (le(&head[12..14]), le(&head[14..16]) & 0xff);
    if version > 3 || shift > 15 {
      return Ok(Err("모르는 버전"));
    }
    let more = [0, 12, 36, 176][version as usize];
    head.resize(0x20 + more, 0);
    f.read_exact(&mut head[0x20..])?;
    // 그 버전에 없는 칸은 0 으로 본다
    head.resize(0xd0, 0);
    let long = |at: usize| le(&head[at..at + 8]);
    let (hashes, blocks) = (u64::from(le32(&head[24..])), u64::from(le32(&head[28..])));
    let hash_at = u64::from(le32(&head[16..])) | le(&head[0x28..0x2a]) << 32;
    let block_at = u64::from(le32(&head[20..])) | le(&head[0x2a..0x2c]) << 32;
    let (high_at, bet_at, het_at) = (long(0x20), long(0x34), long(0x3c));
    // 압축된 표의 크기는 맨 새 버전에만 적혀 있다. 나머지는 다음 표가 시작하는 곳까지로 본다
    let room = |at: u64, written: usize| match long(written) {
      0 => [hash_at, block_at, high_at, bet_at, het_at, long(0x2c), len.saturating_sub(start)].into_iter().filter(|e| *e > at).min().map_or(0, |e| e - at),
      n => n,
    };

    let mut table = |at: u64, count: u64, written: usize, name: &str| -> io::Result<Option<Vec<u8>>> {
      let size = count * 16;
      let stored = if version == 0 { size } else { room(at, written).min(size) };
      let Some(mut b) = read_table(f, start.saturating_add(at), stored, size, len)? else { return Ok(None) };
      decrypt(&mut b, hash(name.as_bytes(), FILE_KEY));
      Ok(if stored < size { decompress(&b, COMPRESS, size as usize).ok() } else { Some(b) })
    };
    if hashes > 0
      && blocks > 0
      && let Some(h) = table(hash_at, hashes, 0x44, "(hash table)")?
      && let Some(b) = table(block_at, blocks, 0x4c, "(block table)")?
    {
      let high = match high_at {
        0 => None,
        at => read_table(f, start.saturating_add(at), blocks * 2, blocks * 2, len)?,
      };
      let (blocks, names) = classic(&h, &b, high.as_deref());
      return Ok(Ok(Mpq { start, sector: 512 << shift, len, blocks, names, het: None }));
    }

    let mut table = |at: u64, written: usize, mark: &[u8], name: &str| -> io::Result<Option<Vec<u8>>> {
      let at_file = start.saturating_add(at);
      let Some(top) = read_table(f, at_file, 12, 12, len)?.filter(|t| at != 0 && t.starts_with(mark)) else { return Ok(None) };
      let size = u64::from(le32(&top[8..]));
      let stored = room(at, written).saturating_sub(12).min(size);
      let Some(mut b) = read_table(f, at_file + 12, stored, size, len)? else { return Ok(None) };
      decrypt(&mut b, hash(name.as_bytes(), FILE_KEY));
      Ok(if stored < size { decompress(&b, COMPRESS, size as usize).ok() } else { Some(b) })
    };
    if let Some(h) = table(het_at, 0x5c, b"HET\x1a", "(hash table)")?
      && let Some(b) = table(bet_at, 0x64, b"BET\x1a", "(block table)")?
      && let Some(t) = het::read(&h, &b)
    {
      return Ok(Ok(Mpq { start, sector: 512 << shift, len, blocks: t.blocks, names: t.names, het: Some(t.bits) }));
    }
    Ok(Err(if hashes == 0 && het_at == 0 { "파일 표가 비어 있음" } else { "파일 표가 깨졌음" }))
  }

  fn key(&self, name: &[u8]) -> u64 {
    self.het.map_or_else(|| pair(hash(name, NAME_A), hash(name, NAME_B)), |bits| het::key(name, bits))
  }

  fn find(&self, name: &[u8]) -> Option<usize> {
    self.names.get(&self.key(name)).copied()
  }

  /// 한 파일을 풀어 `out` 에 쓴다. 바깥 오류는 디스크 문제, 안쪽 오류는 이 파일만의 문제다
  fn extract(&self, f: &mut File, block: usize, name: &[u8], out: &mut impl Write) -> io::Result<std::result::Result<(), String>> {
    let b = self.blocks[block];
    if b.flags & PATCH != 0 {
      return Ok(Err("다른 mpq 를 고치는 조각이라 이것만으로는 쓸 수 없음".into()));
    }
    let at = self.start.saturating_add(b.at);
    if at.saturating_add(b.packed) > self.len {
      return Ok(Err("파일이 잘려 있음".into()));
    }
    if b.size == 0 {
      return Ok(Ok(()));
    }
    let crypt = b.flags & ENCRYPTED != 0;
    let plain = name.rsplit(|c| matches!(c, b'\\' | b'/')).next().unwrap_or(name);
    let mut key = if crypt { hash(plain, FILE_KEY) } else { 0 };
    if b.flags & FIX_KEY != 0 {
      key = key.wrapping_add(b.at as u32) ^ b.size as u32;
    }
    let squeezed = b.flags & (COMPRESS | IMPLODE) != 0;
    let sector = if b.flags & SINGLE != 0 { b.size as usize } else { self.sector };
    let count = b.size.div_ceil(sector as u64);

    // 조각마다 시작하는 곳. 압축하지 않았으면 표가 없다
    let mut spots: Vec<u64> = Vec::new();
    let mut sums: Vec<u8> = Vec::new();
    if b.flags & SINGLE != 0 {
      spots = vec![0, b.packed];
    } else if squeezed {
      let extra = u64::from(b.flags & SECTOR_CRC != 0);
      let table = (count + 1 + extra) * 4;
      if table > b.packed {
        return Ok(Err("조각 표가 깨졌음".into()));
      }
      let mut t = read_at(f, at, table as usize)?;
      if crypt {
        decrypt(&mut t, key.wrapping_sub(1));
      }
      spots = t.chunks_exact(4).map(|s| u64::from(le32(s))).collect();
      if extra == 1 {
        let (from, to) = (spots[count as usize], spots[count as usize + 1]);
        spots.pop();
        // 검사값은 없거나 비어 있는 일이 많다. 제대로 있을 때만 쓴다
        if from <= to && to <= b.packed && spots[0] == table {
          let raw = read_at(f, at + from, (to - from) as usize)?;
          let size = count as usize * 4;
          sums = if raw.len() < size { decompress(&raw, COMPRESS, size).unwrap_or_default() } else { raw };
        }
      }
      if spots[0] < (count + 1) * 4 || spots.windows(2).any(|w| w[0] > w[1]) || spots[count as usize] > b.packed {
        return Ok(Err("조각 표가 깨졌음".into()));
      }
    } else if b.packed < b.size {
      return Ok(Err("파일이 잘려 있음".into()));
    }

    let mut left = b.size;
    for i in 0..count as usize {
      let want = left.min(sector as u64) as usize;
      let (from, len) = if spots.is_empty() { (i as u64 * sector as u64, want) } else { (spots[i], (spots[i + 1] - spots[i]) as usize) };
      let mut raw = read_at(f, at + from, len)?;
      if crypt {
        decrypt(&mut raw, key.wrapping_add(i as u32));
      }
      let sum = sums.get(i * 4..i * 4 + 4).map_or(0, le32);
      if sum != 0 && sum != u32::MAX && sum != adler(&raw) {
        return Ok(Err("내용이 깨졌음 (검사값이 다름)".into()));
      }
      if raw.len() < want {
        if !squeezed {
          return Ok(Err("파일이 잘려 있음".into()));
        }
        raw = match decompress(&raw, b.flags, want) {
          Ok(r) => r,
          Err(e) => return Ok(Err(e)),
        };
      }
      out.write_all(&raw[..want])?;
      left -= want as u64;
    }
    Ok(Ok(()))
  }
}

/// `dest` 에 푼다. 이름 목록이 없거나 모자라면 `known` 이 주는 게임 파일 이름과 맞춰 본다. 풀지 못한 파일은 빼고 돌려준다
pub(crate) fn extract(path: &Path, dest: &Path, known: &dyn Fn() -> Vec<String>) -> Result<Vec<Skipped>> {
  let mut f = File::open(path).at("파일 열기", path)?;
  let mpq = match Mpq::open(&mut f) {
    Ok(Ok(m)) => m,
    Ok(Err(why)) => return err(format!("이 mpq 는 열 수 없습니다. 파일이 깨졌거나 지원하지 않는 형식입니다 ({why})")),
    Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return err("이 mpq 는 열 수 없습니다. 파일이 잘려 있으니 다시 받아 주세요"),
    Err(e) => return Err(e).at("파일 읽기", path),
  };

  // 이름을 아는 파일마다 (블록, mpq 안의 이름, 화면에 보일 이름)
  let mut work: Vec<(usize, Vec<u8>, String)> = Vec::new();
  let mut left: HashSet<u64> = mpq.names.keys().copied().collect();
  for name in INTERNAL {
    left.remove(&mpq.key(name.as_bytes()));
  }
  let mut unknown = left.len();
  let mut add = |raw: &[u8]| {
    let key = mpq.key(raw);
    if left.remove(&key) {
      work.push((mpq.names[&key], raw.to_vec(), text::decode(raw).replace('\\', "/")));
    }
    left.len()
  };
  let mut no_list = "이름 목록이 들어 있지 않고".to_string();
  if let Some(b) = mpq.find(LISTFILE.as_bytes()) {
    let mut list = Vec::new();
    match mpq.extract(&mut f, b, LISTFILE.as_bytes(), &mut list).at("파일 읽기", path)? {
      Ok(()) => {
        no_list = "이름 목록에 빠져 있고".into();
        for line in list.split(|c| matches!(c, b'\r' | b'\n' | b';')).filter(|l| !l.is_empty()) {
          unknown = add(line);
        }
      }
      Err(why) => no_list = format!("이름 목록을 읽지 못했고({why})"),
    }
  }
  let mut no_match = "게임 파일 이름과도 맞지 않음";
  if unknown > 0 {
    let names = known();
    if names.is_empty() {
      no_match = "게임 파일 이름과 맞춰 볼 수도 없음. 게임 폴더를 정하고 비교용 게임 원본이 준비된 뒤 다시 추가해 주세요";
    }
    for name in names {
      add(name.as_bytes());
      unknown = add(format!("data\\{name}").as_bytes());
    }
  }
  let mut skipped = Vec::new();
  if unknown > 0 {
    skipped.push(Skipped { name: format!("이름을 알 수 없는 파일 {unknown}개"), reason: format!("{no_list}, {no_match}"), files: unknown });
  }
  if work.iter().map(|w| mpq.blocks[w.0].size).sum::<u64>() > MAX_TOTAL {
    return err("압축을 풀었을 때 용량이 너무 커서 추가하지 않았습니다");
  }

  let mut jobs = Vec::new();
  let (mut taken, mut dirs) = (HashSet::new(), HashSet::new());
  for (b, raw, name) in work {
    match safe_path(&name).filter(|p| !p.as_os_str().is_empty()) {
      Some(rel) if taken.insert(name.to_lowercase()) => {
        let out = dest.join(rel);
        dirs.extend(out.parent().map(Path::to_path_buf));
        jobs.push((b, raw, name, out));
      }
      Some(_) => {}
      None => skipped.push(Skipped::one(name, "안전하지 않은 위치에 쓰려고 함".into())),
    }
  }
  for d in &dirs {
    // 만들지 못한 폴더의 파일은 아래에서 하나씩 이유와 함께 빠진다
    let _ = fs::create_dir_all(d);
  }
  jobs.sort_by_key(|j| mpq.blocks[j.0].at);
  skipped.extend(extract_all(path, &mpq, &jobs)?);
  skipped.sort_by(|a, b| a.name.cmp(&b.name));
  Ok(skipped)
}

type Job = (usize, Vec<u8>, String, PathBuf);

/// 여러 코어로 나눠 푼다
fn extract_all(path: &Path, mpq: &Mpq, jobs: &[Job]) -> Result<Vec<Skipped>> {
  let (next, skipped, failed) = (AtomicUsize::new(0), Mutex::new(Vec::new()), Mutex::new(None));
  let one = |f: &mut File, (block, raw, name, out): &Job| -> Result<()> {
    let made = File::create(out).and_then(|w| {
      let mut w = BufWriter::with_capacity(1 << 16, w);
      let r = mpq.extract(f, *block, raw, &mut w)?;
      w.flush()?;
      Ok(r)
    });
    let reason = match made {
      Ok(Ok(())) => return Ok(()),
      Ok(Err(why)) => why,
      Err(e) if e.kind() == io::ErrorKind::StorageFull => return err("디스크에 남은 공간이 부족합니다"),
      Err(e) => format!("파일을 쓰지 못함: {e}"),
    };
    let _ = fs::remove_file(out);
    skipped.lock().unwrap_or_else(|e| e.into_inner()).push(Skipped::one(name.clone(), reason));
    Ok(())
  };
  let workers = thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 16).min(jobs.len());
  thread::scope(|s| {
    for _ in 0..workers {
      s.spawn(|| {
        let run = || -> Result<()> {
          let mut f = File::open(path).at("파일 열기", path)?;
          while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
            one(&mut f, job)?;
          }
          Ok(())
        };
        if let Err(e) = run() {
          next.store(jobs.len(), Ordering::Relaxed);
          failed.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(e);
        }
      });
    }
  });
  match failed.into_inner().unwrap_or_else(|e| e.into_inner()) {
    Some(e) => Err(e),
    None => Ok(skipped.into_inner().unwrap_or_else(|e| e.into_inner())),
  }
}
