use crate::{
  error::{Error, IoContext, Result, err},
  import::{self, Candidate, Found},
  mpq::Skipped,
  name, place, scan, text,
};
use serde::{Deserialize, Serialize};
use std::{
  collections::{BTreeSet, HashMap, HashSet},
  fs, io,
  path::{Path, PathBuf},
};

/// 쓰다 만 새 스킨. 다음에 켤 때 지운다
const NEW: &str = ".new-";
/// 교체 중 잠시 비켜 둔 예전 스킨. 교체가 끊겼으면 다음에 켤 때 되돌린다
const OLD: &str = ".old-";

#[derive(Debug, Clone, Serialize)]
pub struct Overlap {
  pub name: String,
  pub files: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Skin {
  pub name: String,
  pub enabled: bool,
  pub description: String,
  pub has_image: bool,
  pub files: usize,
  /// 켜진 스킨끼리 같은 파일을 가진 경우
  pub overlaps: Vec<Overlap>,
  /// 일부를 빼고 쓰는지
  pub trimmed: bool,
}

/// 모드에 들어갈 스킨 하나
pub struct Source {
  pub name: String,
  pub dir: PathBuf,
  /// `dir` 아래의 게임 파일. `/` 로 이은 상대 경로
  pub files: Vec<String>,
  /// 뺀 부분. 파일은 `part_of` 의 값, 문구와 룬 소리는 `:` 이 든 이름이다
  pub excluded: BTreeSet<String>,
  /// 문구나 룬 소리 일부를 빼서 스킨의 파일 대신 쓸 파일. `files` 의 값으로 찾는다
  pub swapped: HashMap<String, PathBuf>,
}

impl Source {
  pub fn path(&self, rel: &str) -> PathBuf {
    self.swapped.get(rel).cloned().unwrap_or_else(|| self.dir.join(rel))
  }

  /// 파일 안의 일부만 뺀 것들
  pub fn inner(&self) -> impl Iterator<Item = &str> {
    self.excluded.iter().filter(|p| is_inner(p)).map(String::as_str)
  }

  fn drop_excluded(&mut self) {
    self.files.retain(|f| !self.excluded.contains(&part_of(f)));
  }
}

/// 파일 이름에는 `:` 을 쓸 수 없어 겹치지 않는다
fn is_inner(part: &str) -> bool {
  part.contains(':')
}

/// 뺄 때 이 파일이 속한 단위. 저해상도 그림은 고해상도 그림과, 멀리서 볼 때의 모델(`_lod1` 부터)은 가까이서 볼 때의 모델(`_lod0`)과 함께 다룬다
pub fn part_of(rel: &str) -> String {
  let k = name::key(rel);
  if let Some(n) = k.strip_suffix(".lowend.sprite") {
    return format!("{n}.sprite");
  }
  match k.strip_suffix(".model").and_then(|n| n.rsplit_once("_lod")) {
    Some((n, level)) if !level.is_empty() && level.bytes().all(|b| b.is_ascii_digit()) => format!("{n}_lod0.model"),
    _ => k,
  }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
  pub id: u32,
  /// 받은 파일·폴더의 이름
  pub source: String,
  pub candidates: Vec<Candidate>,
  /// mpq 에서 꺼내지 못해 빠지는 파일
  pub skipped: Vec<Skipped>,
  /// 폴더 구조가 있는 스킨에 섞여 있어 넣지 않는 파일 수
  pub stray: usize,
  /// 폴더 없이 파일만 들었는데 게임 파일 이름을 아직 모른다. 게임 원본을 준비한 뒤 다시 살펴봐야 한다
  pub needs_game: bool,
}

/// 후보 중 무엇을 어떤 이름으로 넣을지
#[derive(Debug, Clone, Deserialize)]
pub struct Choice {
  pub index: usize,
  pub name: String,
  /// 같은 이름이 있으면 바꿔 넣는다. 순서와 켜짐은 그대로 둔다
  pub replace: bool,
  /// 폴더 구조가 없는 스킨에서 `Candidate::loose` 의 파일마다 넣을 폴더. `None` 은 빼는 파일
  #[serde(default)]
  pub places: Vec<Option<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Item {
  name: String,
  enabled: bool,
  /// 이 스킨에서 뺀 부분. 스킨을 새 버전으로 바꿔도 남는다
  #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
  excluded: BTreeSet<String>,
}

impl Item {
  fn new(name: String) -> Self {
    Item { name, enabled: true, excluded: BTreeSet::new() }
  }
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
  version: u32,
  skins: Vec<Item>,
}

struct Pending {
  found: Vec<Found>,
  staging: PathBuf,
}

type Discard = Box<dyn Fn(&Path) -> Result<()> + Send>;

pub struct Library {
  root: PathBuf,
  items: Vec<Item>,
  pending: HashMap<u32, Pending>,
  next_id: u32,
  discard: Discard,
}

/// 휴지통으로 보낸다
fn to_trash(path: &Path) -> Result<()> {
  #[allow(unused_mut)]
  let mut ctx = trash::TrashContext::default();
  #[cfg(target_os = "macos")]
  {
    use trash::macos::{DeleteMethod, TrashContextExtMacos};
    // 기본값(Finder)은 자동화 권한을 묻는다
    ctx.set_delete_method(DeleteMethod::NsFileManager);
  }
  ctx.delete(path).map_err(|e| Error(format!("휴지통으로 보내지 못했습니다: {e}")))
}

fn remove_dir(path: &Path) -> Result<()> {
  match fs::remove_dir_all(path) {
    Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e).at("임시 폴더 지우기", path),
    _ => Ok(()),
  }
}

impl Library {
  pub fn open(root: &Path) -> Result<Self> {
    Self::open_with(root, Box::new(to_trash))
  }

