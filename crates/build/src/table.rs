//! 게임의 표(`excel/*.txt`). 탭으로 나눈 칸이고 첫 줄이 열 이름이다. 고치지 않은 줄은 그대로 둔다.

use std::collections::HashMap;

#[derive(Clone)]
pub(crate) struct Table {
  lines: Vec<Vec<u8>>,
  cols: Vec<String>,
  /// 키 열의 값(소문자) → 줄
  rows: HashMap<String, usize>,
  newline: &'static [u8],
}

fn text(cell: &[u8]) -> String {
  String::from_utf8_lossy(cell).into_owned()
}

impl Table {
  /// `by` 열의 값으로 줄을 찾는다. 그 열이 없으면 None
  pub fn parse(bytes: &[u8], by: &str) -> Option<Self> {
    let newline: &[u8] = if bytes.windows(2).any(|w| w == b"\r\n") { b"\r\n" } else { b"\n" };
    let mut lines: Vec<Vec<u8>> = bytes.split(|b| *b == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l).to_vec()).collect();
    while lines.last().is_some_and(Vec::is_empty) {
      lines.pop();
    }
    let cols: Vec<String> = lines.first()?.split(|b| *b == b'\t').map(|c| text(c).to_lowercase()).collect();
    let at = cols.iter().position(|c| c == by)?;
    let mut rows = HashMap::with_capacity(lines.len());
    for (n, l) in lines.iter().enumerate().skip(1) {
      if let Some(c) = l.split(|b| *b == b'\t').nth(at).filter(|c| !c.is_empty()) {
        rows.entry(text(c).to_lowercase()).or_insert(n);
      }
    }
    Some(Table { lines, cols, rows, newline })
  }

  /// 한 줄을 (소문자 열 이름, 값)으로
  pub fn row(&self, key: &str) -> Option<Vec<(String, String)>> {
    let line = &self.lines[*self.rows.get(&key.to_lowercase())?];
    Some(self.cols.iter().cloned().zip(line.split(|b| *b == b'\t').map(text)).collect())
  }

  /// 그 줄이나 열이 없으면 false
  pub fn set(&mut self, key: &str, col: &str, value: &str) -> bool {
    let (Some(n), Some(at)) = (self.rows.get(&key.to_lowercase()), self.cols.iter().position(|c| c == col)) else { return false };
    let mut cells: Vec<&[u8]> = self.lines[*n].split(|b| *b == b'\t').collect();
    let Some(cell) = cells.get_mut(at) else { return false };
    *cell = value.as_bytes();
    let line = cells.join(&b'\t');
    self.lines[*n] = line;
    true
  }

  /// 맨 뒤에 줄을 붙인다. 줄 위치를 번호로 쓰는 표가 있어 중간에는 넣지 않는다. 이 표에 없는 열은 버린다
  pub fn push(&mut self, row: &[(String, String)]) {
    let of = |c: &String| row.iter().find(|(name, _)| name == c).map_or("", |(_, v)| v.as_str());
    self.lines.push(self.cols.iter().map(of).collect::<Vec<_>>().join("\t").into_bytes());
  }

  /// 열 이름 줄을 뺀 줄 수
  pub fn len(&self) -> usize {
    self.lines.len() - 1
  }

  pub fn bytes(&self) -> Vec<u8> {
    let mut out = self.lines.join(self.newline);
    out.extend(self.newline);
    out
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn changes_one_cell_and_appends_without_touching_the_rest() {
    let src = b"Name\tCode\tDrop\r\n\xff\tr01\ta\r\nx\tr02\ta\r\n";
    let mut t = Table::parse(src, "code").unwrap();
    assert_eq!(t.bytes(), src);
    assert_eq!(t.row("R02").unwrap()[2], ("drop".into(), "a".into()));
    assert!(t.set("r02", "drop", "b") && !t.set("r03", "drop", "b") && !t.set("r02", "none", "b"));
    t.push(&[("code".into(), "r03".into()), ("other".into(), "z".into())]);
    assert_eq!((t.len(), t.bytes().as_slice()), (3, &b"Name\tCode\tDrop\r\n\xff\tr01\ta\r\nx\tr02\tb\r\n\tr03\t\r\n"[..]));
    assert!(Table::parse(src, "none").is_none());
  }
}
