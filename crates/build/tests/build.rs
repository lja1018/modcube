use modcube_build::{Builder, Built, State};
use modcube_skins::{Choice, Library, Result};
use std::{
  fs,
  path::{Path, PathBuf},
  sync::atomic::{AtomicBool, Ordering},
};

struct Bench {
  dir: tempfile::TempDir,
  lib: Library,
  builder: Builder,
}

fn put(root: &Path, rel: &str, body: &str) {
  let p = root.join(rel);
  fs::create_dir_all(p.parent().unwrap()).unwrap();
  fs::write(p, body).unwrap();
}

fn setup() -> Bench {
  let dir = tempfile::tempdir().unwrap();
  let root = dir.path().join("lib");
  let lib = Library::open_with(&root, Box::new(|p| Ok(fs::remove_dir_all(p).unwrap()))).unwrap();
  put(dir.path(), "game/D2R.exe", "");
  fs::create_dir_all(dir.path().join("game/Data")).unwrap();
  let mut builder = Builder::open(&root);
  builder.set_game(&dir.path().join("game")).unwrap();
  Bench { dir, lib, builder }
}

impl Bench {
  fn add(&mut self, name: &str, files: &[(&str, &str)]) {
    let src = self.dir.path().join("src").join(name);
    for (rel, body) in files {
      put(&src, rel, body);
    }
    let i = self.lib.inspect(&src, &Vec::new).unwrap();
    self.lib.import(i.id, &[Choice { index: 0, name: name.into(), replace: false, places: vec![] }]).unwrap();
  }
  fn build(&mut self) -> Result<Built> {
    self.builder.build(&self.lib, false, &AtomicBool::new(false), &mut |_, _| {})
  }
  fn state(&self) -> State {
    self.builder.status(&self.lib).unwrap().state
  }
  fn mods(&self) -> PathBuf {
    self.dir.path().join("game/mods")
  }
  fn read(&self, rel: &str) -> String {
    fs::read_to_string(self.mods().join("modcube/modcube.mpq/data").join(rel)).unwrap()
  }
  fn leftovers(&self) -> usize {
    fs::read_dir(self.mods().join(".modcube/new")).map(|d| d.count()).unwrap_or(0)
  }
}

#[test]
fn lower_skin_wins_and_disabled_skin_is_left_out() {
  let mut b = setup();
  b.add("위", &[("hd/Same.json", "위"), ("hd/only.json", "위만")]);
  b.add("아래", &[("HD/same.json", "아래")]);
  b.add("꺼짐", &[("hd/same.json", "꺼짐"), ("hd/off.json", "x")]);
  b.lib.set_enabled("꺼짐", false).unwrap();
  let mut seen = Vec::new();
  let r = b.builder.build(&b.lib, false, &AtomicBool::new(false), &mut |d, t| seen.push((d, t))).unwrap();
  assert_eq!((r.skins, r.files, r.overlapped, r.new_name), (2, 2, 1, true));
  assert_eq!((seen[0], *seen.last().unwrap()), ((0, 2), (2, 2)));
  assert_eq!((b.read("hd/same.json"), b.read("hd/only.json")), ("아래".into(), "위만".into()));
  assert!(!b.mods().join("modcube/modcube.mpq/data/hd/off.json").exists());
  let info: serde_json::Value = serde_json::from_slice(&fs::read(b.mods().join("modcube/modcube.mpq/modinfo.json")).unwrap()).unwrap();
  assert_eq!(info, serde_json::json!({ "name": "modcube", "savepath": "../" }));
  assert!(!b.build().unwrap().new_name);
}

#[test]
fn knows_whether_the_mod_matches_the_skins() {
  let mut b = setup();
  b.add("가", &[("hd/a", "1")]);
  b.add("나", &[("hd/a", "22")]);
  b.add("다", &[("hd/c", "3")]);
  assert_eq!(b.state(), State::None);
  b.build().unwrap();
  assert_eq!(b.state(), State::Current);
  b.lib.move_to("다", 0).unwrap();
  assert_eq!(b.state(), State::Current, "겹치지 않는 스킨은 순서가 바뀌어도 결과가 같다");
  b.lib.move_to("나", 0).unwrap();
  assert_eq!(b.state(), State::Stale);
  b.lib.move_to("가", 0).unwrap();
  assert_eq!(b.state(), State::Current);
  b.lib.set_enabled("다", false).unwrap();
  assert_eq!(b.state(), State::Stale);
}

