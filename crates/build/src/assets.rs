//! 룬 드랍 소리와 글꼴. 스킨들의 것과 직접 지정한 것이 다르면 어느 것을 쓸지 고른다.
//!
//! 스킨은 룬 소리를 여러 방법으로 바꾼다. `misc` 표에서 룬마다 다른 소리 이름을 쓰거나, 게임의 소리 파일을 바꿔 넣는다.
//! 그래서 파일이 아니라 "이 스킨만 켰을 때 그 룬에서 나는 소리" 를 비교한다.

use crate::{
  AssetConflict, AssetOption, IdPick,
  custom::{RUNES, Store},
  merging::Merger,
  plan::{Fnv, From, Item},
  table::Table,
};
use modcube_skins::{Error, IoContext, Result, Source, err, key};
use std::{
  cell::OnceCell,
  collections::{BTreeMap, HashMap, HashSet},
  fs,
  path::{Path, PathBuf},
};

const EXCEL: &str = "global/excel/";
const FONTS: &str = "hd/ui/fonts/";
/// 게임이 모든 룬에 쓰는 소리
const DEFAULT: &str = "item_rune";

/// 룬 소리나 글꼴을 정할 때 보는 파일인지
pub(crate) fn relevant(key: &str) -> bool {
  let table = key.strip_prefix(EXCEL).map(|t| t.strip_prefix("base/").unwrap_or(t));
  matches!(table, Some("misc.txt" | "sounds.txt")) || ["global/sfx/", "hd/global/sfx/", FONTS].iter().any(|p| key.starts_with(p))
}

#[derive(Default)]
pub(crate) struct Assets {
  /// 모드에 넣을 파일. 같은 자리의 스킨 파일을 대신한다
  pub items: Vec<Item>,
  pub conflicts: Vec<AssetConflict>,
  /// 여기서 고르므로 '아래쪽 스킨 것을 쓴 파일' 로 세지 않는 파일
  pub handled: HashSet<String>,
  /// (충돌, 고를 것) → 들어 보거나 볼 파일
  pub previews: HashMap<(String, String), PathBuf>,
}

/// 스킨 하나의 파일들. `key` 로 찾는다
struct Layer {
  name: String,
  files: HashMap<String, PathBuf>,
}

/// 소리 표의 한 줄과 그 줄이 쓰는 파일
#[derive(Clone)]
struct Part {
  row: Option<Vec<(String, String)>>,
  /// 표에 적힌 파일 이름
  name: String,
  /// 스킨에 든 파일. 게임에 원래 있는 소리면 None
  path: Option<PathBuf>,
}

/// 룬 하나에서 나는 소리
#[derive(Clone)]
struct Voice {
  drop: String,
  /// 옛날 그래픽
  low: Part,
  high: Option<Part>,
}

struct Tables<'a> {
  misc: Option<&'a Table>,
  sounds: Option<&'a Table>,
}

fn cell<'a>(row: &'a [(String, String)], col: &str) -> &'a str {
  row.iter().find(|(c, _)| c == col).map_or("", |(_, v)| v)
}

fn code(rune: u32) -> String {
  format!("r{rune:02}")
}

fn voice(tables: &Tables, find: &dyn Fn(&str) -> Option<PathBuf>, rune: u32) -> Voice {
  let row = tables.misc.and_then(|t| t.row(&code(rune)));
  let drop = row.as_deref().map(|r| cell(r, "dropsound").to_lowercase()).unwrap_or(DEFAULT.into());
  let part = |sound: &str, folder: &str, usual: &str| {
    let row = tables.sounds.and_then(|t| t.row(sound));
    let name = row.as_deref().map_or(usual, |r| cell(r, "filename")).to_string();
    let path = find(&key(&format!("{folder}{}", name.replace('\\', "/"))));
    Part { row, name, path }
  };
  let usual = drop == DEFAULT;
  let low = part(&drop, "global/sfx/", if usual { "item\\rune.flac" } else { "" });
  let to = low.row.as_deref().map_or(if usual { "item_rune_hd" } else { "" }, |r| cell(r, "redirect")).to_string();
  let high = (!to.is_empty()).then(|| part(&to, "hd/global/sfx/", if usual { "item\\item_rune_hd.flac" } else { "" }));
  Voice { drop, low, high }
}

