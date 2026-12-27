use crate::{
  ImageConflict, ImageOption, ImagePick,
  plan::{Fnv, From, Item},
};
use modcube_skins::{IoContext, Result, err, key};
use std::{collections::BTreeMap, fs, path::PathBuf};

/// 고해상도와 저해상도 파일을 하나로 묶은 이름. 그림이 아니면 None
pub(crate) fn group(key: &str) -> Option<String> {
  let name = key.strip_suffix(".sprite")?;
  Some(format!("{}.sprite", name.strip_suffix(".lowend").unwrap_or(name)))
}

/// 여러 스킨에 있는 그림 하나
pub(crate) struct Image {
  /// `data` 아래의 상대 경로. 고해상도 파일이 있으면 그것
  pub file: String,
  /// 목록 순서대로 (스킨 이름, 그 스킨의 파일). 고해상도 파일이 앞이다
  pub skins: Vec<(String, Vec<ImageFile>)>,
}

pub(crate) struct ImageFile {
  pub rel: String,
  pub path: PathBuf,
  pub size: u64,
}

pub(crate) struct Looked {
  /// 모드에 넣을 파일
  pub items: Vec<Item>,
  pub conflict: Option<ImageConflict>,
  /// 내용이 같아 하나만 넣은 파일 수
  pub same: usize,
}

impl Image {
  /// 내용을 비교해 넣을 것을 정한다. 다르면 고른 스킨의 것을, 고르지 않았으면 가장 아래쪽 스킨의 것을 넣는다
  pub fn look(&self, pick: Option<&ImagePick>) -> Result<Looked> {
    let mut hashes: Vec<Vec<(String, u64)>> = Vec::with_capacity(self.skins.len());
    for (_, files) in &self.skins {
      hashes.push(files.iter().map(|f| Ok((key(&f.rel), hash(f)?))).collect::<Result<_>>()?);
    }
    let mut seen: BTreeMap<&str, (u64, &ImageFile, usize)> = BTreeMap::new();
    let mut differs = false;
    for ((_, files), hashes) in self.skins.iter().zip(&hashes) {
      for (f, (k, h)) in files.iter().zip(hashes) {
        let times = seen.get(k.as_str()).map_or(1, |(before, _, times)| {
          differs |= before != h;
          times + 1
        });
        seen.insert(k, (*h, f, times));
      }
    }
    if !differs {
      let same = seen.values().filter(|(_, _, times)| *times > 1).count();
      return Ok(Looked { items: seen.values().map(|(_, f, _)| f.item()).collect(), conflict: None, same });
    }

    let mut options: Vec<ImageOption> = Vec::new();
    let mut base = String::new();
    for ((name, files), hashes) in self.skins.iter().zip(&hashes) {
      base = hashes.iter().map(|(k, h)| format!("{}{h:016x}", if k.ends_with(".lowend.sprite") { "low-" } else { "" })).collect::<Vec<_>>().join(" ");
      match options.iter_mut().find(|o| o.id == base) {
        Some(o) => o.skins.push(name.clone()),
        None => options.push(ImageOption { id: base.clone(), skins: vec![name.clone()], bytes: files.iter().map(|f| f.size).sum() }),
      }
    }
    let wanted = pick.map_or(&base, |p| &p.id);
    let Some(option) = options.iter().find(|o| o.id == *wanted) else {
      return err("고르는 동안 스킨의 이미지가 바뀌었습니다. 창을 닫고 모드 만들기를 다시 눌러 주세요");
    };
    // 고른 스킨에 저해상도 파일이 없어도 다른 스킨의 것을 섞지 않는다. 그 스킨만 켰을 때와 같아진다
    let items = self.skins.iter().find(|(name, _)| *name == option.skins[0]).into_iter().flat_map(|(_, files)| files.iter().map(ImageFile::item)).collect();
    Ok(Looked { items, conflict: Some(ImageConflict { file: self.file.clone(), options, base, saved: None }), same: 0 })
  }
}

impl ImageFile {
  fn item(&self) -> Item {
    Item { rel: self.rel.clone(), from: From::Copy(self.path.clone()), size: self.size }
  }
}

fn hash(f: &ImageFile) -> Result<u64> {
  let mut hash = Fnv::new();
  hash.add(&fs::read(&f.path).at("스킨 파일 읽기", &f.path)?);
  Ok(hash.0)
}

/// 다음에도 같은 충돌인지 알아보는 값. 스킨의 이름과 순서가 바뀌어도 이미지가 그대로면 같은 충돌이다
pub(crate) fn id(c: &ImageConflict) -> String {
  let mut ids: Vec<&str> = c.options.iter().map(|o| o.id.as_str()).collect();
  ids.sort_unstable();
  let mut hash = Fnv::new();
  hash.add_part(&key(&c.file));
  ids.into_iter().for_each(|id| hash.add_part(id));
  format!("image-{:016x}", hash.0)
}
