//! 실제 게임 폴더를 읽을 수 있는지 확인하는 시험용 프로그램. 앱에는 들어가지 않는다.
//!
//! 실행 파일 옆에 결과(`modcube-check.txt`)와 원본(`<버전>.pack`)을 남긴다. 게임 폴더는 읽기만 한다.

use modcube_game::{Game, Pack, Storage, find, prepare};
use modcube_skins::{Result, err};
use std::{
  fmt::Write,
  fs,
  path::{Path, PathBuf},
  time::Instant,
};

fn check(game: Option<PathBuf>, out: &Path, log: &mut String) -> Result<()> {
  let mut say = |line: String| {
    println!("{line}");
    let _ = writeln!(log, "{line}");
  };
  let Some(dir) = game.or_else(find) else {
    return err("게임 폴더를 찾지 못했습니다. 게임 폴더를 이 프로그램 위에 끌어다 놓아 주세요");
  };
  let game = Game::open(&dir)?;
  say(format!("게임 폴더: {} / 버전: {:?}", dir.display(), game.version));
  for sub in ["data", "ecache", "indices"] {
    say(format!("Data/{sub} 있음: {}", dir.join("Data").join(sub).is_dir()));
  }

  let t = Instant::now();
  let s = Storage::open(&game)?;
  say(format!("목록 읽기: {}개, {}ms (나뉘어 있어 뺀 파일 {}개)", s.files().count(), t.elapsed().as_millis(), s.split()));

  let path = out.join(format!("{}.pack", s.version()));
  let t = Instant::now();
  let made = prepare(&s, &path)?;
  say(format!("원본 만들기: {}개, {:.1}MB, {}ms", made.files, made.bytes as f64 / 1e6, t.elapsed().as_millis()));
  say(format!("읽지 못한 파일: {}개", made.failed.len()));
  for (name, why) in made.failed.iter().take(20) {
    say(format!("  {name}: {why}"));
  }

  let t = Instant::now();
  let mut pack = Pack::open(&path)?;
  say(format!("원본 열기: {}ms", t.elapsed().as_millis()));
  let (mut good, mut bytes, mut bad) = (0, 0, Vec::new());
  for name in pack.files().map(str::to_string).collect::<Vec<_>>() {
    match pack.read(&name) {
      Ok(Some(b)) => (good, bytes) = (good + 1, bytes + b.len()),
      Ok(None) => {}
      Err(e) => bad.push(format!("  {name}: {e}")),
    }
  }
  say(format!("모두 풀기: {good}개, {:.0}MB, {}ms, 실패 {}개", bytes as f64 / 1e6, t.elapsed().as_millis(), bad.len()));
  bad.into_iter().take(20).for_each(say);
  Ok(())
}

fn main() {
  let out = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
  let mut log = String::new();
  if let Err(e) = check(std::env::args_os().nth(1).map(PathBuf::from), &out, &mut log) {
    println!("{e}");
    let _ = writeln!(log, "실패: {e}");
  }
  let report = out.join("modcube-check.txt");
  match fs::write(&report, log) {
    Ok(()) => println!("\n결과를 저장했습니다: {}", report.display()),
    Err(e) => println!("\n결과를 저장하지 못했습니다: {e}"),
  }
  println!("엔터를 누르면 닫힙니다");
  let _ = std::io::stdin().read_line(&mut String::new());
}