  /// 지울 때 할 일을 바꿔 연다 (시험에서 실제 휴지통을 쓰지 않게)
  pub fn open_with(root: &Path, discard: Discard) -> Result<Self> {
    let mut lib = Library { root: root.to_path_buf(), items: Vec::new(), pending: HashMap::new(), next_id: 1, discard };
    fs::create_dir_all(lib.skins()).at("보관함 만들기", &lib.skins())?;
    lib.recover()?;
    lib.items = lib.read_saved()?;
    lib.refresh()?;
    Ok(lib)
  }

  fn skins(&self) -> PathBuf {
    self.root.join("skins")
  }

  fn staging(&self) -> PathBuf {
    self.root.join("importing")
  }

  /// 지난번에 끝내지 못한 작업을 정리한다
  fn recover(&self) -> Result<()> {
    remove_dir(&self.staging())?;
    let dir = self.skins();
    for e in fs::read_dir(&dir).at("보관함 읽기", &dir)?.flatten() {
      let file = e.file_name().to_string_lossy().into_owned();
      if file.starts_with(NEW) {
        remove_dir(&e.path())?;
      } else if let Some(name) = file.strip_prefix(OLD) {
        let home = dir.join(name);
        if home.exists() {
          (self.discard)(&e.path())?;
        } else {
          fs::rename(e.path(), &home).at("교체하던 스킨 되돌리기", &home)?;
        }
      }
    }
    Ok(())
  }

  fn saved_path(&self) -> PathBuf {
    self.root.join("library.json")
  }

  fn read_saved(&self) -> Result<Vec<Item>> {
    let path = self.saved_path();
    let bytes = match fs::read(&path) {
      Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
      r => r.at("순서 읽기", &path)?,
    };
    match serde_json::from_slice::<Saved>(&bytes) {
      Ok(s) => Ok(s.skins),
      Err(_) => {
        // 깨진 설정은 남겨 두고 스킨 폴더만으로 다시 만든다
        let bad = self.root.join("library.broken.json");
        fs::rename(&path, &bad).at("깨진 순서 파일 옮기기", &bad)?;
        Ok(Vec::new())
      }
    }
  }

