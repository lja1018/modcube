//! 문자열 파일 읽기. 어떤 모양이든 읽는 것은 `tree.rs` 다. 게임이 받아 주는 `//` 주석과 남는 쉼표도 읽고, 값이 원문의 어디에 있는지 함께 적어 둔다.

use std::{borrow::Cow, ops::Range};

pub(crate) struct Entry<'a> {
  /// 원문에서 여는 괄호
  pub start: usize,
  /// 원문에서 닫는 괄호 바로 뒤
  pub end: usize,
  pub id: u64,
  /// 따옴표까지 든 원문
  pub key: &'a str,
  /// `id` 와 `Key` 를 뺀 나머지
  pub fields: Vec<Field<'a>>,
  /// 마지막 값 바로 뒤
  pub last: usize,
}

pub(crate) struct Field<'a> {
  /// 따옴표를 뺀 원문
  pub name: &'a str,
  /// 따옴표까지 든 원문
  pub raw: &'a str,
  pub at: Range<usize>,
}

pub(crate) struct Table<'a> {
  /// 여는 대괄호 바로 뒤
  pub start: usize,
  pub entries: Vec<Entry<'a>>,
}

pub(crate) struct Reader<'a> {
  pub text: &'a str,
  pub at: usize,
}

/// 읽지 못하면 몇 번째 줄에서 막혔는지 돌려준다
pub(crate) fn read(text: &str) -> Result<Table<'_>, usize> {
  let mut r = Reader::new(text);
  r.table().ok_or_else(|| r.line())
}

impl<'a> Reader<'a> {
  pub fn new(text: &'a str) -> Self {
    Reader { text, at: if text.starts_with('\u{feff}') { 3 } else { 0 } }
  }

  /// 지금 몇 번째 줄인지
  pub fn line(&self) -> usize {
    self.text.as_bytes()[..self.at].iter().filter(|b| **b == b'\n').count() + 1
  }

  pub fn peek(&self) -> Option<u8> {
    self.text.as_bytes().get(self.at).copied()
  }

  pub fn eat(&mut self, b: u8) -> Option<()> {
    (self.peek()? == b).then(|| self.at += 1)
  }

  /// 빈칸과 주석을 건너뛴다
  pub fn skip(&mut self) -> Option<()> {
    loop {
      let rest = &self.text.as_bytes()[self.at..];
      match rest {
        [b' ' | b'\t' | b'\r' | b'\n', ..] => self.at += 1,
        [b'/', b'/', ..] => self.at += rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len()),
        [b'/', b'*', ..] => self.at += 4 + self.text[self.at + 2..].find("*/")?,
        _ => return Some(()),
      }
    }
  }

  /// 남는 쉼표까지 건너뛴다. 쉼표가 있었는지 돌려준다
  pub fn commas(&mut self) -> Option<bool> {
    let mut any = false;
    self.skip()?;
    while self.eat(b',').is_some() {
      any = true;
      self.skip()?;
    }
    Some(any)
  }

  fn table(&mut self) -> Option<Table<'a>> {
    self.skip()?;
    self.eat(b'[')?;
    let (start, mut entries, mut split) = (self.at, Vec::new(), true);
    loop {
      split |= self.commas()?;
      if self.eat(b']').is_some() {
        self.skip()?;
        return self.peek().is_none().then_some(Table { start, entries });
      }
      if !split {
        return None;
      }
      entries.push(self.entry()?);
      split = false;
    }
  }

  fn entry(&mut self) -> Option<Entry<'a>> {
    let start = self.at;
    self.eat(b'{')?;
    let (mut id, mut key, mut fields, mut last, mut split) = (None, None, Vec::with_capacity(13), 0, true);
    loop {
      split |= self.commas()?;
      if self.eat(b'}').is_some() {
        return Some(Entry { start, end: self.at, id: id?, key: key?, fields, last });
      }
      if !split {
        return None;
      }
      split = false;
      let name = self.string()?;
      let name = &name[1..name.len() - 1];
      self.skip()?;
      self.eat(b':')?;
      self.skip()?;
      let from = self.at;
      if name == "id" {
        while self.peek().is_some_and(|b| b.is_ascii_digit()) {
          self.at += 1;
        }
        id = Some(self.text[from..self.at].parse().ok()?);
      } else {
        let raw = self.string()?;
        if name == "Key" {
          key = Some(raw);
        } else {
          // 같은 이름이 두 번 나오면 뒤의 것이 쓰인다
          fields.retain(|f: &Field| f.name != name);
          fields.push(Field { name, raw, at: from..self.at });
        }
      }
      last = self.at;
    }
  }

  pub fn string(&mut self) -> Option<&'a str> {
    let from = self.at;
    self.eat(b'"')?;
    loop {
      match self.peek()? {
        b'"' => break,
        b'\\' => {
          let len = if *self.text.as_bytes().get(self.at + 1)? == b'u' { 6 } else { 2 };
          let code = self.text.as_bytes().get(self.at + 1..self.at + len)?;
          let known = if len == 6 { code[1..].iter().all(u8::is_ascii_hexdigit) } else { b"\"\\/bfnrt".contains(&code[0]) };
          if !known {
            return None;
          }
          self.at += len;
        }
        _ => self.at += 1,
      }
    }
    self.at += 1;
    Some(&self.text[from..self.at])
  }
}

/// 따옴표를 벗기고 `\n`, `\uE01D` 같은 표기를 글자로 바꾼다
pub(crate) fn value(raw: &str) -> Cow<'_, str> {
  let body = &raw[1..raw.len() - 1];
  if !body.contains('\\') {
    return Cow::Borrowed(body);
  }
  let (mut units, mut rest) = (Vec::with_capacity(body.len()), body);
  while let Some(at) = rest.find('\\') {
    units.extend(rest[..at].encode_utf16());
    let code = rest.as_bytes()[at + 1];
    let mut len = 2;
    units.push(match code {
      b'u' => {
        len = 6;
        u16::from_str_radix(&rest[at + 2..at + 6], 16).unwrap_or(0xfffd)
      }
      b'b' => 8,
      b'f' => 12,
      b'n' => 10,
      b'r' => 13,
      b't' => 9,
      c => u16::from(c),
    });
    rest = &rest[at + len..];
  }
  units.extend(rest.encode_utf16());
  Cow::Owned(String::from_utf16_lossy(&units))
}

/// 표기만 다르고 뜻이 같으면 같은 값이다
pub(crate) fn same(a: &str, b: &str) -> bool {
  a == b || ((a.contains('\\') || b.contains('\\')) && value(a) == value(b))
}

/// 글자를 따옴표까지 든 원문으로 바꾼다
pub(crate) fn quote(text: &str) -> String {
  let mut out = String::with_capacity(text.len() + 2);
  out.push('"');
  for c in text.chars() {
    match c {
      '"' | '\\' => out.extend(['\\', c]),
      '\n' => out += "\\n",
      '\r' => out += "\\r",
      '\t' => out += "\\t",
      c if c < ' ' => out += &format!("\\u{:04x}", u32::from(c)),
      c => out.push(c),
    }
  }
  out.push('"');
  out
}
