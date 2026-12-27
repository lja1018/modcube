//! 스킨 하나가 바꾸는 부분을 종류별로 나눠 보여 준다. 여기서 정한 `Part::id` 로 뺀다.

use crate::{assets, custom::RUNES, merging::Merger};
use modcube_skins::{IoContext, Result, Source, key, part_of};
use serde::Serialize;
use std::{
  collections::{BTreeMap, HashMap, HashSet},
  fs,
  path::PathBuf,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contents {
  pub groups: Vec<Group>,
  /// 비교용 게임 원본이 없어 문구를 하나씩 나누지 못했다. 이때 문구는 파일째로 들어 있다
  pub needs_original: bool,
}

#[derive(Debug, Serialize)]
pub struct Group {
  pub name: String,
  pub parts: Vec<Part>,
}

#[derive(Debug, Serialize)]
pub struct Part {
  pub id: String,
  pub name: String,
  pub kind: PartKind,
  /// 문구일 때만
  pub word: Option<Word>,
  /// 게임에 원래 없던 파일이나 문구
  pub added: bool,
  pub out: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PartKind {
  Image,
  Sound,
  Word,
  File,
}

#[derive(Debug, Serialize)]
pub struct Word {
  /// 스킨이 새로 넣은 문구면 None
  pub original: Option<String>,
  pub text: String,
}

const WORDS: &str = "문구";
const RUNE_SOUNDS: &str = "룬 소리";
const RUNE_ICONS: &str = "룬 아이콘";
const TABLES: &str = "게임 수치 표";
/// 알아보기 쉬운 종류부터. 나머지는 이름순으로 뒤에 둔다
const FIRST: [&str; 9] = [RUNE_ICONS, RUNE_SOUNDS, WORDS, "아이템 아이콘", "화면 이미지", "화면 배치", "소리", "글꼴", TABLES];
/// (그림 파일 이름, 화면에 보일 이름)
const RUNE_NAMES: [(&str, &str); RUNES as usize] = [
  ("el", "엘"), ("eld", "엘드"), ("tir", "티르"), ("nef", "네프"), ("eth", "에드"), ("ith", "아이드"), ("tal", "탈"), ("ral", "랄"), ("ort", "오르트"),
  ("thul", "주울"), ("amn", "앰"), ("sol", "솔"), ("shael", "샤엘"), ("dol", "돌"), ("hel", "헬"), ("io", "이오"), ("lum", "룸"), ("ko", "코"), ("fal", "팔"),
  ("lem", "렘"), ("pul", "풀"), ("um", "우움"), ("mal", "말"), ("ist", "이스트"), ("gul", "굴"), ("vex", "벡스"), ("ohm", "오움"), ("lo", "로"),
  ("sur", "수르"), ("ber", "베르"), ("jah", "자"), ("cham", "참"), ("zod", "조드"),
];

/// 앞에서부터 맞는 폴더의 이름을 쓴다. `{막}` 자리는 바로 뒤의 폴더 이름(`act1`, `expansion`)으로 채운다
const FOLDERS: [(&str, &str); 41] = [
  ("hd/global/ui/items/misc/rune/", RUNE_ICONS),
  ("hd/global/ui/items/", "아이템 아이콘"),
  ("hd/global/ui/", "화면 이미지"),
  ("hd/global/sfx/", "소리"),
  ("global/sfx/", "소리"),
  ("hd/ui/fonts/", "글꼴"),
  ("global/ui/layouts/", "화면 배치"),
  ("global/excel/", TABLES),
  ("local/lng/", WORDS),
  ("hd/objects/chests/", "상자"),
  ("hd/objects/caskets/", "관"),
  ("hd/objects/armor_weapons/", "장비 거치대"),
  ("hd/objects/env_pillars/", "기둥"),
  ("hd/objects/env_skeletons/", "해골"),
  ("hd/objects/env_stone/", "돌"),
  ("hd/objects/env_wood/", "나무 물건"),
  ("hd/objects/env_organic/", "시체·둥지"),
  ("hd/objects/env_manmade/", "생활 소품"),
  ("hd/objects/destructibles/", "부서지는 물건"),
  ("hd/objects/doors/", "문"),
  ("hd/objects/", "기타 물건"),
  ("global/dataversionbuild.txt", "게임 버전 정보"),
  ("global/ui/", "옛날 그래픽 화면 이미지"),
  ("hd/global/video/", "영상"),
  ("hd/env/special/", "기타 지형"),
  ("hd/env/foliage/", "{막} 나무·풀"),
  ("hd/env/model/", "{막} 지형"),
  ("hd/env/preset/", "{막} 지형 배치"),
  ("hd/env/mapguidance/", "길 안내"),
  ("hd/env/vis/", "조명·안개"),
  ("hd/env/weather/", "날씨"),
  ("hd/roomtiles/", "출입구"),
  ("hd/overlays/", "이펙트"),
  ("hd/vfx/", "이펙트"),
  ("hd/missiles/", "투사체"),
  ("hd/items/", "드랍 아이템"),
  ("hd/character/enemy/", "몬스터"),
  ("hd/character/", "캐릭터"),
  ("hd/shaders/", "셰이더"),
  ("global/tiles/", "옛날 그래픽 지형"),
  ("hd/global/textures/", "화면 효과 이미지"),
];

/// (지형 폴더, 화면에 보일 이름)
const AREAS: [(&str, &str); 22] = [
  ("town", "마을"), ("outdoors", "야외"), ("barracks", "병영"), ("catacomb", "지하 묘지"), ("cathedral", "대성당"), ("crypt", "납골당"), ("caves", "동굴"),
  ("jail", "감옥"), ("tristram", "트리스트럼"), ("sewer", "하수도"), ("bigcliff", "절벽"), ("arcane", "비전의 성역"), ("tomb", "무덤"), ("jungle", "밀림"),
  ("kurast", "쿠라스트"), ("travincal", "트라빈칼"), ("docktown", "부두 마을"), ("lava", "용암"), ("fort", "요새"), ("siege", "공성 지역"), ("baallair", "세계석 성채"), ("diab", "혼돈의 성역"),
];

fn group_of(k: &str) -> String {
  let Some((folder, name)) = FOLDERS.iter().find(|(f, _)| k.starts_with(f)) else {
    let folders: Vec<&str> = k.split('/').collect();
    return folders[..folders.len().saturating_sub(1).min(3)].join("/");
  };
  let mut inside = k[folder.len()..].split('/');
  let act = match inside.next().unwrap_or("") {
    "expansion" | "act5" => "5막".to_string(),
    a if a.len() == 4 && a.starts_with("act") => format!("{}막", &a[3..]),
    _ => "기타".into(),
  };
  let name = name.replace("{막}", &act);
  // 지형은 지역마다 나눈다. 모르는 지역은 폴더 이름을 보인다
  match inside.next().filter(|_| ["hd/env/model/", "hd/env/preset/"].contains(folder)) {
    Some(area) if inside.next().is_some() => format!("{name}: {}", AREAS.iter().find(|(a, _)| *a == area).map_or(area, |(_, n)| n)),
    _ => name,
  }
}

/// 옛날 그래픽용(`strings-legacy`) 문구도 함께 빼도록 파일 이름만 쓴다
pub(crate) fn words_file(k: &str) -> Option<&str> {
  modcube_merge::is_strings(k).then(|| k.rsplit('/').next())?
}

fn word_id(file: &str, word: &str) -> String {
  format!("word:{file}:{word}")
}

/// (문자열 파일 이름, 문구 이름)
pub(crate) fn word_of(part: &str) -> Option<(&str, &str)> {
  part.strip_prefix("word:")?.split_once(':')
}

pub(crate) fn rune_of(part: &str) -> Option<u32> {
  part.strip_prefix("rune:")?.parse().ok()
}

/// `s` 에는 뺀 파일까지 모두 들어 있다
pub(crate) fn look(s: &Source, game: &Merger) -> Result<Contents> {
  let mut groups: BTreeMap<String, Vec<Part>> = BTreeMap::new();
  let part = |id: String, name: String, kind: PartKind, added: bool| {
    let out = s.excluded.contains(&id);
    Part { id, name, kind, word: None, added, out }
  };

  let sounds = assets::own_sounds(s)?;
  let voices: HashSet<&PathBuf> = sounds.iter().flat_map(|(_, paths)| paths).collect();
  for (rune, paths) in &sounds {
    let kind = if paths.is_empty() { PartKind::File } else { PartKind::Sound };
    groups.entry(RUNE_SOUNDS.into()).or_default().push(part(format!("rune:{rune}"), rune_name(*rune), kind, false));
  }

  let mut words = Words::default();
  let mut files: BTreeMap<String, String> = BTreeMap::new();
  let mut needs_original = false;
  for rel in &s.files {
    let k = key(rel);
    if modcube_merge::is_strings(&k) {
      needs_original |= !game.ready();
      if words.add(s, rel, &k, game)? {
        continue;
      }
    }
    // 룬 소리로 이미 보여 준 파일
    if voices.contains(&s.path(rel)) {
      continue;
    }
    files.entry(part_of(rel)).or_insert(k);
  }
  let all = groups.entry(WORDS.into()).or_default();
  for (id, name, word) in words.found {
    let added = word.original.is_none();
    all.push(Part { word: Some(word), ..part(id, name, PartKind::Word, added) });
  }

  let mut names: HashMap<(String, String), usize> = HashMap::new();
  let short = |id: &str| id.rsplit('/').next().unwrap_or(id).trim_end_matches(".json").trim_end_matches(".sprite").trim_end_matches(".flac").trim_end_matches("_lod0.model").to_string();
  for id in files.keys() {
    *names.entry((group_of(id), short(id))).or_default() += 1;
  }
  for (id, k) in files {
    let group = group_of(&id);
    let kind = if id.ends_with(".sprite") {
      PartKind::Image
    } else if id.ends_with(".flac") {
      PartKind::Sound
    } else {
      PartKind::File
    };
    let mut name = short(&id);
    if names[&(group.clone(), name.clone())] > 1 {
      // 이름이 같은 파일은 폴더를 붙여 구별한다
      let folder = id.rsplit('/').nth(1).unwrap_or("");
      name = format!("{folder}/{name}");
    }
    if group == RUNE_ICONS {
      if let Some(n) = RUNE_NAMES.iter().position(|(en, _)| name.strip_suffix("_rune").or(name.strip_prefix("rune_")).unwrap_or(&name) == *en) {
        name = rune_name(n as u32 + 1);
      }
    }
    if group == TABLES && !sounds.is_empty() && ["misc.txt", "sounds.txt"].iter().any(|t| name.ends_with(t)) {
      name += " (룬 소리용)";
    }
    let added = game.known(&k) == Some(false);
    groups.entry(group).or_default().push(part(id, name, kind, added));
  }
  if let Some(icons) = groups.get_mut(RUNE_ICONS) {
    let number = |p: &Part| p.name.split_once('번').and_then(|(n, _)| n.parse().ok()).unwrap_or(u32::MAX);
    icons.sort_by_key(number);
  }

  let mut groups: Vec<Group> = groups.into_iter().filter(|(_, parts)| !parts.is_empty()).map(|(name, parts)| Group { name, parts }).collect();
  // 이름순으로 들어 있으므로 순서가 같으면 그대로 둔다
  groups.sort_by_key(|g| FIRST.iter().position(|f| *f == g.name).unwrap_or(FIRST.len()));
  Ok(Contents { groups, needs_original })
}

fn rune_name(rune: u32) -> String {
  format!("{rune}번 {}", RUNE_NAMES[rune as usize - 1].1)
}

#[derive(Default)]
struct Words {
  /// (`Part::id`, 문구 이름, 내용)
  found: Vec<(String, String, Word)>,
  seen: HashMap<String, usize>,
}

impl Words {
  /// 문자열 파일에서 스킨이 바꾼 문구를 모은다. 하나씩 나눌 수 없는 파일이면 false
  fn add(&mut self, s: &Source, rel: &str, k: &str, game: &Merger) -> Result<bool> {
    let (Some(file), Ok(Some(original))) = (words_file(k), game.original(k)) else { return Ok(false) };
    let path = s.path(rel);
    let bytes = fs::read(&path).at("스킨 파일 읽기", &path)?;
    let Ok(cells) = modcube_merge::settled(Some(&original), &[&bytes]) else { return Ok(false) };
    // 한국어를 보이고, 한국어를 바꾸지 않았으면 영어, 그것도 아니면 먼저 나온 언어를 보인다
    let rank = |field: &str| match field {
      "koKR" => 0,
      "enUS" => 1,
      _ => 2,
    };
    let mut shown: HashMap<String, u8> = HashMap::new();
    for c in cells {
      let id = word_id(file, &c.key);
      let word = Word { original: c.original, text: c.values.into_iter().flatten().next().unwrap_or_default() };
      let rank = rank(&c.field);
      match self.seen.get(&id) {
        None => {
          self.seen.insert(id.clone(), self.found.len());
          self.found.push((id.clone(), c.key, word));
          shown.insert(id, rank);
        }
        // 다른 파일(옛날 그래픽용)에서 이미 나온 문구는 그대로 둔다
        Some(at) => {
          if shown.get(&id).is_some_and(|before| rank < *before) {
            self.found[*at].2 = word;
            shown.insert(id, rank);
          }
        }
      }
    }
    Ok(true)
  }
}
