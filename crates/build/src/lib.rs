//! 모드 만들기.
//!
//! 켠 스킨을 목록 순서대로 겹쳐 `<게임>/mods/<이름>/<이름>.mpq/` 를 만든다.
//! 여러 스킨에 있는 문자열 파일은 게임 원본과 비교해 합치고, 그 밖의 같은 파일은 아래쪽 스킨의 것을 쓴다.
//! 작업용 폴더 `mods/.modcube/` 안에 다 만든 뒤 이름만 바꿔 넣으므로, 실패하거나 취소해도 쓰던 모드는 그대로다.

mod merging;
mod plan;

pub use modcube_game::Game;

use merging::{Merger, Outcome};
use modcube_game::Originals;
use modcube_skins::{Error, IoContext, Library, Result, err};
use plan::{From, Item, Plan};
use serde::{Deserialize, Serialize};
use std::{
  collections::{BTreeMap, HashSet},
  fs, io,
  path::{Path, PathBuf},
  sync::{
    Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc,
  },
  thread,
  time::{Duration, Instant},
};

/// 모드큐브가 만든 모드라는 표시. 게임이 읽는 `<이름>.mpq` 폴더 밖에 둔다
const MARKER: &str = "modcube.json";
/// 클래식 디아블로 2 의 모드 이름 제한. D2R 도 같은지 몰라 안전하게 맞춘다
const MAX_NAME: usize = 23;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
  game: Option<PathBuf>,
  name: String,
  /// 마지막으로 만든 모드 이름. 바뀌면 실행 옵션을 다시 넣어야 한다
  built: Option<String>,
}

impl Default for Settings {
  fn default() -> Self {
    Settings { game: None, name: "modcube".into(), built: None }
  }
}

#[derive(Serialize, Deserialize)]
struct Marker {
  app: String,
  fingerprint: String,
  skins: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
  /// 이 이름의 모드가 없다
  None,
  /// 지금 고른 스킨 그대로 들어 있다
  Current,
  /// 만든 뒤 스킨이 바뀌었다
  Stale,
  /// 다른 곳에서 만든 모드가 같은 이름을 쓰고 있다
  Foreign,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
  pub game: Option<Game>,
  pub name: String,
  pub state: State,
  pub can_restore: bool,
  /// 게임 수치 표가 들어 있어 캐릭터에 영향을 줄 수 있는 켜진 스킨
  pub risky: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Built {
  pub skins: usize,
  pub files: usize,
  /// 여러 스킨에 있어 아래쪽 스킨의 것을 쓴 파일. 합치지 못한 파일도 들어 있다
  pub overlapped: usize,
  /// 여러 스킨이 바꾼 곳을 합친 파일
  pub merged: usize,
  /// 여러 스킨이 같은 곳을 다르게 바꿔 아래쪽 스킨의 것을 쓴 곳
  pub conflicts: usize,
  /// 합치지 못한 파일. 이유가 같은 것끼리 모은다
  pub unmerged: Vec<Unmerged>,
  pub millis: u64,
  /// 처음 만들었거나 이름이 바뀌어 실행 옵션을 넣어야 한다
  pub new_name: bool,
  /// 다른 곳에서 만든 모드를 옮겨 둔 폴더 이름
  pub kept_as: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Unmerged {
  pub reason: String,
  /// `data` 아래의 상대 경로
  pub files: Vec<String>,
}

pub struct Builder {
  file: PathBuf,
  originals: Originals,
  settings: Settings,
}

/// 한 이름의 모드가 쓰는 폴더들. 모두 `mods` 안이라 이름 바꾸기만으로 옮겨진다
struct Places {
  mods: PathBuf,
  /// 게임이 읽는 자리
  home: PathBuf,
  /// 만드는 중인 모드
  new: PathBuf,
  /// 바꿔 넣는 동안 잠시 비켜 둔 모드
  aside: PathBuf,
  /// 직전에 쓰던 모드
  previous: PathBuf,
}

impl Places {
  fn new(game: &Path, name: &str) -> Self {
    let mods = game.join("mods");
    let work = mods.join(".modcube");
    let at = |kind: &str| work.join(kind).join(name);
    Places { home: mods.join(name), new: at("new"), aside: at("aside"), previous: at("previous"), mods }
  }

  /// 바꿔 넣다가 끊겼으면 마저 정리한다
  fn recover(&self) -> Result<()> {
    if !self.aside.exists() {
      return Ok(());
    }
    if self.home.exists() { self.keep_aside() } else { rename(&self.aside, &self.home) }
  }

  /// 비켜 둔 모드를 '이전 모드' 로 삼는다
  fn keep_aside(&self) -> Result<()> {
    remove_dir(&self.previous)?;
    rename(&self.aside, &self.previous)
  }

  /// `from` 을 제자리에 넣는다. 쓰던 모드는 `aside` 에 남는다. 실패하면 되돌린다
  fn swap_in(&self, from: &Path) -> Result<()> {
    let had = self.home.exists();
    if had {
      rename(&self.home, &self.aside)?;
    }
    rename(from, &self.home).inspect_err(|_| {
      if had {
        let _ = rename(&self.aside, &self.home);
      }
    })
  }
}

fn create_dir(path: &Path) -> Result<()> {
  match fs::create_dir_all(path) {
    Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
      err("게임 폴더에 파일을 쓸 권한이 없습니다. 모드큐브를 닫고, 마우스 오른쪽 버튼을 눌러 '관리자 권한으로 실행' 해 주세요")
    }
    r => r.at("모드 폴더 만들기", path),
  }
}

fn remove_dir(path: &Path) -> Result<()> {
  match fs::remove_dir_all(path) {
    Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e).at("예전 모드 지우기", path),
    _ => Ok(()),
  }
}

