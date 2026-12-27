//! 문자열(`local/lng/strings/*.json`) 병합. 문구 하나의 언어 하나를 한 칸으로 보고 칸마다 비교한다.

use crate::{
  Broken, Cell, Merged, Picks,
  edit::{Edit, apply},
  json::{Entry, Table, quote, read, same, value},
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

/// 여러 스킨의 같은 문자열 파일을 합친다. `skins` 는 목록 순서대로이고, 같은 칸을 다르게 바꿨으면 `picks` 의 값을, 고르지 않았으면 뒤(아래쪽)의 것을 쓴다.
/// `original` 은 게임 원본. 게임에 없는 파일이면 None
pub fn strings(original: Option<&[u8]>, skins: &[&[u8]], picks: &Picks) -> Result<Merged, Broken> {
  let (bytes, out) = merge(original, skins, picks)?;
  Ok(Merged { bytes, conflicts: out.conflicts })
}

/// 충돌 없이 합쳐진 칸. 한 스킨만 바꿨거나, 여러 스킨이 똑같이 바꾼 곳이다
pub fn settled(original: Option<&[u8]>, skins: &[&[u8]]) -> Result<Vec<Cell>, Broken> {
  let picks = Picks::new();
  let (_, out) = merge(original, skins, &picks)?;
  Ok(out.settled.into_iter().map(|(key, field, original, wanted)| cell(skins.len(), key, field, original, &wanted)).collect())
}

fn merge<'a>(original: Option<&'a [u8]>, skins: &[&'a [u8]], picks: &'a Picks) -> Result<(Vec<u8>, Output<'a>), Broken> {
  let base_text = original.map_or(Ok(EMPTY), |b| text(b, None))?;
  let base = table(base_text, None)?;
  let mut tables = Vec::with_capacity(skins.len());
  for (n, s) in skins.iter().enumerate() {
    tables.push(table(text(s, Some(n))?, Some(n))?);
  }

  let (changed, added) = compare(&base, &tables);
  let mut out = Output { skins: skins.len(), picks, conflicts: Vec::new(), settled: Vec::new() };
  let mut edits: Vec<Edit> = Vec::new();
  let line = if base_text.contains("\r\n") { "\r\n" } else { "\n" };
  for ((n, name), wanted) in changed {
    let entry = &base.entries[n];
    let field = entry.fields.iter().find(|f| f.name == name);
    let raw = out.pick(entry.key, name, field.map(|f| f.raw), wanted);
    match field {
      Some(f) => edits.push((f.at.start, f.at.end, raw)),
      None => edits.push((entry.last, entry.last, format!(",{line}    \"{name}\": {raw}").into())),
    }
  }

  let at = base.entries.last().map_or(base.start, |e| e.end);
  for (n, a) in added.into_iter().enumerate() {
    let comma = if n == 0 && base.entries.is_empty() { "" } else { "," };
    let mut item = format!("{comma}{line}  {{{line}    \"id\": {},{line}    \"Key\": {}", a.id, a.key);
    for (name, wanted) in a.cells {
      let raw = out.pick(a.key, name, None, wanted);
      item += &format!(",{line}    \"{name}\": {raw}");
    }
    item += &format!("{line}  }}");
    edits.push((at, at, item.into()));
  }
  Ok((apply(base_text, edits), out))
}

pub(crate) fn text(bytes: &[u8], skin: Option<usize>) -> Result<&str, Broken> {
  std::str::from_utf8(bytes).map_err(|e| Broken { skin, line: bytes[..e.valid_up_to()].iter().filter(|b| **b == b'\n').count() + 1 })
}

fn table(text: &str, skin: Option<usize>) -> Result<Table<'_>, Broken> {
  read(text).map_err(|line| Broken { skin, line })
}

/// 스킨의 문구가 원본의 몇 번째 문구인지 찾는다
fn finder<'b, 'a>(base: &'b Table<'a>) -> impl Fn(&Entry) -> Option<usize> + use<'a, 'b> {
  let by_id: HashMap<u64, usize> = base.entries.iter().enumerate().map(|(n, e)| (e.id, n)).collect();
  // 이름이 겹치는 문구는 이름만으로 고를 수 없다
  let mut by_key: HashMap<Cow<str>, Option<usize>> = HashMap::new();
  for (n, e) in base.entries.iter().enumerate() {
    by_key.entry(value(e.key)).and_modify(|v| *v = None).or_insert(Some(n));
  }
  // 번호가 같아도 이름이 다르면 다른 문구다. 번호가 달라도 이름이 같으면 같은 문구다
  move |e| by_id.get(&e.id).copied().filter(|n| same(base.entries[*n].key, e.key)).or_else(|| *by_key.get(&value(e.key))?)
}

