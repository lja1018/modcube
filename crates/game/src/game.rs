use modcube_skins::{Result, err};
use serde::Serialize;
use std::{
  fs,
  path::{Path, PathBuf},
};

const EXE: &str = "D2R.exe";

#[derive(Debug, Clone, Serialize)]
pub struct Game {
  pub path: PathBuf,
  /// 읽지 못하면 비어 있다
  pub version: Option<String>,
  /// 지금 설치된 게임의 설정 파일 이름
  #[serde(skip)]
  pub build: Option<String>,
}

impl Game {
  /// 게임 실행 파일과 데이터 폴더가 있는지까지 본다
  pub fn open(dir: &Path) -> Result<Self> {
    if !dir.join(EXE).is_file() || !dir.join("Data").is_dir() {
      return err(format!("디아블로 2 레저렉션이 설치된 폴더가 아닙니다. D2R.exe 파일이 있는 폴더를 골라 주세요 ({})", dir.display()));
    }
    let info = fs::read_to_string(dir.join(".build.info")).unwrap_or_default();
    Ok(Game { path: dir.to_path_buf(), version: column(&info, "Version"), build: column(&info, "Build Key") })
  }

  /// 켜져 있는 실행 파일은 Windows 가 쓰기로 열지 못하게 막는다. 열기만 하고 아무것도 쓰지 않는다
  #[cfg(windows)]
  pub fn running(&self) -> bool {
    const SHARING_VIOLATION: i32 = 32;
    let opened = fs::OpenOptions::new().write(true).open(self.path.join(EXE));
    opened.is_err_and(|e| e.raw_os_error() == Some(SHARING_VIOLATION))
  }

  #[cfg(not(windows))]
  pub fn running(&self) -> bool {
    false
  }
}

/// `.build.info` 는 첫 줄이 `이름!형식` 을 `|` 로 이은 제목인 표다. 여러 줄이면 쓰고 있는(Active) 줄을 본다
fn column(text: &str, name: &str) -> Option<String> {
  let mut lines = text.lines();
  let head: Vec<_> = lines.next()?.split('|').map(|h| h.split('!').next().unwrap_or("")).collect();
  let at = |name: &str| head.iter().position(|h| *h == name);
  let (col, active) = (at(name)?, at("Active"));
  let rows: Vec<Vec<_>> = lines.map(|l| l.split('|').collect()).collect();
  let row = rows.iter().find(|r| active.is_some_and(|a| r.get(a) == Some(&"1"))).or(rows.first())?;
  row.get(col).filter(|v| !v.is_empty()).map(|v| v.to_string())
}

/// 설치 프로그램이 남긴 기록에서 찾고, 없으면 기본 설치 위치를 본다
#[cfg(windows)]
pub fn find() -> Option<PathBuf> {
  use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};
  const UNINSTALL: &str = r"Microsoft\Windows\CurrentVersion\Uninstall\Diablo II Resurrected";
  let root = RegKey::predef(HKEY_LOCAL_MACHINE);
  let recorded = [r"SOFTWARE\WOW6432Node", "SOFTWARE"]
    .into_iter()
    .filter_map(|base| root.open_subkey(format!(r"{base}\{UNINSTALL}")).ok()?.get_value::<String, _>("InstallLocation").ok())
    .map(PathBuf::from);
  let usual = ["ProgramFiles(x86)", "ProgramFiles"].into_iter().filter_map(std::env::var_os).map(|p| PathBuf::from(p).join("Diablo II Resurrected"));
  recorded.chain(usual).find(|p| Game::open(p).is_ok())
}

#[cfg(not(windows))]
pub fn find() -> Option<PathBuf> {
  None
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn reads_the_active_row() {
    let t = "Branch!STRING:0|Active!DEC:1|Version!STRING:0|Product!STRING:0\neu|0|3.3.1|osi\nkr|1|3.4.95032|osi\n";
    assert_eq!(column(t, "Version").as_deref(), Some("3.4.95032"));
    assert_eq!(column(t, "Build Key"), None);
    assert_eq!(column("엉뚱한 내용", "Version"), None);
    assert_eq!(column("", "Version"), None);
  }
}
