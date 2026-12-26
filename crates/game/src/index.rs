//! `.idx`: 키가 어느 `data.NNN` 의 어디에 있는지 적어 둔 표.

use crate::{
  bytes::{be, broken, part},
  storage::Key,
};
use modcube_skins::{IoContext, Result};
use std::{collections::HashMap, fs, path::Path};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Place {
  pub archive: u32,
  pub offset: u64,
  /// 앞에 붙은 머리까지 더한 크기
  pub size: u32,
}

const ENTRY: usize = 18;
const PAGE: usize = 0x200;
/// 나중에 더해진 항목: 해시 4 + 항목 18 + 상태 1 + 빈칸 1
const ADDED: usize = 24;

fn entry(b: &[u8], bits: u32) -> (Key, Place) {
  let mut key = Key::default();
  key.copy_from_slice(&b[..9]);
  let at = be(&b[9..14]);
  // 위치는 큰 자리부터, 크기는 작은 자리부터 적혀 있다
  let size = u32::from_le_bytes([b[14], b[15], b[16], b[17]]);
  (key, Place { archive: (at >> bits) as u32, offset: at & ((1 << bits) - 1), size })
}

pub(crate) fn parse(b: &[u8], out: &mut HashMap<Key, Place>) -> Result<()> {
  let le32 = |at: usize| Ok(u32::from_le_bytes(part(b, at, 4, "idx 머리")?.try_into().unwrap_or_default()) as usize);
  let head = part(b, 8, 16, "idx 머리")?;
  let bits = u32::from(head[7]);
  if head[..2] != [7, 0] || head[4..7] != [4, 5, 9] || !(1..40).contains(&bits) {
    return Err(broken("모르는 idx 형식"));
  }
  let len = le32(0x20)?;
  for e in part(b, 0x28, len, "idx 항목")?.chunks_exact(ENTRY) {
    let (k, p) = entry(e, bits);
    out.insert(k, p);
  }
  // 정리하기 전의 새 항목은 뒤쪽 쪽(page)에 따로 있다. 잘못 읽어도 내용의 MD5 에서 걸린다
  let rest = (0x28 + len).next_multiple_of(0x1000);
  for page in b.get(rest..).unwrap_or_default().chunks_exact(PAGE) {
    for e in page.chunks_exact(ADDED) {
      if e[3] & 0x80 == 0 {
        break;
      }
      if e[22] == 0 {
        let (k, p) = entry(&e[4..22], bits);
        out.entry(k).or_insert(p);
      }
    }
  }
  Ok(())
}

/// 묶음(파일 이름 앞 두 글자)마다 번호가 가장 큰 것이 지금 쓰는 표다
pub(crate) fn load(dir: &Path) -> Result<HashMap<Key, Place>> {
  let mut latest: HashMap<String, String> = HashMap::new();
  for e in fs::read_dir(dir).at("게임 폴더 읽기", dir)? {
    let name = e.at("게임 폴더 읽기", dir)?.file_name().to_string_lossy().to_lowercase();
    if name.len() == 14 && name.ends_with(".idx") && name.as_bytes()[..10].iter().all(u8::is_ascii_hexdigit) {
      let now = latest.entry(name[..2].to_string()).or_default();
      if *now < name {
        *now = name;
      }
    }
  }
  let mut out = HashMap::new();
  for name in latest.values() {
    let path = dir.join(name);
    parse(&fs::read(&path).at("게임 파일 읽기", &path)?, &mut out)?;
  }
  Ok(out)
}
