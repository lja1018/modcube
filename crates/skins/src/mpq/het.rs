//! 새 방식의 파일 표(HET·BET). 이름은 64비트 해시 하나로 찾고, 표의 칸은 비트 단위로 붙어 있다.
//!
//! 읽는 방법은 StormLib 의 `SBaseFileTable.cpp` (MIT, `LICENSE-StormLib`) 를 따랐다.

use super::{Block, le, le32};
use std::collections::HashMap;

/// Bob Jenkins 의 hashlittle2 (lookup3.c, 공개 저작물)
fn jenkins(name: &[u8]) -> u64 {
  let name: Vec<u8> = name.iter().map(|c| if *c == b'/' { b'\\' } else { c.to_ascii_lowercase() }).collect();
  let seed = 0xdead_beefu32.wrapping_add(name.len() as u32).wrapping_add(2);
  let (mut a, mut b, mut c) = (seed, seed, seed.wrapping_add(1));
  let mut rest = &name[..];
  while !rest.is_empty() {
    let (part, next) = rest.split_at(rest.len().min(12));
    rest = next;
    let mut block = [0; 12];
    block[..part.len()].copy_from_slice(part);
    a = a.wrapping_add(le32(&block));
    b = b.wrapping_add(le32(&block[4..]));
    c = c.wrapping_add(le32(&block[8..]));
    if rest.is_empty() {
      for r in [14, 11, 25, 16, 4, 14, 24] {
        c = (c ^ b).wrapping_sub(b.rotate_left(r));
        (a, b, c) = (b, c, a);
      }
      // 일곱 번 돌았으니 한 자리 밀려 있다
      (a, b, c) = (c, a, b);
    } else {
      for r in [4, 6, 8, 16, 19, 4] {
        a = a.wrapping_sub(c) ^ c.rotate_left(r);
        c = c.wrapping_add(b);
        (a, b, c) = (b, c, a);
      }
    }
  }
  u64::from(b) << 32 | u64::from(c)
}

/// 이름 해시의 비트 수에 맞춰 줄인 해시
pub(super) fn key(name: &[u8], bits: u32) -> u64 {
  jenkins(name) & (u64::MAX >> (64 - bits)) | 1 << (bits - 1)
}

/// 비트 `at` 부터 `len` 비트. 표를 벗어나면 None
fn bits(data: &[u8], at: u64, len: u32) -> Option<u64> {
  if len > 64 {
    return None;
  }
  let (from, to) = (at / 8, (at + u64::from(len)).div_ceil(8));
  let part = data.get(usize::try_from(from).ok()?..usize::try_from(to).ok()?)?;
  let v = part.iter().rev().fold(0u128, |n, b| n << 8 | u128::from(*b)) >> (at % 8);
  Some((v & ((1u128 << len) - 1)) as u64)
}

fn numbers<const N: usize>(table: &[u8]) -> Option<([u32; N], &[u8])> {
  let (head, rest) = table.split_at_checked(N * 4)?;
  Some((std::array::from_fn(|i| le32(&head[i * 4..])), rest))
}

const MAX_FILES: u32 = 1 << 24;

pub(super) struct Tables {
  pub blocks: Vec<Block>,
  pub names: HashMap<u64, usize>,
  /// 이름 해시의 비트 수
  pub bits: u32,
}

/// 암호와 압축을 푼 두 표에서 파일 목록을 만든다. 깨졌으면 None
pub(super) fn read(het: &[u8], bet: &[u8]) -> Option<Tables> {
  let ([_, _, total, hash_bits, index_total, _, index_bits, _], het) = numbers::<8>(het)?;
  let (hashes, indexes) = het.split_at_checked(total as usize)?;

  let (h, bet) = numbers::<19>(bet)?;
  let [_, count, _, entry, at_pos, at_size, at_packed, at_flag, _, n_pos, n_size, n_packed, n_flag, _, name_total, _, name_bits, _, flag_count] = h;
  if !(9..=64).contains(&hash_bits) || name_bits != hash_bits - 8 || index_bits > 32 {
    return None;
  }
  let (flags, bet) = bet.split_at_checked(flag_count as usize * 4)?;
  let files_len = (u64::from(entry) * u64::from(count)).div_ceil(8);
  let (files, name_hashes) = bet.split_at_checked(usize::try_from(files_len).ok()?)?;
  // 칸이 0비트면 개수가 아무리 커도 표를 벗어나지 않는다
  if (entry == 0 && count > 0) || count > MAX_FILES {
    return None;
  }

  let mut blocks = Vec::new();
  for i in 0..u64::from(count) {
    let field = |at: u32, len: u32| bits(files, i * u64::from(entry) + u64::from(at), len);
    let flag = field(at_flag, n_flag)? as usize;
    blocks.push(Block {
      at: field(at_pos, n_pos)?,
      packed: field(at_packed, n_packed)?,
      size: field(at_size, n_size)?,
      flags: if flag_count == 0 { super::EXISTS } else { le(flags.chunks_exact(4).nth(flag)?) as u32 },
    });
  }
  let mut names = HashMap::new();
  for (i, top) in hashes.iter().enumerate().filter(|(_, h)| **h != 0) {
    let block = bits(indexes, i as u64 * u64::from(index_total), index_bits)?;
    if block < u64::from(count) && blocks[block as usize].live() {
      let low = bits(name_hashes, block * u64::from(name_total), name_bits)?;
      names.insert(u64::from(*top) << name_bits | low, block as usize);
    }
  }
  Some(Tables { blocks, names, bits: hash_bits })
}
