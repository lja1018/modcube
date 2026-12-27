//! 모드큐브 데스크톱 셸. 파일을 다루는 일은 `modcube-skins`, `modcube-build`, `modcube-game` 이 하고, 여기서는 화면과 이어 주기만 한다.

use modcube_build::{Builder, Cells, Contents, Made, Picks, Status};
use modcube_game::{Game, Originals, Report};
use modcube_skins::{Choice, Inspection, Library, Skin};
use std::{
  path::{Path, PathBuf},
  sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
  },
};
use tauri::{AppHandle, Manager, State, ipc::{Channel, Response}};
use tauri_plugin_opener::OpenerExt;

mod update;

type Shared<'a> = State<'a, Mutex<Library>>;
type Making<'a> = State<'a, Mutex<Builder>>;
type Reply<T> = Result<T, String>;

/// 만드는 중에도 잠금을 기다리지 않고 취소할 수 있게 따로 둔다
struct Cancel(AtomicBool);

/// 오류는 화면에 보여 줄 문장으로 바꿔 보낸다
fn with<T>(lib: &Shared, f: impl FnOnce(&mut Library) -> modcube_skins::Result<T>) -> Reply<T> {
  let mut lib = lib.lock().unwrap_or_else(|e| e.into_inner());
  f(&mut lib).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn list_skins(lib: Shared) -> Reply<Vec<Skin>> {
  with(&lib, |l| {
    l.refresh()?;
    l.list()
  })
}

#[tauri::command(async)]
fn enable_skins(lib: Shared, names: Vec<String>, enabled: bool) -> Reply<()> {
  with(&lib, |l| l.set_enabled(&names, enabled))
}

#[tauri::command(async)]
fn move_skins(lib: Shared, names: Vec<String>, to: usize) -> Reply<()> {
  with(&lib, |l| l.move_to(&names, to))
}

#[tauri::command(async)]
fn rename_skin(lib: Shared, name: &str, new_name: &str) -> Reply<()> {
  with(&lib, |l| l.rename(name, new_name))
}

#[tauri::command(async)]
fn describe_skin(lib: Shared, name: &str, description: &str) -> Reply<()> {
  with(&lib, |l| l.describe(name, description))
}

#[tauri::command(async)]
fn skin_picture(lib: Shared, name: &str) -> Reply<Response> {
  with(&lib, |l| l.picture(name)).map(Response::new)
}

#[tauri::command(async)]
fn set_skin_picture(lib: Shared, name: &str, path: PathBuf) -> Reply<()> {
  with(&lib, |l| l.set_picture(name, &path))
}

#[tauri::command(async)]
fn delete_skins(lib: Shared, names: Vec<String>) -> Reply<()> {
  with(&lib, |l| l.delete(&names))
}

#[tauri::command(async)]
fn open_skin_folder(app: AppHandle, lib: Shared, name: &str) -> Reply<()> {
  let dir = with(&lib, |l| l.folder(name))?;
  app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| format!("폴더 열기 실패: {e}"))
}

#[tauri::command(async)]
fn inspect_import(lib: Shared, making: Making, originals: State<Mutex<Originals>>, path: PathBuf) -> Reply<Inspection> {
  let known = || with_originals(&making, &originals, |o, game| Ok(o.names(game))).unwrap_or_default();
  with(&lib, |l| l.inspect(&path, &known))
}

#[tauri::command(async)]
fn commit_import(lib: Shared, id: u32, choices: Vec<Choice>) -> Reply<Vec<String>> {
  with(&lib, |l| l.import(id, &choices))
}

#[tauri::command(async)]
fn cancel_import(lib: Shared, id: u32) -> Reply<()> {
  with(&lib, |l| l.cancel(id))
}

/// 보관함과 만들기를 함께 잠근다. 만드는 동안 스킨이 바뀌지 않게 한다
fn with_both<T>(lib: &Shared, making: &Making, f: impl FnOnce(&Library, &mut Builder) -> modcube_skins::Result<T>) -> Reply<T> {
  with(lib, |l| f(l, &mut making.lock().unwrap_or_else(|e| e.into_inner())))
}

