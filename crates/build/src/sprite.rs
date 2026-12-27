//! 게임의 그림 파일(`.sprite`). 미리 볼 때만 읽는다.

const HEADER: usize = 40;

/// 너비, 높이, 옆으로 이어진 장수(u32 셋) 뒤에 RGBA 를 붙인다. 모르는 구조면 None
pub(crate) fn decode(file: &[u8]) -> Option<Vec<u8>> {
  let number = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?));
  if !file.starts_with(b"SPa1") || file.get(4..6)? != [31, 0] {
    return None;
  }
  let (width, height, frames) = (number(8)?, number(12)?, number(20)?.max(1));
  let size = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
  if size == 0 || frames > width {
    return None;
  }
  // 크기를 줄여 저장한 파일은 뒤에 예전 내용이 남아 있기도 하다. 적힌 크기만큼만 읽는다
  let pixels = file.get(HEADER..HEADER.checked_add(size)?)?;
  let mut out = Vec::with_capacity(12 + size);
  for n in [width, height, frames] {
    out.extend(n.to_le_bytes());
  }
  out.extend(pixels);
  Some(out)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn sprite(width: u32, height: u32, frames: u32, pixels: &[u8]) -> Vec<u8> {
    let mut all = b"SPa1\x1f\0\0\0".to_vec();
    for n in [width, height, 0, frames, 0, 0, 0, 0] {
      all.extend(n.to_le_bytes());
    }
    all.extend(pixels);
    all
  }

  #[test]
  fn reads_only_as_much_as_the_header_says() {
    let got = decode(&sprite(2, 1, 2, b"rgbaRGBAleftover")).unwrap();
    assert_eq!(got, [&[2, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0][..], b"rgbaRGBA"].concat());
  }

  #[test]
  fn refuses_what_it_does_not_know() {
    let good = sprite(1, 1, 1, b"rgba");
    let other = [b"DDS ", &good[4..]].concat();
    let version = [&good[..4], &[61, 0], &good[6..]].concat();
    for bad in [&[][..], &good[..20], &good[..42], &other, &version, &sprite(0, 1, 1, b""), &sprite(u32::MAX, u32::MAX, 1, b"rgba")] {
      assert!(decode(bad).is_none());
    }
  }
}
