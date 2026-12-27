//! 소리용 ADPCM 압축 풀기. 원래 소리와 조금 다르게 줄이는 방식이라, 풀린 값은 게임이 듣는 값과 같으면 된다.
//!
//! StormLib 의 `adpcm.cpp` (MIT, `LICENSE-StormLib`) 를 Rust 로 옮겼다.

const NEXT: [i32; 32] = [-1, 0, -1, 4, -1, 2, -1, 6, -1, 1, -1, 5, -1, 3, -1, 7, -1, 1, -1, 5, -1, 3, -1, 7, -1, 2, -1, 4, -1, 6, -1, 8];

const STEPS: [i32; 89] = [
  7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230,
  253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327,
  3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

const LAST: usize = STEPS.len() - 1;
const FIRST: usize = 0x2c;

/// `channels` 는 1(모노) 또는 2(스테레오). `limit` 보다 많이 풀리거나 형식이 다르면 None
pub(super) fn unadpcm(data: &[u8], channels: usize, limit: usize) -> Option<Vec<u8>> {
  let shift = u32::from(*data.get(1)?);
  let (start, rest) = data.get(2..)?.split_at_checked(channels * 2)?;
  let (mut now, mut step) = ([0i32; 2], [FIRST; 2]);
  let mut out = start.to_vec();
  for (n, s) in now.iter_mut().zip(start.chunks_exact(2)) {
    *n = i32::from(i16::from_le_bytes([s[0], s[1]]));
  }
  let mut c = 0;
  for code in rest {
    match code {
      0x80 => step[c] = step[c].saturating_sub(1),
      // 걸음만 키우고 같은 채널을 이어서 푼다
      0x81 => {
        step[c] = (step[c] + 8).min(LAST);
        continue;
      }
      _ => {
        let size = STEPS[step[c]];
        let mut diff = size.checked_shr(shift).unwrap_or(0);
        for bit in 0..6 {
          if code >> bit & 1 == 1 {
            diff += size >> bit;
          }
        }
        now[c] = if code & 0x40 != 0 { (now[c] - diff).max(-32768) } else { (now[c] + diff).min(32767) };
        step[c] = step[c].saturating_add_signed(NEXT[usize::from(code & 0x1f)] as isize).min(LAST);
      }
    }
    out.extend_from_slice(&(now[c] as i16).to_le_bytes());
    c = (c + 1) % channels;
    if out.len() > limit {
      return None;
    }
  }
  Some(out)
}