#[tauri::command(async)]
fn mod_status(lib: Shared, making: Making) -> Reply<Status> {
  with_both(&lib, &making, |l, b| b.status(l))
}

#[tauri::command(async)]
fn skin_contents(lib: Shared, making: Making, name: &str) -> Reply<Contents> {
  with_both(&lib, &making, |l, b| b.contents(l, name))
}

#[tauri::command(async)]
fn exclude_parts(lib: Shared, name: &str, parts: Vec<String>, out: bool) -> Reply<()> {
  with(&lib, |l| l.exclude(name, parts, out))
}

/// 읽지 못하는 이미지면 빈 내용
#[tauri::command(async)]
fn part_image(lib: Shared, making: Making, name: &str, part: &str) -> Reply<Response> {
  with_both(&lib, &making, |l, b| b.part_image(l, name, part)).map(Response::new)
}

#[tauri::command(async)]
fn part_sound(lib: Shared, making: Making, name: &str, part: &str) -> Reply<Response> {
  with_both(&lib, &making, |l, b| b.part_sound(l, name, part)).map(Response::new)
}

#[tauri::command(async)]
fn choose_game(lib: Shared, making: Making, path: PathBuf) -> Reply<()> {
  with_both(&lib, &making, |_, b| b.set_game(&path))
}

#[tauri::command(async)]
fn name_mod(lib: Shared, making: Making, name: &str) -> Reply<()> {
  with_both(&lib, &making, |_, b| b.set_name(name))
}

#[tauri::command(async)]
fn build_mod(lib: Shared, making: Making, originals: State<Mutex<Originals>>, cancel: State<Cancel>, busy: State<update::Busy>, replace_foreign: bool, picks: Option<Picks>, progress: Channel<(usize, usize)>) -> Reply<Made> {
  let _turn = busy.take()?;
  cancel.0.store(false, Ordering::Relaxed);
  // 비교용 원본을 준비하는 중이면 끝날 때까지 기다린다. 준비에 실패해도 모드는 만든다
  with_originals(&making, &originals, |_, _| Ok(()))?;
  with_both(&lib, &making, |l, b| b.build(l, replace_foreign, picks.as_ref(), &cancel.0, &mut |done, total| drop(progress.send((done, total)))))
}

#[tauri::command(async)]
fn settled_words(lib: Shared, making: Making) -> Reply<Vec<Cells>> {
  with_both(&lib, &making, |l, b| b.settled(l))
}

fn with_builder<T>(making: &Making, f: impl FnOnce(&mut Builder) -> modcube_skins::Result<T>) -> Reply<T> {
  f(&mut making.lock().unwrap_or_else(|e| e.into_inner())).map_err(|e| e.to_string())
}

/// 읽지 못하는 이미지면 빈 내용
#[tauri::command(async)]
fn conflict_image(making: Making, file: &str, skin: &str) -> Reply<Response> {
  with_builder(&making, |b| b.image(file, skin)).map(Response::new)
}

#[tauri::command(async)]
fn add_sound(making: Making, path: PathBuf, from: u32, to: u32) -> Reply<()> {
  with_builder(&making, |b| b.add_sound(&path, from, to))
}

#[tauri::command(async)]
fn place_sound(making: Making, id: &str, from: u32, to: u32) -> Reply<()> {
  with_builder(&making, |b| b.place_sound(id, from, to))
}

#[tauri::command(async)]
fn remove_sound(making: Making, id: &str) -> Reply<()> {
  with_builder(&making, |b| b.remove_sound(id))
}

#[tauri::command(async)]
fn custom_sound(making: Making, id: &str) -> Reply<Response> {
  with_builder(&making, |b| b.custom_sound(id)).map(Response::new)
}

#[tauri::command(async)]
fn set_font(making: Making, path: Option<PathBuf>) -> Reply<()> {
  with_builder(&making, |b| b.set_font(path.as_deref()))
}

