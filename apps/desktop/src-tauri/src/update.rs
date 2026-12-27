//! 자동 업데이트. 검사, 내려받기, 서명 확인은 Tauri 업데이트 플러그인이, 파일 바꾸기는 `modcube-update` 가 한다.
//! 플러그인의 설치 기능은 설치 파일만 지원해서 쓰지 않는다

use crate::{Making, Reply, Shared};
use std::{
  path::PathBuf,
  sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
  },
  time::Duration,
};
use tauri::{AppHandle, State, ipc::Channel};
use tauri_plugin_updater::{Update, UpdaterExt};

/// 앞서 찾은 새 버전
#[derive(Default)]
pub struct Found(Mutex<Option<Update>>);

/// 모드 만들기와 업데이트는 같이 하지 않는다
#[derive(Default)]
pub struct Busy(AtomicBool);

pub struct Turn<'a>(&'a AtomicBool);

impl Busy {
  pub fn take(&self) -> Reply<Turn<'_>> {
    match self.0.swap(true, Ordering::AcqRel) {
      true => Err("모드 만들기나 업데이트가 진행 중".into()),
      false => Ok(Turn(&self.0)),
    }
  }
}

impl Drop for Turn<'_> {
  fn drop(&mut self) {
    self.0.store(false, Ordering::Release);
  }
}

fn app_file() -> Reply<PathBuf> {
  std::env::current_exe().map_err(|e| format!("앱 파일 찾기 실패: {e}"))
}

/// 화면이 뜨면 부른다. 새 버전이 잘 켜진 것이므로 옛 파일을 지운다. 돌려주는 것은 앱 버전
#[tauri::command]
pub fn app_ready(app: AppHandle) -> String {
  if cfg!(all(windows, not(debug_assertions))) {
    std::thread::spawn(|| app_file().map(|exe| modcube_update::clean(&exe)));
  }
  app.package_info().version.to_string()
}

/// 새 버전이 있으면 그 버전
#[tauri::command]
pub async fn check_update(app: AppHandle, found: State<'_, Found>) -> Reply<Option<String>> {
  // 릴리스에는 Windows 용만 있다
  if !cfg!(windows) {
    return Ok(None);
  }
  let updater = app.updater_builder().timeout(Duration::from_secs(15)).build().map_err(|e| e.to_string())?;
  let update = updater.check().await.map_err(|e| e.to_string())?;
  let version = update.as_ref().map(|u| u.version.clone());
  *found.0.lock().unwrap_or_else(|e| e.into_inner()) = update;
  Ok(version)
}

/// 앞서 찾은 새 버전을 받아 바꾸고 앱을 다시 켠다
#[tauri::command]
pub async fn install_update(app: AppHandle, lib: Shared<'_>, making: Making<'_>, found: State<'_, Found>, busy: State<'_, Busy>, progress: Channel<(u64, u64)>) -> Reply<()> {
  let turn = busy.take()?;
  let update = found.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
  let mut update = update.ok_or("새 버전 없음")?;
  update.timeout = Some(Duration::from_secs(600));
  let mut done = 0;
  let count = |got: usize, total: Option<u64>| {
    done += got as u64;
    let _ = progress.send((done, total.unwrap_or(0)));
  };
  // 서명이 다르거나 서명한 버전이 다르면 여기서 실패한다
  let bytes = update.download(count, || {}).await.map_err(|e| format!("업데이트 받기 실패: {e}"))?;

  // 보관함이나 모드 파일을 쓰는 중에 앱이 꺼지지 않게 한다
  let _lib = lib.lock().unwrap_or_else(|e| e.into_inner());
  let _making = making.lock().unwrap_or_else(|e| e.into_inner());
  modcube_update::install(&app_file()?, &bytes, modcube_update::PROBE).map_err(|e| e.to_string())?;
  // 꺼질 때까지 다른 일을 시작하지 않게 차례를 돌려주지 않는다
  std::mem::forget(turn);
  app.request_restart();
  Ok(())
}
