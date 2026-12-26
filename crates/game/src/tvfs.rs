//! TVFS: 게임 안의 폴더와 파일 이름을 적어 둔 표.

use crate::{
  bytes::{be_at, broken, part},
  storage::Key,
};
use modcube_skins::Result;

const WHAT: &str = "파일 목록";
/// 깨진 표를 끝없이 따라 들어가지 않게
const MAX_DEPTH: usize = 128;

pub(crate) struct Node {
  pub path: String,
  /// 조각마다의 키. 거의 모두 하나다
  pub keys: Vec<Key>,
}

struct Table<'a> {
  b: &'a [u8],
  /// 파일마다의 조각 목록이 시작하는 곳
  spans: usize,
  /// 조각의 키가 적힌 표
  keys: usize,
  /// 그 표 안의 위치를 적는 데 쓰는 바이트 수
  width: usize,
  out: Vec<Node>,
}

pub(crate) fn parse(b: &[u8], prefix: &str) -> Result<Vec<Node>> {
  if !b.starts_with(b"TVFS") {
    return Err(broken(WHAT));
  }
  let n = |at| be_at(b, at, 4, WHAT);
  let (mut from, len, spans, keys, size) = (n(12)?, n(16)?, n(20)?, n(28)?, n(32)?);
  let width = match size {
    0x100_0000.. => 4,
    0x1_0000.. => 3,
    0x100.. => 2,
    _ => 1,
  };
  part(b, from, len, WHAT)?;
  let end = from + len;
  if b.get(from) == Some(&0xff) {
    from += 5;
  }
  let mut t = Table { b, spans, keys, width, out: Vec::new() };
  t.walk(from, end, prefix, 0)?;
  Ok(t.out)
}

impl Table<'_> {
  fn walk(&mut self, mut at: usize, end: usize, base: &str, depth: usize) -> Result<()> {
    if depth > MAX_DEPTH {
      return Err(broken(WHAT));
    }
    let b = self.b;
    let peek = |at: usize| if at < end { b.get(at).copied() } else { None };
    let mut path = base.to_string();
    while at < end {
      if peek(at) == Some(0) {
        slash(&mut path);
        at += 1;
      }
      if let Some(n) = peek(at).filter(|n| *n != 0xff) {
        path.push_str(&String::from_utf8_lossy(part(b, at + 1, n.into(), WHAT)?).to_lowercase().replace('\\', "/"));
        at += 1 + usize::from(n);
      }
      let mut after = false;
      if peek(at) == Some(0) {
        after = true;
        at += 1;
      }
      if peek(at) != Some(0xff) {
        // 이름이 아직 끝나지 않았다. 다음 조각과 이어진다
        slash(&mut path);
        continue;
      }
      let value = be_at(b, at + 1, 4, WHAT)?;
      at += 5;
      if after {
        slash(&mut path);
      }
      if value & 0x8000_0000 != 0 {
        // 폴더. 크기에는 자기 자신의 4바이트가 들어 있다
        let len = (value & 0x7fff_ffff).checked_sub(4).ok_or_else(|| broken(WHAT))?;
        if at + len > end {
          return Err(broken(WHAT));
        }
        self.walk(at, at + len, &path, depth + 1)?;
        at += len;
      } else {
        let keys = self.keys_at(value)?;
        self.out.push(Node { path: std::mem::take(&mut path), keys });
      }
      path.clear();
      path.push_str(base);
    }
    Ok(())
  }

  fn keys_at(&self, value: usize) -> Result<Vec<Key>> {
    let at = self.spans + value;
    let count = be_at(self.b, at, 1, WHAT)?;
    // 조각마다: 시작 4 + 크기 4 + 키가 적힌 곳
    let row = 8 + self.width;
    (0..count)
      .map(|i| {
        let place = be_at(self.b, at + 1 + i * row + 8, self.width, WHAT)?;
        part(self.b, self.keys + place, size_of::<Key>(), WHAT)?.try_into().map_err(|_| broken(WHAT))
      })
      .collect()
  }
}

fn slash(path: &mut String) {
  if !path.is_empty() && !path.ends_with(['/', ':']) {
    path.push('/');
  }
}
