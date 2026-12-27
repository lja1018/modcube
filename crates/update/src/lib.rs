//! 실행 중인 앱 파일(exe 하나)을 새 버전으로 바꾼다.
//!
//! Windows 에서는 실행 중인 exe 를 덮어쓸 수 없지만 이름은 바꿀 수 있다. 지금 파일을 `<이름>.old.exe` 로 옮기고
//! 그 자리에 새 파일을 둔다. 옛 파일은 새 버전이 켜진 뒤 `clean` 으로 지운다.

use modcube_skins::{Error, IoContext, Result, err};
use std::{
  fs::{self, File},
  io::{self, Write},
  path::{Path, PathBuf},
  process::{Command, Stdio},
  thread::sleep,
  time::{Duration, Instant},
};

/// 이 인자로 켜면 앱은 창을 띄우지 않고 바로 끝난다. 받은 파일이 이 컴퓨터에서 실행되는지 볼 때 쓴다
pub const PROBE: &str = "--modcube-probe";

/// `exe` 를 `bytes` 로 바꾼다. 실패하면 `exe` 는 그대로다.
/// `probe` 는 새 파일을 시험 실행할 때 줄 인자 (앱에서는 `PROBE`)
pub fn install(exe: &Path, bytes: &[u8], probe: &str) -> Result<()> {
  let new = beside(exe, "new");
  let done = write(&new, bytes).at("새 버전 저장", &new).and_then(|()| try_run(&new, probe)).and_then(|()| swap(exe, &new));
  if done.is_err() {
    let _ = fs::remove_file(&new);
  }
  done
}

/// 지난 업데이트가 남긴 파일을 지운다. 옛 앱이 아직 끝나는 중이면 잠시 기다린다
pub fn clean(exe: &Path) {
  for file in [beside(exe, "old"), beside(exe, "new")] {
    for _ in 0..20 {
      match fs::remove_file(&file) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => sleep(Duration::from_millis(250)),
        _ => break,
      }
    }
  }
}

/// `modcube.exe` → `modcube.old.exe`
fn beside(exe: &Path, tag: &str) -> PathBuf {
  let mut name = exe.file_stem().unwrap_or_default().to_os_string();
  name.push(format!(".{tag}"));
  if let Some(ext) = exe.extension() {
    name.push(".");
    name.push(ext);
  }
  exe.with_file_name(name)
}

fn write(to: &Path, bytes: &[u8]) -> io::Result<()> {
  let mut file = File::create(to)?;
  file.write_all(bytes)?;
  #[cfg(unix)]
  file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
  file.sync_all()
}

fn try_run(exe: &Path, probe: &str) -> Result<()> {
  let mut child = Command::new(exe).arg(probe).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().at("새 버전 실행", exe)?;
  // 백신이 처음 보는 파일을 살펴보느라 늦을 수 있다
  let until = Instant::now() + Duration::from_secs(30);
  loop {
    match child.try_wait().at("새 버전 실행", exe)? {
      Some(status) if status.success() => return Ok(()),
      Some(status) => return err(format!("새 버전 실행 실패: {status}")),
      None if Instant::now() < until => sleep(Duration::from_millis(50)),
      None => {
        let _ = child.kill();
        let _ = child.wait();
        return err("새 버전 실행 실패: 응답 없음");
      }
    }
  }
}

fn swap(exe: &Path, new: &Path) -> Result<()> {
  let old = beside(exe, "old");
  fs::rename(exe, &old).at("이전 버전 옮기기", exe)?;
  let Err(e) = rename_patiently(new, exe) else { return Ok(()) };
  match fs::rename(&old, exe) {
    Ok(()) => Err(e).at("새 버전 넣기", exe),
    Err(_) => Err(Error(format!("새 버전 넣기 실패: {e}. 이전 버전: {}", old.display()))),
  }
}

/// 방금 실행해 본 파일은 백신이 잠깐 잡고 있을 수 있다
fn rename_patiently(from: &Path, to: &Path) -> io::Result<()> {
  let mut left = 20;
  loop {
    match fs::rename(from, to) {
      Err(e) if left > 0 && e.kind() != io::ErrorKind::NotFound => {
        left -= 1;
        sleep(Duration::from_millis(100));
      }
      done => return done,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn names_stay_next_to_the_app() {
    assert_eq!(beside(Path::new("a/모드 큐브.v1.exe"), "old"), Path::new("a/모드 큐브.v1.old.exe"));
    assert_eq!(beside(Path::new("a/modcube"), "new"), Path::new("a/modcube.new"));
  }

  #[test]
  fn failed_swap_puts_the_app_back() {
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("app.exe");
    fs::write(&exe, "지금").unwrap();
    assert!(swap(&exe, &dir.path().join("없는 파일")).is_err());
    assert_eq!(fs::read_to_string(&exe).unwrap(), "지금");
    assert!(!beside(&exe, "old").exists());
  }
}