#[tauri::command(async)]
fn set_font_targets(making: Making, targets: Vec<String>) -> Reply<()> {
  with_builder(&making, |b| b.set_font_targets(targets))
}

#[tauri::command(async)]
fn custom_font(making: Making) -> Reply<Response> {
  with_builder(&making, |b| b.custom_font()).map(Response::new)
}

#[tauri::command(async)]
fn conflict_asset(making: Making, file: &str, id: &str) -> Reply<Response> {
  with_builder(&making, |b| b.asset(file, id)).map(Response::new)
}

#[tauri::command]
fn cancel_build(cancel: State<Cancel>) {
  cancel.0.store(true, Ordering::Relaxed);
}

#[tauri::command(async)]
fn restore_mod(lib: Shared, making: Making) -> Reply<()> {
  with_both(&lib, &making, |_, b| b.restore())
}

/// 게임 폴더만 물어보고 바로 놓는다. 원본을 준비하는 동안 다른 일을 막지 않는다
fn with_originals<T>(making: &Making, originals: &State<Mutex<Originals>>, f: impl FnOnce(&Originals, Option<&Game>) -> modcube_skins::Result<T>) -> Reply<T> {
  let game = making.lock().unwrap_or_else(|e| e.into_inner()).game().ok();
  f(&originals.lock().unwrap_or_else(|e| e.into_inner()), game.as_ref()).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn prepare_originals(making: Making, originals: State<Mutex<Originals>>) -> Reply<Report> {
  with_originals(&making, &originals, |o, game| o.prepare(game))
}

#[tauri::command(async)]
fn delete_original(making: Making, originals: State<Mutex<Originals>>, version: &str) -> Reply<Report> {
  with_originals(&making, &originals, |o, game| {
    o.delete(version)?;
    o.report(game)
  })
}

/// 개발 빌드는 MODCUBE_LIBRARY 로 다른 보관함을 쓸 수 있다 (시험용)
fn library_dir(app: &AppHandle) -> tauri::Result<PathBuf> {
  if cfg!(debug_assertions) {
    if let Some(dir) = std::env::var_os("MODCUBE_LIBRARY") {
      return Ok(Path::new(&dir).to_path_buf());
    }
  }
  app.path().app_local_data_dir()
}

pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_single_instance::init(|app, _, _| {
      if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.set_focus();
      }
    }))
    .plugin(tauri_plugin_clipboard_manager::init())
    .plugin(tauri_plugin_dialog::init())
    .plugin(tauri_plugin_opener::init())
    .plugin(tauri_plugin_updater::Builder::new().build())
    .setup(|app| {
      let root = library_dir(app.handle())?;
      app.manage(Mutex::new(Library::open(&root)?));
      app.manage(Mutex::new(Builder::open(&root)));
      app.manage(Mutex::new(Originals::new(&root)));
      app.manage(Cancel(AtomicBool::new(false)));
      app.manage(update::Busy::default());
      app.manage(update::Found::default());
      Ok(())
    })
    .invoke_handler(tauri::generate_handler![
      list_skins,
      enable_skins,
      move_skins,
      rename_skin,
      describe_skin,
      skin_picture,
      set_skin_picture,
      delete_skins,
      open_skin_folder,
      inspect_import,
      commit_import,
      cancel_import,
      skin_contents,
      exclude_parts,
      part_image,
      part_sound,
      mod_status,
      choose_game,
      name_mod,
      build_mod,
      settled_words,
      conflict_image,
      add_sound,
      place_sound,
      remove_sound,
      custom_sound,
      set_font,
      set_font_targets,
      custom_font,
      conflict_asset,
      cancel_build,
      restore_mod,
      prepare_originals,
      delete_original,
      update::app_ready,
      update::check_update,
      update::install_update
    ])
    .run(tauri::generate_context!())
    .expect("모드큐브를 시작하지 못했습니다");
}
