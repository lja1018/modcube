//! 폴더 없이 파일만 든 스킨에서, 게임 파일 이름과 맞춰 각 파일이 들어갈 폴더를 찾는다.

use crate::{
  error::{Result, err},
  name, scan,
};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// 폴더 구조 없이 들어 있던 파일 하나
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Loose {
  /// 받은 파일 안에서의 위치
  pub name: String,
  /// 들어갈 수 있는 게임 폴더. 하나면 그 자리가 맞고, 비었으면 게임에 없는 이름이다
  pub folders: Vec<String>,
}

fn split(path: &str) -> (&str, &str) {
  path.rsplit_once('/').unwrap_or(("", path))
}

/// 게임에 넣는 파일이 아닌 것: 설명, 미리 보기 그림, 모드 정보
pub(crate) fn is_aside(rel: &str) -> bool {
  const DOCS: [&str; 10] = ["md", "htm", "html", "url", "lnk", "pdf", "doc", "docx", "hwp", "mpq"];
  let file = split(rel).1.to_lowercase();
  let ext = file.rsplit_once('.').map_or("", |(_, x)| x);
  matches!(file.as_str(), "readme.txt" | "modinfo.json") || DOCS.contains(&ext) || scan::is_image(file.as_ref())
}

/// 이름이 같은 게임 파일을 찾는다. 받은 쪽에 폴더가 일부라도 있으면 그 폴더와 가장 길게 맞는 자리만 남긴다
pub(crate) fn find(files: &[String], names: &[String]) -> Vec<Loose> {
  let keys: Vec<String> = files.iter().map(|f| name::key(f)).collect();
  let mut wanted: HashMap<&str, Vec<usize>> = HashMap::new();
  for (i, k) in keys.iter().enumerate() {
    wanted.entry(split(k).1).or_default().push(i);
  }
  let mut best: Vec<(usize, Vec<&str>)> = vec![(0, Vec::new()); files.len()];
  for n in names {
    let (folder, file) = split(n);
    let Some(found) = wanted.get(file) else { continue };
    if !scan::GAME_DIRS.contains(&folder.split('/').next().unwrap_or("")) {
      continue;
    }
    for &i in found {
      let same = split(&keys[i]).0.rsplit('/').zip(folder.rsplit('/')).take_while(|(a, b)| a == b).count();
      let (most, folders) = &mut best[i];
      if same > *most {
        (*most, *folders) = (same, Vec::new());
      }
      if same == *most {
        folders.push(folder);
      }
    }
  }
  let sorted = |mut folders: Vec<&str>| {
    folders.sort_unstable();
    folders.dedup();
    folders.into_iter().map(String::from).collect()
  };
  files.iter().zip(best).map(|(f, (_, folders))| Loose { name: name::nfc(f), folders: sorted(folders) }).collect()
}

/// 화면에서 받은 폴더를 확인한다. 게임 폴더 밖이나 Windows 에서 못 쓰는 이름은 막는다
fn folder(raw: &str) -> Result<String> {
  let parts: Vec<&str> = raw.split(['/', '\\']).map(str::trim).filter(|p| !p.is_empty()).collect();
  let parts = if parts.first().is_some_and(|p| p.eq_ignore_ascii_case("data")) { &parts[1..] } else { &parts[..] };
  if !parts.first().is_some_and(|p| scan::GAME_DIRS.contains(&p.to_lowercase().as_str())) {
    return err(format!("넣을 폴더는 hd, global, local 중 하나로 시작해야 합니다: {raw}"));
  }
  let mut out = Vec::new();
  for p in parts {
    match name::validate(p) {
      Ok(p) => out.push(p.to_lowercase()),
      Err(_) => return err(format!("폴더에 쓸 수 없는 이름이 있습니다: {raw}")),
    }
  }
  Ok(out.join("/"))
}

/// 파일마다 고른 폴더로 `(파일 번호, 게임 안 경로)` 를 만든다. 폴더가 없는 파일은 뺀다
pub(crate) fn targets(files: &[Loose], places: &[Option<String>]) -> Result<Vec<(usize, String)>> {
  if files.len() != places.len() {
    return err("넣을 자리를 모두 정하지 않았습니다. 다시 넣어 주세요");
  }
  let (mut out, mut used) = (Vec::new(), HashSet::new());
  for (i, (f, place)) in files.iter().zip(places).enumerate() {
    let Some(place) = place else { continue };
    let to = format!("{}/{}", folder(place)?, split(&f.name).1);
    if !used.insert(name::key(&to)) {
      return err(format!("같은 자리에 들어갈 파일이 둘 이상입니다. 하나만 선택해 주세요: {to}"));
    }
    out.push((i, to));
  }
  if out.is_empty() { err("넣을 파일이 하나도 없습니다. 파일을 넣을 폴더를 정해 주세요") } else { Ok(out) }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn folders(file: &str) -> Vec<String> {
    let names = ["global/excel/misc.txt", "global/excel/base/misc.txt", "hd/ui/a.sprite", "other/a.sprite", "hd/x/b.json", "hd/y/b.json"];
    find(&[file.into()], &names.map(String::from)).remove(0).folders
  }

  #[test]
  fn uses_the_folders_it_was_given_to_narrow_down() {
    assert_eq!(folders("misc.txt"), ["global/excel", "global/excel/base"]);
    assert_eq!(folders("Excel/Misc.txt"), ["global/excel"]);
    assert_eq!(folders("스킨/base/misc.txt"), ["global/excel/base"]);
    assert_eq!(folders("아무 폴더/A.sprite"), ["hd/ui"], "게임 폴더 밖의 이름은 자리가 아니다");
    assert_eq!(folders("아무 폴더/b.json"), ["hd/x", "hd/y"]);
    assert!(folders("새그림.sprite").is_empty());
  }

  #[test]
  fn accepts_only_folders_inside_the_game() {
    assert_eq!(folder(" Data\\HD\\global/ui ").unwrap(), "hd/global/ui");
    for bad in ["", "ui", "data", "hd/../..", "/etc", "C:\\hd", "hd/a:b", "hd/con"] {
      assert!(folder(bad).is_err(), "{bad:?}");
    }
  }

  #[test]
  fn never_puts_two_files_in_one_place() {
    let files = ["a/x.json", "b/X.json"].map(|n| Loose { name: n.into(), folders: vec![] });
    let at = |s: &str| Some(s.to_string());
    assert!(targets(&files, &[at("hd"), at("HD")]).is_err());
    assert!(targets(&files, &[None, None]).is_err());
    assert!(targets(&files, &[at("hd")]).is_err());
    assert_eq!(targets(&files, &[None, at("hd")]).unwrap(), [(1, "hd/X.json".to_string())]);
  }

  #[test]
  fn leaves_out_files_that_are_not_for_the_game() {
    for f in ["readme.txt", "a/README.TXT", "x.mpq/modinfo.json", "미리보기.PNG", "홈페이지.url"] {
      assert!(is_aside(f), "{f}");
    }
    for f in ["misc.txt", "a.sprite", "x.json"] {
      assert!(!is_aside(f), "{f}");
    }
  }
}
