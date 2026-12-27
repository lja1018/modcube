use crate::{AssetConflict, Cells, ImageConflict, PartConflict, IdPick, Picks, assets, images, plan::Fnv};
use modcube_merge::{Cell, PartKind};
use modcube_skins::{Error, IoContext, Result, key};
use serde::{Deserialize, Serialize};
use std::{
  collections::{BTreeMap, HashMap},
  fs,
  path::{Path, PathBuf},
};

/// 전에 충돌을 해결한 방법
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Saved {
  /// 넣을 글자. 이미지, 배치·모델, 소리·글꼴이면 고른 것의 `id`. 고르지 않고 그냥 둔 곳은 None 이고, 그때그때 아래쪽 스킨의 것을 쓴다
  pub text: Option<String>,
  /// 하나씩 직접 고르거나 쓴 것
  pub hand: bool,
}

/// 전에 이미지나 배치·모델 충돌을 해결한 방법. 고르지 않고 그냥 둔 곳은 `id` 가 None
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SavedPick {
  pub id: Option<String>,
  pub hand: bool,
}

/// 모드에 넣은 것. 충돌 → 고른 글자
pub(crate) type Used = BTreeMap<String, Option<String>>;

/// 한 곳에서 마지막으로 고른 것. 스킨이 업데이트되어 후보가 달라졌어도, 고른 것이 아직 있으면 그대로 쓴다
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Last {
  text: String,
  hand: bool,
  /// 후보에 없던 글자를 직접 쓴 것. 스킨이 바뀌어도 없어지지 않는다
  own: bool,
}

/// 모드를 만들 때 저장할 것
pub(crate) struct Solved {
  pub saved: BTreeMap<String, Saved>,
  /// 곳 → 고른 것. 고르지 않고 그냥 둔 곳은 None 이고, 전에 고른 것을 잊는다
  last: BTreeMap<String, Option<Last>>,
}

/// 저장해 둔 충돌 해결. 지금 안 나오는 충돌도 남겨 두어, 껐던 스킨을 다시 켜면 그대로 쓴다
pub(crate) struct Choices {
  file: PathBuf,
  saved: BTreeMap<String, Saved>,
  last_file: PathBuf,
  last: BTreeMap<String, Last>,
}