  fn save(&self) -> Result<()> {
    let (path, tmp) = (self.saved_path(), self.root.join("library.json.tmp"));
    let json = serde_json::to_vec_pretty(&Saved { version: 1, skins: self.items.clone() }).map_err(|e| Error(e.to_string()))?;
    fs::write(&tmp, json).at("순서 저장", &tmp)?;
    fs::rename(&tmp, &path).at("순서 저장", &path)
  }

  /// 바꾼 뒤 저장까지 된 경우에만 남긴다
  fn update(&mut self, change: impl FnOnce(&mut Vec<Item>)) -> Result<()> {
    let before = self.items.clone();
    change(&mut self.items);
    self.save().inspect_err(|_| self.items = before)
  }

  /// 폴더에 맞춰 목록을 고친다. 탐색기에서 직접 넣은 스킨은 켜서 맨 아래로, 없어진 스킨은 뺀다
  pub fn refresh(&mut self) -> Result<()> {
    let dirs: Vec<String> = scan::entries(&self.skins())?.into_iter().filter(|e| e.is_dir).map(|e| name::nfc(&e.name)).collect();
    let on_disk: HashSet<String> = dirs.iter().map(|d| name::key(d)).collect();
    let mut seen = HashSet::new();
    let mut next: Vec<Item> = Vec::new();
    for i in &self.items {
      let k = name::key(&i.name);
      if on_disk.contains(&k) && seen.insert(k) {
        next.push(i.clone());
      }
    }
    for d in dirs {
      if seen.insert(name::key(&d)) {
        next.push(Item::new(d));
      }
    }
    self.update(|items| *items = next)
  }

  fn index(&self, skin: &str) -> Result<usize> {
    let k = name::key(skin);
    self.items.iter().position(|i| name::key(&i.name) == k).ok_or_else(|| Error(format!("{skin} 스킨을 찾을 수 없습니다. 새로고침을 눌러 주세요")))
  }

  fn indexes(&self, skins: &[impl AsRef<str>]) -> Result<HashSet<usize>> {
    skins.iter().map(|s| self.index(s.as_ref())).collect()
  }

  /// 목록에 있는 스킨의 폴더. 화면에서 받은 이름을 그대로 경로로 쓰지 않는다
  pub fn folder(&self, skin: &str) -> Result<PathBuf> {
    let dir = self.skins().join(&self.items[self.index(skin)?].name);
    if dir.is_dir() { Ok(dir) } else { err(format!("{skin} 폴더가 없어졌습니다. 새로고침을 눌러 주세요")) }
  }

  pub fn list(&self) -> Result<Vec<Skin>> {
    let mut out = Vec::new();
    let mut sets: Vec<HashSet<String>> = Vec::new();
    for i in &self.items {
      let dir = self.skins().join(&i.name);
      let Source { mut files, excluded, .. } = self.source(i)?;
      let all = files.len();
      files.retain(|f| !excluded.contains(&part_of(f)));
      out.push(Skin {
        name: i.name.clone(),
        enabled: i.enabled,
        description: scan::readme_in(&dir).map(|p| scan::first_line(&p)).unwrap_or_default(),
        has_image: scan::image_in(&dir).is_some(),
        files: files.len(),
        overlaps: Vec::new(),
        trimmed: files.len() < all || excluded.iter().any(|p| is_inner(p)),
      });
      sets.push(files.iter().map(|f| name::key(f)).collect());
    }
    for a in 0..out.len() {
      for b in 0..out.len() {
        if a != b && out[a].enabled && out[b].enabled {
          let files = sets[a].intersection(&sets[b]).count();
          if files > 0 {
            let name = out[b].name.clone();
            out[a].overlaps.push(Overlap { name, files });
          }
        }
      }
    }
    Ok(out)
  }

  /// 켜진 스킨을 목록 순서대로
  pub fn sources(&self) -> Result<Vec<Source>> {
    let on = self.items.iter().filter(|i| i.enabled);
    on.map(|i| {
      let mut s = self.source(i)?;
      s.drop_excluded();
      Ok(s)
    })
    .collect()
  }

