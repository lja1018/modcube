//! 게임 폴더의 CASC 저장소. 배틀넷판의 형식만 읽는다.
//!
//! `.build.info` → `Data/config` 의 설정 → 파일 목록(TVFS) → `.idx` → `data.NNN` 차례로 찾아간다.

use crate::{
  Game, blte,
  bytes::broken,
  index::{self, Place},
  tvfs,
};
use modcube_skins::{Error, IoContext, Result, err};
use std::{
  collections::{BTreeMap, HashMap},
  fs::{self, File},
  io,
  path::{Path, PathBuf},
  sync::{Arc, Mutex},
};

/// 파일 내용을 가리키는 키의 앞 9바이트. `.idx` 에 이만큼만 적혀 있다
pub(crate) type Key = [u8; 9];

/// `data.NNN` 안에서 내용 앞에 붙는 머리
const HEADER: usize = 30;
/// 모드가 바꿀 수 있는 파일이 들어 있는 곳
const DATA: &str = "data:data/";

struct Dir {
  path: PathBuf,
  index: HashMap<Key, Place>,
}

pub struct Storage {
  version: String,
  dirs: Vec<Dir>,
  open: Mutex<HashMap<(usize, u32), Arc<File>>>,
  /// `data` 아래의 경로(소문자, `/`) → 키
  files: BTreeMap<String, Key>,
  /// 여러 조각으로 나뉘어 있어 읽지 못하는 파일
  split: usize,
}