/// 스킨 파일에서 `keys` 에 든 이름의 문구를 원본 글자로 되돌린다. 원본에 없는 문구는 지운다
pub fn without(original: Option<&[u8]>, skin: &[u8], keys: &HashSet<&str>) -> Result<Vec<u8>, Broken> {
  let base = table(original.map_or(Ok(EMPTY), |b| text(b, None))?, None)?;
  let source = text(skin, Some(0))?;
  let table = table(source, Some(0))?;
  let find = finder(&base);
  let mut edits: Vec<Edit> = Vec::new();
  let mut gone = vec![false; table.entries.len()];
  for (n, e) in table.entries.iter().enumerate().filter(|(_, e)| keys.contains(&*value(e.key))) {
    let Some(at) = find(e) else {
      gone[n] = true;
      continue;
    };
    for f in &e.fields {
      if let Some(o) = base.entries[at].fields.iter().find(|o| o.name == f.name) {
        edits.push((f.at.start, f.at.end, o.raw.into()));
      }
    }
  }
  // 뒤에 남는 문구가 있으면 그 문구 앞까지, 없으면 앞에 남은 문구 뒤부터 쉼표째 지운다
  let kept = gone.iter().rposition(|g| !g);
  for n in (0..kept.unwrap_or(0)).filter(|n| gone[*n]) {
    edits.push((table.entries[n].start, table.entries[n + 1].start, "".into()));
  }
  if let Some(last) = table.entries.last().filter(|_| gone.last() == Some(&true)) {
    edits.push((kept.map_or(table.start, |n| table.entries[n].end), last.end, "".into()));
  }
  Ok(apply(source, edits))
}

/// 스킨마다 원본과 다른 칸과 새 문구를 모은다. 스킨에 없는 문구나 언어는 지운 것으로 보지 않는다. 예전 버전용 스킨일 수 있다
fn compare<'a>(base: &Table<'a>, skins: &[Table<'a>]) -> (BTreeMap<(usize, &'a str), Wanted<'a>>, Vec<Added<'a>>) {
  let find = finder(base);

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
  let mut used: HashSet<u64> = base.entries.iter().map(|e| e.id).collect();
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

/// (문구 이름, 언어, 원본, 스킨들의 값)
type Settled<'a> = (&'a str, &'a str, Option<&'a str>, Wanted<'a>);

struct Output<'a> {
  skins: usize,
  picks: &'a Picks,
  conflicts: Vec<Cell>,
  /// 볼 때만 필요하고 수가 많아, 글자로 풀지 않고 둔다
  settled: Vec<Settled<'a>>,
}

impl<'a> Output<'a> {
  /// 넣을 값의 원문을 고른다. 스킨끼리 다르면 충돌로 적어 둔다
  fn pick(&mut self, key: &'a str, field: &'a str, original: Option<&'a str>, wanted: Wanted<'a>) -> Cow<'a, str> {
    let winner = wanted[wanted.len() - 1].1;
    if wanted.iter().all(|(_, raw)| same(raw, winner)) {
      self.settled.push((key, field, original, wanted));
      return winner.into();
    }
    let picked = self.picks.get(&self.conflicts.len());
    self.conflicts.push(cell(self.skins, key, field, original, &wanted));
    let Some(text) = picked else { return winner.into() };
    // 있던 값을 골랐으면 `\uE01D` 같은 표기까지 그대로 쓴다
    let known = wanted.iter().rev().map(|(_, raw)| *raw).chain(original).find(|raw| value(raw) == *text);
    known.map_or_else(|| quote(text).into(), Cow::Borrowed)
  }
}

fn cell(skins: usize, key: &str, field: &str, original: Option<&str>, wanted: &Wanted) -> Cell {
  let mut values = vec![None; skins];
  for (skin, raw) in wanted {
    values[*skin] = Some(value(raw).into_owned());
  }
  Cell { key: value(key).into_owned(), field: field.into(), original: original.map(|o| value(o).into_owned()), values }
}
