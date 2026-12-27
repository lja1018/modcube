use crate::{AssetConflict, Cells, ImageConflict, PartConflict, Pick, Picks, assets, images, plan::Fnv};
use modcube_merge::Cell;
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

/// 저장해 둔 충돌 해결. 지금 안 나오는 충돌도 남겨 두어, 껐던 스킨을 다시 켜면 그대로 쓴다
pub(crate) struct Choices {
  file: PathBuf,
  saved: BTreeMap<String, Saved>,
}

impl Choices {
  pub fn open(root: &Path) -> Self {
    let file = root.join("choices.json");
    let saved = fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    Choices { file, saved }
  }

  /// 파일 → 몇 번째 충돌인지 → 전에 해결한 방법. 없는 것은 새 충돌이다
  pub fn known(&self, conflicts: &[Cells]) -> HashMap<String, HashMap<usize, Saved>> {
    let of = |c: &Cells| ids(c).into_iter().enumerate().filter_map(|(n, id)| Some((n, self.saved.get(&id)?.clone()))).collect();
    conflicts.iter().map(|c| (c.file.clone(), of(c))).collect()
  }

  pub fn known_image(&self, conflict: &ImageConflict) -> Option<SavedPick> {
    self.known_id(&images::id(conflict))
  }

  pub fn known_asset(&self, conflict: &AssetConflict) -> Option<SavedPick> {
    self.known_id(&assets::id(conflict))
  }

  pub fn fill_parts(&self, parts: &mut [PartConflict]) {
    let ids = part_ids(parts);
    for (p, id) in parts.iter_mut().zip(ids) {
      p.saved = self.known_id(&id);
    }
  }

  fn known_id(&self, id: &str) -> Option<SavedPick> {
    self.saved.get(id).map(|s| SavedPick { id: s.text.clone(), hand: s.hand })
  }

  /// 모드에 넣었던 것이 지금 저장된 것과 같은지
  pub fn matches(&self, used: &Used) -> bool {
    used.iter().all(|(id, text)| self.saved.get(id).is_some_and(|s| s.text == *text))
  }

  pub fn save(&mut self, made: BTreeMap<String, Saved>) -> Result<()> {
    if made.iter().all(|(id, s)| self.saved.get(id) == Some(s)) {
      return Ok(());
    }
    let mut next = self.saved.clone();
    next.extend(made);
    let tmp = self.file.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(&next).map_err(|e| Error(e.to_string()))?).at("충돌에서 고른 것 저장", &tmp)?;
    fs::rename(&tmp, &self.file).at("충돌에서 고른 것 저장", &self.file)?;
    self.saved = next;
    Ok(())
  }
}

/// 이번에 나온 충돌을 모두, 고르지 않은 곳까지 저장할 모양으로 바꾼다
pub(crate) fn made(conflicts: &[Cells], images: &[ImageConflict], parts: &[PartConflict], sounds: &[AssetConflict], picks: Option<&Picks>) -> BTreeMap<String, Saved> {
  let mut all = BTreeMap::new();
  for c in conflicts {
    let picked = picks.and_then(|p| p.files.get(&c.file));
    for (n, id) in ids(c).into_iter().enumerate() {
      let saved = match picked.and_then(|p| p.get(&n)) {
        Some(Pick { text, hand }) => Saved { text: Some(text.clone()), hand: *hand },
        None => Saved { text: None, hand: false },
      };
      all.insert(id, saved);
    }
  }
  for c in images {
    let picked = picks.and_then(|p| p.images.get(&c.file));
    all.insert(images::id(c), Saved { text: picked.map(|p| p.id.clone()), hand: picked.is_some_and(|p| p.hand) });
  }
  for c in sounds {
    let picked = picks.and_then(|p| p.assets.get(&c.file));
    all.insert(assets::id(c), Saved { text: picked.map(|p| p.id.clone()), hand: picked.is_some_and(|p| p.hand) });
  }
  for (c, id) in parts.iter().zip(part_ids(parts)) {
    let picked = picks.and_then(|p| p.parts.get(&c.file)?.get(&c.at));
    all.insert(id, Saved { text: picked.map(|p| p.id.clone()), hand: picked.is_some_and(|p| p.hand) });
  }
  all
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
