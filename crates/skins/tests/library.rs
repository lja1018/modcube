use modcube_skins::{Choice, Library};
use std::{
  fs::{self, File},
  io::Write,
  path::{Path, PathBuf},
  sync::{Arc, Mutex},
};
use tempfile::TempDir;
use zip::{ZipWriter, write::SimpleFileOptions};

struct Box_ {
  dir: TempDir,
  lib: Library,
  trashed: Arc<Mutex<Vec<PathBuf>>>,
}

fn open(root: &Path, trashed: &Arc<Mutex<Vec<PathBuf>>>) -> Library {
  let t = trashed.clone();
  Library::open_with(
    root,
    Box::new(move |p| {
      t.lock().unwrap().push(p.to_path_buf());
      fs::remove_dir_all(p).unwrap();
      Ok(())
    }),
  )
  .unwrap()
}

fn setup() -> Box_ {
  let dir = tempfile::tempdir().unwrap();
  let trashed = Arc::default();
  let lib = open(&dir.path().join("lib"), &trashed);
  Box_ { lib, dir, trashed }
}

fn put(root: &Path, rel: &str, body: &str) {
  let p = root.join(rel);
  fs::create_dir_all(p.parent().unwrap()).unwrap();
  fs::write(p, body).unwrap();
}

fn zip(path: &Path, files: &[(&str, &str)]) {
  let mut z = ZipWriter::new(File::create(path).unwrap());
  for (n, body) in files {
    z.start_file(*n, SimpleFileOptions::default()).unwrap();
    z.write_all(body.as_bytes()).unwrap();
  }
  z.finish().unwrap();
}

fn pick(index: usize, name: &str) -> Choice {
  Choice { index, name: name.into(), replace: false, places: Vec::new() }
}

impl Box_ {
  /// 파일 하나짜리 스킨을 넣는다
  fn add(&mut self, name: &str, rel: &str) {
    let src = self.dir.path().join("src").join(name);
    put(&src, rel, name);
    let i = self.lib.inspect(&src, &Vec::new).unwrap();
    self.lib.import(i.id, &[pick(0, name)]).unwrap();
  }
  fn names(&self) -> Vec<String> {
    self.lib.list().unwrap().into_iter().map(|s| s.name).collect()
  }
  fn read(&self, rel: &str) -> String {
    fs::read_to_string(self.dir.path().join("lib/skins").join(rel)).unwrap()
  }
  fn left_in(&self, rel: &str) -> usize {
    fs::read_dir(self.dir.path().join("lib").join(rel)).map(|d| d.count()).unwrap_or(0)
  }
}

#[test]
fn finds_the_game_folder_in_every_layout() {
  for (at, inner) in [("a", "Foo/Foo.mpq/data/hd/x.json"), ("b", "data/global/x.json"), ("c", "local/x.json"), ("d", "deep/er/HD/x.json")] {
    let mut b = setup();
    let z = b.dir.path().join(format!("{at}.zip"));
    zip(&z, &[(inner, "1"), ("설명서.txt", "x")]);
    let i = b.lib.inspect(&z, &Vec::new).unwrap();
    assert_eq!((i.candidates.len(), i.candidates[0].name.as_str(), i.candidates[0].files), (1, at, 1), "{inner}");
    b.lib.import(i.id, &[pick(0, at)]).unwrap();
    let s = &b.lib.list().unwrap()[0];
    assert_eq!((s.files, s.enabled), (1, true), "새 스킨은 켜진 채로 들어온다");
    assert_eq!(b.left_in("importing"), 0, "임시 폴더가 남지 않는다");
  }
}

#[test]
fn offers_each_variant_and_takes_description_from_outside() {
  let mut b = setup();
  let z = b.dir.path().join("묶음.zip");
  zip(&z, &[("readme.txt", "만든이\r\n둘째 줄"), ("큰 글씨/data/hd/a", "1"), ("작은 글씨/data/hd/a", "2"), ("image.PNG", "그림")]);
  let i = b.lib.inspect(&z, &Vec::new).unwrap();
  let names: Vec<_> = i.candidates.iter().map(|c| c.name.as_str()).collect();
  assert_eq!(names, ["작은 글씨", "큰 글씨"]);
  b.lib.import(i.id, &[pick(1, "큰 글씨")]).unwrap();
  let s = &b.lib.list().unwrap()[0];
  assert_eq!((s.name.as_str(), s.description.as_str(), s.has_image), ("큰 글씨", "만든이", true));
  assert_eq!(b.read("큰 글씨/hd/a"), "1");
}