fn rename(from: &Path, to: &Path) -> Result<()> {
  if let Some(p) = to.parent() {
    create_dir(p)?;
  }
  match fs::rename(from, to) {
    Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
      err(format!("모드 폴더를 바꾸지 못했습니다. 게임이나 탐색기에서 이 폴더를 열어 두었다면 닫고 다시 해 주세요 ({})", from.display()))
    }
    r => r.at("모드 폴더 바꾸기", from),
  }
}

fn marker(home: &Path) -> Option<Marker> {
  let m: Marker = serde_json::from_slice(&fs::read(home.join(MARKER)).ok()?).ok()?;
  (m.app == "modcube").then_some(m)
}

/// 실행 옵션에 그대로 들어가므로 안전한 글자만 받는다
fn validate(raw: &str) -> Result<String> {
  let name = raw.trim();
  if name.is_empty() {
    return err("모드 이름을 입력해 주세요");
  }
  if name.len() > MAX_NAME && name.is_ascii() {
    return err(format!("모드 이름은 {MAX_NAME}자까지 쓸 수 있습니다"));
  }
  if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
    return err("모드 이름에는 영문, 숫자, -, _ 만 쓸 수 있습니다");
  }
  if !name.starts_with(|c: char| c.is_ascii_alphanumeric()) {
    return err("모드 이름은 영문이나 숫자로 시작해 주세요");
  }
  let up = name.to_ascii_uppercase();
  let device = matches!(up.as_str(), "CON" | "PRN" | "AUX" | "NUL")
    || (up.len() == 4 && (up.starts_with("COM") || up.starts_with("LPT")) && matches!(up.as_bytes()[3], b'1'..=b'9'));
  if device {
    return err(format!("Windows 에서 쓸 수 없는 이름입니다: {name}"));
  }
  Ok(name.into())
}

impl Builder {
  /// `root` 는 설정을 둘 폴더. 게임 폴더를 아직 모르면 찾아본다
  pub fn open(root: &Path) -> Self {
    let file = root.join("settings.json");
    let mut settings: Settings = fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if validate(&settings.name).is_err() {
      settings.name = Settings::default().name;
    }
    if settings.game.is_none() {
      settings.game = modcube_game::find();
    }
    Builder { file, originals: Originals::new(root), settings }
  }

  fn update(&mut self, change: impl FnOnce(&mut Settings)) -> Result<()> {
    let mut next = self.settings.clone();
    change(&mut next);
    let tmp = self.file.with_extension("json.tmp");
    let json = serde_json::to_vec_pretty(&next).map_err(|e| Error(e.to_string()))?;
    fs::write(&tmp, json).at("설정 저장", &tmp)?;
    fs::rename(&tmp, &self.file).at("설정 저장", &self.file)?;
    self.settings = next;
    Ok(())
  }

  pub fn set_game(&mut self, dir: &Path) -> Result<()> {
    let game = Game::open(dir)?;
    self.update(|s| s.game = Some(game.path))
  }

  pub fn set_name(&mut self, name: &str) -> Result<()> {
    let name = validate(name)?;
    self.update(|s| s.name = name)
  }

  pub fn game(&self) -> Result<Game> {
    match &self.settings.game {
      Some(dir) => Game::open(dir),
      None => err("디아블로 2 레저렉션이 설치된 폴더를 먼저 골라 주세요"),
    }
  }

  pub fn status(&self, lib: &Library) -> Result<Status> {
    let game = self.game().ok();
    let plan = Plan::new(&lib.sources()?, game.as_ref().and_then(|g| self.original(g)))?;
    let (mut state, mut can_restore) = (State::None, false);
    if let Some(g) = &game {
      let p = Places::new(&g.path, &self.settings.name);
      state = match marker(&p.home) {
        Some(m) if m.fingerprint == plan.fingerprint => State::Current,
        Some(_) => State::Stale,
        None if p.home.exists() => State::Foreign,
        None => State::None,
      };
      can_restore = state != State::Foreign && marker(&p.previous).is_some();
    }
    Ok(Status { game, name: self.settings.name.clone(), state, can_restore, risky: plan.risky })
  }