  fn source(&self, i: &Item) -> Result<Source> {
    let dir = self.skins().join(&i.name);
    Ok(Source { name: i.name.clone(), files: scan::game_files(&dir)?, dir, excluded: i.excluded.clone(), swapped: HashMap::new() })
  }

  /// 스킨 하나를 뺀 파일까지 모두
  pub fn whole(&self, skin: &str) -> Result<Source> {
    self.source(&self.items[self.index(skin)?])
  }

  /// 스킨의 일부를 빼거나(`out`) 다시 넣는다. 스킨 파일은 그대로 둔다
  pub fn exclude(&mut self, skin: &str, parts: Vec<String>, out: bool) -> Result<()> {
    let i = self.index(skin)?;
    self.update(|items| {
      let all = &mut items[i].excluded;
      if out {
        all.extend(parts);
      } else {
        all.retain(|p| !parts.contains(p));
      }
    })
  }

  /// 하나라도 없으면 아무것도 바꾸지 않는다
  pub fn set_enabled(&mut self, skins: &[impl AsRef<str>], enabled: bool) -> Result<()> {
    let picked = self.indexes(skins)?;
    self.update(|items| picked.iter().for_each(|&i| items[i].enabled = enabled))
  }

  /// 목록 순서를 지키며 한데 모아 옮긴다. `to` 는 나머지 중 몇 개가 그 위에 오는지 (0 이 맨 위)
  pub fn move_to(&mut self, skins: &[impl AsRef<str>], to: usize) -> Result<()> {
    let picked = self.indexes(skins)?;
    self.update(|items| {
      let (moving, mut rest): (Vec<_>, Vec<_>) = items.drain(..).enumerate().partition(|(i, _)| picked.contains(i));
      let to = to.min(rest.len());
      rest.splice(to..to, moving);
      items.extend(rest.into_iter().map(|(_, it)| it));
    })
  }

  pub fn rename(&mut self, skin: &str, new_name: &str) -> Result<()> {
    let i = self.index(skin)?;
    let new = name::validate(new_name)?;
    if new == self.items[i].name {
      return Ok(());
    }
    if self.items.iter().enumerate().any(|(j, o)| j != i && name::key(&o.name) == name::key(&new)) {
      return err(format!("{new} 스킨이 이미 있습니다"));
    }
    let (from, to) = (self.folder(skin)?, self.skins().join(&new));
    fs::rename(&from, &to).at("이름 바꾸기", &from)?;
    self.update(|items| items[i].name = new).inspect_err(|_| drop(fs::rename(&to, &from)))
  }

  /// readme.txt 의 첫 줄만 바꾸고 나머지는 남긴다
  pub fn describe(&mut self, skin: &str, description: &str) -> Result<()> {
    let dir = self.folder(skin)?;
    let line = description.split_whitespace().collect::<Vec<_>>().join(" ");
    let path = scan::readme_in(&dir).unwrap_or_else(|| dir.join("readme.txt"));
    let old = match fs::read(&path) {
      Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
      r => text::decode(&r.at("설명 읽기", &path)?),
    };
    let rest = old.find('\n').map(|i| if old[..i].ends_with('\r') { &old[i - 1..] } else { &old[i..] }).unwrap_or("");
    let tmp = dir.join(".readme.tmp");
    fs::write(&tmp, format!("{line}{rest}")).at("설명 저장", &path)?;
    fs::rename(&tmp, &path).at("설명 저장", &path)
  }

  pub fn picture(&self, skin: &str) -> Result<Vec<u8>> {
    let Some(path) = scan::image_in(&self.folder(skin)?) else { return err("예시 그림이 없습니다") };
    fs::read(&path).at("그림 읽기", &path)
  }