#[test]
fn explains_what_it_cannot_import() {
  let mut b = setup();
  let at = |n: &str| b.dir.path().join(n);
  zip(&at("escape.zip"), &[("../../밖.txt", "x")]);
  zip(&at("loose.zip"), &[("ohm_rune.sprite", "x")]);
  fs::write(at("broken.zip"), b"PK\x03\x04garbage").unwrap();
  fs::write(at("a.rar"), b"Rar!\x1a\x07\x00").unwrap();
  fs::write(at("a.mpq"), b"MPQ\x1a....").unwrap();
  fs::write(at("a.txt"), b"hello").unwrap();
  let cases = [("escape.zip", "안전하지 않은"), ("loose.zip", "ohm_rune.sprite"), ("broken.zip", "깨졌을 수"), ("a.rar", "rar"), ("a.mpq", "잘려"), ("a.txt", "zip, mpq 파일이나 폴더만")];
  for (file, why) in cases {
    let p = b.dir.path().join(file);
    let e = b.lib.inspect(&p, &|| vec!["hd/a.sprite".into()]).unwrap_err().to_string();
    assert!(e.contains(why), "{file}: {e}");
  }
  assert!(!b.dir.path().join("밖.txt").exists());
  assert_eq!((b.names().len(), b.left_in("importing")), (0, 0));
}

#[test]
fn puts_loose_files_where_the_game_keeps_them() {
  let mut b = setup();
  let names = || ["global/excel/misc.txt", "global/excel/base/misc.txt", "hd/ui/a.sprite"].map(String::from).to_vec();
  let z = b.dir.path().join("낱개.zip");
  zip(&z, &[("묶음/misc.txt", "표"), ("묶음/A.sprite", "그림"), ("묶음/new.sprite", "새 그림"), ("묶음/설명.url", "x"), ("묶음/readme.txt", "만든이"), ("묶음/image.png", "p")]);

  let i = b.lib.inspect(&z, &Vec::new).unwrap();
  assert!(i.needs_game && i.candidates.is_empty(), "이름 목록이 없으면 먼저 준비해야 한다");
  assert_eq!(b.left_in("importing"), 0);

  let i = b.lib.inspect(&z, &names).unwrap();
  let c = &i.candidates[0];
  let loose: Vec<_> = c.loose.iter().map(|l| (l.name.as_str(), l.folders.len())).collect();
  assert_eq!((c.name.as_str(), c.description.as_str(), i.needs_game), ("낱개", "만든이", false));
  assert_eq!(loose, [("묶음/A.sprite", 1), ("묶음/misc.txt", 2), ("묶음/new.sprite", 0)]);

  let with = |places: [Option<&str>; 3]| Choice { places: places.map(|p| p.map(String::from)).to_vec(), ..pick(0, "낱개") };
  assert!(b.lib.import(i.id, &[pick(0, "낱개")]).is_err(), "자리를 정하지 않으면 넣지 않는다");
  assert!(b.lib.import(i.id, &[with([Some("../.."), None, None])]).is_err());
  assert_eq!(b.left_in("skins"), 0);
  b.lib.import(i.id, &[with([Some("hd/ui"), Some("global/excel/base"), None])]).unwrap();
  let s = &b.lib.list().unwrap()[0];
  assert_eq!((s.files, s.has_image), (2, true));
  assert_eq!(b.read("낱개/hd/ui/A.sprite"), "그림");
  assert_eq!(b.read("낱개/global/excel/base/misc.txt"), "표");
}

#[test]
fn counts_files_left_outside_the_game_folders() {
  let mut b = setup();
  let src = b.dir.path().join("src");
  for f in ["Foo.mpq/data/hd/a", "Foo.mpq/modinfo.json", "readme.txt", "미리보기.png", "설명서.txt", "misc.txt", "new.sprite"] {
    put(&src, f, "1");
  }
  let i = b.lib.inspect(&src, &|| vec!["global/excel/misc.txt".into()]).unwrap();
  assert_eq!((i.candidates.len(), i.stray), (1, 2), "misc.txt 와 new.sprite 만 센다");
  assert!(i.candidates[0].loose.is_empty());
}

