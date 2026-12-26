//! 직접 만든 작은 mpq 로 확인한다. 쓰는 쪽은 여기에만 있다.

use flate2::{Compression, write::ZlibEncoder};
use modcube_skins::{Choice, Inspection, Library, Result};
use std::{
  fs,
  io::Write,
  path::{Path, PathBuf},
};

const SECTOR: usize = 512;

fn table() -> Vec<u32> {
  let (mut t, mut seed) = (vec![0; 0x500], 0x0010_0001u32);
  for i in 0..0x100 {
    for j in 0..5 {
      let mut next = || {
        seed = (seed * 125 + 3) % 0x2A_AAAB;
        seed & 0xffff
      };
      t[i + j * 0x100] = next() << 16 | next();
    }
  }
  t
}

fn hash(name: &str, kind: usize) -> u32 {
  let (t, mut a, mut b) = (table(), 0x7FED_7FEDu32, 0xEEEE_EEEEu32);
  for c in name.to_ascii_uppercase().bytes() {
    a = t[kind + c as usize] ^ a.wrapping_add(b);
    b = (c as u32).wrapping_add(a).wrapping_add(b).wrapping_add(b << 5).wrapping_add(3);
  }
  a
}

fn encrypt(data: &mut [u8], mut key: u32) {
  let (t, mut seed) = (table(), 0xEEEE_EEEEu32);
  for w in data.chunks_exact_mut(4) {
    let v = u32::from_le_bytes((&*w).try_into().unwrap());
    seed = seed.wrapping_add(t[0x400 + (key & 0xff) as usize]);
    w.copy_from_slice(&(v ^ key.wrapping_add(seed)).to_le_bytes());
    key = (!key << 21).wrapping_add(0x1111_1111) | (key >> 11);
    seed = v.wrapping_add(seed).wrapping_add(seed << 5).wrapping_add(3);
  }
}

fn decrypt(data: &mut [u8], mut key: u32) {
  let (t, mut seed) = (table(), 0xEEEE_EEEEu32);
  for w in data.chunks_exact_mut(4) {
    seed = seed.wrapping_add(t[0x400 + (key & 0xff) as usize]);
    let v = u32::from_le_bytes((&*w).try_into().unwrap()) ^ key.wrapping_add(seed);
    w.copy_from_slice(&v.to_le_bytes());
    key = (!key << 21).wrapping_add(0x1111_1111) | (key >> 11);
    seed = v.wrapping_add(seed).wrapping_add(seed << 5).wrapping_add(3);
  }
}

fn squeeze(b: &[u8]) -> Vec<u8> {
  let mut z = ZlibEncoder::new(vec![2], Compression::best());
  z.write_all(b).unwrap();
  let out = z.finish().unwrap();
  if out.len() < b.len() { out } else { b.to_vec() }
}

#[derive(Clone, Copy, PartialEq)]
enum How {
  Plain,
  Zlib,
  /// 자리와 크기까지 섞은 암호
  Locked,
  /// 압축 없이 암호만
  LockedPlain,
}

