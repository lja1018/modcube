/// UTF-8 이 아니면 한글 Windows 의 CP949 로 읽는다
pub(crate) fn decode(bytes: &[u8]) -> String {
  let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
  match std::str::from_utf8(bytes) {
    Ok(s) => s.to_string(),
    Err(_) => encoding_rs::EUC_KR.decode_without_bom_handling(bytes).0.into_owned(),
  }
}