#[test]
fn restores_the_previous_mod_and_back() {
  let mut b = setup();
  b.add("가", &[("hd/a", "처음")]);
  b.build().unwrap();
  assert!(b.builder.restore().is_err());
  b.add("나", &[("hd/a", "다음")]);
  b.build().unwrap();
  assert!(b.builder.status(&b.lib).unwrap().can_restore);
  b.builder.restore().unwrap();
  assert_eq!((b.read("hd/a"), b.state()), ("처음".into(), State::Stale));
  b.builder.restore().unwrap();
  assert_eq!((b.read("hd/a"), b.state()), ("다음".into(), State::Current));
}

#[test]
fn never_deletes_a_mod_made_elsewhere() {
  let mut b = setup();
  b.add("가", &[("hd/a", "1")]);
  put(&b.mods(), "modcube/modcube.mpq/data/hd/x", "남의 것");
  assert_eq!(b.state(), State::Foreign);
  assert!(b.build().unwrap_err().to_string().contains("다른 모드"));
  assert!(b.builder.restore().is_err());
  let r = b.builder.build(&b.lib, true, &AtomicBool::new(false), &mut |_, _| {}).unwrap();
  assert_eq!(r.kept_as.as_deref(), Some("modcube-backup1"));
  for _ in 0..3 {
    b.build().unwrap();
  }
  assert_eq!(fs::read_to_string(b.mods().join("modcube-backup1/modcube.mpq/data/hd/x")).unwrap(), "남의 것");
}

#[test]
fn cancelling_or_failing_keeps_the_current_mod() {
  let mut b = setup();
  b.add("가", &[("hd/a", "처음")]);
  b.build().unwrap();
  b.add("나", &[("hd/a", "다음"), ("hd/b", "2")]);
  let cancel = AtomicBool::new(false);
  let e = b.builder.build(&b.lib, false, &cancel, &mut |_, _| cancel.store(true, Ordering::Relaxed)).unwrap_err();
  assert!(e.to_string().contains("취소"));
  assert_eq!((b.read("hd/a"), b.leftovers()), ("처음".into(), 0));
  // 만드는 도중 스킨 파일이 사라진 경우
  let gone = b.dir.path().join("lib/skins/나/hd/b");
  assert!(b.builder.build(&b.lib, false, &AtomicBool::new(false), &mut |_, _| drop(fs::remove_file(&gone))).is_err());
  assert_eq!((b.read("hd/a"), b.leftovers()), ("처음".into(), 0));
}

#[test]
fn finishes_a_swap_that_was_cut_off() {
  let mut b = setup();
  b.add("가", &[("hd/a", "1")]);
  b.build().unwrap();
  let aside = b.mods().join(".modcube/aside");
  fs::create_dir_all(&aside).unwrap();
  fs::rename(b.mods().join("modcube"), aside.join("modcube")).unwrap();
  b.build().unwrap();
  assert_eq!(b.state(), State::Current);
  assert!(b.builder.status(&b.lib).unwrap().can_restore);
}

#[test]
fn explains_why_it_cannot_build() {
  let mut b = setup();
  assert!(b.build().unwrap_err().to_string().contains("켜져 있는 스킨이 없습니다"));
  assert!(b.builder.set_game(b.dir.path()).unwrap_err().to_string().contains("D2R.exe"));
  b.add("표", &[("global/excel/misc.txt", "1")]);
  b.add("그림", &[("hd/a", "1")]);
  assert_eq!(b.builder.status(&b.lib).unwrap().risky, ["표"]);
}

#[test]
fn remembers_the_folder_and_name() {
  let mut b = setup();
  b.builder.set_name("MyMod").unwrap();
  assert!(b.builder.set_name("내 모드").is_err());
  let s = Builder::open(&b.dir.path().join("lib")).status(&b.lib).unwrap();
  assert_eq!((s.name.as_str(), s.game.is_some()), ("MyMod", true));
}

/// 실제 스킨으로 시간을 잰다: MODCUBE_REAL=<폴더> cargo test --release -p modcube-build -- --ignored --nocapture
#[test]
#[ignore = "실제 스킨이 필요하다"]
fn builds_real_skins() {
  let mut b = setup();
  let i = b.lib.inspect(Path::new(&std::env::var("MODCUBE_REAL").unwrap()), &Vec::new).unwrap();
  let all: Vec<_> = i.candidates.iter().enumerate().map(|(index, c)| Choice { index, name: c.name.clone(), replace: false, places: vec![] }).collect();
  b.lib.import(i.id, &all).unwrap();
  for _ in 0..3 {
    println!("{:?}", b.build().unwrap());
  }
  let t = std::time::Instant::now();
  println!("{:?} {:?}", b.state(), t.elapsed());
}
