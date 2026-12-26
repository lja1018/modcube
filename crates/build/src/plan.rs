use modcube_skins::{IoContext, Result, Source, key};
use std::{collections::HashMap, fs, path::PathBuf, time::UNIX_EPOCH};

pub(crate) struct Item {
  /// `data` 아래의 상대 경로
  pub rel: String,
  pub from: PathBuf,
  pub size: u64,
}

/// 어느 파일을 어느 스킨에서 가져올지
pub(crate) struct Plan {
  /// 큰 파일부터. 여러 코어로 나눌 때 마지막에 큰 것 하나만 남지 않게
  pub files: Vec<Item>,
  pub overlapped: usize,
  pub risky: Vec<String>,
  /// 결과물이 같으면 같은 값. 겹치지 않는 스킨끼리 순서만 바꾸면 달라지지 않는다
  pub fingerprint: String,
}

/// 저장해 두고 비교하므로 Rust 버전에 따라 바뀔 수 있는 표준 해시를 쓰지 않는다 (FNV-1a)
struct Fnv(u64);

impl Fnv {
  fn add(&mut self, bytes: &[u8]) {
    for b in bytes {
      self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3);
    }
  }
}

impl Plan {
  pub fn new(sources: &[Source]) -> Result<Self> {
    let mut winner: HashMap<String, (usize, &str)> = HashMap::new();
    let mut shared = std::collections::HashSet::new();
    let mut risky = Vec::new();
    for (n, s) in sources.iter().enumerate() {
      let mut excel = false;
      for rel in &s.files {
        let k = key(rel);
        excel |= k.starts_with("global/excel/");
        if let Some((before, _)) = winner.insert(k.clone(), (n, rel)) {
          if before != n {
            shared.insert(k);
          }
        }
      }
      if excel {
        risky.push(s.name.clone());
      }
    }
    let mut all: Vec<_> = winner.into_iter().collect();
    all.sort_unstable();
    let mut hash = Fnv(0xcbf2_9ce4_8422_2325);
    let mut files = Vec::with_capacity(all.len());
    for (k, (n, rel)) in all {
      let from = sources[n].dir.join(rel);
      let meta = fs::metadata(&from).at("스킨 파일 읽기", &from)?;
      let time = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
      hash.add(k.as_bytes());
      hash.add(&[0]);
      hash.add(&meta.len().to_le_bytes());
      hash.add(&time.to_le_bytes());
      files.push(Item { rel: rel.to_string(), from, size: meta.len() });
    }
    files.sort_by_key(|f| std::cmp::Reverse(f.size));
    Ok(Plan { files, overlapped: shared.len(), risky, fingerprint: format!("{:016x}", hash.0) })
  }
}
