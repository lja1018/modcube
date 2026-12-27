//! 비교용 게임 원본. 게임이 업데이트되면 예전 원본을 다시 꺼낼 수 없어서 버전마다 하나씩 남겨 둔다.
//!
//! 글자 파일(`.txt`, `.json`)을 압축된 그대로 모으고, 끝에 게임의 모든 파일 이름과 위치를 적는다.
//! 파일 끝 40바이트: 이름표의 시작 8 + 크기 8 + MD5 16 + 표시 8.

use crate::{
  Storage, blte,
  bytes::{be, broken},
  storage::{Key, hex, unhex},
};
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use md5::{Digest, Md5};
use modcube_skins::{Error, IoContext, Result, err};
use std::{
  collections::BTreeMap,
  fs::{self, File},
  io::{BufWriter, Read, Seek, SeekFrom, Write},
  path::Path,
  sync::{
    atomic::{AtomicUsize, Ordering},
    mpsc,
  },
  thread,
};

const MAGIC: &[u8; 8] = b"MCPACK01";
const TAIL: usize = 40;

struct Slot {
  key: Key,
  at: u64,
  len: usize,
}

/// 만들어 둔 원본
pub struct Pack {
  file: File,
  names: BTreeMap<String, Option<Slot>>,
}

#[derive(Debug)]
pub struct Prepared {
  pub files: usize,
  pub bytes: u64,
  /// 읽지 못한 파일과 이유
  pub failed: Vec<(String, String)>,
}

fn is_text(rel: &str) -> bool {
  rel.ends_with(".txt") || rel.ends_with(".json")
}

/// `dest` 에 원본을 만든다. 다 쓴 뒤 이름을 바꾸므로 중간에 꺼져도 쓰다 만 파일이 원본으로 보이지 않는다
pub fn prepare(game: &Storage, dest: &Path) -> Result<Prepared> {
  let tmp = dest.with_extension("tmp");
  let made = write(game, &tmp).and_then(|p| fs::rename(&tmp, dest).at("게임 원본 저장", dest).map(|()| p));
  if made.is_err() {
    let _ = fs::remove_file(&tmp);
  }
  made
}

fn write(game: &Storage, tmp: &Path) -> Result<Prepared> {
  let mut wanted: Vec<(&str, Key)> = game.files().filter(|f| is_text(f)).filter_map(|f| Some((f, *game.key(f)?))).collect();
  wanted.sort_by_key(|(_, k)| game.order(k));
  let mut out = BufWriter::with_capacity(1 << 20, File::create(tmp).at("게임 원본 저장", tmp)?);
  let (mut at, mut slots, mut failed) = (0u64, BTreeMap::new(), Vec::new());

  let next = AtomicUsize::new(0);
  let workers = thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 16);
  thread::scope(|scope| -> Result<()> {
    // 쓰는 쪽이 늦으면 읽는 쪽이 기다린다. 메모리에 쌓이지 않게
    let (tx, rx) = mpsc::sync_channel(64);
    for _ in 0..workers {
      let (tx, next, wanted) = (tx.clone(), &next, &wanted);
      scope.spawn(move || {
        while let Some((rel, key)) = wanted.get(next.fetch_add(1, Ordering::Relaxed)) {
          let blob = game.blob(key).and_then(|b| blte::verify(&b, key).map(|()| b));
          if tx.send((*rel, *key, blob)).is_err() {
            break;
          }
        }
      });
    }
    drop(tx);
    for (rel, key, blob) in rx {
      match blob {
        Ok(b) => {
          out.write_all(&b).at("게임 원본 저장", tmp)?;
          slots.insert(rel, Slot { key, at, len: b.len() });
          at += b.len() as u64;
        }
        Err(e) => failed.push((rel.to_string(), e.to_string())),
      }
    }
    Ok(())
  })?;
  if slots.is_empty() {
    return err(format!("게임 원본을 하나도 읽지 못했습니다. {}", failed.first().map_or("", |f| f.1.as_str())));
  }

  let mut table = ZlibEncoder::new(Vec::new(), Compression::fast());
  for rel in game.files() {
    match slots.get(rel) {
      Some(s) => writeln!(table, "{rel}\t{}\t{}\t{}", s.at, s.len, hex(&s.key)),
      None => writeln!(table, "{rel}"),
    }
    .at("게임 원본 저장", tmp)?;
  }
  let table = table.finish().at("게임 원본 저장", tmp)?;
  let mut tail = table.clone();
  tail.extend(at.to_be_bytes());
  tail.extend((table.len() as u64).to_be_bytes());
  tail.extend(Md5::digest(&table));
  tail.extend(MAGIC);
  out.write_all(&tail).at("게임 원본 저장", tmp)?;
  out.into_inner().map_err(|e| e.into_error()).and_then(|f| f.sync_all()).at("게임 원본 저장", tmp)?;
  failed.sort();
  Ok(Prepared { files: slots.len(), bytes: at + tail.len() as u64, failed })
}

