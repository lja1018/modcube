//! 불러오기 1단계: 받은 zip·폴더에서 스킨 후보를 찾는다. 보관함은 아직 바뀌지 않는다.

use crate::{
  archive::{self, Kind},
  error::{Result, err},
  name, scan,
};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
  /// 받은 파일 안에서의 위치
  pub location: String,
  pub name: String,
  pub description: String,
  pub files: usize,
  /// 보관함에 같은 이름이 이미 있다
  pub exists: bool,
}

pub(crate) struct Found {
  pub candidate: Candidate,
  pub root: PathBuf,
  pub readme: Option<PathBuf>,
  pub image: Option<PathBuf>,
}

/// 스킨이 아닌 파일을 받았을 때의 안내
pub(crate) fn refuse(kind: Kind) -> Result<()> {
  match kind {
    Kind::Zip => Ok(()),
    Kind::Rar | Kind::SevenZip => err("rar, 7z 파일은 바로 넣을 수 없습니다. 압축을 푼 뒤 그 폴더를 넣어 주세요"),
    Kind::Mpq => err("mpq 파일은 아직 넣을 수 없습니다"),
    Kind::Unknown => err("zip 파일이나 폴더만 넣을 수 있습니다"),
  }
}

fn strip_mpq(s: &str) -> &str {
  let cut = s.len().saturating_sub(4);
  if cut > 0 && s.is_char_boundary(cut) && s[cut..].eq_ignore_ascii_case(".mpq") { &s[..cut] } else { s }
}

/// 여러 스킨이 들었을 때 서로 구별되는 폴더 이름. 없으면 빈 글자
fn folder_name(root: &Path, top: &Path) -> String {
  let rel = root.strip_prefix(top).unwrap_or(root);
  let parts = rel.iter().map(|p| p.to_string_lossy().into_owned()).filter(|p| !p.eq_ignore_ascii_case("data"));
  parts.last().map(|p| strip_mpq(&p).to_string()).unwrap_or_default()
}

fn found(root: PathBuf, top: &Path, title: &str) -> Result<Found> {
  let readme = scan::nearest(&root, top, scan::readme_in);
  let location = root.strip_prefix(top).unwrap_or(&root).to_string_lossy().replace('\\', "/");
  Ok(Found {
    candidate: Candidate {
      location: name::nfc(&location),
      name: name::suggest(title),
      description: readme.as_deref().map(scan::first_line).unwrap_or_default(),
      files: scan::game_files(&root)?.len(),
      exists: false,
    },
    image: scan::nearest(&root, top, scan::image_in),
    readme,
    root,
  })
}

/// `title` 은 받은 파일·폴더의 이름 (확장자 없이)
pub(crate) fn scan_folder(top: &Path, title: &str) -> Result<Vec<Found>> {
  let roots = scan::find_roots(top)?;
  if roots.is_empty() {
    let files = scan::files_under(top)?;
    if files.is_empty() {
      return err("비어 있습니다. 안에 파일이 하나도 없습니다");
    }
    let shown: Vec<_> = files.iter().take(5).map(String::as_str).collect();
    let more = if files.len() > shown.len() { format!(" 외 {}개", files.len() - shown.len()) } else { String::new() };
    return err(format!("스킨이 아닌 것 같습니다. 스킨에 있어야 할 hd, global, local 폴더가 보이지 않습니다. 들어 있는 파일: {}{more}", shown.join(", ")));
  }
  let single = roots.len() == 1;
  let title = strip_mpq(title);
  let mut out: Vec<Found> = Vec::new();
  for root in roots {
    let folder = folder_name(&root, top);
    let base = if single || folder.is_empty() { title.to_string() } else { folder };
    let mut f = found(root, top, &base)?;
    // 서로 다른 버전이 같은 폴더 이름을 쓰면 번호를 붙인다
    let (stem, mut n) = (f.candidate.name.clone(), 2);
    while out.iter().any(|o| name::key(&o.candidate.name) == name::key(&f.candidate.name)) {
      f.candidate.name = format!("{stem} ({n})");
      n += 1;
    }
    out.push(f);
  }
  Ok(out)
}

pub(crate) fn open(path: &Path, staging: &Path) -> Result<Vec<Found>> {
  let full = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
  if path.is_dir() {
    return scan_folder(path, &full);
  }
  refuse(archive::kind(path)?)?;
  archive::unzip(path, staging)?;
  let stem = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or(full);
  scan_folder(staging, &stem)
}