/// 파일마다 (이름, 내용, 저장 방식)
fn mpq(path: &Path, files: &[(&str, Vec<u8>, How)], list: bool) {
  let names: Vec<_> = files.iter().map(|f| f.0).collect();
  let mut files = files.to_vec();
  if list {
    files.push(("(listfile)", names.join("\r\n").into_bytes(), How::Zlib));
  }
  let (mut out, mut hashes, mut blocks) = (vec![0; 32], vec![0xff; 16 * 16], Vec::new());
  for (i, (name, body, how)) in files.iter().enumerate() {
    let at = out.len() as u32;
    let key = (hash(name.rsplit('\\').next().unwrap(), 0x300).wrapping_add(at)) ^ body.len() as u32;
    let locked = matches!(how, How::Locked | How::LockedPlain);
    let zlib = matches!(how, How::Zlib | How::Locked);
    let mut parts: Vec<Vec<u8>> = body.chunks(SECTOR).map(|c| if zlib { squeeze(c) } else { c.to_vec() }).collect();
    let mut data = Vec::new();
    if zlib {
      let mut spot = (parts.len() as u32 + 1) * 4;
      data.extend(spot.to_le_bytes());
      for p in &parts {
        spot += p.len() as u32;
        data.extend(spot.to_le_bytes());
      }
    }
    if locked {
      encrypt(&mut data, key.wrapping_sub(1));
      parts.iter_mut().enumerate().for_each(|(n, p)| encrypt(p, key.wrapping_add(n as u32)));
    }
    data.extend(parts.concat());
    let flags = 0x8000_0000 | if zlib { 0x200 } else { 0 } | if locked { 0x3_0000 } else { 0 };
    for v in [at, data.len() as u32, body.len() as u32, flags] {
      blocks.extend(v.to_le_bytes());
    }
    let e = &mut hashes[i * 16..][..16];
    e[..4].copy_from_slice(&hash(name, 0x100).to_le_bytes());
    e[4..8].copy_from_slice(&hash(name, 0x200).to_le_bytes());
    e[8..12].fill(0);
    e[12..].copy_from_slice(&(i as u32).to_le_bytes());
    out.extend(data);
  }
  let count = files.len() as u32;
  encrypt(&mut hashes, hash("(hash table)", 0x300));
  encrypt(&mut blocks, hash("(block table)", 0x300));
  let hash_at = out.len() as u32;
  out.extend(&hashes);
  let block_at = out.len() as u32;
  out.extend(&blocks);
  let size = out.len() as u32;
  let mut head = b"MPQ\x1a".to_vec();
  for v in [32, size, 0, hash_at, block_at, 16, count] {
    head.extend(v.to_le_bytes());
  }
  out[..32].copy_from_slice(&head);
  fs::create_dir_all(path.parent().unwrap()).unwrap();
  fs::write(path, out).unwrap();
}

struct Desk {
  dir: tempfile::TempDir,
  lib: Library,
}

impl Desk {
  fn new() -> Self {
    let dir = tempfile::tempdir().unwrap();
    let lib = Library::open_with(&dir.path().join("lib"), Box::new(|p| Ok(fs::remove_dir_all(p).unwrap()))).unwrap();
    Desk { dir, lib }
  }
  fn at(&self, name: &str) -> PathBuf {
    self.dir.path().join(name)
  }
  fn inspect(&mut self, name: &str) -> Result<Inspection> {
    self.lib.inspect(&self.dir.path().join(name), &Vec::new)
  }
  fn take(&mut self, i: &Inspection) -> PathBuf {
    let name = i.candidates[0].name.clone();
    self.lib.import(i.id, &[Choice { index: 0, name: name.clone(), replace: false, places: Vec::new() }]).unwrap();
    self.at("lib/skins").join(name)
  }
}

/// 조각 여러 개에 걸치고 4바이트로 나누어떨어지지 않는 내용
fn long(seed: u8) -> Vec<u8> {
  (0..SECTOR * 3 + 7).map(|i| (i / 9) as u8 ^ seed).collect()
}

#[test]
fn reads_every_way_a_file_is_stored() {
  let mut d = Desk::new();
  let all = [How::Plain, How::Zlib, How::Locked, How::LockedPlain];
  let names = ["data\\global\\a.txt", "data\\global\\b.txt", "data\\hd\\c.json", "data\\hd\\d.json"];
  let mut files: Vec<_> = names.iter().zip(all).enumerate().map(|(i, (n, how))| (*n, long(i as u8), how)).collect();
  files.push(("data\\hd\\empty.json", Vec::new(), How::Plain));
  mpq(&d.at("빛기둥.mpq"), &files, true);
  let i = d.inspect("빛기둥.mpq").unwrap();
  assert_eq!((i.candidates.len(), i.candidates[0].name.as_str(), i.candidates[0].files), (1, "빛기둥", 5));
  assert!(i.skipped.is_empty(), "{:?}", i.skipped);
  let skin = d.take(&i);
  for (name, body, _) in &files {
    let rel = name.replace('\\', "/").replace("data/", "");
    assert!(fs::read(skin.join(&rel)).unwrap() == *body, "{rel}");
  }
}

#[test]
fn matches_missing_names_with_the_game() {
  let mut d = Desk::new();
  let one = |n| (n, b"1".to_vec(), How::Plain);
  mpq(&d.at("a.mpq"), &[one("data\\global\\excel\\armor.txt"), one("hd\\x.json"), one("data\\hd\\my_new.sprite")], false);
  let e = d.inspect("a.mpq").err().unwrap().to_string();
  assert!(e.contains("이름을 알 수 없는 파일 3개") && e.contains("게임 폴더를 정하고"), "{e}");

  let known = || vec!["global/excel/armor.txt".to_string(), "hd/x.json".into(), "hd/y.json".into()];
  let i = d.lib.inspect(&d.at("a.mpq"), &known).unwrap();
  assert_eq!(i.candidates.iter().map(|c| c.files).sum::<usize>(), 2);
  assert_eq!(i.skipped.len(), 1);
  assert_eq!(i.skipped[0].files, 1);
}