impl Pack {
  pub fn open(path: &Path) -> Result<Self> {
    let mut file = File::open(path).at("게임 원본 열기", path)?;
    let len = file.metadata().at("게임 원본 열기", path)?.len();
    let bad = || Error(format!("보관해 둔 게임 원본이 깨졌습니다 ({})", path.display()));
    let start = len.checked_sub(TAIL as u64).ok_or_else(bad)?;
    let mut tail = [0; TAIL];
    file.seek(SeekFrom::Start(start)).and_then(|_| file.read_exact(&mut tail)).at("게임 원본 읽기", path)?;
    let (at, size) = (be(&tail[..8]), be(&tail[8..16]));
    if &tail[32..] != MAGIC || at.checked_add(size) != Some(start) {
      return Err(bad());
    }
    let mut table = vec![0; size as usize];
    file.seek(SeekFrom::Start(at)).and_then(|_| file.read_exact(&mut table)).at("게임 원본 읽기", path)?;
    if Md5::digest(&table)[..] != tail[16..32] {
      return Err(bad());
    }
    let mut text = String::new();
    ZlibDecoder::new(&table[..]).read_to_string(&mut text).map_err(|_| bad())?;
    let slot = |s: &str| {
      let mut p = s.split('\t');
      Some(Slot { at: p.next()?.parse().ok()?, len: p.next()?.parse().ok()?, key: unhex(p.next()?)? })
    };
    let mut names = BTreeMap::new();
    for line in text.lines() {
      match line.split_once('\t') {
        Some((rel, rest)) => names.insert(rel.to_string(), Some(slot(rest).ok_or_else(bad)?)),
        None => names.insert(line.to_string(), None),
      };
    }
    Ok(Pack { file, names })
  }

  /// 그 버전의 게임에 있던 모든 파일 이름
  pub fn files(&self) -> impl Iterator<Item = &str> {
    self.names.keys().map(String::as_str)
  }

  /// 그 버전의 게임에 있던 파일인지. 있는데 `read` 가 None 이면 보관하지 못한 것이다
  pub fn contains(&self, rel: &str) -> bool {
    self.names.contains_key(rel)
  }

  /// 글자 파일인데 읽지 못해 빠진 것의 수
  pub(crate) fn missing(&self) -> usize {
    self.names.iter().filter(|(rel, slot)| slot.is_none() && is_text(rel)).count()
  }

  /// 보관한 원본 하나. 보관하지 않은 파일이면 None
  pub fn read(&mut self, rel: &str) -> Result<Option<Vec<u8>>> {
    self.packed(rel)?.map(|p| p.unpack()).transpose()
  }

  /// `read` 에서 압축을 풀기 전까지만 한다. 여러 코어로 나눠 풀 때 쓴다
  pub fn packed(&mut self, rel: &str) -> Result<Option<Packed>> {
    let Some(Some(s)) = self.names.get(rel) else { return Ok(None) };
    let mut blob = vec![0; s.len];
    self.file.seek(SeekFrom::Start(s.at)).and_then(|_| self.file.read_exact(&mut blob)).map_err(|e| broken(&e.to_string()))?;
    Ok(Some(Packed { blob, key: s.key }))
  }
}

/// 압축을 풀지 않은 원본 하나
pub struct Packed {
  blob: Vec<u8>,
  key: Key,
}

impl Packed {
  pub fn unpack(&self) -> Result<Vec<u8>> {
    blte::decode(&self.blob, &self.key)
  }
}