  pub fn set_picture(&mut self, skin: &str, source: &Path) -> Result<()> {
    let dir = self.folder(skin)?;
    if !scan::is_image(source) {
      return err("png, jpg, gif, webp, bmp 그림만 넣을 수 있습니다");
    }
    let ext = source.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    // 먼저 읽어 둔다. 고른 그림이 지금 예시 그림일 수도 있다
    let bytes = fs::read(source).at("그림 읽기", source)?;
    let (tmp, new) = (dir.join(".image.tmp"), dir.join(format!("image.{ext}")));
    fs::write(&tmp, bytes).at("그림 저장", &new)?;
    while let Some(old) = scan::image_in(&dir) {
      fs::remove_file(&old).at("예전 그림 지우기", &old)?;
    }
    fs::rename(&tmp, &new).at("그림 저장", &new)
  }

  /// 하나라도 없으면 아무것도 지우지 않는다. 지우다가 실패하면 거기서 멈추고, 이미 지운 스킨은 목록에서도 빠져 있다
  pub fn delete(&mut self, skins: &[impl AsRef<str>]) -> Result<()> {
    let folders = skins.iter().map(|s| self.folder(s.as_ref())).collect::<Result<Vec<_>>>()?;
    for (skin, folder) in skins.iter().zip(folders) {
      let i = self.index(skin.as_ref())?;
      (self.discard)(&folder)?;
      self.update(|items| drop(items.remove(i)))?;
    }
    Ok(())
  }

  /// 받은 것 안에서 스킨을 찾는다. 넣거나(`import`) 그만둘(`cancel`) 때까지 후보를 기억한다
  /// `known` 은 게임 파일 이름들. mpq 에 이름이 적혀 있지 않거나 폴더 없이 파일만 들었을 때만 부른다
  pub fn inspect(&mut self, path: &Path, known: &dyn Fn() -> Vec<String>) -> Result<Inspection> {
    let real = path.canonicalize().at("파일 열기", path)?;
    let home = self.root.canonicalize().at("보관함 읽기", &self.root)?;
    if real.starts_with(&home) || home.starts_with(&real) {
      return err("모드큐브가 스킨을 보관하는 폴더는 넣을 수 없습니다");
    }
    let id = self.next_id;
    self.next_id += 1;
    let staging = self.staging().join(id.to_string());
    fs::create_dir_all(&staging).at("임시 폴더 만들기", &staging)?;
    let mut opened = match import::open(path, &staging, known) {
      Ok(s) => s,
      Err(e) => {
        remove_dir(&staging)?;
        return Err(e);
      }
    };
    for f in &mut opened.found {
      f.candidate.exists = self.index(&f.candidate.name).is_ok();
    }
    let out = Inspection {
      id,
      source: name::nfc(&path.file_name().unwrap_or_default().to_string_lossy()),
      candidates: opened.found.iter().map(|f| f.candidate.clone()).collect(),
      skipped: opened.skipped,
      stray: opened.stray,
      needs_game: opened.needs_names,
    };
    if opened.needs_names {
      remove_dir(&staging)?;
      return Ok(out);
    }
    self.pending.insert(id, Pending { found: opened.found, staging });
    Ok(out)
  }

  pub fn cancel(&mut self, id: u32) -> Result<()> {
    match self.pending.remove(&id) {
      Some(p) => remove_dir(&p.staging),
      None => Ok(()),
    }
  }

