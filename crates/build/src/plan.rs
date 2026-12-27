use crate::{
  assets,
  images::{self, Image, ImageFile},
};
use modcube_skins::{IoContext, Result, Source, key};
use std::{
  collections::{BTreeMap, HashMap, HashSet},
  fs, 
  path::PathBuf,
  time::UNIX_EPOCH,
};

pub(crate) struct Item {
  /// `data` 아래의 상대 경로
  pub rel: String,
  pub from: From,
  pub size: u64,
}

pub(crate) enum From {
  Copy(PathBuf),
  /// 새로 만든 내용
  Made(Vec<u8>),
  /// 여러 스킨에 있어 합칠 파일. 목록 순서대로 (스킨 이름, 파일)
  Merge(Vec<(String, PathBuf)>),
}

/// 어느 파일을 어느 스킨에서 가져올지
pub(crate) struct Plan {
  /// 합칠 파일, 그다음 큰 파일부터. 여러 코어로 나눌 때 마지막에 큰 것 하나만 남지 않게
  pub files: Vec<Item>,
  /// 여러 스킨에 있는 그림. 내용을 비교하고 고른 뒤에 `files` 에 넣는다
  pub images: Vec<Image>,
  /// 여러 스킨에 있지만 합칠 수 없어 아래쪽 스킨의 것을 쓰는 파일
  pub overlapped: HashSet<String>,
  pub risky: Vec<String>,
  /// 결과물이 같으면 같은 값. 겹치지 않는 스킨끼리 순서만 바꾸면 달라지지 않는다
  pub fingerprint: String,
}

/// 저장해 두고 비교하므로 Rust 버전에 따라 바뀔 수 있는 표준 해시를 쓰지 않는다 (FNV-1a)
pub(crate) struct Fnv(pub u64);

impl Fnv {
  pub fn new() -> Self {
    Fnv(0xcbf2_9ce4_8422_2325)
  }

  pub fn add(&mut self, bytes: &[u8]) {
    for b in bytes {
      self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3);
    }
  }

  /// 이어 붙인 자리가 달라도 같아 보이지 않게 길이를 함께 넣는다
  pub fn add_part(&mut self, part: &str) {
    self.add(&(part.len() as u64).to_le_bytes());
    self.add(part.as_bytes());
  }
}

