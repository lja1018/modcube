use std::{fmt, io, path::Path};

/// 화면에 그대로 보여 주는 한국어 오류
#[derive(Debug)]
pub struct Error(pub String);

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.0)
  }
}

impl std::error::Error for Error {}

pub fn err<T>(message: impl Into<String>) -> Result<T> {
  Err(Error(message.into()))
}

/// 파일 작업이 실패했을 때 무엇을 하다 실패했는지 붙인다
pub trait IoContext<T> {
  fn at(self, doing: &str, path: &Path) -> Result<T>;
}

impl<T> IoContext<T> for io::Result<T> {
  fn at(self, doing: &str, path: &Path) -> Result<T> {
    self.map_err(|e| {
      let why = match e.kind() {
        io::ErrorKind::PermissionDenied => "권한 없음".to_string(),
        io::ErrorKind::StorageFull => "디스크 공간 부족".to_string(),
        io::ErrorKind::NotFound => "파일 없음".to_string(),
        _ => e.to_string(),
      };
      Error(format!("{doing} 실패: {why} ({})", path.display()))
    })
  }
}