  /// 고른 후보를 보관함에 넣고 들어간 이름을 돌려준다. 이름이 잘못됐으면 하나도 넣지 않는다
  pub fn import(&mut self, id: u32, choices: &[Choice]) -> Result<Vec<String>> {
    let Some(p) = self.pending.get(&id) else { return err("이미 추가했거나 취소한 스킨입니다. 다시 넣어 주세요") };
    let mut plan = Vec::new();
    let mut used = HashSet::new();
    for c in choices {
      let Some(f) = p.found.get(c.index) else { return err("고른 스킨을 찾을 수 없습니다. 다시 넣어 주세요") };
      let new = name::validate(&c.name)?;
      if !used.insert(name::key(&new)) {
        return err(format!("{new} 이름이 겹칩니다. 서로 다른 이름을 써 주세요"));
      }
      let old = self.index(&new).ok();
      if old.is_some() && !c.replace {
        return err(format!("{new} 스킨이 이미 있습니다. 다른 이름을 쓰거나 기존 스킨을 바꾸도록 체크해 주세요"));
      }
      plan.push((f, new, old, files_to_copy(f, &c.places)?));
    }
    if plan.is_empty() {
      return err("추가할 스킨을 선택해 주세요");
    }

    // 전부 복사해 둔 다음에야 보관함을 바꾼다
    let mut ready = Vec::new();
    for (n, (f, _, old, files)) in plan.iter().enumerate() {
      let tmp = self.skins().join(format!("{NEW}{id}-{n}"));
      let keep = old.map(|i| self.skins().join(&self.items[i].name));
      if let Err(e) = copy_skin(f, files, keep.as_deref(), &tmp) {
        for t in ready.iter().chain([&tmp]) {
          remove_dir(t)?;
        }
        return Err(e);
      }
      ready.push(tmp);
    }

    let plan: Vec<_> = plan.into_iter().map(|(_, new, old, _)| (new, old)).collect();
    let mut done = Vec::new();
    for ((new, old), tmp) in plan.into_iter().zip(ready) {
      match old {
        Some(i) => {
          let name = self.items[i].name.clone();
          let (home, aside) = (self.skins().join(&name), self.skins().join(format!("{OLD}{name}")));
          fs::rename(&home, &aside).at("예전 스킨 옮기기", &home)?;
          if let Err(e) = fs::rename(&tmp, &home).at("스킨 넣기", &home) {
            fs::rename(&aside, &home).at("예전 스킨 되돌리기", &home)?;
            return Err(e);
          }
          (self.discard)(&aside)?;
          done.push(name);
        }
        None => {
          let home = self.skins().join(&new);
          fs::rename(&tmp, &home).at("스킨 넣기", &home)?;
          let item = Item::new(new.clone());
          self.update(|items| items.push(item))?;
          done.push(new);
        }
      }
    }
    self.cancel(id)?;
    Ok(done)
  }
}

/// 복사할 파일과 스킨 안에서의 경로
fn files_to_copy(f: &Found, places: &[Option<String>]) -> Result<Vec<(PathBuf, String)>> {
  if !f.loose.is_empty() {
    let targets = place::targets(&f.candidate.loose, places)?;
    return Ok(targets.into_iter().map(|(i, to)| (f.loose[i].clone(), to)).collect());
  }
  let mut out = Vec::new();
  for d in scan::game_dirs(&f.root)? {
    let base = d.name.to_lowercase();
    out.extend(scan::files_under(&d.path)?.into_iter().map(|rel| (d.path.join(&rel), format!("{base}/{rel}"))));
  }
  Ok(out)
}

/// 게임 파일과 설명·예시 그림만 복사한다. 새 것에 설명이나 그림이 없으면 교체되는 스킨의 것을 물려받는다
fn copy_skin(f: &Found, files: &[(PathBuf, String)], replaced: Option<&Path>, dest: &Path) -> Result<()> {
  fs::create_dir_all(dest).at("폴더 만들기", dest)?;
  for (from, to) in files {
    let to = dest.join(to);
    if let Some(p) = to.parent() {
      fs::create_dir_all(p).at("폴더 만들기", p)?;
    }
    fs::copy(from, &to).at("스킨 복사", from)?;
  }
  let extra = |mine: &Option<PathBuf>, find: fn(&Path) -> Option<PathBuf>| mine.clone().or_else(|| replaced.and_then(find));
  if let Some(p) = extra(&f.readme, scan::readme_in) {
    fs::copy(&p, dest.join("readme.txt")).at("설명 복사", &p)?;
  }
  if let Some(p) = extra(&f.image, scan::image_in) {
    let ext = p.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    fs::copy(&p, dest.join(format!("image.{ext}"))).at("예시 그림 복사", &p)?;
  }
  Ok(())
}
