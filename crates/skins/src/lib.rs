//! 스킨 보관함.
//!
//! 스킨 하나가 `skins/<이름>/` 폴더 하나다. 안에는 게임 폴더(`hd`·`global`·`local`)와 `readme.txt`(첫 줄이 설명), `image.*`(예시)가 있다.
//! 순서와 켜짐은 `library.json` 에 둔다. 아래쪽(뒤) 스킨이 우선한다.

mod archive;
mod error;
mod import;
mod library;
mod mpq;
mod name;
mod place;
mod scan;
mod text;

pub use error::{Error, IoContext, Result, err};
pub use import::Candidate;
pub use library::{Choice, Inspection, Library, Overlap, Skin, Source, part_of};
pub use mpq::Skipped;
pub use name::key;
pub use place::Loose;