/// 같은 파일을 여러 번 읽지 않게 기억한다
#[derive(Default)]
struct Hashes(HashMap<PathBuf, u64>);

impl Hashes {
  fn file(&mut self, path: &Path) -> Result<u64> {
    if let Some(h) = self.0.get(path) {
      return Ok(*h);
    }
    let mut hash = Fnv::new();
    hash.add(&fs::read(path).at("소리나 글꼴 파일 읽기", path)?);
    self.0.insert(path.into(), hash.0);
    Ok(hash.0)
  }

  fn voice(&mut self, v: &Voice) -> Result<String> {
    let mut hash = Fnv::new();
    for part in [Some(&v.low), v.high.as_ref()] {
      match part {
        Some(Part { path: Some(p), .. }) => hash.add(&self.file(p)?.to_le_bytes()),
        Some(Part { name, .. }) => hash.add_part(&key(name)),
        None => hash.add(&[0]),
      }
    }
    Ok(format!("{:016x}", hash.0))
  }
}

/// 내용이 같은 것끼리 묶은 고를 것들
struct Options<T> {
  all: Vec<(AssetOption, T)>,
  base: String,
}

impl<T> Options<T> {
  fn new() -> Self {
    Options { all: Vec::new(), base: String::new() }
  }

  /// `skin` 이 None 이면 직접 지정한 것. 나중에 넣은 것이 기본이다
  fn add(&mut self, id: String, skin: Option<&str>, what: T) {
    self.base.clone_from(&id);
    let n = self.all.iter().position(|(o, _)| o.id == id).unwrap_or_else(|| {
      self.all.push((AssetOption { id, skins: Vec::new(), custom: false }, what));
      self.all.len() - 1
    });
    match skin {
      Some(s) => self.all[n].0.skins.push(s.into()),
      None => self.all[n].0.custom = true,
    }
  }

  /// 넣을 것을 정한다. 둘 이상이면 충돌로도 적어 둔다
  fn choose(self, file: String, rune: Option<u32>, picks: Option<&HashMap<String, IdPick>>, conflicts: &mut Vec<AssetConflict>) -> Result<Option<(String, T)>> {
    let Options { mut all, base } = self;
    let clash = all.len() > 1;
    let wanted = picks.filter(|_| clash).and_then(|p| p.get(&file)).map_or(&base, |p| &p.id);
    let Some(n) = all.iter().position(|(o, _)| o.id == *wanted) else {
      return if all.is_empty() { Ok(None) } else { err("선택하는 동안 스킨의 소리나 글꼴이 바뀌었습니다. 모드 만들기를 다시 눌러 주세요") };
    };
    if clash {
      conflicts.push(AssetConflict { file, rune, options: all.iter().map(|(o, _)| o.clone()).collect(), base, saved: None });
    }
    let (option, what) = all.swap_remove(n);
    Ok(Some((option.id, what)))
  }
}

/// `game` 은 게임 원본. 볼 일이 있을 때만 연다
pub(crate) fn look<'m>(sources: &[Source], store: &Store, game: &dyn Fn() -> &'m Merger, picks: Option<&HashMap<String, IdPick>>) -> Result<Assets> {
  let layer = |s: &Source| Layer {
    name: s.name.clone(),
    files: s.files.iter().map(|rel| (key(rel), rel)).filter(|(k, _)| relevant(k)).map(|(k, rel)| (k, s.path(rel))).collect(),
  };
  let layers: Vec<Layer> = sources.iter().map(layer).filter(|l| !l.files.is_empty()).collect();
  let mut out = Assets::default();
  if layers.is_empty() && store.mark().is_empty() {
    return Ok(out);
  }
  let mut hashes = Hashes::default();
  sounds(&layers, store, game, picks, &mut hashes, &mut out)?;
  fonts(&layers, store, game, picks, &mut hashes, &mut out)?;
  Ok(out)
}

