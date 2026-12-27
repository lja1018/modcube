//! 모양이 정해지지 않은 JSON 읽기. 주석과 남는 쉼표를 받아 주고, 값이 원문의 어디에 있는지 함께 적어 둔다.

use crate::json::{Reader, quote, same as same_string, value};
use std::ops::Range;

/// 이보다 깊으면 깨진 파일로 본다
const DEEPEST: usize = 200;

#[derive(Debug)]
pub(crate) struct Node<'a> {
  pub at: Range<usize>,
  pub kind: Kind<'a>,
}

#[derive(Debug)]
pub(crate) enum Kind<'a> {
  /// 글자, 숫자, true, false, null 의 원문
  Plain(&'a str),
  List(Vec<Node<'a>>, Tail),
  Map(Vec<Member<'a>>, Tail),
}

#[derive(Debug)]
pub(crate) struct Member<'a> {
  /// 따옴표를 뺀 원문
  pub name: &'a str,
  /// 이름부터 값까지
  pub at: Range<usize>,
  pub node: Node<'a>,
}

/// 마지막 값과 그 뒤에 남은 쉼표의 바로 뒤. 비어 있으면 여는 괄호의 바로 뒤
pub(crate) type Tail = usize;

/// 읽지 못하면 몇 번째 줄에서 막혔는지 돌려준다
pub(crate) fn read(text: &str) -> Result<Node<'_>, usize> {
  let mut r = Reader::new(text);
  let node = r.skip().and_then(|()| node(&mut r, 0)).filter(|_| r.skip().is_some() && r.peek().is_none());
  node.ok_or_else(|| r.line())
}

fn node<'a>(r: &mut Reader<'a>, depth: usize) -> Option<Node<'a>> {
  let from = r.at;
  let kind = match r.peek()? {
    b'[' if depth < DEEPEST => {
      let mut all = Vec::new();
      let tail = many(r, b']', |r| {
        all.push(node(r, depth + 1)?);
        Some(())
      })?;
      Kind::List(all, tail)
    }
    b'{' if depth < DEEPEST => {
      let mut all: Vec<Member> = Vec::new();
      let tail = many(r, b'}', |r| {
        let from = r.at;
        let name = r.string()?;
        let name = &name[1..name.len() - 1];
        r.skip()?;
        r.eat(b':')?;
        r.skip()?;
        let node = node(r, depth + 1)?;
        // 같은 이름이 두 번 나오면 어느 쪽을 고쳐야 할지 알 수 없다
        if all.iter().any(|m| m.name == name) {
          return None;
        }
        all.push(Member { name, at: from..r.at, node });
        Some(())
      })?;
      Kind::Map(all, tail)
    }
    b'"' => Kind::Plain(r.string()?),
    _ => {
      while r.peek().is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'+' | b'.')) {
        r.at += 1;
      }
      let word = &r.text[from..r.at];
      if !(matches!(word, "true" | "false" | "null") || is_number(word)) {
        r.at = from;
        return None;
      }
      Kind::Plain(word)
    }
  };
  Some(Node { at: from..r.at, kind })
}

fn many<'a>(r: &mut Reader<'a>, close: u8, mut one: impl FnMut(&mut Reader<'a>) -> Option<()>) -> Option<Tail> {
  r.at += 1;
  let (mut tail, mut split) = (r.at, true);
  loop {
    r.skip()?;
    while r.eat(b',').is_some() {
      (tail, split) = (r.at, true);
      r.skip()?;
    }
    if r.eat(close).is_some() {
      return Some(tail);
    }
    if !split {
      return None;
    }
    one(r)?;
    (tail, split) = (r.at, false);
  }
}

