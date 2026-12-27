//! 비교용 원본 보관함: `originals/<게임 버전>.pack`

use crate::{Game, Pack, Storage, prepare};
use modcube_skins::{IoContext, Result, err};
use serde::Serialize;
use std::{
  cmp::Reverse,
  fs, io,
  path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Kept {
  pub version: String,
  pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
  /// 지금 설치된 게임의 버전
  pub current: Option<String>,
  /// 지금 버전에서 읽지 못해 빠진 파일 수
  pub missing: usize,
  /// 새 버전부터
  pub kept: Vec<Kept>,
  /// 지금 버전을 준비하지 못한 이유
  pub error: Option<String>,
}

pub struct Originals {
  dir: PathBuf,
}

impl Originals {
  /// `root` 는 앱 자료 폴더
  pub fn new(root: &Path) -> Self {
    Originals { dir: root.join("originals") }
  }

  /// 버전이 그대로 파일 이름이 되므로 숫자와 점만 받는다
  fn path(&self, version: &str) -> Result<PathBuf> {
    if !version.starts_with(|c: char| c.is_ascii_digit()) || !version.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
      return err(format!("알 수 없는 게임 버전입니다: {version}"));
    }
    Ok(self.dir.join(format!("{version}.pack")))
  }

  /// 지금 버전의 원본이 없거나 빠진 파일이 있으면 만든다. 실패해도 이미 있는 원본은 그대로다
  pub fn prepare(&self, game: Option<&Game>) -> Result<Report> {
    let made = game.map_or(Ok(()), |g| self.make(g));
    let mut report = self.report(game)?;
    let ready = report.kept.iter().any(|k| Some(&k.version) == report.current.as_ref());
    report.error = made.err().filter(|_| !ready).map(|e| e.to_string());
    Ok(report)
  }

  fn make(&self, game: &Game) -> Result<()> {
    if let Some(v) = &game.version {
      let path = self.path(v)?;
      match Pack::open(&path) {
        Ok(p) if p.missing() == 0 => return Ok(()),
        Ok(_) => {}
        // 깨진 것을 준비된 것으로 보이지 않게 치운다
        Err(_) if path.exists() => fs::remove_file(&path).at("깨진 게임 원본 지우기", &path)?,
        Err(_) => {}
      }
    }
    let storage = Storage::open(game)?;
    fs::create_dir_all(&self.dir).at("게임 원본 폴더 만들기", &self.dir)?;
    prepare(&storage, &self.path(storage.version())?).map(drop)
  }

  /// 이 버전의 원본이 준비되어 있는지. 내용은 열어 보지 않는다
  pub fn has(&self, version: &str) -> bool {
    self.path(version).is_ok_and(|p| p.is_file())
  }

  pub fn open(&self, version: &str) -> Result<Pack> {
    Pack::open(&self.path(version)?)
  }

  /// 게임의 모든 파일 이름. 지금 버전이 없으면 보관한 것 중 가장 새 버전의 것
  pub fn names(&self, game: Option<&Game>) -> Vec<String> {
    let kept = self.kept().unwrap_or_default();
    let versions = game.and_then(|g| g.version.clone()).into_iter().chain(kept.into_iter().map(|k| k.version));
    let pack = versions.filter_map(|v| Pack::open(&self.path(&v).ok()?).ok()).next();
    pack.map(|p| p.files().map(str::to_string).collect()).unwrap_or_default()
  }

  pub fn report(&self, game: Option<&Game>) -> Result<Report> {
    let current = game.and_then(|g| g.version.clone());
    let missing = current.as_ref().and_then(|v| Pack::open(&self.path(v).ok()?).ok()).map_or(0, |p| p.missing());
    Ok(Report { current, missing, kept: self.kept()?, error: None })
  }

  fn kept(&self) -> Result<Vec<Kept>> {
    let entries = match fs::read_dir(&self.dir) {
      Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
      r => r.at("게임 원본 폴더 읽기", &self.dir)?,
    };
    let mut kept = Vec::new();
    for e in entries {
      let e = e.at("게임 원본 폴더 읽기", &self.dir)?;
      let name = e.file_name().to_string_lossy().into_owned();
      let Some(version) = name.strip_suffix(".pack").filter(|v| self.path(v).is_ok()) else { continue };
      kept.push(Kept { version: version.into(), bytes: e.metadata().at("게임 원본 폴더 읽기", &self.dir)?.len() });
    }
    kept.sort_by_cached_key(|k| Reverse(k.version.split('.').map(|n| n.parse().unwrap_or(0)).collect::<Vec<u64>>()));
    Ok(kept)
  }

  pub fn delete(&self, version: &str) -> Result<()> {
    let path = self.path(version)?;
    fs::remove_file(&path).at("게임 원본 지우기", &path)
  }
}
