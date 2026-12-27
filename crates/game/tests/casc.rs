//! 직접 만든 작은 CASC 저장소로 확인한다. 게임 파일은 쓰지 않는다.

use flate2::{Compression, write::ZlibEncoder};
use md5::{Digest, Md5};
use modcube_game::{Originals, Game, Pack, Storage, prepare};
use std::{fs, io::Write, path::Path};

const BUILD: &str = "00112233445566778899aabbccddeeff";

/// 조각 표가 있는 BLTE. 키는 머리의 MD5 다
fn blte(frames: &[(u8, &[u8])]) -> (Vec<u8>, [u8; 16]) {
  let (mut table, mut body) = (Vec::new(), Vec::new());
  for (mode, plain) in frames {
    let mut f = vec![*mode];
    if *mode == b'Z' {
      let mut z = ZlibEncoder::new(&mut f, Compression::default());
      z.write_all(plain).unwrap();
      z.finish().unwrap();
    } else {
      f.extend(*plain);
    }
    table.extend((f.len() as u32).to_be_bytes());
    table.extend((plain.len() as u32).to_be_bytes());
    table.extend(Md5::digest(&f));
    body.extend(f);
  }
  let mut out = b"BLTE".to_vec();
  out.extend((12 + table.len() as u32).to_be_bytes());
  out.extend((0x0f00_0000 | frames.len() as u32).to_be_bytes());
  out.extend(table);
  let key = Md5::digest(&out).into();
  out.extend(body);
  (out, key)
}

fn sized(value: u32, body: &[u8]) -> Vec<u8> {
  [&[0xff][..], &value.to_be_bytes(), body].concat()
}

fn name(s: &str) -> Vec<u8> {
  [&[s.len() as u8][..], s.as_bytes()].concat()
}

/// 이름은 `폴더/…/파일`. 폴더마다 따로 묶는다
fn tvfs(files: &[(&str, [u8; 16])]) -> Vec<u8> {
  let (mut paths, mut spans, mut keys) = (Vec::new(), Vec::new(), Vec::new());
  for (path, key) in files {
    let mut node: Vec<u8> = Vec::new();
    for (i, part) in path.rsplit('/').enumerate() {
      let head = name(part);
      node = if i == 0 {
        [head, sized(spans.len() as u32, &[])].concat()
      } else {
        // 폴더 이름 뒤에 구분 표시(0)를 붙인다
        [head, vec![0], sized(0x8000_0000 | (node.len() as u32 + 4), &node)].concat()
      };
    }
    paths.extend(node);
    spans.push(1);
    spans.extend([0; 8]);
    spans.push(keys.len() as u8);
    keys.extend(&key[..9]);
  }
  assert!(keys.len() < 0x100);
  let mut out = b"TVFS\x01\x26\x09\x09".to_vec();
  let (p, s) = (38, 38 + paths.len());
  for n in [0, p, paths.len(), s, spans.len(), s + spans.len(), keys.len()] {
    out.extend((n as u32).to_be_bytes());
  }
  out.extend([0; 2]);
  [out, paths, spans, keys].concat()
}

struct Maker {
  data: Vec<u8>,
  entries: Vec<[u8; 18]>,
}

impl Maker {
  fn put(&mut self, (blob, key): (Vec<u8>, [u8; 16])) -> [u8; 16] {
    let mut e = [0; 18];
    e[..9].copy_from_slice(&key[..9]);
    e[10..14].copy_from_slice(&(self.data.len() as u32).to_be_bytes());
    e[14..].copy_from_slice(&(blob.len() as u32 + 30).to_le_bytes());
    self.entries.push(e);
    self.data.extend([0; 30]);
    self.data.extend(blob);
    key
  }
}

fn idx(sorted: &[[u8; 18]], added: &[[u8; 18]]) -> Vec<u8> {
  let mut b = vec![16, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 0, 4, 5, 9, 30];
  b.resize(0x20, 0);
  b.extend((sorted.len() as u32 * 18).to_le_bytes());
  b.extend([0; 4]);
  b.extend(sorted.concat());
  b.resize(b.len().next_multiple_of(0x1000), 0);
  for e in added {
    b.extend(0x8000_0001u32.to_le_bytes());
    b.extend(e);
    b.extend([0; 2]);
  }
  b.resize(b.len().next_multiple_of(0x200), 0);
  b
}

