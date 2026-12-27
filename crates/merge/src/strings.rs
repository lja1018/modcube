//! 문자열(`local/lng/strings/*.json`) 병합. 문구 하나의 언어 하나를 한 칸으로 보고 칸마다 비교한다.

use crate::{
  Broken, Conflict, Merged,
  json::{Entry, Table, read, same, value},
};
use std::{
  borrow::Cow,
  collections::{BTreeMap, HashMap, HashSet},
};

/// 게임에 없는 파일은 빈 파일을 원본으로 본다. 게임의 문자열 파일은 모두 BOM 이 있고 CRLF 다
const EMPTY: &str = "\u{feff}[\r\n]\r\n";
/// 새로 매기는 번호의 시작. 3.4.95032 의 모든 문자열 파일에서 가장 큰 번호는 251780 이다
const FREE_ID: u64 = 300_000;

/// 칸 하나에 스킨들이 넣으려는 값. (스킨 번호, 원문) 을 스킨 순서대로
type Wanted<'a> = Vec<(usize, &'a str)>;

/// 스킨이 새로 넣은 문구
struct Added<'a> {
  id: u64,
  key: &'a str,
  cells: Vec<(&'a str, Wanted<'a>)>,
}

/// 이 병합이 다루는 파일인지. `rel` 은 `data` 아래의 소문자 경로. 안쪽 `metadata` 폴더는 문구가 아니라 형식이 다르다
pub fn is_strings(rel: &str) -> bool {
  let name = rel.strip_prefix("local/lng/strings/").or_else(|| rel.strip_prefix("local/lng/strings-legacy/"));
  name.is_some_and(|n| n.ends_with(".json") && !n.contains('/'))
}

/// 여러 스킨의 같은 문자열 파일을 합친다. `skins` 는 목록 순서대로이고, 같은 칸을 다르게 바꿨으면 뒤(아래쪽)의 것을 쓴다.
/// `original` 은 게임 원본. 게임에 없는 파일이면 None
pub fn strings(original: Option<&[u8]>, skins: &[&[u8]]) -> Result<Merged, Broken> {
  let base_text = original.map_or(Ok(EMPTY), |b| text(b, None))?;
  let base = table(base_text, None)?;
  let mut tables = Vec::with_capacity(skins.len());
  for (n, s) in skins.iter().enumerate() {
    tables.push(table(text(s, Some(n))?, Some(n))?);
  }

  let (changed, added) = compare(&base, &tables);
  let mut out = Output { skins: skins.len(), conflicts: Vec::new(), edits: Vec::new() };
  let line = if base_text.contains("\r\n") { "\r\n" } else { "\n" };
  for ((n, name), wanted) in &changed {
    let entry = &base.entries[*n];
    let field = entry.fields.iter().find(|f| f.name == *name);
    let raw = out.pick(entry.key, name, field.map(|f| f.raw), wanted);
    match field {
      Some(f) => out.edits.push((f.at.start, f.at.end, raw.into())),
      None => out.edits.push((entry.last, entry.last, format!(",{line}    \"{name}\": {raw}"))),
    }
  }

  let at = base.entries.last().map_or(base.start, |e| e.end);
  for (n, a) in added.iter().enumerate() {
    let comma = if n == 0 && base.entries.is_empty() { "" } else { "," };
    let mut item = format!("{comma}{line}  {{{line}    \"id\": {},{line}    \"Key\": {}", a.id, a.key);
    for (name, wanted) in &a.cells {
      let raw = out.pick(a.key, name, None, wanted);
      item += &format!(",{line}    \"{name}\": {raw}");
    }
    item += &format!("{line}  }}");
    out.edits.push((at, at, item));
  }
  Ok(Merged { bytes: apply(base_text, out.edits), conflicts: out.conflicts })
}

fn text(bytes: &[u8], skin: Option<usize>) -> Result<&str, Broken> {
  std::str::from_utf8(bytes).map_err(|e| Broken { skin, line: bytes[..e.valid_up_to()].iter().filter(|b| **b == b'\n').count() + 1 })
}

fn table(text: &str, skin: Option<usize>) -> Result<Table<'_>, Broken> {
  read(text).map_err(|line| Broken { skin, line })
}