#[test]
fn finds_mpq_files_inside_zips_and_folders() {
  let mut d = Desk::new();
  let files = [("data\\hd\\a.json", b"1".to_vec(), How::Zlib)];
  mpq(&d.at("받은 폴더/큰 글씨/mod.mpq"), &files, true);
  fs::write(d.at("받은 폴더/큰 글씨/readme.txt"), "설명 첫 줄").unwrap();
  mpq(&d.at("받은 폴더/작은 글씨.mpq"), &files, true);
  let i = d.inspect("받은 폴더").unwrap();
  let mut got: Vec<_> = i.candidates.iter().map(|c| (c.name.as_str(), c.description.as_str())).collect();
  got.sort();
  assert_eq!(got, [("mod", "설명 첫 줄"), ("작은 글씨", "")]);
  // 받은 폴더는 그대로다
  assert!(d.at("받은 폴더/작은 글씨.mpq").is_file());

  let mut z = zip::ZipWriter::new(fs::File::create(d.at("b.zip")).unwrap());
  z.start_file("모음/mod.mpq", zip::write::SimpleFileOptions::default()).unwrap();
  z.write_all(&fs::read(d.at("받은 폴더/작은 글씨.mpq")).unwrap()).unwrap();
  z.finish().unwrap();
  let i = d.inspect("b.zip").unwrap();
  assert_eq!((i.candidates.len(), i.candidates[0].name.as_str()), (1, "b"));
  assert_eq!(fs::read(d.take(&i).join("hd/a.json")).unwrap(), b"1");
}

/// 어디가 깨져도 앱이 꺼지지 않고, 보관함 밖에 쓰지 않는다
#[test]
fn damage_is_reported_not_a_crash() {
  let mut d = Desk::new();
  mpq(&d.at("a.mpq"), &[("data\\hd\\a.json", long(1), How::Zlib), ("data\\hd\\b.json", b"ok".to_vec(), How::Plain), ("..\\..\\out.txt", b"x".to_vec(), How::Plain)], true);
  let i = d.inspect("a.mpq").unwrap();
  assert_eq!(i.skipped.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["../../out.txt"]);
  d.lib.cancel(i.id).unwrap();

  let good = fs::read(d.at("a.mpq")).unwrap();
  let mut lost = 0;
  for at in 0..good.len() {
    let mut bad = good.clone();
    bad[at] ^= 0xff;
    fs::write(d.at("bad.mpq"), &bad).unwrap();
    if let Ok(i) = d.inspect("bad.mpq") {
      lost += usize::from(i.skipped.iter().any(|s| s.name.ends_with("a.json")));
      d.lib.cancel(i.id).unwrap();
    }
  }
  assert!(lost > 0);
  for len in 0..good.len() {
    fs::write(d.at("bad.mpq"), &good[..len]).unwrap();
    if let Ok(i) = d.inspect("bad.mpq") {
      d.lib.cancel(i.id).unwrap();
    }
  }
  assert!(!d.at("out.txt").exists() && !d.at("lib/out.txt").exists());
}

/// 두 이름이 같은 내용을 가리켜도 둘 다 나온다
#[test]
fn keeps_both_names_of_shared_content() {
  let mut d = Desk::new();
  mpq(&d.at("a.mpq"), &[("data\\hd\\a.json", b"1".to_vec(), How::Plain), ("data\\hd\\b.json", b"2".to_vec(), How::Plain)], true);
  let mut raw = fs::read(d.at("a.mpq")).unwrap();
  let at = u32::from_le_bytes(raw[16..20].try_into().unwrap()) as usize;
  let table = &mut raw[at..][..16 * 16];
  decrypt(table, hash("(hash table)", 0x300));
  table[16 + 12] = 0;
  encrypt(table, hash("(hash table)", 0x300));
  fs::write(d.at("a.mpq"), raw).unwrap();
  let i = d.inspect("a.mpq").unwrap();
  let skin = d.take(&i);
  assert_eq!((fs::read(skin.join("hd/a.json")).unwrap(), fs::read(skin.join("hd/b.json")).unwrap()), (b"1".to_vec(), b"1".to_vec()));
}

