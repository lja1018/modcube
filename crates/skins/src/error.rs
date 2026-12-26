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

pub(crate) fn err<T>(message: impl Into<String>) -> Result<T> {
  Err(Error(message.into()))
}

/// 파일 작업이 실패했을 때 무엇을 하다 실패했는지 붙인다
pub(crate) trait IoContext<T> {
  fn at(self, doing: &str, path: &Path) -> Result<T>;
}

impl<T> IoContext<T> for io::Result<T> {
  fn at(self, doing: &str, path: &Path) -> Result<T> {
    self.map_err(|e| {
      let why = match e.kind() {
        io::ErrorKind::PermissionDenied => "이 폴더나 파일을 쓸 권한이 없습니다".to_string(),
        io::ErrorKind::StorageFull => "디스크에 남은 공간이 부족합니다".to_string(),
        io::ErrorKind::NotFound => "파일이나 폴더를 찾을 수 없습니다".to_string(),
        _ => e.to_string(),
      };
      Error(format!("{doing}에 실패했습니다. {why} ({})", path.display()))
    })
  }
}