fn read_table(path: &Path, by: &str) -> Result<Option<Table>> {
  Ok(Table::parse(&fs::read(path).at("스킨 파일 읽기", path)?, by))
}

fn sounds<'m>(layers: &[Layer], store: &Store, game: &dyn Fn() -> &'m Merger, picks: Option<&HashMap<String, IdPick>>, hashes: &mut Hashes, out: &mut Assets) -> Result<()> {
  let layers: Vec<&Layer> = layers.iter().filter(|l| l.files.keys().any(|k| !k.starts_with(FONTS))).collect();
  if layers.is_empty() && store.custom.sounds.is_empty() {
    return Ok(());
  }
  let original = |rel: &str, by: &str| game().original(rel).ok().flatten().and_then(|b| Table::parse(&b, by));
  let (first_misc, first_sounds) = (OnceCell::new(), OnceCell::new());
  let game_misc = || first_misc.get_or_init(|| original("global/excel/misc.txt", "code")).as_ref();
  let game_sounds = || first_sounds.get_or_init(|| original("global/excel/sounds.txt", "sound")).as_ref();
  let mut own = Vec::with_capacity(layers.len());
  for l in &layers {
    let table = |name: &str, by: &str| l.files.get(&format!("{EXCEL}{name}")).map_or(Ok(None), |p| read_table(p, by));
    own.push((table("misc.txt", "code")?, table("sounds.txt", "sound")?));
  }

  // 아무것도 고르지 않고 겹쳤을 때의 표와 소리
  let mixed = Tables {
    misc: own.iter().rev().find_map(|(m, _)| m.as_ref()).or_else(game_misc),
    sounds: own.iter().rev().find_map(|(_, s)| s.as_ref()).or_else(game_sounds),
  };
  let lowest = |k: &str| layers.iter().rev().find_map(|l| l.files.get(k).cloned());
  let default = Tables { misc: game_misc(), sounds: game_sounds() };
  // 직접 지정한 소리도 음량 같은 값은 게임이 룬에 쓰던 것을 따른다
  let model = voice(&Tables { misc: None, sounds: mixed.sounds }, &|_| None, 1);

  let mut wanted = Vec::new();
  for rune in 1..=RUNES {
    let mut options = Options::new();
    let before = voice(&default, &|_| None, rune).drop;
    for (l, (misc, sounds)) in layers.iter().zip(&own) {
      let tables = Tables { misc: misc.as_ref().or(default.misc), sounds: sounds.as_ref().or(default.sounds) };
      let v = voice(&tables, &|k| l.files.get(k).cloned(), rune);
      let parts = || [Some(&v.low), v.high.as_ref()].into_iter().flatten();
      if v.drop != before || parts().any(|p| p.path.is_some()) {
        for p in parts().filter(|p| p.path.is_some()) {
          out.handled.extend(["global/sfx/", "hd/global/sfx/"].map(|f| key(&format!("{f}{}", p.name.replace('\\', "/")))));
        }
        options.add(hashes.voice(&v)?, Some(&l.name), v);
      }
    }
    if let Some(path) = store.sound_of(rune) {
      let with = |p: &Part| Part { path: Some(path.clone()), ..p.clone() };
      let v = Voice { drop: String::new(), low: with(&model.low), high: model.high.as_ref().map(with) };
      options.add(hashes.voice(&v)?, None, v);
    }
    let file = format!("rune{rune}");
    for (o, v) in &options.all {
      if let Some(p) = v.high.as_ref().and_then(|p| p.path.as_ref()).or(v.low.path.as_ref()) {
        out.previews.insert((file.clone(), o.id.clone()), p.clone());
      }
    }
    if let Some((id, v)) = options.choose(file, Some(rune), picks, &mut out.conflicts)? {
      if hashes.voice(&voice(&mixed, &lowest, rune))? != id {
        wanted.push((rune, id, v));
      }
    }
  }
  if wanted.is_empty() {
    return Ok(());
  }

  let must = !store.custom.sounds.is_empty() || out.conflicts.iter().any(|c| c.rune.is_some());
  for folder in [EXCEL.to_string(), format!("{EXCEL}base/")] {
    let table = |name: &str, by: &str| {
      let rel = format!("{folder}{name}");
      lowest(&rel).map_or_else(|| Ok(original(&rel, by)), |p| read_table(&p, by))
    };
    let (Some(mut misc), Some(mut sounds)) = (table("misc.txt", "code")?, table("sounds.txt", "sound")?) else {
      if folder != EXCEL {
        break;
      }
      // 고른 것이 없으면 전처럼 아래쪽 스킨의 것이 그대로 들어간다
      return if must { err("룬 소리를 바꾸려면 게임 원본이 필요합니다. 잠시 후 다시 눌러 주세요") } else { Ok(()) };
    };
    write_rows(&mut misc, &mut sounds, &wanted)?;
    for (name, t) in [("misc.txt", misc), ("sounds.txt", sounds)] {
      let bytes = t.bytes();
      out.items.push(Item { rel: format!("{folder}{name}"), size: bytes.len() as u64, from: From::Made(bytes) });
    }
  }
  for (name, _, v) in named(&wanted) {
    for (part, rel) in [(Some(&v.low), format!("global/sfx/item/{name}.flac")), (v.high.as_ref(), format!("hd/global/sfx/item/{name}_hd.flac"))] {
      if let Some(path) = part.and_then(|p| p.path.as_ref()) {
        out.items.push(copy(rel, path)?);
      }
    }
  }
  Ok(())
}