fn files_in(dir: &Path) -> Vec<String> {
  fn walk(top: &Path, dir: &Path, out: &mut Vec<String>) {
    for p in fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
      if p.is_dir() { walk(top, &p, out) } else { out.push(p.strip_prefix(top).unwrap().to_str().unwrap().replace('\\', "/")) }
    }
  }
  let mut out = Vec::new();
  walk(dir, dir, &mut out);
  out.sort();
  out
}

/// StormLib 으로 만든 mpq. 새 방식의 파일 표(HET/BET)만 있고, 파일마다 압축 방식이 다르다.
/// 소리는 원래와 조금 다르게 줄이는 방식이라 StormLib 이 푼 것과 비교한다
#[test]
fn reads_what_stormlib_wrote() {
  let mut d = Desk::new();
  fs::write(d.at("storm.mpq"), include_bytes!("data/storm.mpq")).unwrap();
  let i = d.inspect("storm.mpq").unwrap();
  assert!(i.skipped.is_empty(), "{:?}", i.skipped);
  let skin = d.take(&i);
  let sum = |b: &[u8]| b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, x| (h ^ u64::from(*x)).wrapping_mul(0x100_0000_01b3));
  let got: Vec<_> = files_in(&skin).into_iter().map(|f| fs::read(skin.join(&f)).map(|b| (f, b.len(), sum(&b))).unwrap()).collect();
  let want = [
    ("global/excel/table.txt", 3009, 0x7346121ae2e25c18),
    ("global/sfx/mono.wav", 6044, 0x2ffe41297f3630cf),
    ("global/sfx/stereo.wav", 8044, 0xd45340b7f0871822),
    ("hd/empty.bin", 0, 0xcbf29ce484222325),
    ("hd/mixed.bin", 3000, 0x83dbddae2665687d),
    ("hd/noise.bin", 2003, 0xb75b10487a3dde41),
    ("hd/one.bin", 1, 0xaf63f54c86021707),
    ("hd/zeros.bin", 4101, 0x1dec651444079eac),
    ("hd/한글.json", 200, 0xcaa9323ce73c0edd),
  ];
  assert_eq!(got, want.map(|(f, len, sum)| (f.to_string(), len, sum)));
}

/// 압축 방식마다 깨진 자료를 만나도 앱이 꺼지지 않는다
#[test]
fn damaged_compression_is_not_a_crash() {
  let mut d = Desk::new();
  let good = include_bytes!("data/storm.mpq");
  for at in (0..good.len()).step_by(37) {
    let mut bad = good.to_vec();
    bad[at] ^= 0xff;
    fs::write(d.at("bad.mpq"), &bad).unwrap();
    if let Ok(i) = d.inspect("bad.mpq") {
      d.lib.cancel(i.id).unwrap();
    }
  }
}

/// 다른 프로그램으로 만든 mpq 와 비교한다. MODCUBE_MPQ 폴더에 `<이름>.mpq` 와 그것을 푼 `<이름>/data/…` 를 나란히 둔다
#[test]
#[ignore = "다른 프로그램으로 만든 mpq 가 필요하다"]
fn matches_another_tool() {
  let dir = PathBuf::from(std::env::var_os("MODCUBE_MPQ").expect("MODCUBE_MPQ"));
  let mut all: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "mpq")).collect();
  all.sort();
  let mut bad = Vec::new();
  for path in &all {
    let raw = path.with_extension("").join("data");
    let want = files_in(&raw);
    let mut d = Desk::new();
    let why = match d.lib.inspect(path, &Vec::new) {
      Ok(i) => {
        let skin = d.take(&i);
        let differ: Vec<_> = want.iter().filter(|f| fs::read(skin.join(f)).ok() != fs::read(raw.join(f)).ok()).collect();
        if differ.is_empty() && i.skipped.is_empty() && files_in(&skin) == want { continue }
        format!("다름 {differ:?}, 뺀 것 {:?}", i.skipped)
      }
      Err(e) => e.to_string(),
    };
    bad.push(format!("{}: {why}", path.display()));
  }
  println!("{}개 중 {}개가 다름", all.len(), bad.len());
  assert!(!all.is_empty() && bad.is_empty(), "{}", bad.join("\n"));
}