fn read<T: Default + for<'a> Deserialize<'a>>(file: &Path) -> T {
  fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn write(file: &Path, all: &impl Serialize) -> Result<()> {
  let tmp = file.with_extension("json.tmp");
  fs::write(&tmp, serde_json::to_vec_pretty(all).map_err(|e| Error(e.to_string()))?).at("충돌에서 고른 내용 저장", &tmp)?;
  fs::rename(&tmp, file).at("충돌에서 고른 내용 저장", file)
}

impl Choices {
  pub fn open(root: &Path) -> Self {
    let (file, last_file) = (root.join("choices.json"), root.join("last-choices.json"));
    Choices { saved: read(&file), last: read(&last_file), file, last_file }
  }

  /// 파일 → 몇 번째 충돌인지 → 전에 해결한 방법. 없는 것은 새 충돌이다
  pub fn known(&self, conflicts: &[Cells]) -> HashMap<String, HashMap<usize, Saved>> {
    let of = |c: &Cells| {
      let all = ids(c).into_iter().zip(cell_places(c)).zip(&c.cells).enumerate();
      all.filter_map(|(n, ((id, place), cell))| Some((n, self.find(&id, place.as_deref(), |t| offers(cell, t))?))).collect()
    };
    conflicts.iter().map(|c| (c.file.clone(), of(c))).collect()
  }

  pub fn known_image(&self, conflict: &ImageConflict) -> Option<SavedPick> {
    self.pick(&images::id(conflict), Some(&image_place(conflict)), |id| conflict.options.iter().any(|o| o.id == id))
  }

  pub fn known_asset(&self, conflict: &AssetConflict) -> Option<SavedPick> {
    self.pick(&assets::id(conflict), Some(&asset_place(conflict)), |id| conflict.options.iter().any(|o| o.id == id))
  }

  pub fn fill_parts(&self, parts: &mut [PartConflict]) {
    let all = part_ids(parts).into_iter().zip(part_places(parts));
    for (p, (id, place)) in parts.iter_mut().zip(all) {
      // '둘 다 넣기' 는 후보가 달라지면 들어가는 것도 달라지므로 다시 고른다
      p.saved = self.pick(&id, place.as_deref(), |id| p.options.iter().any(|o| o.id == id && !matches!(o.kind, PartKind::Both)));
    }
  }

  fn pick(&self, id: &str, place: Option<&str>, offered: impl Fn(&str) -> bool) -> Option<SavedPick> {
    self.find(id, place, offered).map(|s| SavedPick { id: s.text, hand: s.hand })
  }

  /// 똑같은 충돌이면 전에 한 대로. 후보가 달라졌으면 이곳에서 마지막으로 고른 것이 아직 있을 때만 그것을 쓴다
  fn find(&self, id: &str, place: Option<&str>, offered: impl Fn(&str) -> bool) -> Option<Saved> {
    self.saved.get(id).cloned().or_else(|| {
      let last = self.last.get(place?).filter(|l| l.own || offered(&l.text))?;
      Some(Saved { text: Some(last.text.clone()), hand: last.hand })
    })
  }

  /// 모드에 넣었던 것이 지금 저장된 것과 같은지
  pub fn matches(&self, used: &Used) -> bool {
    used.iter().all(|(id, text)| self.saved.get(id).is_some_and(|s| s.text == *text))
  }

  pub fn save(&mut self, made: Solved) -> Result<()> {
    if made.saved.iter().any(|(id, s)| self.saved.get(id) != Some(s)) {
      let mut next = self.saved.clone();
      next.extend(made.saved);
      write(&self.file, &next)?;
      self.saved = next;
    }
    if made.last.iter().any(|(place, l)| self.last.get(place) != l.as_ref()) {
      let mut next = self.last.clone();
      for (place, last) in made.last {
        match last {
          Some(l) => drop(next.insert(place, l)),
          None => drop(next.remove(&place)),
        }
      }
      write(&self.last_file, &next)?;
      self.last = next;
    }
    Ok(())
  }
}

/// 이번에 나온 충돌을 모두, 고르지 않은 곳까지 저장할 모양으로 바꾼다
pub(crate) fn made(conflicts: &[Cells], images: &[ImageConflict], parts: &[PartConflict], sounds: &[AssetConflict], picks: Option<&Picks>) -> Solved {
  let mut all = Solved { saved: BTreeMap::new(), last: BTreeMap::new() };
  let mut add = |id: String, place: Option<String>, picked: Option<(&str, bool)>, own: bool| {
    if let Some(place) = place {
      all.last.insert(place, picked.map(|(text, hand)| Last { text: text.into(), hand, own }));
    }
    all.saved.insert(id, Saved { text: picked.map(|(text, _)| text.into()), hand: picked.is_some_and(|(_, hand)| hand) });
  };
  let id_pick = |p: &'_ IdPick| (p.id.clone(), p.hand);
  for c in conflicts {
    let picked = picks.and_then(|p| p.files.get(&c.file));
    for (n, ((id, place), cell)) in ids(c).into_iter().zip(cell_places(c)).zip(&c.cells).enumerate() {
      let pick = picked.and_then(|p| p.get(&n));
      add(id, place, pick.map(|p| (p.text.as_str(), p.hand)), pick.is_some_and(|p| !offers(cell, &p.text)));
    }
  }
  for c in images {
    let picked = picks.and_then(|p| p.images.get(&c.file)).map(id_pick);
    add(images::id(c), Some(image_place(c)), picked.as_ref().map(|(id, hand)| (id.as_str(), *hand)), false);
  }
  for c in sounds {
    let picked = picks.and_then(|p| p.assets.get(&c.file)).map(id_pick);
    add(assets::id(c), Some(asset_place(c)), picked.as_ref().map(|(id, hand)| (id.as_str(), *hand)), false);
  }
  for ((c, id), place) in parts.iter().zip(part_ids(parts)).zip(part_places(parts)) {
    let picked = picks.and_then(|p| p.parts.get(&c.file)?.get(&c.at)).map(id_pick);
    add(id, place, picked.as_ref().map(|(id, hand)| (id.as_str(), *hand)), false);
  }
  all
}

/// 이 글자가 후보에 있는지
fn offers(cell: &Cell, text: &str) -> bool {
  cell.values.iter().chain([&cell.original]).flatten().any(|v| v == text)
}

/// 후보와 상관없이 어느 곳인지 알아보는 값. 게임 원본이 바뀌면 다른 곳으로 보아 다시 묻는다
fn place(kind: &str, parts: &[&str]) -> String {
  let mut hash = Fnv::new();
  parts.iter().for_each(|p| hash.add_part(p));
  format!("{kind}-{:016x}", hash.0)
}

fn image_place(c: &ImageConflict) -> String {
  place("image", &[&key(&c.file)])
}

fn asset_place(c: &AssetConflict) -> String {
  place("asset", &[&c.file])
}

fn cell_places(c: &Cells) -> Vec<Option<String>> {
  let file = key(&c.file);
  let original = |cell: &Cell| if cell.original.is_some() { "1" } else { "0" };
  only_once(c.cells.iter().map(|cell| place("word", &[&file, &cell.key, &cell.field, original(cell), cell.original.as_deref().unwrap_or("")])).collect())
}

fn part_places(parts: &[PartConflict]) -> Vec<Option<String>> {
  let of = |c: &PartConflict| {
    let (file, depth) = (key(&c.file), c.item.len().to_string());
    let original = c.options.iter().filter(|o| matches!(o.kind, PartKind::Original)).filter_map(|o| o.value.as_deref());
    let all: Vec<&str> = [file.as_str(), &depth].into_iter().chain(c.item.iter().map(String::as_str)).chain([c.field.as_deref().unwrap_or("")]).chain(original).collect();
    place("part", &all)
  };
  only_once(parts.iter().map(of).collect())
}

/// 이름이 같은 곳이 여러 개면 어느 것인지 알 수 없어 None 으로 둔다. 후보가 달라지면 다시 묻는다
fn only_once(places: Vec<String>) -> Vec<Option<String>> {
  let mut times: HashMap<String, usize> = HashMap::new();
  places.iter().for_each(|p| *times.entry(p.clone()).or_default() += 1);
  places.into_iter().map(|p| (times[&p] == 1).then_some(p)).collect()
}

/// 다음에도 같은 충돌인지 알아보는 값. 몇 번째인지는 스킨이 바뀌면 달라지므로 내용으로 만든다.
/// 내용까지 같은 문구가 한 파일에 여러 번 나오면 나온 차례로 나눈다
fn ids(c: &Cells) -> Vec<String> {
  let file = key(&c.file);
  let mut times: HashMap<u64, u64> = HashMap::new();
  let mut id = |cell: &Cell| {
    let hash = hash(&file, cell);
    let time = times.entry(hash).or_default();
    *time += 1;
    if *time == 1 { format!("{hash:016x}") } else { format!("{hash:016x}-{time}") }
  };
  c.cells.iter().map(&mut id).collect()
}

/// 배치·모델 충돌마다의 값. 같은 이름의 항목이 여러 개라 내용까지 같으면 나온 차례로 나눈다
fn part_ids(parts: &[PartConflict]) -> Vec<String> {
  let mut times: HashMap<u64, u64> = HashMap::new();
  let mut id = |c: &PartConflict| {
    let mut options: Vec<&str> = c.options.iter().map(|o| o.id.as_str()).collect();
    options.sort_unstable();
    // 원본이 바뀌면 다시 묻는다
    let original = c.options.iter().filter(|o| o.skins.is_empty()).filter_map(|o| o.value.as_deref());
    let mut hash = Fnv::new();
    hash.add_part(&key(&c.file));
    hash.add(&(c.item.len() as u64).to_le_bytes());
    c.item.iter().map(String::as_str).chain([c.field.as_deref().unwrap_or("")]).chain(options).chain(original).for_each(|t| hash.add_part(t));
    let time = times.entry(hash.0).or_default();
    *time += 1;
    if *time == 1 { format!("part-{:016x}", hash.0) } else { format!("part-{:016x}-{time}", hash.0) }
  };
  parts.iter().map(&mut id).collect()
}

/// 스킨의 이름과 순서는 넣지 않는다. 바꿔도 같은 충돌이다
fn hash(file: &str, cell: &Cell) -> u64 {
  let mut texts: Vec<&str> = cell.values.iter().flatten().map(String::as_str).collect();
  texts.sort_unstable();
  texts.dedup();
  let mut hash = Fnv::new();
  hash.add(&[u8::from(cell.original.is_some())]);
  for part in [file, &cell.key, &cell.field, cell.original.as_deref().unwrap_or("")].into_iter().chain(texts) {
    hash.add_part(part);
  }
  hash.0
}