impl Plan {
  /// `original` 은 합칠 때 비교할 게임 원본의 버전. 준비되지 않았으면 None. `custom` 은 직접 지정한 소리와 글꼴
  pub fn new(sources: &[Source], original: Option<&str>, custom: &str) -> Result<Self> {
    let mut found: HashMap<String, Vec<(usize, &str)>> = HashMap::new();
    let mut risky = Vec::new();
    let mut sounding = Vec::new();
    for (n, s) in sources.iter().enumerate() {
      let (mut excel, mut assets) = (false, Vec::new());
      for rel in &s.files {
        let k = key(rel);
        excel |= k.starts_with("global/excel/");
        if assets::relevant(&k) {
          assets.push(k.clone());
        }
        let places = found.entry(k).or_default();
        // 한 스킨에 대소문자만 다른 같은 파일이 있으면 뒤의 것을 쓴다
        places.retain(|(before, _)| *before != n);
        places.push((n, rel));
      }
      if excel {
        risky.push(s.name.clone());
      }
      if !assets.is_empty() {
        assets.sort_unstable();
        sounding.push(assets);
      }
    }
    let mut all: Vec<_> = found.into_iter().collect();
    all.sort_unstable();
    let mut shared_images: BTreeMap<String, bool> = BTreeMap::new();
    for (k, places) in &all {
      if let Some(group) = images::group(k) {
        *shared_images.entry(group).or_default() |= places.len() > 1;
      }
    }
    let mut groups: BTreeMap<String, BTreeMap<usize, Vec<ImageFile>>> = BTreeMap::new();
    let mut hash = Fnv::new();
    let mut files = Vec::with_capacity(all.len());
    let mut overlapped = HashSet::new();
    // 룬 소리와 글꼴은 파일이 겹치지 않아도 스킨 순서에 따라 달라질 수 있다
    if sounding.len() > 1 || !custom.is_empty() {
      sounding.iter().flatten().map(String::as_str).chain([custom, original.unwrap_or("")]).for_each(|t| hash.add_part(t));
    }
    // 문구나 룬 소리를 빼면 파일의 크기와 시각은 그대로일 수 있다
    for s in sources.iter().filter(|s| s.inner().next().is_some()) {
      s.inner().chain([original.unwrap_or("")]).for_each(|t| hash.add_part(t));
    }
    for (k, places) in all {
      let shared = places.len() > 1;
      let merge = shared && (modcube_merge::is_strings(&k) || modcube_merge::is_parts(&k));
      let image = images::group(&k).filter(|g| shared_images[g]);
      if shared && !merge && image.is_none() {
        overlapped.insert(k.clone());
      }
      hash.add(k.as_bytes());
      hash.add(&[0]);
      // 합친 파일은 겹친 스킨 모두와 순서, 비교한 원본에 따라, 겹친 그림은 고른 스킨에 따라 달라진다. 룬 소리와 글꼴도 고를 수 있다. 나머지는 아래쪽 스킨의 것만 본다
      let used = if merge || image.is_some() || assets::relevant(&k) { &places[..] } else { &places[places.len() - 1..] };
      let (mut size, mut parts) = (0, Vec::with_capacity(used.len()));
      for (n, rel) in used {
        let from = sources[*n].path(rel);
        let meta = fs::metadata(&from).at("스킨 파일 읽기", &from)?;
        let time = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        hash.add(&meta.len().to_le_bytes());
        hash.add(&time.to_le_bytes());
        size = if merge { size + meta.len() } else { meta.len() };
        if let Some(group) = &image {
          // 저해상도 파일 이름(`x.lowend.sprite`)이 고해상도(`x.sprite`)보다 앞에 오므로 고해상도를 앞에 끼운다
          let same = groups.entry(group.clone()).or_default().entry(*n).or_default();
          let at = if k == *group { 0 } else { same.len() };
          same.insert(at, ImageFile { rel: rel.to_string(), path: from, size: meta.len() });
        } else {
          parts.push((sources[*n].name.clone(), from));
        }
      }
      if image.is_some() {
        continue;
      }
      if merge {
        // 지형을 섞어 만든 예전 모드는 다시 만들게 한다
        hash.add(if modcube_merge::is_preset(&k) { b"merge-preset" } else { b"merge" });
        hash.add(original.unwrap_or("").as_bytes());
      }
      let from = if merge { From::Merge(parts) } else { From::Copy(parts.swap_remove(parts.len() - 1).1) };
      files.push(Item { rel: places[places.len() - 1].1.to_string(), from, size });
    }
    let images = groups
      .into_iter()
      .map(|(group, skins)| {
        let high = skins.values().rev().flatten().find(|f| key(&f.rel) == group);
        let file = high.or(skins.values().next_back().and_then(|f| f.first())).map_or(group.clone(), |f| f.rel.clone());
        Image { file, skins: skins.into_iter().map(|(n, files)| (sources[n].name.clone(), files)).collect() }
      })
      .collect();
    let mut plan = Plan { files, images, overlapped, risky, fingerprint: format!("{:016x}", hash.0) };
    plan.sort();
    Ok(plan)
  }

  /// 고른 파일을 더한다. 같은 자리의 파일이 이미 있으면 바꾼다
  pub fn add(&mut self, items: Vec<Item>) {
    let new: HashSet<String> = items.iter().map(|i| key(&i.rel)).collect();
    if !new.is_empty() {
      self.files.retain(|f| !new.contains(&key(&f.rel)));
    }
    self.files.extend(items);
    self.sort();
  }

  fn sort(&mut self) {
    self.files.sort_by_key(|f| (!matches!(f.from, From::Merge(_)), std::cmp::Reverse(f.size)));
  }

  /// 합칠 파일과 그 파일이 있는 스킨들
  pub fn merges(&self) -> impl Iterator<Item = (&Item, &[(String, PathBuf)])> {
    self.files.iter().filter_map(|f| match &f.from {
      From::Merge(parts) => Some((f, parts.as_slice())),
      From::Copy(_) | From::Made(_) => None,
    })
  }
}
