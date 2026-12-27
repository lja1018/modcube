use modcube_merge::{Broken, Cell, Merged, Picks, is_strings, settled, strings, without};
use serde_json::Value;

const BASE: &str = "\u{feff}[\r\n  {\r\n    \"id\": 1,\r\n    \"Key\": \"sword\",\r\n    \"enUS\": \"Sword\",\r\n    \"koKR\": \"검\"\r\n  }, // 메모\r\n  {\r\n    \"id\": 2,\r\n    \"Key\": \"rune\",\r\n    \"enUS\": \"\\uE01DRune\",\r\n    \"koKR\": \"룬\"\r\n  }\r\n]\r\n";

fn file(entries: &[&str]) -> String {
  format!("[{}]", entries.join(","))
}

fn merge(skins: &[&str]) -> Merged {
  merge_with(skins, &[])
}

fn merge_with(skins: &[&str], picks: &[(usize, &str)]) -> Merged {
  let picks = picks.iter().map(|(n, text)| (*n, text.to_string())).collect();
  strings(Some(BASE.as_bytes()), &skins.iter().map(|s| s.as_bytes()).collect::<Vec<_>>(), &picks).unwrap()
}

/// 결과가 주석을 모르는 일반 JSON 으로도 읽히는지 함께 본다
fn parse(m: &Merged) -> Vec<Value> {
  let text = String::from_utf8(m.bytes.clone()).unwrap().replace(" // 메모", "");
  serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap()
}

#[test]
fn keeps_what_each_skin_changed_and_leaves_the_rest_untouched() {
  let a = BASE.replace("\"검\"", "\"칼\"");
  let b = BASE.replace("\"Sword\"", "\"Blade\"").replace("\"룬\"", "\"룬!\"");
  let m = merge(&[&a, &b]);
  let want = BASE.replace("\"검\"", "\"칼\"").replace("\"Sword\"", "\"Blade\"").replace("\"룬\"", "\"룬!\"");
  assert_eq!(String::from_utf8(m.bytes).unwrap(), want);
  assert!(m.conflicts.is_empty());
}