pub(crate) fn hex(key: &Key) -> String {
  key.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn unhex(s: &str) -> Option<Key> {
  let mut key = Key::default();
  for (i, b) in key.iter_mut().enumerate() {
    *b = u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()?;
  }
  Some(key)
}

/// `이름 = 값 값` 이 줄마다 있는 설정에서 파일 목록들의 키를 찾는다
fn lists(config: &str) -> (Option<Key>, Vec<Key>) {
  let (mut root, mut all) = (None, Vec::new());
  for (name, value) in config.lines().filter_map(|l| l.split_once(" = ")) {
    let Some(kind) = name.strip_prefix("vfs-") else { continue };
    let Some(key) = value.split_whitespace().nth(1).and_then(unhex) else { continue };
    if kind == "root" {
      root = Some(key);
    }
    if kind == "root" || kind.bytes().all(|c| c.is_ascii_digit()) {
      all.push(key);
    }
  }
  (root, all)
}

#[cfg(windows)]
fn read_at(f: &File, buf: &mut [u8], at: u64) -> io::Result<usize> {
  std::os::windows::fs::FileExt::seek_read(f, buf, at)
}

#[cfg(unix)]
fn read_at(f: &File, buf: &mut [u8], at: u64) -> io::Result<usize> {
  std::os::unix::fs::FileExt::read_at(f, buf, at)
}

fn read_exact_at(f: &File, mut buf: &mut [u8], mut at: u64) -> io::Result<()> {
  while !buf.is_empty() {
    match read_at(f, buf, at) {
      Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
      Ok(n) => {
        buf = &mut buf[n..];
        at += n as u64;
      }
      Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
      Err(e) => return Err(e),
    }
  }
  Ok(())
}

impl Storage {
  pub fn open(game: &Game) -> Result<Self> {
    let (Some(version), Some(build)) = (&game.version, &game.build) else {
      return err("게임 버전을 알 수 없어 게임 파일을 읽지 못했습니다. 배틀넷 앱으로 설치한 게임인지 확인해 주세요");
    };
    if build.len() != 32 || !build.bytes().all(|c| c.is_ascii_hexdigit()) {
      return Err(broken("build.info 의 Build Key"));
    }
    let data = game.path.join("Data");
    let path = data.join("config").join(&build[..2]).join(&build[2..4]).join(build);
    let config = fs::read_to_string(&path).at("게임 설정 읽기", &path)?;

    // 2026-04 패치부터 목록 같은 작은 파일은 ecache 에 따로 있을 수 있다
    let mut dirs = Vec::new();
    for path in ["data", "ecache"].map(|d| data.join(d)).into_iter().filter(|p| p.is_dir()) {
      dirs.push(Dir { index: index::load(&path)?, path });
    }
    let mut s = Storage { version: version.clone(), dirs, open: Mutex::default(), files: BTreeMap::new(), split: 0 };
    let (root, all) = lists(&config);
    s.list(root.ok_or_else(|| broken("설정에 파일 목록이 없음"))?, &all)?;
    if s.files.is_empty() {
      return Err(broken("파일 목록이 비어 있음"));
    }
    Ok(s)
  }

  /// 목록 안에 다른 목록이 파일처럼 들어 있다. 이름 뒤에 `:` 을 붙여 이어 간다
  fn list(&mut self, root: Key, all: &[Key]) -> Result<()> {
    let mut todo = vec![(root, String::new())];
    let mut seen = 0;
    while let Some((key, prefix)) = todo.pop() {
      seen += 1;
      if seen > 10_000 {
        return Err(broken("파일 목록이 끝나지 않음"));
      }
      let table = self.blob(&key).and_then(|b| blte::decode(&b, &key)).map_err(|e| Error(format!("게임의 파일 목록을 읽지 못했습니다. {e}")))?;
      for node in tvfs::parse(&table, &prefix)? {
        match node.keys[..] {
          [k] if all.contains(&k) => todo.push((k, node.path + ":")),
          [k] => {
            if let Some(rel) = node.path.strip_prefix(DATA) {
              self.files.insert(rel.to_string(), k);
            }
          }
          _ => self.split += usize::from(node.path.starts_with(DATA)),
        }
      }
    }
    Ok(())
  }

  pub fn version(&self) -> &str {
    &self.version
  }

  /// `data` 아래의 모든 게임 파일. 소문자이고 `/` 로 잇는다
  pub fn files(&self) -> impl Iterator<Item = &str> {
    self.files.keys().map(String::as_str)
  }

  /// 목록에는 있지만 조각이 나뉘어 있어 다루지 않는 파일 수
  pub fn split(&self) -> usize {
    self.split
  }

  /// 파일 하나를 꺼낸다. 게임에 없는 파일이면 None
  pub fn read(&self, rel: &str) -> Result<Option<Vec<u8>>> {
    self.files.get(rel).map(|k| blte::decode(&self.blob(k)?, k)).transpose()
  }

  pub(crate) fn key(&self, rel: &str) -> Option<&Key> {
    self.files.get(rel)
  }

  /// 디스크에 놓인 차례. 이 차례로 읽으면 왔다 갔다 하지 않는다
  pub(crate) fn order(&self, key: &Key) -> (usize, u32, u64) {
    let at = |(i, d): (usize, &Dir)| d.index.get(key).map(|p| (i, p.archive, p.offset));
    self.dirs.iter().enumerate().find_map(at).unwrap_or((usize::MAX, 0, 0))
  }

  /// 압축된 그대로의 내용. 아직 확인하지 않은 것이다
  pub(crate) fn blob(&self, key: &Key) -> Result<Vec<u8>> {
    let mut why = None;
    for (i, d) in self.dirs.iter().enumerate() {
      let Some(place) = d.index.get(key) else { continue };
      match self.blob_at(i, place) {
        Ok(b) => return Ok(b),
        Err(e) => why = why.or(Some(e)),
      }
    }
    why.map_or_else(|| err(format!("이 PC 에 아직 받아지지 않은 게임 파일입니다 ({})", hex(key))), Err)
  }

  fn blob_at(&self, dir: usize, place: &Place) -> Result<Vec<u8>> {
    let path = self.dirs[dir].path.join(format!("data.{:03}", place.archive));
    let file = self.archive(dir, place.archive, &path)?;
    let len = file.metadata().at("게임 파일 읽기", &path)?.len();
    let spot = || format!("{}, 위치 {}, 크기 {}, 파일 {len}", path.display(), place.offset, place.size);
    if place.offset + u64::from(place.size) > len {
      return Err(broken(&format!("data 파일이 idx 에 적힌 것보다 짧음: {}", spot())));
    }
    let mut out = vec![0; place.size as usize];
    read_exact_at(&file, &mut out, place.offset).at("게임 파일 읽기", &path)?;
    // 머리 없이 바로 내용이 시작하는 것도 있다
    if !out.starts_with(b"BLTE") {
      if !out.get(HEADER..).is_some_and(|b| b.starts_with(b"BLTE")) {
        return Err(broken(&format!("BLTE 표시가 없음: {}", spot())));
      }
      out.drain(..HEADER);
    }
    Ok(out)
  }

  fn archive(&self, dir: usize, n: u32, path: &Path) -> Result<Arc<File>> {
    let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(f) = open.get(&(dir, n)) {
      return Ok(f.clone());
    }
    let f = Arc::new(File::open(path).at("게임 파일 열기", path)?);
    open.insert((dir, n), f.clone());
    Ok(f)
  }
}