const TABLE: &[u8] = b"code\tname\r\ncap\tCap\r\n";

fn make(root: &Path) -> Game {
  let mut m = Maker { data: Vec::new(), entries: Vec::new() };
  let table = m.put(blte(&[(b'Z', &TABLE[..5]), (b'N', &TABLE[5..])]));
  let json = m.put(blte(&[(b'Z', b"[]")]));
  let sprite = m.put(blte(&[(b'N', b"SPa1")]));
  let locked = m.put(blte(&[(b'E', b"secret")]));
  let list = m.put(blte(&[(
    b'Z',
    &tvfs(&[
      ("data/global/Excel/armor.txt", table),
      ("data/hd/items/items.json", json),
      ("data/hd/ui/a.sprite", sprite),
      ("data/hd/locked.json", locked),
      ("data/hd/absent.json", [9; 16]),
      ("locales/data/x.json", json),
    ]),
  )]));
  let top = m.put(blte(&[(b'Z', &tvfs(&[("data", list)]))]));

  let hex = |k: [u8; 16]| k.iter().map(|b| format!("{b:02x}")).collect::<String>();
  let config = root.join("Data/config/00/11");
  fs::create_dir_all(&config).unwrap();
  let none = "0".repeat(32);
  let text = format!("# Build\n\nroot = {none}\nvfs-root = {none} {}\nvfs-root-size = 1 2\nvfs-1 = {none} {}\n", hex(top), hex(list));
  fs::write(config.join(BUILD), text).unwrap();
  let data = root.join("Data/data");
  fs::create_dir_all(&data).unwrap();
  fs::write(data.join("data.000"), &m.data).unwrap();
  // 마지막 항목은 나중에 더해진 자리에 둔다. 번호가 작은 예전 표는 읽지 않아야 한다
  let (added, sorted) = m.entries.split_last().unwrap();
  fs::write(data.join("0000000002.idx"), idx(sorted, &[*added])).unwrap();
  fs::write(data.join("0000000001.idx"), b"old").unwrap();
  fs::write(root.join("D2R.exe"), "").unwrap();
  fs::write(root.join(".build.info"), format!("Active!DEC:1|Build Key!HEX:16|Version!STRING:0\n1|{BUILD}|3.4.95032\n")).unwrap();
  Game::open(root).unwrap()
}

#[test]
fn reads_files_by_their_place_in_the_game() {
  let dir = tempfile::tempdir().unwrap();
  let s = Storage::open(&make(dir.path())).unwrap();
  assert_eq!(s.version(), "3.4.95032");
  assert_eq!(
    s.files().collect::<Vec<_>>(),
    ["global/excel/armor.txt", "hd/absent.json", "hd/items/items.json", "hd/locked.json", "hd/ui/a.sprite"]
  );
  assert_eq!(s.read("global/excel/armor.txt").unwrap().unwrap(), TABLE);
  assert_eq!(s.read("hd/ui/a.sprite").unwrap().unwrap(), b"SPa1");
  assert!(s.read("hd/none.json").unwrap().is_none());
  assert!(s.read("hd/locked.json").unwrap_err().to_string().contains("암호"));
  assert!(s.read("hd/absent.json").unwrap_err().to_string().contains("다운로드 안 된"));
}

#[test]
fn keeps_text_originals_after_the_game_is_gone() {
  let dir = tempfile::tempdir().unwrap();
  let game = make(&dir.path().join("game"));
  let path = dir.path().join("3.4.95032.pack");
  let made = prepare(&Storage::open(&game).unwrap(), &path).unwrap();
  assert_eq!((made.files, made.bytes), (3, fs::metadata(&path).unwrap().len()));
  assert_eq!(made.failed.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["hd/absent.json"]);
  fs::remove_dir_all(&game.path).unwrap();

  let mut p = Pack::open(&path).unwrap();
  assert_eq!(p.files().count(), 5);
  assert_eq!(p.read("global/excel/armor.txt").unwrap().unwrap(), TABLE);
  assert!(p.read("hd/ui/a.sprite").unwrap().is_none());
  assert!(!path.with_extension("tmp").exists());
}

