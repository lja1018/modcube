use crate::{
  error::{Error, IoContext, Result, err},
  text,
};
use std::{
  fs::{self, File},
  io::{self, Read},
  path::{Path, PathBuf},
};
use zip::{ZipArchive, result::ZipError};

/// 풀었을 때 이보다 크면 거부한다 (압축 폭탄, 엉뚱한 파일)
pub(crate) const MAX_TOTAL: u64 = 20 * 1024 * 1024 * 1024;

#[derive(Debug, PartialEq)]
pub(crate) enum Kind {
  Zip,
  Rar,
  SevenZip,
  Mpq,
  Unknown,
}

/// 확장자가 아니라 내용으로 구별한다
pub(crate) fn kind(path: &Path) -> Result<Kind> {
  let mut head = Vec::new();
  File::open(path).at("파일 열기", path)?.take(8).read_to_end(&mut head).at("파일 읽기", path)?;
  Ok(match head.as_slice() {
    [b'P', b'K', 3, 4, ..] | [b'P', b'K', 5, 6, ..] => Kind::Zip,
    [b'R', b'a', b'r', b'!', ..] => Kind::Rar,
    [b'7', b'z', 0xbc, 0xaf, ..] => Kind::SevenZip,
    [b'M', b'P', b'Q', 0x1a | 0x1b, ..] => Kind::Mpq,
    _ => Kind::Unknown,
  })
}

/// 압축 안 경로를 안전한 상대 경로로. 보관함 밖을 가리키면 None
pub(crate) fn safe_path(raw: &str) -> Option<PathBuf> {
  if raw.starts_with(['/', '\\']) {
    return None;
  }
  let mut out = PathBuf::new();
  for part in raw.split(['/', '\\']) {
    match part {
      "" | "." => {}
      ".." => return None,
      p if p.contains([':', '\0']) => return None,
      p => out.push(p),
    }
  }
  Some(out)
}

fn explain(e: ZipError) -> Error {
  Error(match e {
    ZipError::UnsupportedArchive(what) => format!("이 zip 은 압축 방식이 달라 열 수 없습니다. 압축을 푼 폴더를 넣어 주세요 ({what})"),
    ZipError::Io(e) if e.kind() == io::ErrorKind::StorageFull => "디스크에 남은 공간이 부족합니다".into(),
    e => format!("압축 파일을 열 수 없습니다. 파일이 깨졌을 수 있으니 다시 받아 주세요 ({e})"),
  })
}

pub(crate) fn unzip(archive: &Path, dest: &Path) -> Result<()> {
  let mut zip = ZipArchive::new(io::BufReader::new(File::open(archive).at("파일 열기", archive)?)).map_err(explain)?;
  let mut left = MAX_TOTAL;
  for i in 0..zip.len() {
    // 내용을 풀기 전에 이름·암호부터 확인한다
    let (rel, is_dir, is_link) = {
      let f = zip.by_index_raw(i).map_err(explain)?;
      if f.encrypted() {
        return err("암호가 걸린 압축 파일입니다. 압축을 직접 푼 뒤 그 폴더를 넣어 주세요");
      }
      let name = text::decode(f.name_raw());
      let Some(rel) = safe_path(&name) else {
        return err(format!("안전하지 않은 압축 파일이라 추가하지 않았습니다. 다른 폴더에 파일을 쓰려고 합니다 ({name})"));
      };
      (rel, name.ends_with(['/', '\\']), f.is_symlink())
    };
    if is_link || rel.as_os_str().is_empty() {
      continue;
    }
    let out = dest.join(&rel);
    if is_dir {
      fs::create_dir_all(&out).at("폴더 만들기", &out)?;
      continue;
    }
    if let Some(p) = out.parent() {
      fs::create_dir_all(p).at("폴더 만들기", p)?;
    }
    let f = zip.by_index(i).map_err(explain)?;
    let mut w = File::create(&out).at("파일 쓰기", &out)?;
    // 적힌 크기는 믿지 않고 실제로 푼 양을 센다
    let wrote = io::copy(&mut f.take(left + 1), &mut w).map_err(|e| explain(ZipError::Io(e)))?;
    if wrote > left {
      return err("압축을 풀었을 때 용량이 너무 커서 추가하지 않았습니다");
    }
    left -= wrote;
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn blocks_paths_outside() {
    for bad in ["../a", "a/../../b", "/etc/passwd", "\\\\server\\x", "C:\\x", "a\\..\\b"] {
      assert!(safe_path(bad).is_none(), "{bad}");
    }
    assert_eq!(safe_path("a\\b/./c.txt").unwrap(), Path::new("a").join("b").join("c.txt"));
  }
}
