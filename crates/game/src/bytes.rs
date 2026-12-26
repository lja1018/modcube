use modcube_skins::{Error, Result};

/// 게임 파일의 내용이 형식과 다를 때
pub(crate) fn broken(what: &str) -> Error {
  Error(format!("게임 파일을 읽을 수 없습니다. 게임이 업데이트 중이면 끝난 뒤 다시 해 주세요 ({what})"))
}

/// 범위를 벗어나면 앱이 꺼지지 않고 오류가 된다
pub(crate) fn part<'a>(b: &'a [u8], at: usize, len: usize, what: &str) -> Result<&'a [u8]> {
  at.checked_add(len).and_then(|end| b.get(at..end)).ok_or_else(|| broken(what))
}

/// 큰 자리부터 적힌 수 (8바이트까지)
pub(crate) fn be(b: &[u8]) -> u64 {
  b.iter().fold(0, |n, x| n << 8 | u64::from(*x))
}

pub(crate) fn be_at(b: &[u8], at: usize, len: usize, what: &str) -> Result<usize> {
  Ok(be(part(b, at, len, what)?) as usize)
}
