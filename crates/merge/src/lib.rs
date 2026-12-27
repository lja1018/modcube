//! 병합. 여러 스킨이 고친 같은 파일을 게임 원본과 비교해, 스킨마다 바꾼 곳만 골라 합친다.
//!
//! 내용만 받아 내용만 돌려준다. 파일을 읽고 쓰는 일은 부르는 쪽이 한다.

mod json;
mod strings;

pub use strings::{is_strings, strings};

/// 합친 결과
#[derive(Debug)]
pub struct Merged {
  pub bytes: Vec<u8>,
  /// 여러 스킨이 같은 곳을 다르게 바꾼 곳. 결과에는 아래쪽 스킨의 값이 들어 있다
  pub conflicts: Vec<Conflict>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Conflict {
  /// 문구의 이름 (`Key`)
  pub key: String,
  /// 언어 (`koKR` 등)
  pub field: String,
  /// 게임 원본의 값. 스킨이 새로 넣은 문구면 없다
  pub original: Option<String>,
  /// 받은 스킨과 같은 순서. 이 곳을 바꾸지 않은 스킨은 None
  pub values: Vec<Option<String>>,
}

/// 읽을 수 없는 파일
#[derive(Debug, PartialEq)]
pub struct Broken {
  /// 몇 번째 스킨의 파일인지. 게임 원본이면 None
  pub skin: Option<usize>,
  pub line: usize,
}