#[test]
fn reads_cp949_names_and_readme() {
  let mut b = setup();
  let z = b.dir.path().join("k.zip");
  // zip 라이브러리는 UTF-8 이름만 쓰므로, 같은 길이의 자리를 CP949 로 바꾼다
  zip(&z, &[("AAAA/hd/a", "1"), ("AAAA/readme.txt", "BBBB")]);
  let (name, _, _) = encoding_rs::EUC_KR.encode("한글");
  let mut bytes = fs::read(&z).unwrap();
  for i in 0..bytes.len() - 4 {
    if &bytes[i..i + 4] == b"AAAA" {
      bytes[i..i + 4].copy_from_slice(&name);
    }
  }
  fs::write(&z, bytes).unwrap();
  let i = b.lib.inspect(&z, &Vec::new).unwrap();
  assert_eq!(i.candidates[0].location, "한글");

  let dir = b.dir.path().join("skin");
  put(&dir, "hd/a", "1");
  fs::write(dir.join("readme.txt"), encoding_rs::EUC_KR.encode("제작 : 쿠레이어").0).unwrap();
  assert_eq!(b.lib.inspect(&dir, &Vec::new).unwrap().candidates[0].description, "제작 : 쿠레이어");
}

#[test]
fn replacing_keeps_place_state_and_missing_extras() {
  let mut b = setup();
  for n in ["가", "나", "다"] {
    b.add(n, "hd/a");
  }
  b.lib.set_enabled(&["나"], false).unwrap();
  b.lib.describe("나", "내가 쓴 설명").unwrap();
  let src = b.dir.path().join("v2");
  put(&src, "hd/new", "2");
  let i = b.lib.inspect(&src, &Vec::new).unwrap();
  assert!(b.lib.import(i.id, &[pick(0, "나")]).unwrap_err().to_string().contains("이미"));
  b.lib.import(i.id, &[Choice { index: 0, name: "나".into(), replace: true, places: Vec::new() }]).unwrap();
  assert_eq!(b.names(), ["가", "나", "다"]);
  let s = &b.lib.list().unwrap()[1];
  assert_eq!((s.enabled, s.files, s.description.as_str()), (false, 1, "내가 쓴 설명"));
  assert_eq!(b.read("나/hd/new"), "2");
  assert_eq!(b.trashed.lock().unwrap().len(), 1, "예전 것은 휴지통으로 간다");
}

#[test]
fn one_bad_name_imports_nothing() {
  let mut b = setup();
  let src = b.dir.path().join("src");
  put(&src, "a/hd/x", "1");
  put(&src, "b/hd/x", "1");
  let i = b.lib.inspect(&src, &Vec::new).unwrap();
  assert!(b.lib.import(i.id, &[pick(0, "좋음"), pick(1, "나/쁨")]).is_err());
  assert!(b.lib.import(i.id, &[pick(0, "같음"), pick(1, "같음")]).is_err());
  assert_eq!(b.left_in("skins"), 0);
}

#[test]
fn order_state_and_edits_survive_reopening() {
  let mut b = setup();
  for n in ["가", "나", "다"] {
    b.add(n, "hd/a");
  }
  b.lib.move_to(&["다"], 0).unwrap();
  b.lib.set_enabled(&["나"], false).unwrap();
  b.lib.rename("나", "라").unwrap();
  assert!(b.lib.rename("라", "가").is_err());
  assert!(b.lib.rename("라", "../밖").is_err());
  b.lib.delete(&["다"]).unwrap();
  let again = open(&b.dir.path().join("lib"), &b.trashed);
  let got: Vec<_> = again.list().unwrap().into_iter().map(|s| (s.name, s.enabled)).collect();
  assert_eq!(got, [("가".to_string(), true), ("라".to_string(), false)]);
}

