use modcube_game::Pack;
use modcube_merge::Broken;
use modcube_skins::{IoContext, Result, key};
use std::{
  fs,
  path::{Path, PathBuf},
  sync::Mutex,
};

/// 여러 스킨에 있는 파일 하나를 어떻게 했는지
pub(crate) enum Outcome {
  /// 스킨마다 내용이 같아 그대로 넣었다
  Same,
  /// 합쳤다. 여러 스킨이 같은 곳을 다르게 바꾼 곳의 수
  Merged(usize),
  /// 합치지 못해 아래쪽 스킨의 것을 통째로 넣었다. 그 이유
  Whole(String),
}

/// 게임 원본과 비교해 합친다. 원본이 없으면 누가 무엇을 바꿨는지 알 수 없어 합치지 않는다
#[derive(Default)]
pub(crate) struct Merger {
  pack: Option<Mutex<Pack>>,
}

impl Merger {
  pub fn new(pack: Option<Pack>) -> Self {
    Merger { pack: pack.map(Mutex::new) }
  }

  pub fn ready(&self) -> bool {
    self.pack.is_some()
  }

  /// `parts` 는 목록 순서대로 (스킨 이름, 파일). 읽은 크기의 합과 결과를 돌려준다
  pub fn write(&self, rel: &str, parts: &[(String, PathBuf)], to: &Path) -> Result<(u64, Outcome)> {
    let mut files = Vec::with_capacity(parts.len());
    for (_, from) in parts {
      files.push(fs::read(from).at("스킨 파일 읽기", from)?);
    }
    let size = files.iter().map(|f| f.len() as u64).sum();
    let (made, outcome) = if files.windows(2).all(|w| w[0] == w[1]) {
      (None, Outcome::Same)
    } else {
      match self.merge(rel, parts, &files) {
        Ok(m) => (Some(m.bytes), Outcome::Merged(m.conflicts.len())),
        Err(reason) => (None, Outcome::Whole(reason)),
      }
    };
    fs::write(to, made.as_ref().unwrap_or(&files[files.len() - 1])).at("모드 파일 쓰기", to)?;
    Ok((size, outcome))
  }

  /// 합치지 못하면 그 이유
  fn merge(&self, rel: &str, parts: &[(String, PathBuf)], files: &[Vec<u8>]) -> std::result::Result<modcube_merge::Merged, String> {
    let original = self.original(&key(rel))?;
    modcube_merge::strings(original.as_deref(), &files.iter().map(Vec::as_slice).collect::<Vec<_>>()).map_err(|Broken { skin, line }| match skin {
      Some(n) => format!("{} 스킨의 파일을 {line}번째 줄에서 읽지 못했습니다", parts[n].0),
      None => format!("게임 원본을 {line}번째 줄에서 읽지 못했습니다"),
    })
  }

  /// 게임에 없는 파일이면 None
  fn original(&self, rel: &str) -> std::result::Result<Option<Vec<u8>>, String> {
    let Some(pack) = &self.pack else { return Err("비교할 게임 원본이 아직 준비되지 않았습니다".into()) };
    let mut pack = pack.lock().unwrap_or_else(|e| e.into_inner());
    match pack.read(rel) {
      Ok(None) if pack.contains(rel) => Err("비교할 게임 원본에 이 파일이 빠져 있습니다".into()),
      Ok(o) => Ok(o),
      Err(e) => Err(e.to_string()),
    }
  }
}