  /// 비교할 원본이 준비되어 있으면 그 버전
  fn original<'a>(&self, game: &'a Game) -> Option<&'a str> {
    game.version.as_deref().filter(|v| self.originals.has(v))
  }

  /// `progress` 는 (끝낸 파일, 전체 파일). `replace_foreign` 은 다른 곳에서 만든 같은 이름의 모드를 옮겨 두고 만들지
  pub fn build(&mut self, lib: &Library, replace_foreign: bool, cancel: &AtomicBool, progress: &mut dyn FnMut(usize, usize)) -> Result<Built> {
    let started = Instant::now();
    let game = self.game()?;
    let sources = lib.sources()?;
    if sources.is_empty() {
      return err("켜져 있는 스킨이 없습니다. 모드에 넣을 스킨을 켜 주세요");
    }
    let original = self.original(&game);
    let mut plan = Plan::new(&sources, original)?;
    let mut merger = Merger::default();
    if plan.merges() {
      merger = Merger::new(original.and_then(|v| self.originals.open(v).ok()));
      if original.is_some() && !merger.ready() {
        // 원본이 깨져 있으면 없는 것과 같다. 원본을 다시 준비한 뒤에는 모드를 다시 만들어야 한다고 알린다
        plan = Plan::new(&sources, None)?;
      }
    }
    if plan.files.is_empty() {
      return err("켜 둔 스킨에 게임 파일이 하나도 없습니다");
    }
    if game.running() {
      return err("게임이 켜져 있습니다. 게임을 끄고 다시 눌러 주세요");
    }
    let name = self.settings.name.clone();
    let p = Places::new(&game.path, &name);
    p.recover()?;
    let foreign = p.home.exists() && marker(&p.home).is_none();
    if foreign && !replace_foreign {
      return err(format!("{name} 이라는 다른 모드가 이미 있습니다. 모드 이름을 바꿔 주세요"));
    }

    remove_dir(&p.new)?;
    let made = write_mod(&p.new, &name, &plan, &sources.iter().map(|s| s.name.clone()).collect::<Vec<_>>(), &merger, cancel, progress);
    let merging = match made {
      Ok(m) => m,
      Err(e) => {
        let _ = remove_dir(&p.new);
        return Err(e);
      }
    };
    let mut kept_as = None;
    if foreign {
      // 남이 만든 모드는 '이전 모드' 처럼 다음번에 지워지면 안 되므로 따로 옮겨 둔다
      let spare = (1..).map(|n| format!("{name}-backup{n}")).find(|n| !p.mods.join(n).exists()).unwrap_or_default();
      rename(&p.home, &p.mods.join(&spare))?;
      if let Err(e) = p.swap_in(&p.new) {
        let _ = rename(&p.mods.join(&spare), &p.home);
        return Err(e);
      }
      kept_as = Some(spare);
    } else {
      p.swap_in(&p.new)?;
      if p.aside.exists() {
        // 새 모드는 이미 들어갔다. 정리를 못 해도 다음번에 recover 가 마저 한다
        let _ = p.keep_aside();
      }
    }
    let new_name = self.settings.built.as_ref() != Some(&name);
    if new_name {
      self.update(|s| s.built = Some(name))?;
    }
    Ok(Built {
      skins: sources.len(),
      files: plan.files.len(),
      overlapped: plan.overlapped + merging.unmerged.iter().map(|u| u.files.len()).sum::<usize>(),
      merged: merging.merged,
      conflicts: merging.conflicts,
      unmerged: merging.unmerged,
      millis: started.elapsed().as_millis() as u64,
      new_name,
      kept_as,
    })
  }

  /// 쓰던 모드와 이전 모드를 맞바꾼다. 한 번 더 하면 원래대로 돌아온다
  pub fn restore(&mut self) -> Result<()> {
    let game = self.game()?;
    if game.running() {
      return err("게임이 켜져 있습니다. 게임을 끄고 다시 눌러 주세요");
    }
    let p = Places::new(&game.path, &self.settings.name);
    p.recover()?;
    if marker(&p.previous).is_none() {
      return err("되돌릴 이전 모드가 없습니다");
    }
    if p.home.exists() && marker(&p.home).is_none() {
      return err("모드큐브로 만든 모드가 아니라서 되돌릴 수 없습니다");
    }
    p.swap_in(&p.previous)?;
    if p.aside.exists() { p.keep_aside() } else { Ok(()) }
  }
}

/// 합친 파일들의 결과를 모은 것
#[derive(Default)]
struct Merging {
  merged: usize,
  conflicts: usize,
  unmerged: Vec<Unmerged>,
}

