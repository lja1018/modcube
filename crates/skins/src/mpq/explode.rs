//! 옛 mpq 가 쓰는 PKWARE 압축(implode) 풀기.
//!
//! Mark Adler 의 blast.c (zlib 라이선스, Copyright (C) 2003, 2012, 2013 Mark Adler) 를 Rust 로 옮기며 고친 것이다. 원본이 아니다.

const MAX_BITS: usize = 13;

/// 부호 길이를 (반복 - 1) << 4 | 길이 로 줄여 적은 표
const LITERAL: [u8; 98] = [
  11, 124, 8, 7, 28, 7, 188, 13, 76, 4, 10, 8, 12, 10, 12, 10, 8, 23, 8, 9, 7, 6, 7, 8, 7, 6, 55, 8, 23, 24, 12, 11, 7, 9, 11, 12, 6, 7, 22, 5, 7, 24,
  6, 11, 9, 6, 7, 22, 7, 11, 38, 7, 9, 8, 25, 11, 8, 11, 9, 12, 8, 12, 5, 38, 5, 38, 5, 11, 7, 5, 6, 21, 6, 10, 53, 8, 7, 24, 10, 27, 44, 253, 253,
  253, 252, 252, 252, 13, 12, 45, 12, 45, 12, 61, 12, 45, 44, 173,
];
const LENGTH: [u8; 6] = [2, 35, 36, 53, 38, 23];
const DISTANCE: [u8; 7] = [2, 20, 53, 230, 247, 151, 248];
const BASE: [usize; 16] = [3, 2, 4, 5, 6, 7, 8, 9, 10, 12, 16, 24, 40, 72, 136, 264];
const EXTRA: [u32; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
const END: usize = 519;

struct Codes {
  count: [usize; MAX_BITS + 1],
  symbol: Vec<usize>,
}

impl Codes {
  fn new(packed: &[u8]) -> Self {
    let lengths: Vec<usize> = packed.iter().flat_map(|p| std::iter::repeat_n(usize::from(p & 15), usize::from(p >> 4) + 1)).collect();
    let mut count = [0; MAX_BITS + 1];
    for l in &lengths {
      count[*l] += 1;
    }
    let mut symbol: Vec<usize> = (0..lengths.len()).collect();
    symbol.sort_by_key(|s| lengths[*s]);
    Codes { count, symbol }
  }
}

struct Bits<'a> {
  data: &'a [u8],
  at: usize,
}

impl Bits<'_> {
  fn take(&mut self, n: u32) -> Option<usize> {
    let mut v = 0;
    for i in 0..n {
      let byte = self.data.get(self.at / 8)?;
      v |= usize::from(byte >> (self.at % 8) & 1) << i;
      self.at += 1;
    }
    Some(v)
  }

  /// 부호는 비트가 뒤집혀 있다
  fn symbol(&mut self, c: &Codes) -> Option<usize> {
    let (mut code, mut first, mut index) = (0, 0, 0);
    for count in &c.count[1..] {
      code |= self.take(1)? ^ 1;
      if code < first + count {
        return c.symbol.get(index + code - first).copied();
      }
      index += count;
      first = (first + count) << 1;
      code <<= 1;
    }
    None
  }
}

/// `limit` 보다 많이 풀리거나 형식이 다르면 None
pub(super) fn explode(data: &[u8], limit: usize) -> Option<Vec<u8>> {
  let mut b = Bits { data, at: 0 };
  let (coded, dict) = (b.take(8)?, b.take(8)? as u32);
  if coded > 1 || !(4..=6).contains(&dict) {
    return None;
  }
  let (literal, length, distance) = (Codes::new(&LITERAL), Codes::new(&LENGTH), Codes::new(&DISTANCE));
  let mut out = Vec::new();
  loop {
    if b.take(1)? == 0 {
      out.push(if coded == 1 { b.symbol(&literal)? } else { b.take(8)? } as u8);
    } else {
      let s = b.symbol(&length)?;
      let len = BASE[s] + b.take(EXTRA[s])?;
      if len == END {
        return Some(out);
      }
      let low = if len == 2 { 2 } else { dict };
      let back = (b.symbol(&distance)? << low) + b.take(low)? + 1;
      let from = out.len().checked_sub(back)?;
      if out.len() + len > limit {
        return None;
      }
      for i in from..from + len {
        out.push(out[i]);
      }
    }
    if out.len() > limit {
      return None;
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn explodes_the_known_sample() {
    let packed = [0x00, 0x04, 0x82, 0x24, 0x25, 0x8f, 0x80, 0x7f];
    assert_eq!(explode(&packed, 13).unwrap(), b"AIAIAIAIAIAIA");
    assert_eq!(explode(&packed, 12), None);
    for len in 0..packed.len() - 1 {
      assert_eq!(explode(&packed[..len], 13), None);
    }
  }
}
