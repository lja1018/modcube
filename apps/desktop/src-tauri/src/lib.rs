//! 모드큐브 데스크톱 셸. 파일을 다루는 일은 `modcube-skins` 가 하고, 여기서는 화면과 이어 주기만 한다.

use modcube_skins::{Choice, Inspection, Library, Skin};
use std::{
  path::{Path, PathBuf},
  sync::Mutex,
};
use tauri::{AppHandle, Manager, State, ipc::Response};
use tauri_plugin_opener::OpenerExt;

type Shared<'a> = State<'a, Mutex<Library>>;
type Reply<T> = Result<T, String>;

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
fn enable_skin(lib: Shared, name: &str, enabled: bool) -> Reply<()> {
  with(&lib, |l| l.set_enabled(name, enabled))
}

#[tauri::command(async)]
fn move_skin(lib: Shared, name: &str, to: usize) -> Reply<()> {
  with(&lib, |l| l.move_to(name, to))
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
fn delete_skin(lib: Shared, name: &str) -> Reply<()> {
  with(&lib, |l| l.delete(name))
}

#[tauri::command(async)]
fn open_skin_folder(app: AppHandle, lib: Shared, name: &str) -> Reply<()> {
  let dir = with(&lib, |l| l.folder(name))?;
  app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| format!("폴더를 열지 못했습니다: {e}"))
}

#[tauri::command(async)]
fn inspect_import(lib: Shared, path: PathBuf) -> Reply<Inspection> {
  with(&lib, |l| l.inspect(&path))
}

#[tauri::command(async)]
fn commit_import(lib: Shared, id: u32, choices: Vec<Choice>) -> Reply<Vec<String>> {
  with(&lib, |l| l.import(id, &choices))
}

#[tauri::command(async)]
fn cancel_import(lib: Shared, id: u32) -> Reply<()> {
  with(&lib, |l| l.cancel(id))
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
    .plugin(tauri_plugin_dialog::init())
    .plugin(tauri_plugin_opener::init())
    .setup(|app| {
      app.manage(Mutex::new(Library::open(&library_dir(app.handle())?)?));
      Ok(())
    })
    .invoke_handler(tauri::generate_handler![
      list_skins,
      enable_skin,
      move_skin,
      rename_skin,
      describe_skin,
      skin_picture,
      set_skin_picture,
      delete_skin,
      open_skin_folder,
      inspect_import,
      commit_import,
      cancel_import
    ])
    .run(tauri::generate_context!())
    .expect("모드큐브를 시작하지 못했습니다");
}