fn write_mod(
  dest: &Path,
  name: &str,
  plan: &Plan,
  skins: &[String],
  merger: &Merger,
  cancel: &AtomicBool,
  progress: &mut dyn FnMut(usize, usize),
) -> Result<Merging> {
  let mpq = dest.join(format!("{name}.mpq"));
  let data = mpq.join("data");
  create_dir(&data)?;
  let dirs: HashSet<PathBuf> = plan.files.iter().filter_map(|f| data.join(&f.rel).parent().map(Path::to_path_buf)).collect();
  for d in dirs {
    create_dir(&d)?;
  }
  let merging = write_all(&data, plan, merger, cancel, progress)?;
  let json = |v: serde_json::Value| format!("{v:#}\n");
  // savepath "../" = 모드 없이 하던 캐릭터를 그대로 쓴다
  let info = mpq.join("modinfo.json");
  fs::write(&info, json(serde_json::json!({ "name": name, "savepath": "../" }))).at("모드 정보 쓰기", &info)?;
  let mark = Marker { app: "modcube".into(), fingerprint: plan.fingerprint.clone(), skins: skins.to_vec() };
  let path = dest.join(MARKER);
  fs::write(&path, json(serde_json::to_value(mark).map_err(|e| Error(e.to_string()))?)).at("모드 정보 쓰기", &path)?;
  Ok(merging)
}

/// 파일 하나를 복사하거나 합쳐서 넣는다
fn write_item(f: &Item, to: &Path, merger: &Merger) -> Result<Outcome> {
  let (n, outcome) = match &f.from {
    From::Copy(from) => (fs::copy(from, to).at("스킨 복사", from)?, Outcome::Same),
    From::Merge(parts) => merger.write(&f.rel, parts, to)?,
  };
  if n == f.size { Ok(outcome) } else { err(format!("복사하는 동안 스킨 파일이 바뀌었습니다. 다시 눌러 주세요 ({})", f.rel)) }
}

/// 여러 코어로 나눠 넣는다. 하나라도 실패하면 모두 멈춘다
fn write_all(data: &Path, plan: &Plan, merger: &Merger, cancel: &AtomicBool, progress: &mut dyn FnMut(usize, usize)) -> Result<Merging> {
  let total = plan.files.len();
  let (next, stop, failed) = (AtomicUsize::new(0), AtomicBool::new(false), Mutex::new(None));
  let workers = thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 16).min(total);
  let (mut merging, mut unmerged) = (Merging::default(), BTreeMap::<String, Vec<String>>::new());
  progress(0, total);
  thread::scope(|scope| {
    let (tx, rx) = mpsc::channel();
    for _ in 0..workers {
      let (tx, next, stop, failed) = (tx.clone(), &next, &stop, &failed);
      scope.spawn(move || {
        while !stop.load(Ordering::Relaxed) && !cancel.load(Ordering::Relaxed) {
          let Some(f) = plan.files.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
          match write_item(f, &data.join(&f.rel), merger) {
            Ok(outcome) => drop(tx.send((f, outcome))),
            Err(e) => {
              failed.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(e);
              stop.store(true, Ordering::Relaxed);
              break;
            }
          }
        }
      });
    }
    drop(tx);
    // 화면에는 너무 자주 알리지 않는다
    let mut told = Instant::now();
    for (done, (f, outcome)) in rx.iter().enumerate() {
      match outcome {
        Outcome::Same => {}
        Outcome::Merged(conflicts) => {
          merging.merged += 1;
          merging.conflicts += conflicts;
        }
        Outcome::Whole(reason) => unmerged.entry(reason).or_default().push(f.rel.clone()),
      }
      if told.elapsed() > Duration::from_millis(50) {
        progress(done + 1, total);
        told = Instant::now();
      }
    }
  });
  if let Some(e) = failed.into_inner().unwrap_or_else(|e| e.into_inner()) {
    return Err(e);
  }
  if cancel.load(Ordering::Relaxed) {
    return err("모드 만들기를 취소했습니다. 쓰던 모드는 그대로입니다");
  }
  progress(total, total);
  merging.unmerged = unmerged
    .into_iter()
    .map(|(reason, mut files)| {
      files.sort_unstable();
      Unmerged { reason, files }
    })
    .collect();
  Ok(merging)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn accepts_only_names_safe_in_launch_options() {
    for bad in ["", " ", "a b", "모드", "..", "a/b", "a\\b", "-txt", "_a", "a.b", "nul", "Com1", "abcdefghijklmnopqrstuvwx"] {
      assert!(validate(bad).is_err(), "{bad:?}");
    }
    for ok in ["modcube", "My-Mod_2", "abcdefghijklmnopqrstuvw"] {
      assert_eq!(validate(ok).unwrap(), ok);
    }
  }
}
