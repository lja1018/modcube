//! 불러오기 1단계: 받은 zip·폴더에서 스킨 후보를 찾는다. 보관함은 아직 바뀌지 않는다.

use crate::{
  archive::{self, Kind},
  error::{IoContext, Result, err},
  mpq::{self, Skipped},
  name, scan,
};
use serde::Serialize;
use std::{
  fs,
  path::{Path, PathBuf},
};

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

/// mpq 에 이름이 적혀 있지 않을 때 맞춰 볼 게임 파일 이름. 필요할 때만 부른다
pub(crate) type Known<'a> = &'a dyn Fn() -> Vec<String>;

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

/// 안에 든 mpq 파일을 `staging` 아래 같은 자리에 같은 이름의 폴더로 푼다. 받은 폴더는 건드리지 않는다
fn unpack_inside(top: &Path, staging: &Path, known: Known) -> Result<Vec<Skipped>> {
  let mut skipped = Vec::new();
  for rel in scan::files_under(top)? {
    let inside_game = rel.split('/').any(|p| scan::GAME_DIRS.contains(&p.to_lowercase().as_str()));
    let from = top.join(&rel);
    if inside_game || strip_mpq(&rel) == rel || archive::kind(&from)? != Kind::Mpq {
      continue;
    }
    let dest = staging.join(&rel);
    let mut source = from.clone();
    if from == dest {
      // zip 에서 푼 것은 그 자리를 폴더가 써야 한다
      source = staging.join(".unpacking");
      fs::rename(&from, &source).at("임시 파일 옮기기", &from)?;
    }
    fs::create_dir_all(&dest).at("폴더 만들기", &dest)?;
    match mpq::extract(&source, &dest, known) {
      Ok(s) => skipped.extend(s.into_iter().map(|s| Skipped { name: format!("{rel}/{}", s.name), ..s })),
      Err(e) => skipped.push(Skipped::one(rel.clone(), e.to_string())),
    }
    if source != from {
      fs::remove_file(&source).at("임시 파일 지우기", &source)?;
      continue;
    }
    // mpq 옆이나 바깥에 있는 설명과 그림도 찾을 수 있게 같은 자리에 둔다
    for dir in Path::new(&rel).ancestors().skip(1) {
      for find in [scan::readme_in, scan::image_in] {
        if let Some(p) = find(&top.join(dir)) {
          let to = staging.join(dir).join(p.file_name().unwrap_or_default());
          fs::copy(&p, &to).at("설명 복사", &p)?;
        }
      }
    }
  }
  Ok(skipped)
}

/// `tops` 는 살펴볼 폴더들, `title` 은 받은 파일·폴더의 이름 (확장자 없이)
fn scan_folders(tops: &[&Path], title: &str, skipped: &[Skipped]) -> Result<Vec<Found>> {
  let mut roots = Vec::new();
  for top in tops {
    roots.extend(scan::find_roots(top)?.into_iter().map(|r| (r, *top)));
  }
  if roots.is_empty() {
    let mut files = Vec::new();
    for top in tops {
      files.extend(scan::files_under(top)?);
    }
    if let Some(s) = skipped.first() {
      let more = if skipped.len() > 1 { format!(" (외 {}건)", skipped.len() - 1) } else { String::new() };
      return err(format!("mpq 에서 스킨 파일을 꺼내지 못했습니다. {}: {}{more}", s.name, s.reason));
    }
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
  for (root, top) in roots {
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

pub(crate) fn open(path: &Path, staging: &Path, known: Known) -> Result<(Vec<Found>, Vec<Skipped>)> {
  let full = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
  if path.is_dir() {
    let skipped = unpack_inside(path, staging, known)?;
    return Ok((scan_folders(&[path, staging], &full, &skipped)?, skipped));
  }
  let skipped = match archive::kind(path)? {
    Kind::Zip => {
      archive::unzip(path, staging)?;
      unpack_inside(staging, staging, known)?
    }
    Kind::Mpq => mpq::extract(path, staging, known)?,
    Kind::Rar | Kind::SevenZip => return err("rar, 7z 파일은 바로 넣을 수 없습니다. 압축을 푼 뒤 그 폴더를 넣어 주세요"),
    Kind::Unknown => return err("zip, mpq 파일이나 폴더만 넣을 수 있습니다"),
  };
  let stem = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or(full);
  Ok((scan_folders(&[staging], &stem, &skipped)?, skipped))
}
