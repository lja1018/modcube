//! 모드 만들기.
//!
//! 켠 스킨을 목록 순서대로 겹쳐 `<게임>/mods/<이름>/<이름>.mpq/` 를 만든다.
//! 여러 스킨에 있는 문자열, 화면 배치, `hd` 의 JSON 은 게임 원본과 비교해 합치고, 그림은 어느 스킨의 것을 쓸지 고른다.
//! 룬 드랍 소리와 글꼴은 직접 지정할 수 있고, 스킨의 것과 다르면 어느 것을 쓸지 고른다.
//! 그 밖의 같은 파일은 아래쪽 스킨의 것을 쓴다.
//! 작업용 폴더 `mods/.modcube/` 안에 다 만든 뒤 이름만 바꿔 넣으므로, 실패하거나 취소해도 쓰던 모드는 그대로다.

mod assets;
mod choices;
mod contents;
mod custom;
mod images;
mod merging;
mod plan;
mod sprite;
mod table;
mod trim;

pub use choices::{Saved, SavedPick};
pub use contents::{Contents, Group, Part as SkinPart, PartKind as SkinPartKind, Word};
pub use custom::{Custom, CustomFont, CustomSound, Hangul};
pub use modcube_game::Game;

use assets::Assets;
use choices::{Choices, Used};
use custom::Store;
use merging::{Merger, Outcome};
use modcube_game::Originals;
use modcube_merge::{Cell, Part, PartKind};
use modcube_skins::{Error, IoContext, Library, Result, Source, err, key, part_of};
use plan::{From, Item, Plan};
use serde::{Deserialize, Serialize};
use std::{
  cell::OnceCell,
  collections::{BTreeMap, HashMap, HashSet},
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
  /// 충돌에서 고른 것. 이전 모드로 되돌렸을 때 지금 저장된 것과 다른지 본다
  #[serde(default)]
  choices: Used,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
  /// 이 이름의 모드가 없다
  None,
  /// 지금 고른 스킨 그대로 들어 있다
  Current,
  /// 만든 뒤 스킨이 바뀌었거나, 충돌에서 고른 것이 저장된 것과 다르다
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
  pub custom: Custom,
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
  /// 여러 스킨이 같은 곳을 다르게 바꿔 하나를 골라 넣은 곳
  pub conflicts: usize,
  /// 여러 스킨이 다르게 바꿔 하나를 골라 넣은 그림
  pub images: usize,
  /// 여러 개 중에 하나를 골라 넣은 룬 소리와 글꼴
  pub assets: usize,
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

/// 만들기를 누른 결과
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Made {
  Built(Built),
  /// 충돌이 있어 아무것도 만들지 않았다. 고른 것과 함께 다시 부른다
  Conflicts(Review),
}

#[derive(Debug, Clone, Serialize)]
pub struct Review {
  /// 고르는 사이에 스킨이 바뀌었는지 볼 때 쓴다. `Picks` 에 그대로 돌려준다
  pub fingerprint: String,
  pub files: Vec<Cells>,
  /// 전에 해결한 충돌. `Cells::file` → 몇 번째 충돌인지. 없는 것은 새 충돌이다
  pub saved: HashMap<String, HashMap<usize, Saved>>,
  pub images: Vec<ImageConflict>,
  pub parts: Vec<PartConflict>,
  pub assets: Vec<AssetConflict>,
}

/// 룬 하나의 소리나 게임 글꼴 하나를 바꾸는 것이 여러 개인 곳
#[derive(Debug, Clone, Serialize)]
pub struct AssetConflict {
  /// 이 충돌의 이름. 글꼴이면 게임 글꼴 이름이다
  pub file: String,
  /// 몇 번 룬의 소리인지. 글꼴이면 None
  pub rune: Option<u32>,
  /// 목록 순서대로 스킨들의 것, 직접 지정한 것. 내용이 같으면 하나로 묶는다
  pub options: Vec<AssetOption>,
  /// 고르지 않으면 넣는 것. 직접 지정한 것이고, 없으면 가장 아래쪽 스킨의 것이다
  pub base: String,
  /// 전에 해결한 방법. 새 충돌이면 None
  pub saved: Option<SavedPick>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AssetOption {
  /// 내용으로 만든 값
  pub id: String,
  pub skins: Vec<String>,
  /// 직접 지정한 것인지
  pub custom: bool,
}

/// 화면 배치나 `hd` 의 JSON 에서 여러 스킨이 다르게 바꾼 곳 하나
#[derive(Debug, Clone, Serialize)]
pub struct PartConflict {
  /// `data` 아래의 상대 경로
  pub file: String,
  /// 파일 안에서 몇 번째 충돌인지
  pub at: usize,
  /// 바깥쪽부터 이 항목까지의 이름
  pub item: Vec<String>,
  /// 항목의 어느 값인지. 항목 전체면 None
  pub field: Option<String>,
  pub options: Vec<PartOption>,
  /// 고르지 않으면 넣는 것. 가장 아래쪽 스킨의 것이다
  pub base: String,
  /// 전에 해결한 방법. 새 충돌이면 None
  pub saved: Option<SavedPick>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PartOption {
  /// 내용으로 만든 값
  pub id: String,
  pub kind: PartKind,
  pub skins: Vec<String>,
  /// 보여 줄 JSON
  pub value: Option<String>,
}

/// 여러 스킨이 다르게 바꾼 그림 하나. 고해상도와 저해상도 파일은 하나로 묶는다
#[derive(Debug, Clone, Serialize)]
pub struct ImageConflict {
  /// `data` 아래의 상대 경로
  pub file: String,
  /// 목록 순서대로. 내용이 같은 스킨은 하나로 묶는다
  pub options: Vec<ImageOption>,
  /// 고르지 않으면 넣는 것. 가장 아래쪽 스킨의 것이다
  pub base: String,
  /// 전에 해결한 방법. 새 충돌이면 None
  pub saved: Option<SavedPick>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImageOption {
  /// 내용으로 만든 값
  pub id: String,
  pub skins: Vec<String>,
  pub bytes: u64,
}

/// 파일 하나에서 스킨들이 바꾼 곳
#[derive(Debug, Clone, Serialize)]
pub struct Cells {
  /// `data` 아래의 상대 경로
  pub file: String,
  /// 이 파일이 있는 스킨. 목록 순서대로이고 `Cell::values` 와 순서가 같다
  pub skins: Vec<String>,
  pub cells: Vec<Cell>,
}

/// 충돌에서 고른 것
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Picks {
  pub fingerprint: String,
  /// `Cells::file` → 그 파일에서 고른 값. 고르지 않은 곳은 아래쪽 스킨의 것을 쓴다
  pub files: HashMap<String, HashMap<usize, Pick>>,
  /// `ImageConflict::file` → 고른 그림. 고르지 않은 것은 아래쪽 스킨의 것을 쓴다
  #[serde(default)]
  pub images: HashMap<String, IdPick>,
  /// `PartConflict::file` → `PartConflict::at` → 고른 것
  #[serde(default)]
  pub parts: HashMap<String, HashMap<usize, IdPick>>,
  /// `AssetConflict::file` → 고른 것
  #[serde(default)]
  pub assets: HashMap<String, IdPick>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct IdPick {
  /// `ImageOption::id`, `PartOption::id`, `AssetOption::id`
  pub id: String,
  /// 하나씩 직접 고른 것
  pub hand: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Pick {
  pub text: String,
  /// 하나씩 직접 고르거나 쓴 것
  pub hand: bool,
}

pub struct Builder {
  file: PathBuf,
  originals: Originals,
  settings: Settings,
  choices: Choices,
  custom: Store,
  /// 마지막으로 돌려준 충돌의 그림 파일. (파일, 스킨 이름) 으로 찾는다
  previews: HashMap<(String, String), PathBuf>,
  /// 마지막으로 돌려준 충돌의 소리와 글꼴 파일. (충돌, 고를 것의 id) 로 찾는다
  samples: HashMap<(String, String), PathBuf>,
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
    Builder { file, originals: Originals::new(root), settings, choices: Choices::open(root), custom: Store::open(root), previews: HashMap::new(), samples: HashMap::new() }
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
      None => err("디아블로 2 레저렉션 폴더를 먼저 선택해 주세요"),
    }
  }

  pub fn status(&self, lib: &Library) -> Result<Status> {
    let game = self.game().ok();
    // 원본이 없어 문구를 빼지 못해도 상태는 보여 준다. 만들 때 알린다
    let sources = self.sources(lib, game.as_ref(), false)?;
    let plan = Plan::new(&sources, game.as_ref().and_then(|g| self.original(g)), &self.custom.mark())?;
    let (mut state, mut can_restore) = (State::None, false);
    if let Some(g) = &game {
      let p = Places::new(&g.path, &self.settings.name);
      state = match marker(&p.home) {
        Some(m) if m.fingerprint == plan.fingerprint && self.choices.matches(&m.choices) => State::Current,
        Some(_) => State::Stale,
        None if p.home.exists() => State::Foreign,
        None => State::None,
      };
      can_restore = state != State::Foreign && marker(&p.previous).is_some();
    }
    Ok(Status { game, name: self.settings.name.clone(), state, can_restore, risky: plan.risky, custom: self.custom.custom.clone() })
  }

  /// 비교할 원본이 준비되어 있으면 그 버전
  fn original<'a>(&self, game: &'a Game) -> Option<&'a str> {
    game.version.as_deref().filter(|v| self.originals.has(v))
  }

  /// 충돌이 있는데 `picks` 가 없으면 만들지 않고 충돌 목록을 전에 해결한 방법과 함께 돌려준다. 고른 것은 모드가 만들어졌을 때만 저장한다.
  /// `progress` 는 (끝낸 파일, 전체 파일). `replace_foreign` 은 다른 곳에서 만든 같은 이름의 모드를 옮겨 두고 만들지
  pub fn build(
    &mut self,
    lib: &Library,
    replace_foreign: bool,
    picks: Option<&Picks>,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(usize, usize),
  ) -> Result<Made> {
    let started = Instant::now();
    let game = self.game()?;
    let sources = self.sources(lib, Some(&game), true)?;
    if sources.is_empty() {
      return err("켜져 있는 스킨이 없습니다. 모드에 넣을 스킨을 켜 주세요");
    }
    let (mut plan, merger) = self.plan(&sources, &game)?;
    if plan.files.is_empty() && plan.images.is_empty() {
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

    if picks.is_some_and(|p| p.fingerprint != plan.fingerprint) {
      return err("선택하는 동안 스킨이나 게임이 바뀌었습니다. 모드 만들기를 다시 눌러 주세요");
    }
    let Merging { ready, merged, conflicts, mut parts, unmerged } = merge_all(&plan, &merger, picks, cancel)?;
    let (items, mut images, same) = look_all(&plan, picks, cancel)?;
    // 합칠 파일이 없으면 원본을 열지 않았다. 소리와 글꼴에 필요할 때만 연다
    let opened = OnceCell::new();
    let pack = || if merger.ready() { &merger } else { opened.get_or_init(|| Merger::new(self.original(&game).and_then(|v| self.originals.open(v).ok()))) };
    let Assets { items: sounds, conflicts: mut chosen, handled, previews: samples } = assets::look(&sources, &self.custom, &pack, picks.map(|p| &p.assets))?;
    if picks.is_none() && !(conflicts.is_empty() && images.is_empty() && parts.is_empty() && chosen.is_empty()) {
      let saved = self.choices.known(&conflicts);
      for i in &mut images {
        i.saved = self.choices.known_image(i);
      }
      self.choices.fill_parts(&mut parts);
      for a in &mut chosen {
        a.saved = self.choices.known_asset(a);
      }
      self.previews = previews(&plan);
      self.samples = samples;
      return Ok(Made::Conflicts(Review { fingerprint: plan.fingerprint, files: conflicts, saved, images, parts, assets: chosen }));
    }
    plan.add(items);
    plan.add(sounds);
    let made = choices::made(&conflicts, &images, &parts, &chosen, picks);

    remove_dir(&p.new)?;
    let mark = Marker {
      app: "modcube".into(),
      fingerprint: plan.fingerprint.clone(),
      skins: sources.iter().map(|s| s.name.clone()).collect(),
      choices: made.saved.iter().map(|(id, s)| (id.clone(), s.text.clone())).collect(),
    };
    if let Err(e) = write_mod(&p.new, &name, &plan, &mark, &ready, cancel, progress) {
      let _ = remove_dir(&p.new);
      return Err(e);
    }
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
    self.choices.save(made)?;
    let new_name = self.settings.built.as_ref() != Some(&name);
    if new_name {
      self.update(|s| s.built = Some(name))?;
    }
    Ok(Made::Built(Built {
      skins: sources.len(),
      files: plan.files.len(),
      overlapped: plan.overlapped.difference(&handled).count() + same + unmerged.iter().map(|u| u.files.len()).sum::<usize>(),
      merged,
      conflicts: conflicts.iter().map(|c| c.cells.len()).sum::<usize>() + parts.len(),
      images: images.len(),
      assets: chosen.len(),
      unmerged,
      millis: started.elapsed().as_millis() as u64,
      new_name,
      kept_as,
    }))
  }

  /// 마지막으로 돌려준 충돌의 그림. 너비, 높이, 장수(u32 셋) 뒤에 RGBA 가 이어진다. 읽지 못하는 그림이면 비어 있다
  pub fn image(&self, file: &str, skin: &str) -> Result<Vec<u8>> {
    let Some(path) = self.previews.get(&(file.into(), skin.into())) else { return err("이미지를 찾을 수 없습니다") };
    Ok(sprite::decode(&fs::read(path).at("스킨 파일 읽기", path)?).unwrap_or_default())
  }

  /// 직접 지정한 룬 소리와 글꼴을 바꾼다
  pub fn add_sound(&mut self, path: &Path, from: u32, to: u32) -> Result<()> {
    self.custom.add_sound(path, from, to)
  }

  pub fn place_sound(&mut self, id: &str, from: u32, to: u32) -> Result<()> {
    self.custom.place_sound(id, from, to)
  }

  pub fn remove_sound(&mut self, id: &str) -> Result<()> {
    self.custom.remove_sound(id)
  }

  /// None 이면 뺀다
  pub fn set_font(&mut self, path: Option<&Path>) -> Result<()> {
    self.custom.set_font(path)
  }

  pub fn set_font_targets(&mut self, targets: Vec<String>) -> Result<()> {
    self.custom.set_font_targets(targets)
  }

  pub fn custom_sound(&self, id: &str) -> Result<Vec<u8>> {
    sample(self.custom.sound(id))
  }

  pub fn custom_font(&self) -> Result<Vec<u8>> {
    sample(self.custom.font())
  }

  /// 마지막으로 돌려준 충돌의 소리나 글꼴 파일. 게임에 원래 있는 소리면 파일이 없다
  pub fn asset(&self, file: &str, id: &str) -> Result<Vec<u8>> {
    sample(self.samples.get(&(file.into(), id.into())).cloned())
  }

  /// 충돌 없이 합쳐지는 문구들
  pub fn settled(&self, lib: &Library) -> Result<Vec<Cells>> {
    let game = self.game()?;
    let (plan, merger) = self.plan(&self.sources(lib, Some(&game), true)?, &game)?;
    let mut all = Vec::new();
    let items: Vec<_> = plan.merges().filter(|(f, _)| modcube_merge::is_strings(&key(&f.rel))).collect();
    each(&items, &AtomicBool::new(false), |(f, parts)| Ok(cells(f, parts, merger.settled(&f.rel, parts)?)), |c| all.push(c))?;
    all.retain(|c| !c.cells.is_empty());
    all.sort_unstable_by(|a, b| a.file.cmp(&b.file));
    Ok(all)
  }

  /// 켜진 스킨들. 파일 안의 일부를 뺐으면 뺀 파일을 만들어 대신 쓴다. `must` 면 빼지 못했을 때 멈춘다
  fn sources(&self, lib: &Library, game: Option<&Game>, must: bool) -> Result<Vec<Source>> {
    let mut sources = lib.sources()?;
    let version = game.and_then(|g| self.original(g));
    trim::apply(&mut sources, &self.file.with_file_name("trimmed"), version, &|| self.pack(version), must)?;
    Ok(sources)
  }

  fn pack(&self, version: Option<&str>) -> Merger {
    Merger::new(version.and_then(|v| self.originals.open(v).ok()))
  }

  /// 스킨 하나가 바꾸는 부분을 종류별로
  pub fn contents(&self, lib: &Library, skin: &str) -> Result<Contents> {
    let game = self.game().ok();
    contents::look(&lib.whole(skin)?, &self.pack(game.as_ref().and_then(|g| self.original(g))))
  }

  /// `contents` 의 그림. 모양은 `image` 와 같다
  pub fn part_image(&self, lib: &Library, skin: &str, part: &str) -> Result<Vec<u8>> {
    let s = lib.whole(skin)?;
    // 고해상도 파일이 있으면 그것을 보인다
    let Some(rel) = s.files.iter().filter(|f| part_of(f) == part).min_by_key(|f| key(f) != part) else { return err("이미지를 찾을 수 없습니다") };
    let path = s.path(rel);
    Ok(sprite::decode(&fs::read(&path).at("스킨 파일 읽기", &path)?).unwrap_or_default())
  }

  /// `contents` 의 소리
  pub fn part_sound(&self, lib: &Library, skin: &str, part: &str) -> Result<Vec<u8>> {
    let s = lib.whole(skin)?;
    sample(match contents::rune_of(part) {
      Some(rune) => assets::own_sounds(&s)?.into_iter().find(|(r, _)| *r == rune).and_then(|(_, paths)| paths.into_iter().next()),
      None => s.files.iter().find(|f| part_of(f) == part).map(|f| s.path(f)),
    })
  }

  fn plan(&self, sources: &[Source], game: &Game) -> Result<(Plan, Merger)> {
    let original = self.original(game);
    let custom = self.custom.mark();
    let plan = Plan::new(sources, original, &custom)?;
    if plan.merges().next().is_none() {
      return Ok((plan, Merger::default()));
    }
    let merger = Merger::new(original.and_then(|v| self.originals.open(v).ok()));
    if original.is_some() && !merger.ready() {
      // 원본이 깨져 있으면 없는 것과 같다. 원본을 다시 준비한 뒤에는 모드를 다시 만들어야 한다고 알린다
      return Ok((Plan::new(sources, None, &custom)?, merger));
    }
    Ok((plan, merger))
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

fn sample(path: Option<PathBuf>) -> Result<Vec<u8>> {
  let Some(path) = path else { return err("파일을 찾을 수 없습니다") };
  fs::read(&path).at("소리나 글꼴 파일 읽기", &path)
}

/// 합친 파일들의 결과를 모은 것
#[derive(Default)]
struct Merging {
  /// 모드에 넣을 내용. `Item::rel` 로 찾는다
  ready: HashMap<String, Vec<u8>>,
  merged: usize,
  conflicts: Vec<Cells>,
  parts: Vec<PartConflict>,
  unmerged: Vec<Unmerged>,
}

fn cells(f: &Item, parts: &[(String, PathBuf)], cells: Vec<Cell>) -> Cells {
  Cells { file: f.rel.clone(), skins: parts.iter().map(|(name, _)| name.clone()).collect(), cells }
}

fn part_conflicts(f: &Item, parts: &[(String, PathBuf)], conflicts: Vec<Part>) -> impl Iterator<Item = PartConflict> {
  let name = |n: usize| parts[n].0.clone();
  let option = move |o: modcube_merge::PartOption| PartOption { id: o.id, kind: o.kind, skins: o.skins.into_iter().map(name).collect(), value: o.value };
  conflicts.into_iter().enumerate().map(move |(at, c)| PartConflict {
    file: f.rel.clone(),
    at,
    item: c.item,
    field: c.field,
    options: c.options.into_iter().map(option).collect(),
    base: c.base,
    saved: None,
  })
}

/// 겹친 파일을 모두 합쳐 둔다. 디스크에는 아무것도 쓰지 않는다
fn merge_all(plan: &Plan, merger: &Merger, picks: Option<&Picks>, cancel: &AtomicBool) -> Result<Merging> {
  let items: Vec<_> = plan.merges().collect();
  let (mut out, mut unmerged) = (Merging::default(), BTreeMap::<String, Vec<String>>::new());
  each(
    &items,
    cancel,
    |(f, parts)| {
      let words = picks.and_then(|p| p.files.get(&f.rel)).into_iter().flatten().map(|(n, p)| (*n, p.text.clone()));
      let ids = picks.and_then(|p| p.parts.get(&f.rel)).into_iter().flatten().map(|(n, p)| (*n, p.id.clone()));
      let picked = words.chain(ids).collect();
      let (size, bytes, outcome) = merger.make(&f.rel, parts, &picked)?;
      unchanged(f, size)?;
      Ok((*f, *parts, bytes, outcome))
    },
    |(f, parts, bytes, outcome)| {
      out.ready.insert(f.rel.clone(), bytes);
      match outcome {
        Outcome::Same => {}
        Outcome::Parts(conflicts) => {
          out.merged += 1;
          out.parts.extend(part_conflicts(f, parts, conflicts));
        }
        Outcome::Words(conflicts) => {
          out.merged += 1;
          if !conflicts.is_empty() {
            out.conflicts.push(cells(f, parts, conflicts));
          }
        }
        Outcome::Whole(reason) => unmerged.entry(reason).or_default().push(f.rel.clone()),
      }
    },
  )?;
  out.conflicts.sort_unstable_by(|a, b| a.file.cmp(&b.file));
  out.parts.sort_unstable_by(|a, b| (&a.file, a.at).cmp(&(&b.file, b.at)));
  out.unmerged = unmerged
    .into_iter()
    .map(|(reason, mut files)| {
      files.sort_unstable();
      Unmerged { reason, files }
    })
    .collect();
  Ok(out)
}

/// 겹친 그림을 모두 비교한다. (모드에 넣을 파일, 충돌, 내용이 같아 하나만 넣은 파일 수)
fn look_all(plan: &Plan, picks: Option<&Picks>, cancel: &AtomicBool) -> Result<(Vec<Item>, Vec<ImageConflict>, usize)> {
  let (mut items, mut conflicts, mut same) = (Vec::new(), Vec::new(), 0);
  each(&plan.images, cancel, |i| i.look(picks.and_then(|p| p.images.get(&i.file))), |looked| {
    items.extend(looked.items);
    conflicts.extend(looked.conflict);
    same += looked.same;
  })?;
  conflicts.sort_unstable_by(|a, b| a.file.cmp(&b.file));
  Ok((items, conflicts, same))
}

/// 미리 볼 파일. 고해상도 파일이 앞이다
fn previews(plan: &Plan) -> HashMap<(String, String), PathBuf> {
  let of = |i: &images::Image| i.skins.iter().filter_map(|(skin, files)| Some(((i.file.clone(), skin.clone()), files.first()?.path.clone()))).collect::<Vec<_>>();
  plan.images.iter().flat_map(of).collect()
}

fn write_mod(
  dest: &Path,
  name: &str,
  plan: &Plan,
  mark: &Marker,
  ready: &HashMap<String, Vec<u8>>,
  cancel: &AtomicBool,
  progress: &mut dyn FnMut(usize, usize),
) -> Result<()> {
  let mpq = dest.join(format!("{name}.mpq"));
  let data = mpq.join("data");
  create_dir(&data)?;
  let dirs: HashSet<PathBuf> = plan.files.iter().filter_map(|f| data.join(&f.rel).parent().map(Path::to_path_buf)).collect();
  for d in dirs {
    create_dir(&d)?;
  }
  let total = plan.files.len();
  progress(0, total);
  // 화면에는 너무 자주 알리지 않는다
  let (mut done, mut told) = (0, Instant::now());
  each(&plan.files, cancel, |f| write_item(f, &data.join(&f.rel), ready), |()| {
    done += 1;
    if told.elapsed() > Duration::from_millis(50) {
      progress(done, total);
      told = Instant::now();
    }
  })?;
  progress(total, total);
  let json = |v: serde_json::Value| format!("{v:#}\n");
  // savepath "../" = 모드 없이 하던 캐릭터를 그대로 쓴다
  let info = mpq.join("modinfo.json");
  fs::write(&info, json(serde_json::json!({ "name": name, "savepath": "../" }))).at("모드 정보 쓰기", &info)?;
  let path = dest.join(MARKER);
  fs::write(&path, json(serde_json::to_value(mark).map_err(|e| Error(e.to_string()))?)).at("모드 정보 쓰기", &path)
}

/// 합쳐 둔 것이 있으면 그것을, 없으면 스킨의 파일을 넣는다
fn write_item(f: &Item, to: &Path, ready: &HashMap<String, Vec<u8>>) -> Result<()> {
  match &f.from {
    From::Copy(from) => unchanged(f, fs::copy(from, to).at("스킨 복사", from)?),
    From::Made(bytes) => fs::write(to, bytes).at("모드 파일 쓰기", to),
    From::Merge(_) => fs::write(to, &ready[&f.rel]).at("모드 파일 쓰기", to),
  }
}

/// 읽은 크기가 처음 살펴본 크기와 같은지
fn unchanged(f: &Item, size: u64) -> Result<()> {
  if size == f.size { Ok(()) } else { err(format!("복사하는 동안 스킨 파일이 바뀌었습니다. 다시 눌러 주세요 ({})", f.rel)) }
}

/// 여러 코어로 나눠 하고, 끝나는 대로 `took` 에 넘긴다. 하나라도 실패하면 모두 멈춘다
fn each<I: Sync, T: Send>(items: &[I], cancel: &AtomicBool, work: impl Fn(&I) -> Result<T> + Sync, mut took: impl FnMut(T)) -> Result<()> {
  if items.is_empty() {
    return Ok(());
  }
  let (next, stop, failed) = (AtomicUsize::new(0), AtomicBool::new(false), Mutex::new(None));
  let workers = thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 16).min(items.len());
  thread::scope(|scope| {
    let (tx, rx) = mpsc::channel();
    for _ in 0..workers {
      let (tx, next, stop, failed, work) = (tx.clone(), &next, &stop, &failed, &work);
      scope.spawn(move || {
        while !stop.load(Ordering::Relaxed) && !cancel.load(Ordering::Relaxed) {
          let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
          match work(item) {
            Ok(got) => drop(tx.send(got)),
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
    rx.iter().for_each(&mut took);
  });
  if let Some(e) = failed.into_inner().unwrap_or_else(|e| e.into_inner()) {
    return Err(e);
  }
  if cancel.load(Ordering::Relaxed) {
    return err("모드 만들기를 취소했습니다. 쓰던 모드는 그대로입니다");
  }
  Ok(())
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
