//! 폴더 안에서 스킨의 시작 위치(게임의 `data` 폴더에 해당하는 곳)를 찾는다.

use crate::{
  error::{IoContext, Result, err},
  name, text,
};
use std::{
  fs,
  path::{Path, PathBuf},
};

/// 게임이 읽는 최상위 폴더
pub(crate) const GAME_DIRS: [&str; 3] = ["hd", "global", "local"];
const IMAGE_EXTS: [&str; 7] = ["png", "jpg", "jpeg", "jfif", "gif", "webp", "bmp"];
/// 엉뚱한 폴더(예: 사용자 폴더 전체)를 넣었을 때 끝없이 훑지 않게
const MAX_ENTRIES: usize = 200_000;

pub(crate) struct Entry {
  pub path: PathBuf,
  pub name: String,
  pub is_dir: bool,
}

/// 이름순. 심볼릭 링크와 Mac·Windows 가 만든 찌꺼기는 뺀다
pub(crate) fn entries(dir: &Path) -> Result<Vec<Entry>> {
  let mut out = Vec::new();
  for e in fs::read_dir(dir).at("폴더 읽기", dir)? {
    let e = e.at("폴더 읽기", dir)?;
    let kind = e.file_type().at("폴더 읽기", dir)?;
    let name = e.file_name().to_string_lossy().into_owned();
    let junk = name.starts_with('.') || name == "__MACOSX" || matches!(name.to_lowercase().as_str(), "thumbs.db" | "desktop.ini");
    if junk || kind.is_symlink() {
      continue;
    }
    out.push(Entry { path: e.path(), name, is_dir: kind.is_dir() });
  }
  out.sort_by_key(|e| name::key(&e.name));
  Ok(out)
}

fn is_game_dir(e: &Entry) -> bool {
  e.is_dir && GAME_DIRS.contains(&e.name.to_lowercase().as_str())
}

pub(crate) fn game_dirs(dir: &Path) -> Result<Vec<Entry>> {
  Ok(entries(dir)?.into_iter().filter(is_game_dir).collect())
}

/// 폴더 안의 모든 파일을 `/` 로 이은 상대 경로로
pub(crate) fn files_under(dir: &Path) -> Result<Vec<String>> {
  fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) -> Result<()> {
    for e in entries(dir)? {
      let rel = if prefix.is_empty() { e.name.clone() } else { format!("{prefix}/{}", e.name) };
      if e.is_dir {
        walk(&e.path, &rel, out)?;
      } else {
        out.push(rel);
      }
      if out.len() > MAX_ENTRIES {
        return err("파일이 너무 많습니다. 스킨 폴더가 맞는지 확인해 주세요");
      }
    }
    Ok(())
  }
  let mut out = Vec::new();
  walk(dir, "", &mut out)?;
  Ok(out)
}

/// 게임에 들어가는 파일만. 설명·예시 그림은 빠진다
pub(crate) fn game_files(root: &Path) -> Result<Vec<String>> {
  let mut out = Vec::new();
  for d in game_dirs(root)? {
    out.extend(files_under(&d.path)?.into_iter().map(|f| format!("{}/{f}", d.name.to_lowercase())));
  }
  Ok(out)
}

/// 스킨의 시작 위치를 모두 찾는다. 한 압축 파일에 여러 버전이 든 경우가 있다.
///
/// 이미 시작 위치로 잡힌 폴더라도 게임 폴더가 아닌 나머지는 계속 찾는다 (선택용 변형이 옆에 들어 있는 경우).
pub(crate) fn find_roots(top: &Path) -> Result<Vec<PathBuf>> {
  fn walk(dir: &Path, seen: &mut usize, out: &mut Vec<PathBuf>) -> Result<()> {
    let list = entries(dir)?;
    *seen += list.len();
    if *seen > MAX_ENTRIES {
      return err("파일이 너무 많습니다. 스킨 폴더가 맞는지 확인해 주세요");
    }
    if list.iter().any(is_game_dir) {
      out.push(dir.to_path_buf());
    }
    for e in list.iter().filter(|e| e.is_dir && !is_game_dir(e)) {
      walk(&e.path, seen, out)?;
    }
    Ok(())
  }
  let mut out = Vec::new();
  walk(top, &mut 0, &mut out)?;
  // 빈 폴더만 있는 것은 스킨이 아니다
  let mut found = Vec::new();
  for r in out {
    if !game_files(&r)?.is_empty() {
      found.push(r);
    }
  }
  Ok(found)
}

pub(crate) fn readme_in(dir: &Path) -> Option<PathBuf> {
  entries(dir).ok()?.into_iter().find(|e| !e.is_dir && e.name.eq_ignore_ascii_case("readme.txt")).map(|e| e.path)
}

pub(crate) fn image_in(dir: &Path) -> Option<PathBuf> {
  entries(dir).ok()?.into_iter().find(|e| !e.is_dir && is_image(&e.path) && stem_is_image(&e.name)).map(|e| e.path)
}

fn stem_is_image(name: &str) -> bool {
  name.to_lowercase().starts_with("image.")
}

pub(crate) fn is_image(path: &Path) -> bool {
  path.extension().is_some_and(|x| IMAGE_EXTS.contains(&x.to_string_lossy().to_lowercase().as_str()))
}

pub(crate) fn first_line(readme: &Path) -> String {
  let Ok(bytes) = fs::read(readme) else { return String::new() };
  text::decode(&bytes).lines().next().unwrap_or("").trim().to_string()
}

/// 시작 위치에서 위로 올라가며 설명·예시 그림을 찾는다 (`이름/이름.mpq/data` 의 바깥에 둔 경우)
pub(crate) fn nearest(root: &Path, top: &Path, find: fn(&Path) -> Option<PathBuf>) -> Option<PathBuf> {
  root.ancestors().take_while(|d| d.starts_with(top)).find_map(find)
}
