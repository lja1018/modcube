//! 화면 배치(`global/ui/layouts`)와 `hd` 의 JSON 병합. 버튼이나 모델 같은 항목마다 짝을 찾아 값 하나씩 비교한다.

use crate::{
  Broken, Picks,
  edit::{Edit, apply, apply_in},
  json::value,
  strings::text,
  tree::{Kind, Member, Node, Tail, read, same},
};
use serde::Serialize;
use std::{borrow::Cow, collections::HashMap, ops::Range};

/// 게임 원본을 그대로 두는 `PartOption::id`
const ORIGINAL: &str = "original";
/// 스킨들이 넣은 것을 모두 넣는 `PartOption::id`
const BOTH: &str = "both";

#[derive(Debug)]
pub struct MergedParts {
  pub bytes: Vec<u8>,
  /// 여러 스킨이 같은 곳을 다르게 바꾼 곳. 입력이 같으면 고른 것과 상관없이 늘 같은 순서다
  pub conflicts: Vec<Part>,
}

/// 충돌한 곳 하나
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
  /// 바깥쪽부터 이 항목까지의 이름
  pub item: Vec<String>,
  /// 항목의 어느 값인지. 항목 전체면 None
  pub field: Option<String>,
  /// 게임 원본, 스킨 순서대로, 모두 넣기의 순서
  pub options: Vec<PartOption>,
  /// 고르지 않으면 넣는 것. 가장 아래쪽 스킨의 것이다
  pub base: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartOption {
  /// 내용으로 만든 값
  pub id: String,
  pub kind: PartKind,
  /// 몇 번째 스킨인지. 똑같이 바꾼 스킨은 하나로 묶는다
  pub skins: Vec<usize>,
  /// 보여 줄 JSON. `Edits` 면 바꾼 값만 모은 것이다
  pub value: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PartKind {
  Original,
  Value,
  /// 다른 스킨이 없앤 항목을 고쳤다
  Edits,
  Gone,
  Both,
  /// 이 스킨의 파일을 통째로 쓴다
  File,
}

/// 이 병합이 다루는 파일인지. `rel` 은 `data` 아래의 소문자 경로
pub fn is_parts(rel: &str) -> bool {
  rel.ends_with(".json") && (rel.starts_with("global/ui/layouts/") || rel.starts_with("hd/"))
}

/// 지형 파일인지. 충돌한 곳만 골라 섞으면 게임이 꺼질 수 있다
pub fn is_preset(rel: &str) -> bool {
  rel.starts_with("hd/env/preset/") && is_parts(rel)
}

/// `parts` 처럼 합치되, 충돌이 하나라도 있으면 섞지 않고 한 스킨의 파일을 통째로 쓴다. 이때 충돌은 파일에 하나다
pub fn preset(original: Option<&[u8]>, skins: &[&[u8]], picks: &Picks) -> Result<MergedParts, Broken> {
  run(original, skins, picks, true)
}

/// 여러 스킨의 같은 파일을 합친다. `skins` 는 목록 순서대로이고, `picks` 는 몇 번째 충돌인지 → 고른 `PartOption::id`.
/// `original` 은 게임 원본. 게임에 없는 파일이면 None
pub fn parts(original: Option<&[u8]>, skins: &[&[u8]], picks: &Picks) -> Result<MergedParts, Broken> {
  run(original, skins, picks, false)
}

fn run(original: Option<&[u8]>, skins: &[&[u8]], picks: &Picks, whole: bool) -> Result<MergedParts, Broken> {
  let texts: Vec<&str> = skins.iter().enumerate().map(|(n, s)| text(s, Some(n))).collect::<Result<_, _>>()?;
  let nodes: Vec<Node> = texts.iter().enumerate().map(|(n, t)| read(t).map_err(|line| Broken { skin: Some(n), line })).collect::<Result<_, _>>()?;
  let base_text = match original {
    Some(b) => text(b, None)?,
    None if nodes.iter().all(|n| matches!(n.kind, Kind::List(..))) => "[]",
    None => "{}",
  };
  let base = read(base_text).map_err(|line| Broken { skin: None, line })?;
  let mut m = Merge { base: base_text, texts, picks, path: Vec::new(), conflicts: Vec::new() };
  let states = nodes.iter().enumerate().filter(|(_, n)| !same(&base, n)).map(|(n, node)| (n, Some(node))).collect();
  let edits = match m.settle(Some(&base), states, Place { label: None, key: "", unit: false, item: false }) {
    Settled::Edit(edits) => edits,
    _ => Vec::new(),
  };
  if whole && !m.conflicts.is_empty() {
    return Ok(one_file(&base, &nodes, skins, picks));
  }
  Ok(MergedParts { bytes: apply(base_text, edits), conflicts: m.conflicts })
}

/// 고른 스킨의 파일을 그대로 쓴다. 원본에서 바꾼 것이 없는 스킨은 고르지 않는다
fn one_file(base: &Node, nodes: &[Node], skins: &[&[u8]], picks: &Picks) -> MergedParts {
  let mut options: Vec<PartOption> = Vec::new();
  let mut last = String::new();
  for (n, node) in nodes.iter().enumerate().filter(|(_, n)| !same(base, n)) {
    last = id(node);
    match options.iter_mut().find(|o| o.id == last) {
      Some(o) => o.skins.push(n),
      None => options.push(PartOption { id: last.clone(), kind: PartKind::File, skins: vec![n], value: None }),
    }
  }
  let picked = options.iter().find(|o| Some(&o.id) == picks.get(&0)).or_else(|| options.iter().find(|o| o.id == last));
  // 내용이 같은 스킨이 여럿이면 아래쪽 것
  let bytes = picked.and_then(|o| o.skins.last()).map_or_else(Vec::new, |n| skins[*n].to_vec());
  MergedParts { bytes, conflicts: vec![Part { item: Vec::new(), field: None, options, base: last }] }
}

/// 원본과 다르게 한 스킨들. 없앴으면 None
type States<'n, 'a> = Vec<(usize, Option<&'n Node<'a>>)>;

/// 비교하는 자리
struct Place<'k> {
  /// 보여 줄 이름. 파일 전체면 None
  label: Option<String>,
  /// 묶음 안에서의 이름. 목록의 항목이면 비어 있다
  key: &'k str,
  /// 안을 나누지 않고 값 하나로 본다
  unit: bool,
  /// 목록의 항목인지
  item: bool,
}

