use crate::error::{Result, err};
use unicode_normalization::UnicodeNormalization;

const MAX_LEN: usize = 100;

pub(crate) fn nfc(s: &str) -> String {
  s.nfc().collect()
}

/// 같은 이름인지 비교할 때 쓰는 값. Windows 폴더처럼 대소문자를 구분하지 않는다
pub(crate) fn key(s: &str) -> String {
  nfc(s).to_lowercase()
}

fn reserved(name: &str) -> bool {
  let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
  matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
    || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && matches!(stem.as_bytes()[3], b'1'..=b'9'))
}

fn forbidden(c: char) -> bool {
  c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
}

/// 스킨 이름은 폴더 이름으로 쓰므로 Windows 에서 못 쓰는 이름을 막는다
pub(crate) fn validate(raw: &str) -> Result<String> {
  let name = nfc(raw.trim());
  if name.is_empty() {
    return err("이름을 입력해 주세요");
  }
  if name.chars().count() > MAX_LEN {
    return err(format!("이름은 {MAX_LEN}자까지 쓸 수 있습니다"));
  }
  if let Some(c) = name.chars().find(|c| forbidden(*c)) {
    return if c.is_control() { err("이름에 쓸 수 없는 글자가 있습니다") } else { err(format!("이름에 {c} 는 쓸 수 없습니다")) };
  }
  if name.starts_with('.') || name.ends_with('.') {
    return err("이름의 처음과 끝에는 마침표를 쓸 수 없습니다");
  }
  if reserved(&name) {
    return err(format!("Windows 에서 쓸 수 없는 이름입니다: {name}"));
  }
  Ok(name)
}

/// 파일 이름에서 기본 스킨 이름을 만든다
pub(crate) fn suggest(raw: &str) -> String {
  let cleaned: String = nfc(raw).chars().map(|c| if forbidden(c) { ' ' } else { c }).take(MAX_LEN).collect();
  let cleaned = cleaned.trim_matches(|c: char| c == '.' || c.is_whitespace());
  validate(cleaned).unwrap_or_else(|_| "새 스킨".into())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn rejects_names_windows_cannot_use() {
    for bad in ["", "  ", "a/b", "a\\b", "..", ".숨김", "끝.", "CON", "nul.txt", "com1", "a:b", "a\nb"] {
      assert!(validate(bad).is_err(), "{bad:?}");
    }
  }

  #[test]
  fn accepts_real_skin_names() {
    for ok in ["[컨트롤러] 툴팁 딜레이 제거", "주요템 빛기둥 (부적, 보석, 키, 룬)", "전리품필터.연대기 이름표시 패치", "console"] {
      assert_eq!(validate(ok).unwrap(), ok);
    }
  }

  #[test]
  fn joins_decomposed_hangul() {
    let nfd: String = "룬 스킨".nfd().collect();
    assert_eq!(validate(&nfd).unwrap(), "룬 스킨");
    assert_eq!(key(&nfd), key("룬 스킨"));
  }

  #[test]
  fn suggestion_is_always_valid() {
    for raw in ["", "...", "a:b?", "CON", "정상"] {
      assert!(validate(&suggest(raw)).is_ok(), "{raw:?}");
    }
  }
}
