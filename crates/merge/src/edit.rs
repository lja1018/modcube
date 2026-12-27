use std::{borrow::Cow, ops::Range};

/// 원문에서 (시작, 끝) 자리를 이 글로 바꾼다
pub(crate) type Edit<'a> = (usize, usize, Cow<'a, str>);

/// 바뀐 자리만 고치고 나머지는 원문 그대로 둔다
pub(crate) fn apply(text: &str, edits: Vec<Edit>) -> Vec<u8> {
  apply_in(text, 0..text.len(), edits)
}

/// 원문의 `range` 만 고쳐서 돌려준다. `edits` 는 모두 그 안에 있다
pub(crate) fn apply_in(text: &str, range: Range<usize>, mut edits: Vec<Edit>) -> Vec<u8> {
  // 같은 자리에 끼워 넣는 것끼리는 넣은 순서를 지킨다
  edits.sort_by_key(|e| (e.0, e.1));
  let mut out = Vec::with_capacity(range.len() + edits.iter().map(|e| e.2.len()).sum::<usize>());
  let mut at = range.start;
  for (from, to, new) in edits {
    out.extend_from_slice(&text.as_bytes()[at..from]);
    out.extend_from_slice(new.as_bytes());
    at = to;
  }
  out.extend_from_slice(&text.as_bytes()[at..range.end]);
  out
}