fn is_number(word: &str) -> bool {
  let body = word.strip_prefix('-').unwrap_or(word);
  let (body, power) = body.split_once(['e', 'E']).map_or((body, None), |(b, p)| (b, Some(p)));
  let (whole, part) = body.split_once('.').map_or((body, None), |(w, p)| (w, Some(p)));
  let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
  digits(whole) && (whole == "0" || !whole.starts_with('0')) && part.is_none_or(digits) && power.is_none_or(|p| digits(p.strip_prefix(['+', '-']).unwrap_or(p)))
}

impl<'a> Node<'a> {
  pub fn get(&self, name: &str) -> Option<&Node<'a>> {
    match &self.kind {
      Kind::Map(all, _) => all.iter().find(|m| m.name == name).map(|m| &m.node),
      _ => None,
    }
  }

  pub fn plain(&self) -> Option<&'a str> {
    if let Kind::Plain(raw) = self.kind { Some(raw) } else { None }
  }

  /// 글자면 따옴표를 벗긴 것, 아니면 원문
  pub fn text(&self) -> Option<String> {
    self.plain().map(|raw| if raw.starts_with('"') { value(raw).into_owned() } else { raw.into() })
  }

  /// 다른 도구에서도 읽히는 JSON 으로 쓴다. 주석은 빠진다
  pub fn pretty(&self) -> String {
    let mut out = String::new();
    self.write(&mut out, 0);
    out
  }

  fn write(&self, out: &mut String, depth: usize) {
    let line = |out: &mut String, depth: usize| {
      out.push('\n');
      out.extend(std::iter::repeat_n("  ", depth));
    };
    match &self.kind {
      Kind::Plain(raw) if raw.starts_with('"') => *out += &quote(&value(raw)),
      Kind::Plain(raw) => *out += raw,
      Kind::List(all, _) => {
        out.push('[');
        for (n, node) in all.iter().enumerate() {
          *out += if n > 0 { "," } else { "" };
          line(out, depth + 1);
          node.write(out, depth + 1);
        }
        if !all.is_empty() {
          line(out, depth);
        }
        out.push(']');
      }
      Kind::Map(all, _) => {
        out.push('{');
        for (n, m) in all.iter().enumerate() {
          *out += if n > 0 { "," } else { "" };
          line(out, depth + 1);
          *out += &format!("\"{}\": ", m.name);
          m.node.write(out, depth + 1);
        }
        if !all.is_empty() {
          line(out, depth);
        }
        out.push('}');
      }
    }
  }
}

/// 뜻이 같은지. 다른 도구로 다시 저장하면서 생기는 아주 작은 숫자 차이는 바꾼 것으로 보지 않는다
pub(crate) fn same(a: &Node, b: &Node) -> bool {
  match (&a.kind, &b.kind) {
    (Kind::Plain(a), Kind::Plain(b)) => a == b || if a.starts_with('"') { b.starts_with('"') && same_string(a, b) } else { near(a, b) },
    (Kind::List(a, _), Kind::List(b, _)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
    (Kind::Map(a, _), Kind::Map(b, _)) => {
      // 이름은 겹치지 않으므로 개수가 같고 모두 있으면 된다. 대개 순서도 같다
      let find = |n: usize, name: &str| b.get(n).filter(|m| m.name == name).or_else(|| b.iter().find(|m| m.name == name));
      a.len() == b.len() && a.iter().enumerate().all(|(n, m)| find(n, m.name).is_some_and(|o| same(&m.node, &o.node)))
    }
    _ => false,
  }
}

fn near(a: &str, b: &str) -> bool {
  let number = |s: &str| s.parse::<f64>().ok().filter(|_| s.starts_with(|c: char| c == '-' || c.is_ascii_digit()));
  let (Some(x), Some(y)) = (number(a), number(b)) else { return false };
  // 정수는 번호일 수 있어 정확히 비교한다
  let whole = |s: &str| !s.contains(['.', 'e', 'E']);
  x == y || (!(whole(a) && whole(b)) && (x - y).abs() <= (2e-7 * x.abs().max(y.abs())).max(1e-7))
}
