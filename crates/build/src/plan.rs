use modcube_skins::{IoContext, Result, Source, key};
use std::{collections::HashMap, fs, path::PathBuf, time::UNIX_EPOCH};

pub(crate) struct Item {
  /// `data` 아래의 상대 경로
  pub rel: String,
  pub from: From,
  pub size: u64,
}

pub(crate) enum From {
  Copy(PathBuf),
  /// 여러 스킨에 있어 합칠 파일. 목록 순서대로 (스킨 이름, 파일)
  Merge(Vec<(String, PathBuf)>),
}

/// 어느 파일을 어느 스킨에서 가져올지
pub(crate) struct Plan {
  /// 합칠 파일, 그다음 큰 파일부터. 여러 코어로 나눌 때 마지막에 큰 것 하나만 남지 않게
  pub files: Vec<Item>,
  /// 여러 스킨에 있지만 합칠 수 없어 아래쪽 스킨의 것을 쓰는 파일
  pub overlapped: usize,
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
}

impl Plan {
  /// `original` 은 합칠 때 비교할 게임 원본의 버전. 준비되지 않았으면 None
  pub fn new(sources: &[Source], original: Option<&str>) -> Result<Self> {
    let mut found: HashMap<String, Vec<(usize, &str)>> = HashMap::new();
    let mut risky = Vec::new();
    for (n, s) in sources.iter().enumerate() {
      let mut excel = false;
      for rel in &s.files {
        let k = key(rel);
        excel |= k.starts_with("global/excel/");
        let places = found.entry(k).or_default();
        // 한 스킨에 대소문자만 다른 같은 파일이 있으면 뒤의 것을 쓴다
        places.retain(|(before, _)| *before != n);
        places.push((n, rel));
      }
      if excel {
        risky.push(s.name.clone());
      }
    }
    let mut all: Vec<_> = found.into_iter().collect();
    all.sort_unstable();
    let mut hash = Fnv::new();
    let mut files = Vec::with_capacity(all.len());
    let mut overlapped = 0;
    for (k, places) in all {
      let shared = places.len() > 1;
      let merge = shared && modcube_merge::is_strings(&k);
      overlapped += usize::from(shared && !merge);
      hash.add(k.as_bytes());
      hash.add(&[0]);
      // 합친 파일은 겹친 스킨 모두와 순서, 비교한 원본에 따라 달라진다. 나머지는 아래쪽 스킨의 것만 본다
      let used = if merge { &places[..] } else { &places[places.len() - 1..] };
      let (mut size, mut parts) = (0, Vec::with_capacity(used.len()));
      for (n, rel) in used {
        let from = sources[*n].dir.join(rel);
        let meta = fs::metadata(&from).at("스킨 파일 읽기", &from)?;
        let time = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        hash.add(&meta.len().to_le_bytes());
        hash.add(&time.to_le_bytes());
        size += meta.len();
        parts.push((sources[*n].name.clone(), from));
      }
      if merge {
        hash.add(b"merge");
        hash.add(original.unwrap_or("").as_bytes());
      }
      let from = if merge { From::Merge(parts) } else { From::Copy(parts.remove(0).1) };
      files.push(Item { rel: places[places.len() - 1].1.to_string(), from, size });
    }
    files.sort_by_key(|f| (matches!(f.from, From::Copy(_)), std::cmp::Reverse(f.size)));
    Ok(Plan { files, overlapped, risky, fingerprint: format!("{:016x}", hash.0) })
  }

  /// 합칠 파일과 그 파일이 있는 스킨들
  pub fn merges(&self) -> impl Iterator<Item = (&Item, &[(String, PathBuf)])> {
    self.files.iter().filter_map(|f| match &f.from {
      From::Merge(parts) => Some((f, parts.as_slice())),
      From::Copy(_) => None,
    })
  }
}