enum Settled<'a> {
  Keep,
  Remove,
  Edit(Vec<Edit<'a>>),
  /// 원본에 없던 것
  Insert(Vec<Cow<'a, str>>),
}

/// 안을 나눌 수 없어 통째로 골라야 한다
struct Whole;

struct Merge<'a> {
  base: &'a str,
  texts: Vec<&'a str>,
  picks: &'a Picks,
  path: Vec<String>,
  conflicts: Vec<Part>,
}

impl<'a> Merge<'a> {
  fn raw(&self, skin: usize, node: &Node) -> Cow<'a, str> {
    let text: &'a str = self.texts[skin];
    text[node.at.clone()].into()
  }

  /// 한 자리에 무엇을 넣을지 정한다. `base` 가 None 이면 스킨이 새로 넣은 것이다
  fn settle(&mut self, base: Option<&Node<'a>>, states: States<'_, 'a>, place: Place) -> Settled<'a> {
    let Some((last, node)) = states.last() else { return Settled::Keep };
    if states.iter().all(|(_, n)| match (n, node) {
      (Some(a), Some(b)) => same(a, b),
      (a, b) => a.is_none() && b.is_none(),
    }) {
      return match (node, base) {
        (None, _) => Settled::Remove,
        (Some(n), Some(b)) => Settled::Edit(vec![(b.at.start, b.at.end, self.raw(*last, n))]),
        (Some(n), None) => Settled::Insert(vec![self.raw(*last, n)]),
      };
    }
    if let Some(b) = base.filter(|_| !place.unit) {
      let changed: Option<Vec<_>> = states.iter().map(|(skin, n)| Some((*skin, (*n)?))).collect();
      if let Some(changed) = changed {
        // 어디에나 있는 묶음의 이름은 보여 주지 않는다
        let shown = place.label.clone().filter(|l| place.item || !matches!(l.as_str(), "children" | "fields" | "entities" | "components" | "dependencies"));
        let depth = self.path.len();
        self.path.extend(shown);
        let inside = self.inside(b, &changed, &place);
        self.path.truncate(depth);
        if let Ok(edits) = inside {
          return Settled::Edit(edits);
        }
      }
    }
    self.conflict(base, &states, place)
  }

  fn inside(&mut self, base: &Node<'a>, skins: &[(usize, &Node<'a>)], place: &Place) -> Result<Vec<Edit<'a>>, Whole> {
    match &base.kind {
      Kind::Map(all, tail) => {
        let maps: Option<Vec<_>> = skins.iter().map(|(n, s)| if let Kind::Map(m, _) = &s.kind { Some((*n, m.as_slice())) } else { None }).collect();
        let maps = maps.ok_or(Whole)?;
        // 위치나 색처럼 함께 움직이는 값은 나누지 않는다. x 와 y 를 다른 스킨에서 가져오면 아무도 뜻하지 않은 자리가 된다
        let together = |m: &[Member]| m.iter().all(|m| matches!(m.node.kind, Kind::Plain(_)) && m.name != "type" && m.name != "name");
        if place.label.is_some() && !place.item && together(all) && maps.iter().all(|(_, m)| together(m)) {
          return Err(Whole);
        }
        Ok(self.map(base, all, *tail, &maps, place.key == "fields"))
      }
      Kind::List(all, tail) => {
        let lists: Option<Vec<_>> = skins.iter().map(|(n, s)| if let Kind::List(l, _) = &s.kind { Some((*n, l.as_slice())) } else { None }).collect();
        self.list(base, all, *tail, &lists.ok_or(Whole)?)
      }
      Kind::Plain(_) => Err(Whole),
    }
  }

  fn map(&mut self, base: &Node<'a>, all: &[Member<'a>], tail: Tail, skins: &[(usize, &[Member<'a>])], fields: bool) -> Vec<Edit<'a>> {
    let place = |name| Place { label: Some(value(&format!("\"{name}\"")).into_owned()), key: name, unit: fields, item: false };
    let (mut edits, mut kept) = (Vec::new(), Vec::with_capacity(all.len()));
    for m in all {
      let mut states = Vec::new();
      for (skin, members) in skins {
        match members.iter().find(|o| o.name == m.name) {
          None => states.push((*skin, None)),
          Some(o) if !same(&m.node, &o.node) => states.push((*skin, Some(&o.node))),
          Some(_) => {}
        }
      }
      kept.push(self.take(Some(&m.node), states, place(m.name), &mut edits));
    }
    let mut added: Vec<(&str, States)> = Vec::new();
    for (skin, members) in skins {
      for m in members.iter().filter(|m| all.iter().all(|b| b.name != m.name)) {
        match added.iter_mut().find(|(name, _)| *name == m.name) {
          Some((_, states)) => states.push((*skin, Some(&m.node))),
          None => added.push((m.name, vec![(*skin, Some(&m.node))])),
        }
      }
    }
    let mut new = Vec::new();
    for (name, states) in added {
      if let Settled::Insert(raws) = self.settle(None, states, place(name)) {
        new.extend(raws.into_iter().map(|raw| (all.len().checked_sub(1), Cow::Owned(format!("\"{name}\": {raw}")))));
      }
    }
    let spans: Vec<_> = all.iter().map(|m| m.at.clone()).collect();
    splice(self.base, base, &spans, tail, &kept, new, &mut edits);
    edits
  }

  /// 있던 것 하나를 정해 `edits` 에 넣는다. 남기는지 돌려준다
  fn take(&mut self, base: Option<&Node<'a>>, states: States<'_, 'a>, place: Place, edits: &mut Vec<Edit<'a>>) -> bool {
    match self.settle(base, states, place) {
      Settled::Remove => return false,
      Settled::Edit(more) => edits.extend(more),
      Settled::Keep | Settled::Insert(_) => {}
    }
    true
  }

  fn list(&mut self, base: &Node<'a>, all: &[Node<'a>], tail: Tail, skins: &[(usize, &[Node<'a>])]) -> Result<Vec<Edit<'a>>, Whole> {
    let by = By::of(std::iter::once(all).chain(skins.iter().map(|(_, l)| *l))).ok_or(Whole)?;
    let pairs = skins.iter().map(|(_, l)| by.pair(all, l)).collect::<Option<Vec<_>>>().ok_or(Whole)?;
    // 순서를 바꾼 스킨이 둘 이상이면 서로 같아야 한다
    let mut order: Option<&Pairs> = None;
    for p in pairs.iter().filter(|p| !p.order.is_sorted()) {
      if let Some(before) = order {
        let common = |a: &Pairs, b: &Pairs| a.order.iter().copied().filter(|n| b.at[*n].is_some()).collect::<Vec<_>>();
        if common(before, p) != common(p, before) {
          return Err(Whole);
        }
      }
      order = Some(p);
    }

    let place = |node: &Node| Place { label: Some(by.label(node)), key: "", unit: false, item: true };
    let (mut each, mut kept) = (Vec::with_capacity(all.len()), Vec::with_capacity(all.len()));
    for (n, node) in all.iter().enumerate() {
      let mut states = Vec::new();
      for ((skin, list), pair) in skins.iter().zip(&pairs) {
        match pair.at[n] {
          None => states.push((*skin, None)),
          Some(at) if !same(node, &list[at]) => states.push((*skin, Some(&list[at]))),
          Some(_) => {}
        }
      }
      let mut edits = Vec::new();
      kept.push(states.is_empty() || self.take(Some(node), states, place(node), &mut edits));
      each.push(edits);
    }
    // 여러 스킨이 같은 이름으로 새로 넣은 것은 서로 짝지어 비교한다
    let mut added: Vec<(Option<usize>, States)> = Vec::new();
    let mut named: HashMap<String, Vec<usize>> = HashMap::new();
    for ((skin, list), pair) in skins.iter().zip(&pairs) {
      for (at, after) in &pair.new {
        let node = &list[*at];
        let same_name = named.entry(by.key(node)).or_default();
        match same_name.iter().copied().find(|n: &usize| added[*n].1.iter().all(|(s, _)| s != skin)) {
          Some(n) => added[n].1.push((*skin, Some(node))),
          None => {
            same_name.push(added.len());
            added.push((*after, vec![(*skin, Some(node))]));
          }
        }
      }
    }
    let mut new = Vec::new();
    for (after, states) in added {
      let place = place(states[0].1.unwrap_or(base));
      if let Settled::Insert(raws) = self.settle(None, states, place) {
        new.extend(raws.into_iter().map(|raw| (after, raw)));
      }
    }

    let mut edits = Vec::new();
    if let Some(p) = order {
      // 순서를 바꾼 스킨에 있는 항목끼리 자리를 바꾼다. 나머지는 제자리에 둔다
      let wanted: Vec<usize> = p.order.iter().copied().filter(|n| kept[*n]).collect();
      let mut slots = wanted.clone();
      slots.sort_unstable();
      for (slot, from) in slots.into_iter().zip(wanted) {
        let text = apply_in(self.base, all[from].at.clone(), std::mem::take(&mut each[from]));
        edits.push((all[slot].at.start, all[slot].at.end, String::from_utf8_lossy(&text).into_owned().into()));
      }
    }
    edits.extend(each.into_iter().zip(&kept).filter(|(_, kept)| **kept).flat_map(|(e, _)| e));
    let spans: Vec<_> = all.iter().map(|n| n.at.clone()).collect();
    splice(self.base, base, &spans, tail, &kept, new, &mut edits);
    Ok(edits)
  }

  /// 충돌로 적어 두고, 고른 것이나 가장 아래쪽 스킨의 것을 돌려준다
  fn conflict(&mut self, base: Option<&Node<'a>>, states: &States<'_, 'a>, place: Place) -> Settled<'a> {
    let gone = states.iter().any(|(_, n)| n.is_none());
    let mut options: Vec<PartOption> = Vec::new();
    let mut distinct: Vec<(usize, Option<&Node<'a>>)> = Vec::new();
    let mut last = String::new();
    for (skin, node) in states {
      let known = distinct.iter().position(|(_, d)| match (d, node) {
        (Some(a), Some(b)) => same(a, b),
        (a, b) => a.is_none() && b.is_none(),
      });
      let n = known.unwrap_or_else(|| {
        let (id, kind, value) = match (node, base) {
          (None, _) => ("gone".into(), PartKind::Gone, None),
          (Some(node), Some(b)) if gone && place.item => (id(node), PartKind::Edits, Some(edited(b, node))),
          (Some(node), _) => (id(node), PartKind::Value, Some(node.pretty())),
        };
        options.push(PartOption { id, kind, skins: Vec::new(), value });
        distinct.push((*skin, *node));
        options.len() - 1
      });
      options[n].skins.push(*skin);
      last = options[n].id.clone();
    }

    let picked = self.picks.get(&self.conflicts.len()).unwrap_or(&last);
    // 번호까지 같으면 게임이 둘을 구별하지 못할 수 있어 모두 넣지 않는다
    let number = |n: &Option<&Node<'a>>| n.and_then(|n| n.get("id")?.plain());
    let clash = distinct.iter().enumerate().any(|(n, (_, a))| number(a).is_some() && distinct[..n].iter().any(|(_, b)| number(a) == number(b)));
    let both = base.is_none() && place.item && !clash;
    let settled = if both && picked == BOTH {
      Settled::Insert(distinct.iter().filter_map(|(skin, n)| Some(self.raw(*skin, (*n)?))).collect())
    } else if base.is_some() && picked == ORIGINAL {
      Settled::Keep
    } else {
      let at = options.iter().position(|o| o.id == *picked).or_else(|| options.iter().position(|o| o.id == last)).unwrap_or(0);
      let (skin, node) = distinct[at];
      match (node, base) {
        (None, _) => Settled::Remove,
        (Some(n), Some(b)) => Settled::Edit(vec![(b.at.start, b.at.end, self.raw(skin, n))]),
        (Some(n), None) => Settled::Insert(vec![self.raw(skin, n)]),
      }
    };

    if let Some(b) = base {
      let value = (!place.item).then(|| b.pretty());
      options.insert(0, PartOption { id: ORIGINAL.into(), kind: PartKind::Original, skins: Vec::new(), value });
    } else if both {
      options.push(PartOption { id: BOTH.into(), kind: PartKind::Both, skins: Vec::new(), value: None });
    }
    let (mut item, mut field) = (self.path.clone(), None);
    // `{ "hax": { … } }` 는 항목과 값의 이름이 같다
    if place.item { item.extend(place.label) } else if place.label != item.last().cloned() { field = place.label }
    self.conflicts.push(Part { item, field, options, base: last });
    settled
  }
}

/// 목록의 항목을 무엇으로 알아보는지
#[derive(Clone, Copy, PartialEq)]
enum By {
  /// 번호(`id`). 이름은 겹칠 수 있다
  Id,
  /// 종류(`type`)와 이름(`name`)
  Name,
  /// 파일 경로(`path`)
  Path,
  /// 하나뿐인 값의 이름. `items.json` 의 `{ "hax": { … } }`
  Key,
}

/// 원본과 한 스킨의 짝
struct Pairs {
  /// 원본의 항목 → 스킨의 몇 번째인지. 없으면 None
  at: Vec<Option<usize>>,
  /// 스킨에 나온 차례대로 원본의 몇 번째인지
  order: Vec<usize>,
  /// 새 항목이 스킨의 몇 번째인지와, 바로 앞에 있던 원본의 항목
  new: Vec<(usize, Option<usize>)>,
}

impl By {
  fn of<'n, 'a: 'n>(lists: impl Iterator<Item = &'n [Node<'a>]> + Clone) -> Option<By> {
    let all = |test: &dyn Fn(&Node) -> bool| lists.clone().flatten().all(test);
    let has = |n: &Node, name: &str| n.get(name).is_some_and(|v| v.plain().is_some());
    let unique = |l: &[Node]| {
      let mut ids: Vec<_> = l.iter().filter_map(|n| n.get("id")?.plain()).collect();
      ids.sort_unstable();
      ids.windows(2).all(|w| w[0] != w[1])
    };
    if all(&|n| has(n, "id") && has(n, "name")) && lists.clone().all(unique) {
      Some(By::Id)
    } else if all(&|n| has(n, "name") || has(n, "type")) {
      Some(By::Name)
    } else if all(&|n| has(n, "path")) {
      Some(By::Path)
    } else {
      all(&|n| matches!(&n.kind, Kind::Map(m, _) if m.len() == 1)).then_some(By::Key)
    }
  }

  /// 짝을 찾는 이름. 번호는 따로 본다
  fn key(self, node: &Node) -> String {
    let of = |name| node.get(name).and_then(Node::text).unwrap_or_default();
    match self {
      By::Id | By::Name => format!("{}\n{}", of("type"), of("name")),
      By::Path => of("path").to_lowercase(),
      By::Key => self.label(node),
    }
  }

  fn label(self, node: &Node) -> String {
    let of = |name| node.get(name).and_then(Node::text).filter(|t| !t.is_empty());
    match self {
      By::Path => of("path").unwrap_or_default(),
      By::Key => if let Kind::Map(m, _) = &node.kind { m.first().map(|m| m.name.into()).unwrap_or_default() } else { String::new() },
      // 부품의 이름은 길고 알아보기 어려워 종류를 쓴다
      _ => of("type").filter(|t| t.ends_with("Component")).or_else(|| of("name")).or_else(|| of("type")).unwrap_or_default(),
    }
  }

  /// 짝이 애매하면 추측하지 않고 None
  fn pair(self, base: &[Node], skin: &[Node]) -> Option<Pairs> {
    let mut at = vec![None; base.len()];
    let mut from = vec![None; skin.len()];
    if self == By::Id {
      let ids: HashMap<_, _> = base.iter().enumerate().filter_map(|(n, b)| Some((b.get("id")?.plain()?, n))).collect();
      for (s, node) in skin.iter().enumerate() {
        if let Some(b) = node.get("id").and_then(Node::plain).and_then(|id| ids.get(id)) {
          (at[*b], from[s]) = (Some(s), Some(*b));
        }
      }
    }
    let mut groups: HashMap<String, (Vec<usize>, Vec<usize>)> = HashMap::new();
    for (n, b) in base.iter().enumerate().filter(|(n, _)| at[*n].is_none()) {
      groups.entry(self.key(b)).or_default().0.push(n);
    }
    for (n, s) in skin.iter().enumerate().filter(|(n, _)| from[*n].is_none()) {
      groups.entry(self.key(s)).or_default().1.push(n);
    }
    for (b, s) in groups.values() {
      if b.is_empty() || s.is_empty() {
        continue;
      }
      if b.len() != s.len() && self != By::Path {
        // 번호가 있으면 짝을 못 찾은 것은 없앤 것과 새로 넣은 것이다
        if self == By::Id { continue } else { return None }
      }
      for (b, s) in b.iter().zip(s) {
        (at[*b], from[*s]) = (Some(*s), Some(*b));
      }
    }
    let (mut order, mut new) = (Vec::new(), Vec::new());
    for (s, b) in from.into_iter().enumerate() {
      match b {
        Some(b) => order.push(b),
        None => new.push((s, order.last().copied())),
      }
    }
    Some(Pairs { at, order, new })
  }
}

/// 없앤 것을 지우고 새것을 끼운다. `new` 는 (원본의 몇 번째 뒤인지, 넣을 글)
fn splice<'a>(text: &str, node: &Node, spans: &[Range<usize>], tail: Tail, kept: &[bool], new: Vec<(Option<usize>, Cow<'a, str>)>, edits: &mut Vec<Edit<'a>>) {
  let first = kept.iter().position(|k| *k);
  let last = kept.iter().rposition(|k| *k);
  // 옆에 있던 것과 같은 줄 간격을 쓴다
  let gap = spans.first().map_or("", |s| {
    let before = &text[node.at.start + 1..s.start];
    before.rfind('\n').map_or("", |n| &before[n - usize::from(before[..n].ends_with('\r'))..])
  });
  let gap = if gap.trim().is_empty() { gap } else { "" };
  let (Some(first), Some(last)) = (first, last) else {
    if !(spans.is_empty() && new.is_empty()) {
      let from = spans.first().map_or(node.at.start + 1, |s| s.start);
      let all: Vec<_> = new.into_iter().map(|(_, t)| t).collect();
      edits.push((from, tail, all.join(&format!(",{gap}")).into()));
    }
    return;
  };
  for n in 0..last {
    if !kept[n] {
      edits.push((spans[n].start, spans[n + 1].start, "".into()));
    }
  }
  if last + 1 < spans.len() {
    edits.push((spans[last].end, spans[spans.len() - 1].end, "".into()));
  }
  for (after, t) in new {
    match after.and_then(|a| (0..=a).rev().find(|n| kept[*n])) {
      Some(n) => edits.push((spans[n].end, spans[n].end, format!(",{gap}{t}").into())),
      None => edits.push((spans[first].start, spans[first].start, format!("{t},{gap}").into())),
    }
  }
}

/// 바꾼 값만 모은 JSON
fn edited(base: &Node, node: &Node) -> String {
  fn collect(name: &str, base: &Node, node: &Node, out: &mut Vec<(String, String)>) {
    if same(base, node) {
      return;
    }
    match (&base.kind, &node.kind) {
      (Kind::Map(b, _), Kind::Map(n, _)) if name.is_empty() || b.iter().any(|m| !matches!(m.node.kind, Kind::Plain(_)) || m.name == "type") => {
        for m in b {
          match n.iter().find(|o| o.name == m.name) {
            Some(o) => collect(m.name, &m.node, &o.node, out),
            None => out.push((m.name.into(), "null".into())),
          }
        }
        out.extend(n.iter().filter(|o| b.iter().all(|m| m.name != o.name)).map(|o| (o.name.into(), o.node.pretty())));
      }
      (Kind::List(b, _), Kind::List(n, _)) if b.len() == n.len() && matches!(b.first().map(|b| &b.kind), Some(Kind::Map(..))) => {
        b.iter().zip(n).for_each(|(b, n)| collect(name, b, n, out));
      }
      _ => out.push((name.into(), node.pretty())),
    }
  }
  let mut all = Vec::new();
  collect("", base, node, &mut all);
  let mut seen: Vec<String> = Vec::new();
  for (name, value) in all {
    // 다른 부품의 같은 값이면 처음 것만 보여 준다
    let start = format!("\"{name}\": ");
    if seen.iter().all(|s| !s.starts_with(&start)) {
      seen.push(start + &value.replace('\n', "\n  "));
    }
  }
  format!("{{\n  {}\n}}", seen.join(",\n  "))
}

/// 표기가 달라도 내용이 같으면 같은 값. 저장해 두고 비교하므로 표준 해시를 쓰지 않는다 (FNV-1a)
fn id(node: &Node) -> String {
  fn add(node: &Node, hash: &mut u64) {
    let mut put = |bytes: &[u8]| bytes.iter().for_each(|b| *hash = (*hash ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3));
    match &node.kind {
      Kind::Plain(raw) if raw.starts_with('"') => {
        let text = value(raw);
        put(b"s");
        put(&(text.len() as u64).to_le_bytes());
        put(text.as_bytes());
      }
      Kind::Plain(raw) => {
        put(b"p");
        // 정수는 번호일 수 있어 원문 그대로 쓴다
        match raw.parse::<f32>().ok().filter(|_| raw.contains(['.', 'e', 'E'])) {
          Some(n) => put(n.to_string().as_bytes()),
          None => put(raw.as_bytes()),
        }
        put(b";");
      }
      Kind::List(all, _) => {
        put(b"[");
        put(&(all.len() as u64).to_le_bytes());
        all.iter().for_each(|n| add(n, hash));
      }
      Kind::Map(all, _) => {
        put(b"{");
        put(&(all.len() as u64).to_le_bytes());
        let mut all: Vec<_> = all.iter().collect();
        all.sort_unstable_by_key(|m| m.name);
        for m in all {
          let mut put = |bytes: &[u8]| bytes.iter().for_each(|b| *hash = (*hash ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3));
          put(m.name.as_bytes());
          put(b":");
          add(&m.node, hash);
        }
      }
    }
  }
  let mut hash = 0xcbf2_9ce4_8422_2325;
  add(node, &mut hash);
  format!("{hash:016x}")
}