#[test]
fn several_skins_change_together() {
  let mut b = setup();
  for n in ["가", "나", "다", "라", "마"] {
    b.add(n, "hd/a");
  }
  // 고른 순서가 아니라 목록 순서로 모인다
  b.lib.move_to(&["마", "나"], 0).unwrap();
  assert_eq!(b.names(), ["나", "마", "가", "다", "라"]);
  b.lib.move_to(&["나", "가"], 1).unwrap();
  assert_eq!(b.names(), ["마", "나", "가", "다", "라"]);
  b.lib.move_to(&["마", "다"], 99).unwrap();
  assert_eq!(b.names(), ["나", "가", "라", "마", "다"]);

  b.lib.set_enabled(&["나", "라"], false).unwrap();
  let on: Vec<_> = b.lib.list().unwrap().into_iter().filter(|s| s.enabled).map(|s| s.name).collect();
  assert_eq!(on, ["가", "마", "다"]);

  // 없는 스킨이 섞이면 아무것도 하지 않는다
  assert!(b.lib.move_to(&["다", "없음"], 0).is_err());
  assert!(b.lib.set_enabled(&["가", "없음"], false).is_err());
  assert!(b.lib.delete(&["가", "없음"]).is_err());
  assert_eq!(b.names(), ["나", "가", "라", "마", "다"]);
  assert!(b.lib.list().unwrap()[1].enabled);

  b.lib.delete(&["다", "나"]).unwrap();
  assert_eq!(b.names(), ["가", "라", "마"]);
  assert_eq!(b.left_in("skins"), 3);
}

#[test]
fn renaming_only_the_case_works() {
  let mut b = setup();
  b.add("runes", "hd/a");
  b.lib.rename("runes", "Runes").unwrap();
  assert_eq!(b.names(), ["Runes"]);
}

#[test]
fn description_keeps_the_rest_of_the_readme() {
  let mut b = setup();
  b.add("가", "hd/a");
  put(&b.dir.path().join("lib/skins/가"), "readme.txt", "옛 설명\r\n사용법\r\n끝");
  b.lib.describe("가", " 새\n설명 ").unwrap();
  assert_eq!(b.read("가/readme.txt"), "새 설명\r\n사용법\r\n끝");
}

#[test]
fn counts_overlaps_only_between_enabled_skins() {
  let mut b = setup();
  b.add("가", "hd/Same.json");
  b.add("나", "HD/same.json");
  b.lib.set_enabled(&["나"], false).unwrap();
  assert!(b.lib.list().unwrap()[0].overlaps.is_empty());
  b.lib.set_enabled(&["나"], true).unwrap();
  let l = b.lib.list().unwrap();
  assert_eq!((l[0].overlaps[0].name.as_str(), l[0].overlaps[0].files), ("나", 1));
}

#[test]
fn picture_is_replaced_not_piled_up() {
  let mut b = setup();
  b.add("가", "hd/a");
  let src = b.dir.path().join("예시.png");
  fs::write(&src, "p").unwrap();
  b.lib.set_picture("가", &src).unwrap();
  let jpg = b.dir.path().join("다른.JPG");
  fs::write(&jpg, "j").unwrap();
  b.lib.set_picture("가", &jpg).unwrap();
  assert_eq!(b.lib.picture("가").unwrap(), b"j");
  assert!(!b.dir.path().join("lib/skins/가/image.png").exists());
}

#[test]
fn recovers_from_interruption_and_a_broken_order_file() {
  let mut b = setup();
  b.add("가", "hd/a");
  let root = b.dir.path().join("lib");
  put(&root, "skins/.new-1-0/hd/x", "쓰다 만 것");
  fs::rename(root.join("skins/가"), root.join("skins/.old-가")).unwrap();
  fs::write(root.join("library.json"), "{깨짐").unwrap();
  let lib = open(&root, &b.trashed);
  assert_eq!(lib.list().unwrap()[0].name, "가");
  assert!(!root.join("skins/.new-1-0").exists());
  assert!(root.join("library.broken.json").exists());
}

/// 실제 스킨 폴더나 zip 으로 확인: MODCUBE_REAL=<경로> cargo test -p modcube-skins -- --ignored
#[test]
#[ignore = "실제 스킨이 필요하다"]
fn imports_real_skins() {
  let mut b = setup();
  let i = b.lib.inspect(Path::new(&std::env::var("MODCUBE_REAL").unwrap()), &Vec::new).unwrap();
  let all: Vec<_> = i.candidates.iter().enumerate().map(|(n, c)| pick(n, &c.name)).collect();
  b.lib.import(i.id, &all).unwrap();
  let l = b.lib.list().unwrap();
  for s in &l {
    println!("{:3}개 그림:{} {} | {} {:?}", s.files, s.has_image, s.name, s.description, s.overlaps.iter().map(|o| (&o.name, o.files)).collect::<Vec<_>>());
  }
  println!("스킨 {} 파일 {}", l.len(), l.iter().map(|s| s.files).sum::<usize>());
}