/// 내용이 같은 소리는 한 번만 넣는다. (새 소리 이름, 그 소리를 쓰는 룬들, 소리)
fn named(wanted: &[(u32, String, Voice)]) -> Vec<(String, Vec<u32>, &Voice)> {
  let mut all: BTreeMap<&str, (Vec<u32>, &Voice)> = BTreeMap::new();
  for (rune, id, v) in wanted {
    all.entry(id).or_insert_with(|| (Vec::new(), v)).0.push(*rune);
  }
  all.into_values().map(|(runes, v)| (format!("modcube_rune{}", runes[0]), runes, v)).collect()
}

/// 룬의 드랍 소리 칸만 바꾸고, 새 소리를 소리 표의 맨 뒤에 붙인다
fn write_rows(misc: &mut Table, sounds: &mut Table, wanted: &[(u32, String, Voice)]) -> Result<()> {
  let broken = || Error("룬 소리 표의 모양이 달라 바꾸지 못했습니다".into());
  for (name, runes, v) in named(wanted) {
    for rune in runes {
      if !misc.set(&code(rune), "dropsound", &name) {
        return Err(broken());
      }
    }
    let high = format!("{name}_hd");
    for (sound, part, to) in [(&name, Some(&v.low), if v.high.is_some() { high.as_str() } else { "" }), (&high, v.high.as_ref(), "")] {
      let Some(part) = part else { continue };
      let mut row = part.row.clone().ok_or_else(broken)?;
      let index = sounds.len().to_string();
      let file = if part.path.is_some() { format!("item\\{sound}.flac") } else { part.name.clone() };
      for (col, value) in &mut row {
        match col.as_str() {
          "sound" => value.clone_from(sound),
          "*index" => value.clone_from(&index),
          "redirect" => *value = to.into(),
          "filename" => value.clone_from(&file),
          _ => {}
        }
      }
      sounds.push(&row);
    }
  }
  Ok(())
}

