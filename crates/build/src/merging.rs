use modcube_game::Pack;
use modcube_merge::{Broken, Cell, Merged, MergedParts, Part, Picks, is_strings};
use modcube_skins::{IoContext, Result, key};
use std::{fs, path::PathBuf, sync::Mutex};

/// 여러 스킨에 있는 파일 하나를 어떻게 했는지
pub(crate) enum Outcome {
  /// 스킨마다 내용이 같아 그대로 넣었다
  Same,
  /// 합쳤다. 여러 스킨이 같은 곳을 다르게 바꾼 곳들
  Words(Vec<Cell>),
  Parts(Vec<Part>),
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

  /// `parts` 는 목록 순서대로 (스킨 이름, 파일). 읽은 크기의 합과 넣을 내용, 어떻게 했는지를 돌려준다
  pub fn make(&self, rel: &str, parts: &[(String, PathBuf)], picks: &Picks) -> Result<(u64, Vec<u8>, Outcome)> {
    let mut files = read(parts)?;
    let size = files.iter().map(|f| f.len() as u64).sum();
    let outcome = if all_same(&files) {
      Outcome::Same
    } else {
      let merged = self.compare(rel, parts, &files, |original, files| {
        if is_strings(&key(rel)) {
          modcube_merge::strings(original, files, picks).map(|Merged { bytes, conflicts }| (bytes, Outcome::Words(conflicts)))
        } else {
          let merge = if modcube_merge::is_preset(&key(rel)) { modcube_merge::preset } else { modcube_merge::parts };
          merge(original, files, picks).map(|MergedParts { bytes, conflicts }| (bytes, Outcome::Parts(conflicts)))
        }
      });
      match merged {
        Ok((bytes, outcome)) => return Ok((size, bytes, outcome)),
        Err(reason) => Outcome::Whole(reason),
      }
    };
    Ok((size, files.pop().unwrap_or_default(), outcome))
  }

  /// 충돌 없이 합쳐지는 문구. 합치지 못하는 파일이면 비어 있다
  pub fn settled(&self, rel: &str, parts: &[(String, PathBuf)]) -> Result<Vec<Cell>> {
    let files = read(parts)?;
    if all_same(&files) {
      return Ok(Vec::new());
    }
    Ok(self.compare(rel, parts, &files, modcube_merge::settled).unwrap_or_default())
  }

  /// 원본과 함께 넘겨 비교한다. 하지 못하면 그 이유
  fn compare<T>(
    &self,
    rel: &str,
    parts: &[(String, PathBuf)],
    files: &[Vec<u8>],
    work: impl FnOnce(Option<&[u8]>, &[&[u8]]) -> std::result::Result<T, Broken>,
  ) -> std::result::Result<T, String> {
    let original = self.original(&key(rel))?;
    work(original.as_deref(), &files.iter().map(Vec::as_slice).collect::<Vec<_>>()).map_err(|Broken { skin, line }| match skin {
      Some(n) => format!("{} 스킨의 파일을 {line}번째 줄에서 읽지 못했습니다", parts[n].0),
      None => format!("게임 원본을 {line}번째 줄에서 읽지 못했습니다"),
    })
  }

  /// `folder` 아래에서 이름이 `end` 로 끝나는 게임 파일
  pub fn find(&self, folder: &str, end: &str) -> Option<String> {
    let pack = self.pack.as_ref()?.lock().unwrap_or_else(|e| e.into_inner());
    pack.files().find(|f| f.starts_with(folder) && f.ends_with(end)).map(str::to_string)
  }

  /// 게임에 있는 파일인지. 원본이 없으면 모른다
  pub fn known(&self, rel: &str) -> Option<bool> {
    Some(self.pack.as_ref()?.lock().unwrap_or_else(|e| e.into_inner()).contains(rel))
  }

  /// 게임에 없는 파일이면 None
  pub fn original(&self, rel: &str) -> std::result::Result<Option<Vec<u8>>, String> {
    let Some(pack) = &self.pack else { return Err("게임 원본이 아직 준비되지 않았습니다".into()) };
    let packed = {
      let mut pack = pack.lock().unwrap_or_else(|e| e.into_inner());
      match pack.packed(rel) {
        Ok(None) if pack.contains(rel) => return Err("게임 원본에 이 파일이 빠져 있습니다".into()),
        got => got,
      }
    };
    // 큰 파일은 푸는 데 오래 걸려, 다른 코어가 기다리지 않게 잠금을 푼 뒤에 한다
    packed.and_then(|p| p.map(|p| p.unpack()).transpose()).map_err(|e| e.to_string())
  }
}

fn read(parts: &[(String, PathBuf)]) -> Result<Vec<Vec<u8>>> {
  parts.iter().map(|(_, from)| fs::read(from).at("스킨 파일 읽기", from)).collect()
}

fn all_same(files: &[Vec<u8>]) -> bool {
  files.windows(2).all(|w| w[0] == w[1])
}
