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
    ZipError::UnsupportedArchive(what) => format!("미지원 zip. 압축 풀고 폴더로 추가 ({what})"),
    ZipError::Io(e) if e.kind() == io::ErrorKind::StorageFull => "디스크 공간 부족".into(),
    e => format!("압축 파일 손상 ({e})"),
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
        return err("암호 걸린 파일. 압축 풀고 폴더로 추가");
      }
      let name = text::decode(f.name_raw());
      let Some(rel) = safe_path(&name) else {
        return err(format!("위험한 압축 파일 ({name})"));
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
      return err("용량 초과");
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