#[test]
fn is_byte_for_byte_the_original_when_nothing_changed() {
  // 표기만 다른 것(\uE01D)과 빠진 문구는 바꾼 것이 아니다
  let same = BASE.replace("\\uE01D", "\u{e01d}").replace("\r\n", "\n");
  let missing = file(&[r#"{"id":1,"Key":"sword","koKR":"검"}"#]);
  assert_eq!(merge(&[&same, &missing]).bytes, BASE.as_bytes());
}

#[test]
fn reports_the_same_place_changed_differently_and_uses_the_lower_skin() {
  let to = |v: &str| BASE.replace("\"검\"", &format!("\"{v}\""));
  let m = merge(&[&to("가"), BASE, &to("나")]);
  assert_eq!(parse(&m)[0]["koKR"], "나");
  let values = vec![Some("가".into()), None, Some("나".into())];
  assert_eq!(m.conflicts, [Cell { key: "sword".into(), field: "koKR".into(), original: Some("검".into()), values }]);
  assert!(merge(&[&to("가"), &to("가")]).conflicts.is_empty());
}

#[test]
fn adds_new_entries_and_renumbers_clashing_ids() {
  let a = file(&[r#"{"id":9,"Key":"mine","koKR":"가"}"#, r#"{"id":10,"Key":"both","koKR":"같음","enUS":"A"}"#]);
  let b = file(&[r#"{"id":9,"Key":"yours","koKR":"나"}"#, r#"{"id":11,"Key":"both","koKR":"같음","enUS":"B"}"#, r#"{"id":1,"Key":"other","koKR":"다"}"#]);
  let m = merge(&[&a, &b]);
  let all: Vec<_> = parse(&m).iter().map(|e| (e["id"].as_u64().unwrap(), e["Key"].as_str().unwrap().to_string())).collect();
  let want = [(1, "sword"), (2, "rune"), (9, "mine"), (10, "both"), (300_000, "yours"), (300_001, "other")];
  assert_eq!(all, want.map(|(id, k)| (id, k.to_string())));
  assert_eq!(m.conflicts.iter().map(|c| (c.key.as_str(), c.field.as_str(), &c.original)).collect::<Vec<_>>(), [("both", "enUS", &None)]);
  assert_eq!(parse(&m)[3]["enUS"], "B");
}

#[test]
fn finds_an_entry_by_name_when_its_number_differs_and_adds_missing_languages() {
  let a = file(&[r#"{"id":77,"Key":"rune","koKR":"룬2","jaJP":"ルーン"}"#]);
  let all = parse(&merge(&[&a, BASE]));
  assert_eq!(all.len(), 2);
  assert_eq!((&all[1]["id"], &all[1]["koKR"], &all[1]["jaJP"]), (&2.into(), &"룬2".into(), &"ルーン".into()));
}

#[test]
fn keeps_a_name_a_skin_uses_twice() {
  let twice = file(&[r#"{"id":20,"Key":"x","koKR":"1"}"#, r#"{"id":21,"Key":"x","koKR":"2"}"#]);
  let swapped = file(&[r#"{"id":21,"Key":"x","koKR":"2"}"#, r#"{"id":20,"Key":"x","koKR":"1"}"#]);
  let m = merge(&[&twice, &swapped]);
  assert_eq!(parse(&m).len(), 4);
  assert!(m.conflicts.is_empty(), "나온 순서가 달라도 번호가 같은 것끼리 짝이다");
}

#[test]
fn reads_comments_and_spare_commas() {
  let a = "[ // 한글 주석\n /* 여러\n줄 */ {\"id\":1,\"Key\":\"sword\",\"koKR\":\"// \\\"칼\\\"\",},,\n]";
  assert_eq!(parse(&merge(&[a, BASE]))[0]["koKR"], "// \"칼\"");
}

#[test]
fn merges_a_file_the_game_does_not_have() {
  let (a, b) = (file(&[r#"{"id":1,"Key":"a","koKR":"가"}"#]), file(&[r#"{"id":2,"Key":"b","koKR":"나"}"#]));
  let m = strings(None, &[a.as_bytes(), b.as_bytes()], &Picks::new()).unwrap();
  assert_eq!(parse(&m).len(), 2);
  assert!(m.bytes.starts_with("\u{feff}[\r\n  {\r\n    \"id\": 1,".as_bytes()) && m.bytes.ends_with(b"\r\n  }\r\n]\r\n"));
}

#[test]
fn says_which_file_is_broken_and_where() {
  let fail = |s: &[u8]| strings(Some(BASE.as_bytes()), &[BASE.as_bytes(), s], &Picks::new()).unwrap_err();
  let at = |line| Broken { skin: Some(1), line };
  assert_eq!(fail(b"[\n{\"id\":1,\"Key\":\"a\"\n\"koKR\":\"b\"}]"), at(3));
  assert_eq!(fail(b"[\n\"\xff\"]"), at(2));
  for bad in ["", "{}", "[", "[{}]", "[] x", "[/*", r#"[{"id":1,"Key":"a\"#, r#"[{"id":1,"Key":"\u12"}]"#, r#"[{"id":1,"Key":"\u가나"}]"#, r#"[{"id":1,"Key":"a","koKR":[1]}]"#] {
    assert_eq!(fail(bad.as_bytes()).skin, Some(1), "{bad}");
  }
  assert_eq!(strings(Some(b"x"), &[], &Picks::new()).unwrap_err().skin, None);
}

#[test]
fn knows_which_files_it_can_merge() {
  assert!(is_strings("local/lng/strings/ui.json") && is_strings("local/lng/strings-legacy/ui.json"));
  assert!(!is_strings("local/lng/strings/metadata/x.json") && !is_strings("hd/items/items.json") && !is_strings("local/lng/strings/a.txt"));
}

#[test]
fn uses_the_picked_value() {
  let a = BASE.replace("\"검\"", "\"\\uE01D가\"").replace("\"룬\"", "\"룬1\"");
  let b = BASE.replace("\"검\"", "\"나\"").replace("\"룬\"", "\"룬2\"");
  let ko = |picks: &[(usize, &str)]| parse(&merge_with(&[&a, &b], picks)).iter().map(|e| e["koKR"].as_str().unwrap().to_string()).collect::<Vec<_>>();
  assert_eq!(ko(&[]), ["나", "룬2"]);
  assert_eq!(ko(&[(1, "룬1")]), ["나", "룬1"]);
  let typed = "\"직접\" \\ 쓴\n글\t\u{1}";
  assert_eq!(ko(&[(0, typed)]), [typed, "룬2"]);
  assert_eq!(merge_with(&[&a, &b], &[(0, "검"), (1, "룬")]).bytes, BASE.as_bytes(), "모두 원본을 고르면 원본과 같다");
  let kept = merge_with(&[&a, &b], &[(0, "\u{e01d}가")]);
  assert!(String::from_utf8(kept.bytes).unwrap().contains("\"\\uE01D가\""), "스킨의 표기를 그대로 둔다");
  assert_eq!(kept.conflicts, merge(&[&a, &b]).conflicts, "고른 값에 따라 충돌 목록이 달라지지 않는다");
}

#[test]
fn uses_the_picked_value_in_a_new_entry() {
  let (a, b) = (file(&[r#"{"id":9,"Key":"x","koKR":"가"}"#]), file(&[r#"{"id":9,"Key":"x","koKR":"나"}"#]));
  assert_eq!(parse(&merge_with(&[&a, &b], &[(0, "가")]))[2]["koKR"], "가");
}

#[test]
fn lists_what_was_merged_without_a_conflict() {
  let a = BASE.replace("\"검\"", "\"칼\"").replace("\"룬\"", "\"룬1\"");
  let b = BASE.replace("\"Sword\"", "\"Blade\"").replace("\"룬\"", "\"룬2\"");
  let cells = settled(Some(BASE.as_bytes()), &[a.as_bytes(), b.as_bytes()]).unwrap();
  let cell = |field: &str, original: &str, values| Cell { key: "sword".into(), field: field.into(), original: Some(original.into()), values };
  assert_eq!(cells, [cell("enUS", "Sword", vec![None, Some("Blade".into())]), cell("koKR", "검", vec![Some("칼".into()), None])]);
}

#[test]
fn takes_entries_back_to_the_original() {
  let own = |id: u32, key: &str| format!("{{\"id\":{id},\"Key\":\"{key}\",\"koKR\":\"새 {key}\"}}");
  let sword = r#"{"id":1,"Key":"sword","enUS":"Blade","koKR":"칼"}"#;
  let rune = r#"{"id":2,"Key":"rune","koKR":"룬!"}"#;
  let skin = file(&[&own(7, "x"), sword, &own(8, "y"), rune, &own(9, "z"), &own(10, "w")]);
  let back = |keys: &[&str]| {
    let bytes = without(Some(BASE.as_bytes()), skin.as_bytes(), &keys.iter().copied().collect()).unwrap();
    String::from_utf8(bytes).unwrap()
  };
  assert_eq!(back(&[]), skin);
  assert_eq!(back(&["sword"]), skin.replace("Blade", "Sword").replace("칼", "검"));
  assert_eq!(back(&["x", "y"]), file(&[sword, rune, &own(9, "z"), &own(10, "w")]));
  assert_eq!(back(&["y", "z", "w"]), file(&[&own(7, "x"), sword, rune]));
  assert_eq!(back(&["z"]), file(&[&own(7, "x"), sword, &own(8, "y"), rune, &own(10, "w")]));
  let only = file(&[&own(7, "x"), &own(8, "y")]);
  assert_eq!(without(None, only.as_bytes(), &["x", "y"].into()).unwrap(), b"[]");
}
