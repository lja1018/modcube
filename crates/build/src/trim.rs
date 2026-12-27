//! 스킨에서 문구나 룬 소리를 하나씩 뺐을 때, 그 부분만 되돌린 파일을 만들어 스킨의 파일 대신 쓴다. 스킨의 파일은 그대로 둔다.

use crate::{
  assets,
  contents::{rune_of, word_of, words_file},
  merging::Merger,
  plan::Fnv,
};
use modcube_skins::{IoContext, Result, Source, err, key};
use std::{
  collections::{HashMap, HashSet},
  fs,
  path::Path,
  time::UNIX_EPOCH,
};

/// `dir` 은 만든 파일을 두는 폴더. 스킨과 뺀 부분이 그대로면 다시 만들지 않는다. `original` 은 볼 일이 있을 때만 연다
pub(crate) fn apply(sources: &mut [Source], dir: &Path, version: Option<&str>, original: &dyn Fn() -> Merger, must: bool) -> Result<()> {
  let (mut pack, mut used) = (None, HashSet::new());
  for s in sources.iter_mut() {
    let runes: Vec<u32> = s.inner().filter_map(rune_of).collect();
    let mut words: HashMap<String, HashSet<&str>> = HashMap::new();
    for (file, word) in s.inner().filter_map(word_of) {
      words.entry(file.into()).or_default().insert(word);
    }
    let mut swapped = HashMap::new();
    for rel in &s.files {
      let k = key(rel);
      let drops = words_file(&k).and_then(|f| words.get(f));
      let misc = !runes.is_empty() && matches!(k.as_str(), "global/excel/misc.txt" | "global/excel/base/misc.txt");
      if drops.is_none() && !misc {
        continue;
      }
      if drops.is_some() && version.is_none() {
        if must {
          return err(format!("{} 스킨에서 문구를 빼려면 게임 원본이 필요합니다. 잠시 후 다시 눌러 주세요", s.name));
        }
        continue;
      }
      let from = s.dir.join(rel);
      let meta = fs::metadata(&from).at("스킨 파일 읽기", &from)?;
      let time = meta.modified().at("스킨 파일 읽기", &from)?;
      let mut hash = Fnv::new();
      hash.add_part(&s.name);
      hash.add_part(&k);
      hash.add(&meta.len().to_le_bytes());
      hash.add(&time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos()).to_le_bytes());
      s.inner().chain(version).for_each(|t| hash.add_part(t));
      let name = format!("{:016x}", hash.0);
      let to = dir.join(&name);
      if !to.is_file() {
        let bytes = fs::read(&from).at("스킨 파일 읽기", &from)?;
        let made = if let Some(drops) = drops {
          let game = pack.get_or_insert_with(original).original(&k);
          match game {
            // 게임에 없거나 읽지 못하는 파일은 문구를 하나씩 보여 주지 않는다. 전에 뺀 문구가 남아 있어도 그대로 쓴다
            Ok(None) => None,
            Ok(game) => modcube_merge::without(game.as_deref(), &bytes, drops).ok(),
            Err(why) if must => return err(format!("{} 스킨에서 문구를 빼지 못했습니다. {why}", s.name)),
            Err(_) => None,
          }
        } else {
          assets::quiet(&bytes, &runes)
        };
        let Some(made) = made else { continue };
        fs::create_dir_all(dir).at("뺀 파일 만들기", dir)?;
        let tmp = dir.join(format!("{name}.tmp"));
        fs::write(&tmp, made).at("뺀 파일 만들기", &tmp)?;
        // 다시 만들어도 같은 모드로 알아보게 스킨 파일의 시각을 따른다
        fs::File::options().write(true).open(&tmp).and_then(|f| f.set_modified(time)).at("뺀 파일 만들기", &tmp)?;
        fs::rename(&tmp, &to).at("뺀 파일 만들기", &to)?;
      }
      used.insert(name);
      swapped.insert(rel.clone(), to);
    }
    s.swapped = swapped;
  }
  // 이제 쓰지 않는 파일. 지우지 못해도 다음에 다시 한다
  for e in fs::read_dir(dir).into_iter().flatten().flatten() {
    if !used.contains(&*e.file_name().to_string_lossy()) {
      let _ = fs::remove_file(e.path());
    }
  }
  Ok(())
}
