//! BLTE: 게임 파일 하나를 조각으로 나눠 압축해 둔 형식.

use crate::{
  bytes::{be_at, broken, part},
  storage::Key,
};
use flate2::read::ZlibDecoder;
use md5::{Digest, Md5};
use modcube_skins::{Result, err};
use std::io::Read;

struct Frame<'a> {
  body: &'a [u8],
  /// 조각 표가 없는 파일은 푼 크기가 적혀 있지 않다
  size: Option<usize>,
}

/// 조각으로 나누면서 내용이 깨지지 않았는지 확인한다. 조각마다 MD5 가 있고, 그 표의 MD5 가 파일의 키다
fn frames<'a>(blob: &'a [u8], key: &Key) -> Result<Vec<Frame<'a>>> {
  if !blob.starts_with(b"BLTE") {
    return Err(broken("BLTE 표시가 없음"));
  }
  let head = be_at(blob, 4, 4, "BLTE 머리")?;
  let signed = if head == 0 { blob } else { part(blob, 0, head, "BLTE 머리")? };
  if Md5::digest(signed)[..key.len()] != key[..] {
    return Err(broken("파일의 MD5 가 다름"));
  }
  if head == 0 {
    return Ok(vec![Frame { body: &blob[8..], size: None }]);
  }
  let count = be_at(signed, 9, 3, "BLTE 조각 수")?;
  let (mut out, mut at) = (Vec::new(), head);
  for i in 0..count {
    let row = part(signed, 12 + i * 24, 24, "BLTE 조각 표")?;
    let len = be_at(row, 0, 4, "BLTE 조각 표")?;
    let body = part(blob, at, len, "BLTE 조각")?;
    if Md5::digest(body)[..] != row[8..] {
      return Err(broken("조각의 MD5 가 다름"));
    }
    out.push(Frame { body, size: Some(be_at(row, 4, 4, "BLTE 조각 표")?) });
    at += len;
  }
  Ok(out)
}

pub(crate) fn verify(blob: &[u8], key: &Key) -> Result<()> {
  frames(blob, key).map(drop)
}

pub(crate) fn decode(blob: &[u8], key: &Key) -> Result<Vec<u8>> {
  let mut out = Vec::new();
  for f in frames(blob, key)? {
    let before = out.len();
    let (mode, body) = f.body.split_first().ok_or_else(|| broken("빈 조각"))?;
    match mode {
      b'N' => out.extend_from_slice(body),
      b'Z' => {
        // 적힌 크기보다 많이 풀리면 거기서 멈춘다
        let limit = f.size.map_or(u64::MAX, |n| n as u64 + 1);
        ZlibDecoder::new(body).take(limit).read_to_end(&mut out).map_err(|e| broken(&format!("압축을 풀지 못함: {e}")))?;
      }
      b'E' => return err("암호가 걸린 게임 파일이라 읽을 수 없습니다"),
      m => return Err(broken(&format!("모르는 압축 방식 {m:#04x}"))),
    }
    if f.size.is_some_and(|n| n != out.len() - before) {
      return Err(broken("푼 크기가 다름"));
    }
  }
  Ok(out)
}