/// 스킨마다 원본과 다른 칸과 새 문구를 모은다. 스킨에 없는 문구나 언어는 지운 것으로 보지 않는다. 예전 버전용 스킨일 수 있다
fn compare<'a>(base: &Table<'a>, skins: &[Table<'a>]) -> (BTreeMap<(usize, &'a str), Wanted<'a>>, Vec<Added<'a>>) {
  let by_id: HashMap<u64, usize> = base.entries.iter().enumerate().map(|(n, e)| (e.id, n)).collect();
  // 이름이 겹치는 문구는 이름만으로 고를 수 없다
  let mut by_key: HashMap<Cow<str>, Option<usize>> = HashMap::new();
  for (n, e) in base.entries.iter().enumerate() {
    by_key.entry(value(e.key)).and_modify(|v| *v = None).or_insert(Some(n));
  }
  // 번호가 같아도 이름이 다르면 다른 문구다. 번호가 달라도 이름이 같으면 같은 문구다
  let find = |e: &Entry| by_id.get(&e.id).copied().filter(|n| same(base.entries[*n].key, e.key)).or_else(|| *by_key.get(&value(e.key))?);

  let mut changed: BTreeMap<(usize, &str), Wanted> = BTreeMap::new();
  let mut added: Vec<Added> = Vec::new();
  let mut added_at: HashMap<Cow<str>, Vec<usize>> = HashMap::new();
  for (skin, t) in skins.iter().enumerate() {
    let mut times: HashMap<Cow<str>, usize> = HashMap::new();
    for e in &t.entries {
      *times.entry(value(e.key)).or_default() += 1;
    }
    for e in &t.entries {
      if let Some(n) = find(e) {
        for f in &e.fields {
          let original = base.entries[n].fields.iter().find(|b| b.name == f.name);
          if original.is_none_or(|b| !same(b.raw, f.raw)) {
            want(changed.entry((n, f.name)).or_default(), skin, f.raw);
          }
        }
        continue;
      }
      // 번호까지 같은 것을 먼저 찾는다. 번호가 다르면, 이름이 겹치지 않아 짝이 분명할 때만 같은 문구로 본다
      let named = added_at.entry(value(e.key)).or_default();
      let pair = named.iter().copied().find(|n| added[*n].id == e.id);
      let pair = pair.or(if named.len() == 1 && times[&value(e.key)] == 1 { Some(named[0]) } else { None });
      let n = pair.unwrap_or_else(|| {
        added.push(Added { id: e.id, key: e.key, cells: Vec::with_capacity(e.fields.len()) });
        named.push(added.len() - 1);
        added.len() - 1
      });
      let cells = &mut added[n].cells;
      for f in &e.fields {
        let at = cells.iter().position(|(name, _)| *name == f.name).unwrap_or_else(|| {
          cells.push((f.name, Vec::new()));
          cells.len() - 1
        });
        want(&mut cells[at].1, skin, f.raw);
      }
    }
  }

  // 위쪽 스킨의 문구가 앞에 있으므로, 번호가 겹치면 아래쪽 스킨의 문구가 새 번호를 받는다
  let mut used: HashSet<u64> = by_id.into_keys().collect();
  let taken: HashSet<u64> = skins.iter().flat_map(|t| &t.entries).map(|e| e.id).collect();
  let mut free = FREE_ID;
  for a in &mut added {
    if !used.insert(a.id) {
      while used.contains(&free) || taken.contains(&free) {
        free += 1;
      }
      a.id = free;
      used.insert(free);
    }
  }
  (changed, added)
}

/// 한 스킨이 같은 칸을 두 번 적었으면 뒤의 것만 남긴다
fn want<'a>(wanted: &mut Wanted<'a>, skin: usize, raw: &'a str) {
  match wanted.last_mut() {
    Some(last) if last.0 == skin => last.1 = raw,
    _ => wanted.push((skin, raw)),
  }
}

struct Output {
  skins: usize,
  conflicts: Vec<Conflict>,
  /// 원문에서 (시작, 끝) 자리를 이 글로 바꾼다
  edits: Vec<(usize, usize, String)>,
}

impl Output {
  /// 넣을 값을 고른다. 스킨끼리 다르면 부딪힌 곳으로 적어 둔다
  fn pick<'a>(&mut self, key: &str, field: &str, original: Option<&str>, wanted: &Wanted<'a>) -> &'a str {
    let winner = wanted[wanted.len() - 1].1;
    if wanted.iter().any(|(_, raw)| !same(raw, winner)) {
      let mut values = vec![None; self.skins];
      for (skin, raw) in wanted {
        values[*skin] = Some(value(raw).into_owned());
      }
      self.conflicts.push(Conflict {
        key: value(key).into_owned(),
        field: field.into(),
        original: original.map(|o| value(o).into_owned()),
        values,
      });
    }
    winner
  }
}

/// 바뀐 자리만 고치고 나머지는 원문 그대로 둔다
fn apply(text: &str, mut edits: Vec<(usize, usize, String)>) -> Vec<u8> {
  // 같은 자리에 끼워 넣는 것끼리는 넣은 순서를 지킨다
  edits.sort_by_key(|e| (e.0, e.1));
  let mut out = Vec::with_capacity(text.len() + edits.iter().map(|e| e.2.len()).sum::<usize>());
  let mut at = 0;
  for (from, to, new) in edits {
    out.extend_from_slice(&text.as_bytes()[at..from]);
    out.extend_from_slice(new.as_bytes());
    at = to;
  }
  out.extend_from_slice(&text.as_bytes()[at..]);
  out
}
