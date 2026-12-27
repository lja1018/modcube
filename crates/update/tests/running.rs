//! 이 시험 프로그램 자신을 복사해 앱처럼 켜 놓고 바꾼다. 시험 프로그램은 `--list` 로 켜면 바로 끝난다

use modcube_update::{clean, install};
use std::{
  env, fs,
  io::{BufRead, BufReader, Read},
  path::{Path, PathBuf},
  process::{Child, Command, Stdio},
};

/// 앱 노릇. 표준 입력이 닫힐 때까지 켜져 있다
#[test]
#[ignore]
fn stay_open() {
  println!("켜짐");
  let _ = std::io::stdin().read_to_end(&mut Vec::new());
}

fn open(exe: &Path) -> Child {
  let mut child = Command::new(exe).args(["--ignored", "--exact", "--nocapture", "stay_open"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
  let out = child.stdout.take().unwrap();
  assert!(BufReader::new(out).lines().any(|l| l.unwrap().contains("켜짐")));
  child
}

fn copied(dir: &Path) -> (PathBuf, Vec<u8>) {
  let me = env::current_exe().unwrap();
  let exe = dir.join("모드 큐브.exe");
  fs::copy(&me, &exe).unwrap();
  (exe, fs::read(me).unwrap())
}

fn names(dir: &Path) -> Vec<String> {
  let mut names: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
  names.sort();
  names
}

#[test]
fn replaces_a_running_app() {
  let dir = tempfile::tempdir().unwrap();
  let (exe, mut new) = copied(dir.path());
  // 옛 파일과 구별되게. exe 뒤에 붙은 내용은 실행에 영향이 없다 (mac 은 서명이 깨져 그대로 쓴다)
  if cfg!(windows) {
    new.extend(b"new");
  }
  let mut running = open(&exe);

  install(&exe, &new, "--list").unwrap();
  assert_eq!(names(dir.path()), ["모드 큐브.exe", "모드 큐브.old.exe"]);
  assert_eq!(fs::read(&exe).unwrap(), new);
  assert!(running.try_wait().unwrap().is_none(), "옛 앱은 스스로 끝날 때까지 켜져 있다");

  // 새 앱이 켜진 채로, 옛 앱이 조금 늦게 끝나도 지운다
  let mut next = open(&exe);
  let cleaning = std::thread::spawn({
    let exe = exe.clone();
    move || clean(&exe)
  });
  std::thread::sleep(std::time::Duration::from_millis(400));
  drop(running.stdin.take());
  running.wait().unwrap();
  cleaning.join().unwrap();
  assert_eq!(names(dir.path()), ["모드 큐브.exe"]);
  drop(next.stdin.take());
  next.wait().unwrap();
}

#[test]
fn keeps_the_app_when_the_new_one_does_not_run() {
  let dir = tempfile::tempdir().unwrap();
  let (exe, old) = copied(dir.path());
  // 실행 파일이 아닌 것, 켜지지만 오류로 끝나는 것
  assert!(install(&exe, b"not an exe", "--list").is_err());
  assert!(install(&exe, &old, "--no-such-option").is_err());
  assert_eq!(names(dir.path()), ["모드 큐브.exe"]);
  assert_eq!(fs::read(&exe).unwrap(), old);
}