#[test]
fn damage_is_an_error_not_a_crash() {
  let dir = tempfile::tempdir().unwrap();
  let game = make(&dir.path().join("game"));
  let archive = game.path.join("Data/data/data.000");
  let good = fs::read(&archive).unwrap();
  for at in 0..good.len() {
    let mut bad = good.clone();
    bad[at] ^= 0xff;
    fs::write(&archive, &bad).unwrap();
    if let Ok(s) = Storage::open(&game) {
      if let Ok(got) = s.read("global/excel/armor.txt") {
        assert_eq!(got.unwrap(), TABLE, "{at}");
      }
    }
  }
  fs::write(&archive, &good[..good.len() / 2]).unwrap();
  assert!(Storage::open(&game).is_err());

  fs::write(&archive, &good).unwrap();
  let path = dir.path().join("a.pack");
  prepare(&Storage::open(&game).unwrap(), &path).unwrap();
  let pack = fs::read(&path).unwrap();
  for len in [0, 39, 40, pack.len() - 1] {
    fs::write(&path, &pack[..len]).unwrap();
    assert!(Pack::open(&path).is_err(), "{len}");
  }
}

#[test]
fn keeps_one_original_per_game_version() {
  let dir = tempfile::tempdir().unwrap();
  let (game, o) = (make(&dir.path().join("game")), Originals::new(dir.path()));
  let kept = |r: &modcube_game::Report| r.kept.iter().map(|k| k.version.clone()).collect::<Vec<_>>();
  assert!(o.prepare(None).unwrap().kept.is_empty());

  let r = o.prepare(Some(&game)).unwrap();
  assert_eq!((kept(&r), r.missing, r.error), (vec!["3.4.95032".to_string()], 1, None));

  // 게임이 업데이트되면 새로 만들고 예전 것은 남긴다. 10 은 9 보다 새 버전이다
  let newer = Game { version: Some("3.10.1".into()), ..game.clone() };
  assert_eq!(kept(&o.prepare(Some(&newer)).unwrap()), ["3.10.1", "3.4.95032"]);

  // 깨진 원본은 다시 만든다
  let pack = dir.path().join("originals/3.10.1.pack");
  fs::write(&pack, "깨짐").unwrap();
  o.prepare(Some(&newer)).unwrap();
  assert!(Pack::open(&pack).is_ok());

  // 게임을 읽지 못해도 있는 원본은 쓸 수 있고, 없는 버전만 이유를 알린다
  fs::remove_dir_all(game.path.join("Data/data")).unwrap();
  assert_eq!(o.prepare(Some(&newer)).unwrap().error, None);
  let r = o.prepare(Some(&Game { version: Some("3.11.0".into()), ..game.clone() })).unwrap();
  assert!(r.error.is_some() && r.kept.len() == 2);

  o.delete("3.4.95032").unwrap();
  assert_eq!(kept(&o.report(Some(&newer)).unwrap()), ["3.10.1"]);
  assert!(o.delete("../settings").is_err() && o.delete("..").is_err());
}

/// MODCUBE_PACK=<원본.pack> MODCUBE_RAW=<다른 도구로 꺼낸 폴더: excel, strings, layouts, hd/items>
#[test]
#[ignore = "실제 게임 원본이 필요하다"]
fn matches_files_from_another_tool() {
  let env = |k: &str| std::path::PathBuf::from(std::env::var_os(k).expect(k));
  let (mut pack, raw) = (Pack::open(&env("MODCUBE_PACK")).unwrap(), env("MODCUBE_RAW"));
  let mut same = 0;
  for (dir, rel) in [("excel", "global/excel"), ("strings", "local/lng/strings"), ("layouts", "global/ui/layouts"), ("hd/items", "hd/items")] {
    for e in fs::read_dir(raw.join(dir)).unwrap().map(Result::unwrap) {
      let name = e.file_name().to_string_lossy().to_lowercase();
      if name.ends_with(".txt") || name.ends_with(".json") {
        let rel = format!("{rel}/{name}");
        assert!(pack.read(&rel).unwrap().as_deref() == Some(&fs::read(e.path()).unwrap()[..]), "{rel}");
        same += 1;
      }
    }
  }
  println!("{same}개가 똑같다");
  assert!(same > 0);
}
