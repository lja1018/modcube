use modcube_build::{Builder, Built, IdPick, Made, Pick, Picks, Review, Saved, State};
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
  fn make(&mut self, picks: Option<&Picks>) -> Result<Made> {
    self.builder.build(&self.lib, false, picks, &AtomicBool::new(false), &mut |_, _| {})
  }
  /// 충돌이 있으면 아무것도 고르지 않고 만든다
  fn build(&mut self) -> Result<Built> {
    let made = match self.make(None)? {
      Made::Conflicts(r) => self.make(Some(&Picks { fingerprint: r.fingerprint, ..Picks::default() }))?,
      made => made,
    };
    Ok(built(made))
  }
  fn review(&mut self) -> Review {
    match self.make(None).unwrap() {
      Made::Conflicts(r) => r,
      Made::Built(b) => panic!("{b:?}"),
    }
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

fn built(made: Made) -> Built {
  match made {
    Made::Built(b) => b,
    Made::Conflicts(r) => panic!("{r:?}"),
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
  let r = built(b.builder.build(&b.lib, false, None, &AtomicBool::new(false), &mut |d, t| seen.push((d, t))).unwrap());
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
  let r = built(b.builder.build(&b.lib, true, None, &AtomicBool::new(false), &mut |_, _| {}).unwrap());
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
  let e = b.builder.build(&b.lib, false, None, &cancel, &mut |_, _| cancel.store(true, Ordering::Relaxed)).unwrap_err();
  assert!(e.to_string().contains("취소"));
  assert_eq!((b.read("hd/a"), b.leftovers()), ("처음".into(), 0));
  // 만드는 도중 스킨 파일이 사라진 경우
  let gone = b.dir.path().join("lib/skins/나/hd/b");
  assert!(b.builder.build(&b.lib, false, None, &AtomicBool::new(false), &mut |_, _| drop(fs::remove_file(&gone))).is_err());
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

/// 게임 원본 보관 파일을 직접 만든다. 형식은 `crates/game/src/pack.rs`. 내용이 None 이면 이름만 있고 보관하지 못한 파일
fn put_originals(b: &Bench, files: &[(&str, Option<&[u8]>)]) {
  use md5::{Digest, Md5};
  let (mut out, mut table) = (Vec::new(), String::new());
  for (rel, body) in files {
    table += rel;
    if let Some(body) = body {
      let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
      std::io::Write::write_all(&mut z, body).unwrap();
      let blob = [b"BLTE\0\0\0\0Z", &z.finish().unwrap()[..]].concat();
      let key: String = Md5::digest(&blob)[..9].iter().map(|b| format!("{b:02x}")).collect();
      table += &format!("\t{}\t{}\t{key}", out.len(), blob.len());
      out.extend(blob);
    }
    table += "\n";
  }
  let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
  std::io::Write::write_all(&mut z, table.as_bytes()).unwrap();
  let (at, table) = (out.len() as u64, z.finish().unwrap());
  out.extend(&table);
  out.extend(at.to_be_bytes());
  out.extend((table.len() as u64).to_be_bytes());
  out.extend(Md5::digest(&table));
  out.extend(b"MCPACK01");
  put(b.dir.path(), "game/.build.info", "Active!DEC:1|Version!STRING:0\n1|3.4.95032\n");
  let dir = b.dir.path().join("lib/originals");
  fs::create_dir_all(&dir).unwrap();
  fs::write(dir.join("3.4.95032.pack"), out).unwrap();
}

const UI: &str = "local/lng/strings/ui.json";

fn words(en: &str, ko: &str) -> String {
  format!(r#"[{{"id":1,"Key":"a","enUS":"{en}","koKR":"{ko}"}}]"#)
}

#[test]
fn merges_strings_against_the_game_original() {
  let mut b = setup();
  put_originals(&b, &[(UI, Some(words("A", "가").as_bytes()))]);
  b.add("위", &[("local/lng/strings/UI.json", &words("B", "가")), ("hd/a", "1"), ("local/lng/strings/new.json", "[]")]);
  b.add("아래", &[(UI, &words("A", "나")), ("hd/a", "2"), ("local/lng/strings/new.json", "[]")]);
  let r = b.build().unwrap();
  assert_eq!(b.read(UI), words("B", "나"));
  assert_eq!((r.files, r.overlapped, r.merged, r.conflicts, r.unmerged.len()), (3, 1, 1, 0, 0), "내용이 같은 new.json 은 합친 것으로 세지 않는다");
  assert_eq!(b.state(), State::Current);

  b.add("맨 아래", &[(UI, &words("C", "나"))]);
  assert_eq!(b.build().unwrap().conflicts, 1);
  assert_eq!(b.read(UI), words("C", "나"));
  b.lib.move_to("위", 1).unwrap();
  assert_eq!(b.state(), State::Stale, "합친 파일은 가운데 스킨의 순서도 결과를 바꾼다");
}

#[test]
fn asks_about_conflicts_before_making_anything() {
  let mut b = setup();
  put_originals(&b, &[(UI, Some(words("A", "가").as_bytes()))]);
  b.add("위", &[(UI, &words("B", "나"))]);
  b.add("아래", &[(UI, &words("A", "다"))]);
  let r = b.review();
  assert_eq!((b.state(), b.leftovers()), (State::None, 0));
  let (f, c) = (&r.files[0], &r.files[0].cells[0]);
  assert_eq!((r.files.len(), f.file.as_str(), f.skins.as_slice(), f.cells.len()), (1, UI, &["위".to_string(), "아래".into()][..], 1));
  assert_eq!((c.original.as_deref(), c.values.as_slice()), (Some("가"), &[Some("나".to_string()), Some("다".into())][..]));
  let settled = b.builder.settled(&b.lib).unwrap();
  assert_eq!((settled.len(), settled[0].cells.len(), settled[0].cells[0].field.as_str()), (1, 1, "enUS"));

  // 화면이 보내는 모양 그대로 읽는다
  let picks = |fingerprint: &str| serde_json::from_value::<Picks>(serde_json::json!({ "fingerprint": fingerprint, "files": { UI: { "0": { "text": "직접", "hand": true } } } })).unwrap();
  assert!(b.make(Some(&picks("예전"))).unwrap_err().to_string().contains("바뀌었습니다"));
  assert_eq!(built(b.make(Some(&picks(&r.fingerprint))).unwrap()).conflicts, 1);
  assert_eq!((b.read(UI), b.state()), (words("B", "직접"), State::Current));
}

/// 첫 파일의 충돌에서 고른 것
fn pick(r: &Review, all: &[(usize, &str, bool)]) -> Picks {
  let picked = all.iter().map(|(n, text, hand)| (*n, Pick { text: text.to_string(), hand: *hand })).collect();
  Picks { fingerprint: r.fingerprint.clone(), files: [(r.files[0].file.clone(), picked)].into(), ..Picks::default() }
}

fn saved(text: Option<&str>, hand: bool) -> Option<Saved> {
  Some(Saved { text: text.map(Into::into), hand })
}

/// 첫 파일의 (언어, 전에 해결한 방법)
fn known(r: &Review) -> Vec<(&str, Option<Saved>)> {
  let f = &r.files[0];
  f.cells.iter().enumerate().map(|(n, c)| (c.field.as_str(), r.saved[&f.file].get(&n).cloned())).collect()
}

#[test]
fn remembers_how_conflicts_were_solved() {
  let mut b = setup();
  put_originals(&b, &[(UI, Some(words("A", "가").as_bytes()))]);
  b.add("위", &[(UI, &words("B", "나"))]);
  b.add("아래", &[(UI, &words("C", "다"))]);
  let r = b.review();
  assert_eq!(known(&r), [("enUS", None), ("koKR", None)]);

  // 만들지 못하면 저장하지 않는다
  let picks = pick(&r, &[(1, "다", true)]);
  assert!(b.builder.build(&b.lib, false, Some(&picks), &AtomicBool::new(true), &mut |_, _| {}).is_err());
  assert_eq!(known(&b.review()), [("enUS", None), ("koKR", None)]);
  built(b.make(Some(&picks)).unwrap());
  let solved = [("enUS", saved(None, false)), ("koKR", saved(Some("다"), true))];
  assert_eq!(known(&b.review()), solved);

  // 앱을 다시 열고 스킨의 이름과 순서를 바꿔도 남아 있다
  b.builder = Builder::open(&b.dir.path().join("lib"));
  b.lib.rename("위", "새 이름").unwrap();
  b.lib.move_to("아래", 0).unwrap();
  assert_eq!(known(&b.review()), solved);

  // 후보가 달라진 문구만 새 충돌이다. 스킨을 끄면 전에 해결한 대로 돌아온다
  b.add("셋째", &[(UI, &words("D", "다"))]);
  assert_eq!(known(&b.review()), [("enUS", None), ("koKR", saved(Some("다"), true))]);
  b.build().unwrap();
  b.lib.set_enabled("셋째", false).unwrap();
  assert_eq!(known(&b.review())[0], solved[0]);
}

#[test]
fn tells_apart_identical_entries_in_one_file() {
  let mut b = setup();
  let twice = |ko: &str| format!(r#"[{{"id":1,"Key":"a","koKR":"{ko}"}},{{"id":2,"Key":"a","koKR":"{ko}"}}]"#);
  put_originals(&b, &[(UI, Some(twice("가").as_bytes()))]);
  b.add("위", &[(UI, &twice("나"))]);
  b.add("아래", &[(UI, &twice("다"))]);
  let picks = pick(&b.review(), &[(1, "나", false)]);
  built(b.make(Some(&picks)).unwrap());
  assert_eq!(known(&b.review()), [("koKR", saved(None, false)), ("koKR", saved(Some("나"), false))]);
}

#[test]
fn restoring_a_mod_with_other_choices_is_stale() {
  let mut b = setup();
  put_originals(&b, &[(UI, Some(words("A", "가").as_bytes()))]);
  b.add("위", &[(UI, &words("A", "나"))]);
  b.add("아래", &[(UI, &words("A", "다"))]);
  let r = b.review();
  for text in ["처음", "다음"] {
    built(b.make(Some(&pick(&r, &[(0, text, true)]))).unwrap());
    assert_eq!(b.state(), State::Current);
  }
  b.builder.restore().unwrap();
  assert_eq!((b.read(UI), b.state()), (words("A", "처음"), State::Stale));
  b.builder.restore().unwrap();
  assert_eq!((b.read(UI), b.state()), (words("A", "다음"), State::Current));
}

#[test]
fn uses_the_lower_skin_whole_until_the_original_is_ready() {
  let mut b = setup();
  b.add("위", &[(UI, &words("B", "가"))]);
  b.add("아래", &[(UI, &words("A", "나"))]);
  let r = b.build().unwrap();
  assert_eq!((b.read(UI), r.merged, r.overlapped), (words("A", "나"), 0, 1));
  assert_eq!((r.unmerged[0].files.as_slice(), r.unmerged[0].reason.contains("준비되지 않았습니다")), (&[UI.to_string()][..], true));
  assert_eq!(b.state(), State::Current);

  put_originals(&b, &[(UI, Some(words("A", "가").as_bytes()))]);
  assert_eq!(b.state(), State::Stale, "원본이 준비되면 다시 만들어 합칠 수 있다");
  assert_eq!(b.build().unwrap().merged, 1);

  // 깨진 원본은 없는 것과 같다
  fs::write(b.dir.path().join("lib/originals/3.4.95032.pack"), "x").unwrap();
  assert_eq!(b.build().unwrap().unmerged.len(), 1);
  assert_eq!(b.state(), State::Stale);
}

#[test]
fn says_why_a_file_could_not_be_merged() {
  let mut b = setup();
  put_originals(&b, &[(UI, None)]);
  let broken = "local/lng/strings/bad.json";
  b.add("위", &[(UI, "[]"), (broken, "[\n{")]);
  b.add("아래", &[(UI, "[ ]"), (broken, "[]")]);
  let r = b.build().unwrap();
  let reasons: Vec<_> = r.unmerged.iter().map(|u| (u.reason.as_str(), u.files[0].as_str())).collect();
  assert_eq!(reasons, [("비교할 게임 원본에 이 파일이 빠져 있습니다", UI), ("위 스킨의 파일을 2번째 줄에서 읽지 못했습니다", broken)]);
  assert_eq!((b.read(UI), b.read(broken)), ("[ ]".into(), "[]".into()));
}

const RUNE: &str = "hd/ui/rune/el.sprite";
const RUNE_LOW: &str = "hd/ui/rune/el.lowend.sprite";

/// (파일, 고르는 스킨, 직접 골랐는지)
fn pick_images(r: &Review, all: &[(&str, &str, bool)]) -> Picks {
  let id = |file: &str, skin: &str| r.images.iter().find(|i| i.file == file).unwrap().options.iter().find(|o| o.skins.iter().any(|s| s == skin)).unwrap().id.clone();
  let images = all.iter().map(|(file, skin, hand)| (file.to_string(), IdPick { id: id(file, skin), hand: *hand })).collect();
  Picks { fingerprint: r.fingerprint.clone(), images, ..Picks::default() }
}

#[test]
fn asks_which_image_to_use_and_keeps_both_sizes_together() {
  let mut b = setup();
  b.add("위", &[(RUNE, "보라"), ("hd/ui/same.sprite", "같음"), ("hd/ui/solo.sprite", "혼자")]);
  b.add("가운데", &[("HD/ui/rune/EL.sprite", "보라"), ("hd/x.bin", "1")]);
  b.add("아래", &[(RUNE, "붉은색"), (RUNE_LOW, "작은 붉은색"), ("hd/ui/same.sprite", "같음"), ("hd/x.bin", "2")]);
  let r = b.review();
  assert!(!b.mods().join("modcube").exists());
  let [i] = r.images.as_slice() else { panic!("{r:?}") };
  assert_eq!((i.file.as_str(), i.options.iter().map(|o| o.skins.join(",")).collect::<Vec<_>>()), (RUNE, vec!["위,가운데".to_string(), "아래".into()]));
  assert_eq!((&i.base, i.saved.is_none()), (&i.options[1].id, true));

  let made = b.build().unwrap();
  assert_eq!((made.images, made.overlapped, made.files), (1, 2, 5));
  assert_eq!((b.read(RUNE), b.read(RUNE_LOW)), ("붉은색".into(), "작은 붉은색".into()));

  let r = b.review();
  built(b.make(Some(&pick_images(&r, &[(RUNE, "위", true)]))).unwrap());
  assert_eq!((b.read(RUNE), b.read("hd/ui/same.sprite"), b.read("hd/ui/solo.sprite")), ("보라".into(), "같음".into(), "혼자".into()));
  assert!(!b.mods().join("modcube/modcube.mpq/data").join(RUNE_LOW).exists(), "다른 스킨의 저해상도 그림을 섞지 않는다");
  assert_eq!(b.state(), State::Current);
}

#[test]
fn does_not_ask_when_only_the_low_size_is_missing() {
  let mut b = setup();
  b.add("위", &[(RUNE, "1"), (RUNE_LOW, "2")]);
  b.add("아래", &[(RUNE, "1")]);
  assert_eq!(built(b.make(None).unwrap()).files, 2);
  assert_eq!(b.read(RUNE_LOW), "2");
}

#[test]
fn remembers_images_until_they_change() {
  let mut b = setup();
  b.add("위", &[(RUNE, "보라")]);
  b.add("아래", &[(RUNE, "붉은색")]);
  let r = b.review();
  built(b.make(Some(&pick_images(&r, &[(RUNE, "위", true)]))).unwrap());

  b.builder = Builder::open(&b.dir.path().join("lib"));
  b.lib.rename("위", "새 이름").unwrap();
  b.lib.move_to("새 이름", 1).unwrap();
  let r = b.review();
  let old = r.images[0].saved.clone().unwrap();
  assert_eq!((old.id.as_ref(), old.hand), (Some(&r.images[0].options[1].id), true));

  b.add("셋째", &[(RUNE, "초록")]);
  assert!(b.review().images[0].saved.is_none(), "후보가 늘면 새 충돌이다");
  b.lib.set_enabled("셋째", false).unwrap();
  assert!(b.review().images[0].saved.is_some());
}

#[test]
fn refuses_images_picked_before_the_skins_changed() {
  let mut b = setup();
  b.add("위", &[(RUNE, "보라")]);
  b.add("아래", &[(RUNE, "붉은색")]);
  let r = b.review();
  let mut picks = pick_images(&r, &[(RUNE, "위", true)]);
  picks.images.get_mut(RUNE).unwrap().id = "없음".into();
  assert!(b.make(Some(&picks)).unwrap_err().to_string().contains("바뀌었습니다"));
  assert!(!b.mods().join("modcube").exists());
}

#[test]
fn previews_the_images_in_conflict() {
  let mut b = setup();
  let pixels = |c: &str| format!("SPa1\x1f\0\0\0\x01\0\0\0\x01\0\0\0\0\0\0\0\x01\0\0\0{}{c}", "\0".repeat(16));
  b.add("위", &[(RUNE, &pixels("rgba"))]);
  b.add("아래", &[(RUNE, "그림이 아님")]);
  assert!(b.builder.image(RUNE, "위").is_err());
  b.review();
  assert_eq!(b.builder.image(RUNE, "위").unwrap(), b"\x01\0\0\0\x01\0\0\0\x01\0\0\0rgba");
  assert_eq!(b.builder.image(RUNE, "아래").unwrap(), b"");
}

const CHEST: &str = "hd/objects/chest.json";

fn chest(more: &str) -> String {
  format!(r#"{{"entities":[{{"id":1,"name":"root","v":1}}{more}]}}"#)
}

#[test]
fn asks_about_parts_and_remembers_them() {
  let mut b = setup();
  put_originals(&b, &[(CHEST, Some(chest("").as_bytes()))]);
  let (up, down) = (r#",{"id":2,"name":"vfx","v":2}"#, r#",{"id":3,"name":"vfx","v":3}"#);
  b.add("위", &[(CHEST, &chest(up).replace("\"v\":1", "\"v\":9"))]);
  b.add("아래", &[(CHEST, &chest(down))]);
  let r = b.review();
  let p = &r.parts[0];
  assert_eq!((r.files.len(), r.images.len(), r.parts.len(), p.file.as_str(), p.saved.clone()), (0, 0, 1, CHEST, None));
  assert_eq!((p.options[0].skins.as_slice(), p.base == p.options[1].id), (&["위".to_string()][..], true));
  assert!(b.builder.settled(&b.lib).unwrap().is_empty(), "문구만 보여 준다");

  // 화면이 보내는 모양 그대로 읽는다
  let picks = |id: &str| serde_json::from_value::<Picks>(serde_json::json!({ "fingerprint": r.fingerprint, "files": {}, "parts": { CHEST: { "0": { "id": id, "hand": true } } } })).unwrap();
  let made = built(b.make(Some(&picks("both"))).unwrap());
  assert_eq!((made.merged, made.conflicts, made.overlapped), (1, 1, 0));
  let root = r#"{"entities":[{"id":1,"name":"root","v":9}"#;
  assert_eq!((b.read(CHEST), b.state()), (format!("{root}{up}{down}]}}"), State::Current));

  // 순서를 바꿔도 같은 충돌이고, 내용이 바뀌면 새 충돌이다
  b.lib.move_to("위", 1).unwrap();
  let saved = b.review().parts[0].saved.clone().unwrap();
  assert_eq!((saved.id.as_deref(), saved.hand), (Some("both"), true));
  b.add("맨 아래", &[(CHEST, &chest(r#",{"id":4,"name":"vfx","v":4}"#))]);
  assert_eq!(b.review().parts[0].saved, None);
  b.build().unwrap();
  assert_eq!(b.read(CHEST), format!(r#"{root},{{"id":4,"name":"vfx","v":4}}]}}"#));
}

/// 실제 스킨으로 시간을 잰다. 게임의 `strings` 폴더를 MODCUBE_STRINGS 로, 원본의 `data` 폴더를 MODCUBE_ORIGINALS 로 주면 합치는 시간까지 잰다.
/// 스킨이 여러 파일이면 PATH 처럼 이어 쓴다. MODCUBE_KEEP 을 주면 만든 모드를 지우지 않는다:
/// MODCUBE_REAL=<폴더> cargo test --release -p modcube-build -- --ignored --nocapture
#[test]
#[ignore = "실제 스킨이 필요하다"]
fn builds_real_skins() {
  let mut b = setup();
  for path in std::env::split_paths(&std::env::var_os("MODCUBE_REAL").unwrap()) {
    let i = b.lib.inspect(&path, &Vec::new).unwrap();
    let all: Vec<_> = i.candidates.iter().enumerate().map(|(index, c)| Choice { index, name: c.name.clone(), replace: false, places: vec![] }).collect();
    b.lib.import(i.id, &all).unwrap();
  }
  fn walk(dir: &Path, rel: &str, files: &mut Vec<(String, Vec<u8>)>) {
    for e in fs::read_dir(dir).unwrap().map(|e| e.unwrap()) {
      let rel = format!("{rel}{}", e.file_name().to_str().unwrap());
      if e.path().is_dir() { walk(&e.path(), &format!("{rel}/"), files) } else { files.push((rel, fs::read(e.path()).unwrap())) }
    }
  }
  let mut files = Vec::new();
  for (name, rel) in [("MODCUBE_STRINGS", "local/lng/strings/"), ("MODCUBE_ORIGINALS", "")] {
    if let Some(dir) = std::env::var_os(name) {
      walk(Path::new(&dir), rel, &mut files);
    }
  }
  if !files.is_empty() {
    // 실제 원본처럼 이름이 15만 개 있게 한다
    let names: Vec<_> = (0..150_000).map(|n| format!("hd/items/armor/some_folder/file_{n}.model")).collect();
    let kept = files.iter().map(|(rel, body)| (rel.as_str(), Some(body.as_slice())));
    put_originals(&b, &kept.chain(names.iter().map(|n| (n.as_str(), None))).collect::<Vec<_>>());
  }
  for _ in 0..3 {
    let r = b.build().unwrap();
    println!("{} ms, 파일 {}, 합침 {}, 충돌 {}, 이미지 {}, 통째로 {}, 못 합침 {:?}", r.millis, r.files, r.merged, r.conflicts, r.images, r.overlapped, r.unmerged);
  }
  let time = |what: &str, work: &mut dyn FnMut() -> usize| {
    let t = std::time::Instant::now();
    println!("{what} {} {:?}", work(), t.elapsed());
  };
  time("충돌", &mut || match b.make(None).unwrap() {
    Made::Conflicts(r) => {
      println!("이미지 {}", r.images.len());
      for i in &r.images {
        for o in &i.options {
          assert!(!b.builder.image(&i.file, &o.skins[0]).unwrap().is_empty(), "{}", i.file);
        }
      }
      println!("배치·모델 {}", r.parts.len());
      if std::env::var_os("MODCUBE_KEEP").is_some() {
        fs::write(b.dir.path().join("parts.json"), serde_json::to_vec(&r.parts).unwrap()).unwrap();
      }
      r.files.iter().map(|f| f.cells.len()).sum()
    }
    Made::Built(_) => 0,
  });
  time("자동으로 합친 곳", &mut || b.builder.settled(&b.lib).unwrap().iter().map(|f| f.cells.len()).sum());
  time("상태", &mut || b.state() as usize);
  if std::env::var_os("MODCUBE_KEEP").is_some() {
    println!("{}", b.dir.path().display());
    std::mem::forget(b);
  }
}