/// 실제 스킨의 폴더 구조를 없앤 뒤 제자리를 찾는지 확인:
/// MODCUBE_REAL=<스킨 폴더들이 든 폴더> MODCUBE_NAMES=<게임 파일 이름이 한 줄에 하나> cargo test --release -p modcube-skins -- --ignored --nocapture finds_places
#[test]
#[ignore = "실제 스킨과 게임 파일 목록이 필요하다"]
fn finds_places_for_real_skins() {
  let mut b = setup();
  let list = fs::read_to_string(std::env::var("MODCUBE_NAMES").unwrap()).unwrap();
  let names = || list.lines().map(String::from).collect::<Vec<_>>();
  let i = b.lib.inspect(Path::new(&std::env::var("MODCUBE_REAL").unwrap()), &Vec::new).unwrap();
  let all: Vec<_> = i.candidates.iter().enumerate().map(|(n, c)| pick(n, &c.name)).collect();
  b.lib.import(i.id, &all).unwrap();
  let (mut one, mut many, mut none, mut wrong) = (0, 0, 0, Vec::new());
  for s in b.lib.sources().unwrap() {
    // 이름이 같은 파일이 여럿이면 번호 폴더로 나눠 담는다
    let flat = b.dir.path().join("flat").join(&s.name);
    for (n, rel) in s.files.iter().enumerate() {
      let to = flat.join(n.to_string()).join(rel.rsplit('/').next().unwrap());
      fs::create_dir_all(to.parent().unwrap()).unwrap();
      fs::copy(s.dir.join(rel), to).unwrap();
    }
    let start = std::time::Instant::now();
    let Ok(i) = b.lib.inspect(&flat, &names) else {
      println!("맞는 이름이 없음: {} ({}개)", s.name, s.files.len());
      none += s.files.len();
      continue;
    };
    println!("{:?} {}", start.elapsed(), s.name);
    for l in &i.candidates[0].loose {
      let n: usize = l.name.split('/').next().unwrap().parse().unwrap();
      let home = modcube_skins::key(s.files[n].rsplit_once('/').unwrap().0);
      match l.folders.len() {
        0 => none += 1,
        _ if !l.folders.contains(&home) => wrong.push((s.files[n].clone(), l.folders.clone())),
        1 => one += 1,
        _ => many += 1,
      }
    }
  }
  println!("하나 {one} 여럿 {many} 없음 {none} 틀림 {}", wrong.len());
  assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn leaves_out_the_excluded_parts_only() {
  let mut b = setup();
  let src = b.dir.path().join("src/가");
  for f in ["hd/a.json", "hd/B.json", "hd/r.sprite", "hd/r.lowend.sprite"] {
    put(&src, f, "1");
  }
  b.add("가", "hd/z");
  b.add("나", "hd/b.json");
  let files = |lib: &Library| lib.sources().unwrap()[0].files.clone();
  assert_eq!(b.lib.list().unwrap()[0].overlaps.len(), 1);
  b.lib.exclude("가", vec!["hd/b.json".into(), "hd/r.sprite".into()], true).unwrap();
  let s = &b.lib.list().unwrap()[0];
  assert_eq!((s.files, s.trimmed, s.overlaps.len()), (2, true, 0));
  assert_eq!(files(&b.lib), ["hd/a.json", "hd/z"], "저해상도 그림도 함께 빠진다");
  assert_eq!(b.lib.whole("가").unwrap().files.len(), 5);

  // 이름을 바꾸거나 새 버전으로 바꾸거나 앱을 껐다 켜도 남는다
  b.lib.rename("가", "다").unwrap();
  put(&src, "hd/new", "1");
  let i = b.lib.inspect(&src, &Vec::new).unwrap();
  b.lib.import(i.id, &[Choice { index: 0, name: "다".into(), replace: true, places: Vec::new() }]).unwrap();
  let mut lib = open(&b.dir.path().join("lib"), &b.trashed);
  assert_eq!(files(&lib), ["hd/a.json", "hd/new", "hd/z"]);
  lib.exclude("다", vec!["hd/b.json".into(), "hd/r.sprite".into()], false).unwrap();
  assert_eq!((files(&lib).len(), lib.list().unwrap()[0].trimmed), (6, false));
}