fn fonts<'m>(layers: &[Layer], store: &Store, game: &dyn Fn() -> &'m Merger, picks: Option<&HashMap<String, IdPick>>, hashes: &mut Hashes, out: &mut Assets) -> Result<()> {
  let mut all: BTreeMap<String, Options<PathBuf>> = BTreeMap::new();
  for l in layers {
    for (k, path) in l.files.iter().filter(|(k, _)| k.starts_with(FONTS)) {
      all.entry(k.clone()).or_insert_with(Options::new).add(format!("{:016x}", hashes.file(path)?), Some(&l.name), path.clone());
      out.handled.insert(k.clone());
    }
  }
  if let (Some(font), Some(path)) = (&store.custom.font, store.font()) {
    for t in &font.targets {
      let k = game().find(FONTS, &format!("/{t}.ttf")).unwrap_or_else(|| format!("{FONTS}{t}.ttf"));
      all.entry(k).or_insert_with(Options::new).add(format!("{:016x}", hashes.file(&path)?), None, path.clone());
    }
  }
  for (k, options) in all {
    let file = k[FONTS.len()..].trim_end_matches(".ttf").to_string();
    out.previews.extend(options.all.iter().map(|(o, p)| ((file.clone(), o.id.clone()), p.clone())));
    if let Some((_, path)) = options.choose(file, None, picks, &mut out.conflicts)? {
      out.items.push(copy(k, &path)?);
    }
  }
  Ok(())
}

/// 이 스킨이 룬마다 따로 붙인 소리. (룬, 스킨에 든 파일들). 고해상도 소리가 앞이고, 게임의 소리를 쓰면 비어 있다
pub(crate) fn own_sounds(s: &Source) -> Result<Vec<(u32, Vec<PathBuf>)>> {
  let files: HashMap<String, PathBuf> = s.files.iter().map(|rel| (key(rel), s.path(rel))).filter(|(k, _)| relevant(k)).collect();
  let table = |name: &str, by: &str| files.get(&format!("{EXCEL}{name}")).map_or(Ok(None), |p| read_table(p, by));
  let (misc, sounds) = (table("misc.txt", "code")?, table("sounds.txt", "sound")?);
  let tables = Tables { misc: misc.as_ref(), sounds: sounds.as_ref() };
  let voices = (1..=RUNES).map(|rune| (rune, voice(&tables, &|k| files.get(k).cloned(), rune)));
  Ok(voices.filter(|(_, v)| v.drop != DEFAULT).map(|(rune, v)| (rune, v.high.and_then(|p| p.path).into_iter().chain(v.low.path).collect())).collect())
}

/// `misc` 표에서 이 룬들의 소리를 게임이 모든 룬에 쓰는 소리로 되돌린다. 읽지 못하는 표면 None
pub(crate) fn quiet(misc: &[u8], runes: &[u32]) -> Option<Vec<u8>> {
  let mut table = Table::parse(misc, "code")?;
  for rune in runes {
    table.set(&code(*rune), "dropsound", DEFAULT);
  }
  Some(table.bytes())
}

fn copy(rel: String, path: &Path) -> Result<Item> {
  let size = fs::metadata(path).at("소리나 글꼴 파일 읽기", path)?.len();
  Ok(Item { rel, from: From::Copy(path.into()), size })
}

/// 다음에도 같은 충돌인지 알아보는 값. 스킨의 이름과 순서가 바뀌어도 내용이 그대로면 같은 충돌이다
pub(crate) fn id(c: &AssetConflict) -> String {
  let mut ids: Vec<&str> = c.options.iter().map(|o| o.id.as_str()).collect();
  ids.sort_unstable();
  let mut hash = Fnv::new();
  hash.add_part(&c.file);
  ids.into_iter().for_each(|id| hash.add_part(id));
  format!("asset-{:016x}", hash.0)
}
