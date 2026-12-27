//! 직접 지정한 룬 소리와 글꼴. 고른 파일은 `custom/` 에 복사해 두어 원래 파일을 옮기거나 지워도 된다.

use crate::plan::Fnv;
use modcube_skins::{Error, IoContext, Result, err};
use serde::{Deserialize, Serialize};
use std::{
  fs,
  path::{Path, PathBuf},
};

pub const RUNES: u32 = 33;
const FONTS: [&str; 3] = ["kodia", "irisl", "blizzardglobaltcunicode"];
const HANGUL: std::ops::RangeInclusive<u32> = 0xAC00..=0xD7A3;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Custom {
  /// 범위가 겹치면 뒤의 것을 쓴다
  pub sounds: Vec<CustomSound>,
  pub font: Option<CustomFont>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomSound {
  pub id: String,
  /// 고른 파일 이름
  pub name: String,
  pub from: u32,
  pub to: u32,
  /// `custom/` 안의 파일
  file: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomFont {
  /// 내용으로 만든 값
  pub id: String,
  pub name: String,
  /// 바꿀 게임 글꼴
  pub targets: Vec<String>,
  pub hangul: Hangul,
  file: String,
}

/// 한글이 얼마나 들어 있는지
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hangul {
  All,
  Some,
  None,
}

pub(crate) struct Store {
  file: PathBuf,
  dir: PathBuf,
  pub custom: Custom,
}

impl Store {
  pub fn open(root: &Path) -> Self {
    let file = root.join("custom.json");
    let custom = fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    Store { file, dir: root.join("custom"), custom }
  }

  /// 만든 모드가 지금과 같은지 볼 때 쓴다. 지정한 것이 없으면 비어 있다
  pub fn mark(&self) -> String {
    if self.custom == Custom::default() { String::new() } else { serde_json::to_string(&self.custom).unwrap_or_default() }
  }

  /// 이 룬에 지정한 소리
  pub fn sound_of(&self, rune: u32) -> Option<PathBuf> {
    self.custom.sounds.iter().rfind(|s| (s.from..=s.to).contains(&rune)).map(|s| self.dir.join(&s.file))
  }

  pub fn sound(&self, id: &str) -> Option<PathBuf> {
    self.custom.sounds.iter().find(|s| s.id == id).map(|s| self.dir.join(&s.file))
  }

  pub fn font(&self) -> Option<PathBuf> {
    self.custom.font.as_ref().map(|f| self.dir.join(&f.file))
  }

  pub fn add_sound(&mut self, path: &Path, from: u32, to: u32) -> Result<()> {
    check(from, to)?;
    let bytes = fs::read(path).at("소리 파일 읽기", path)?;
    if !bytes.starts_with(b"fLaC") {
      return err(format!("flac 파일이 아닙니다: {}", name(path)));
    }
    let (_, file) = self.keep(&bytes, "flac")?;
    let id = (1..).map(|n| n.to_string()).find(|id| self.sound(id).is_none()).unwrap_or_default();
    self.update(|c| c.sounds.push(CustomSound { id, name: name(path), from, to, file }))
  }

  pub fn place_sound(&mut self, id: &str, from: u32, to: u32) -> Result<()> {
    check(from, to)?;
    self.update(|c| {
      if let Some(s) = c.sounds.iter_mut().find(|s| s.id == id) {
        (s.from, s.to) = (from, to);
      }
    })
  }

  pub fn remove_sound(&mut self, id: &str) -> Result<()> {
    self.update(|c| c.sounds.retain(|s| s.id != id))
  }

  /// None 이면 뺀다
  pub fn set_font(&mut self, path: Option<&Path>) -> Result<()> {
    let Some(path) = path else { return self.update(|c| c.font = None) };
    let bytes = fs::read(path).at("글꼴 파일 읽기", path)?;
    let Some(hangul) = hangul(&bytes) else { return err(format!("ttf 글꼴이 아닙니다: {}", name(path))) };
    let (id, file) = self.keep(&bytes, "ttf")?;
    self.update(|c| {
      let targets = c.font.take().map_or_else(|| vec![FONTS[0].into()], |f| f.targets);
      c.font = Some(CustomFont { id, name: name(path), targets, hangul, file });
    })
  }

  pub fn set_font_targets(&mut self, targets: Vec<String>) -> Result<()> {
    if targets.is_empty() || targets.iter().any(|t| !FONTS.contains(&t.as_str())) {
      return err("바꿀 게임 글꼴을 하나 이상 선택해 주세요");
    }
    self.update(|c| {
      if let Some(f) = &mut c.font {
        f.targets = targets;
      }
    })
  }

  /// (내용으로 만든 값, 파일 이름)
  fn keep(&self, bytes: &[u8], ext: &str) -> Result<(String, String)> {
    let mut hash = Fnv::new();
    hash.add(bytes);
    let id = format!("{:016x}", hash.0);
    let file = format!("{id}.{ext}");
    fs::create_dir_all(&self.dir).at("고른 파일 보관", &self.dir)?;
    let (to, tmp) = (self.dir.join(&file), self.dir.join(format!("{file}.tmp")));
    fs::write(&tmp, bytes).at("고른 파일 보관", &tmp)?;
    fs::rename(&tmp, &to).at("고른 파일 보관", &to)?;
    Ok((id, file))
  }

  fn update(&mut self, change: impl FnOnce(&mut Custom)) -> Result<()> {
    let mut next = self.custom.clone();
    change(&mut next);
    let tmp = self.file.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(&next).map_err(|e| Error(e.to_string()))?).at("설정 저장", &tmp)?;
    fs::rename(&tmp, &self.file).at("설정 저장", &self.file)?;
    let before = files(&std::mem::replace(&mut self.custom, next));
    let now = files(&self.custom);
    for gone in before.iter().filter(|f| !now.contains(f)) {
      // 복사해 둔 것이라 남아도 해가 없다
      let _ = fs::remove_file(self.dir.join(gone));
    }
    Ok(())
  }
}

fn files(c: &Custom) -> Vec<String> {
  c.sounds.iter().map(|s| s.file.clone()).chain(c.font.iter().map(|f| f.file.clone())).collect()
}

fn name(path: &Path) -> String {
  path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn check(from: u32, to: u32) -> Result<()> {
  if 1 <= from && from <= to && to <= RUNES { Ok(()) } else { err("룬 범위가 잘못되었습니다") }
}

/// 글꼴의 글자 목록(`cmap`)을 읽어 한글을 센다. ttf 가 아니거나 깨졌으면 None
fn hangul(font: &[u8]) -> Option<Hangul> {
  let u16_at = |at: usize| Some(u32::from(u16::from_be_bytes(font.get(at..at + 2)?.try_into().ok()?)));
  let u32_at = |at: usize| Some(u32::from_be_bytes(font.get(at..at + 4)?.try_into().ok()?));
  if ![&[0, 1, 0, 0][..], b"true"].contains(&font.get(..4)?) {
    return None;
  }
  let table = (0..u16_at(4)? as usize).map(|n| 12 + n * 16).find(|at| font.get(*at..at + 4) == Some(b"cmap"))?;
  let cmap = u32_at(table + 8)? as usize;
  let mut ranges = Vec::new();
  for n in 0..u16_at(cmap + 2)? as usize {
    let sub = cmap + u32_at(cmap + 8 + n * 8)? as usize;
    match u16_at(sub)? {
      4 => {
        let twice = u16_at(sub + 6)? as usize;
        for at in (0..twice).step_by(2) {
          ranges.push((u16_at(sub + 16 + twice + at)?, u16_at(sub + 14 + at)?));
        }
      }
      12 => {
        for n in 0..u32_at(sub + 12)? as usize {
          let at = sub + 16 + n * 12;
          ranges.push((u32_at(at)?, u32_at(at + 4)?));
        }
      }
      _ => {}
    }
  }
  ranges.sort_unstable();
  let (mut count, mut next) = (0, *HANGUL.start());
  for (from, to) in ranges {
    let (from, to) = (from.max(next), to.min(*HANGUL.end()));
    if from <= to {
      count += to - from + 1;
      next = to + 1;
    }
  }
  Some(match count {
    0 => Hangul::None,
    n if n == HANGUL.end() - HANGUL.start() + 1 => Hangul::All,
    _ => Hangul::Some,
  })
}
