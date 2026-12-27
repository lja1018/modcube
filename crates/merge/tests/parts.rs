use modcube_merge::{Broken, MergedParts, PartKind, is_parts, is_preset, parts, preset};
use serde_json::{Value, json};

const LAYOUT: &str = r#"{
    // 메모
    "type": "Panel", "name": "Difficulty",
    "fields": { "anchor": { "x": 0.5, "y": 0.5 }, },
    "children": [
        { "type": "Button", "name": "Normal", "fields": { "rect": { "x": 1, "y": 1 }, "text": "@normal" } },
        { "type": "Button", "name": "Hell", "fields": { "rect": { "x": 1, "y": 9 }, "text": "@hell" } },
    ]
}"#;

fn merge_with(base: &str, skins: &[&str], picks: &[(usize, &str)]) -> MergedParts {
  let picks = picks.iter().map(|(n, id)| (*n, id.to_string())).collect();
  parts(Some(base.as_bytes()), &skins.iter().map(|s| s.as_bytes()).collect::<Vec<_>>(), &picks).unwrap()
}

fn merge(base: &str, skins: &[&str]) -> MergedParts {
  merge_with(base, skins, &[])
}

/// 합친 것을 한 번 더 합쳐 읽히는지 보고, 주석과 남는 쉼표를 뺀 값을 얻는다
fn parse(m: &MergedParts) -> Value {
  let text = String::from_utf8(m.bytes.clone()).unwrap();
  let lines: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect();
  let mut out = String::new();
  for c in lines.chars().filter(|c| !c.is_whitespace()) {
    if matches!(c, ']' | '}') && out.ends_with(',') {
      out.pop();
    }
    out.push(c);
  }
  serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

fn names(v: &Value) -> Vec<&str> {
  v.as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect()
}

#[test]
fn keeps_what_each_skin_changed_and_leaves_the_rest_untouched() {
  let a = LAYOUT.replace("@normal", "@easy");
  let b = LAYOUT.replace("\"y\": 9", "\"y\": 7");
  let m = merge(LAYOUT, &[&a, &b]);
  assert_eq!(String::from_utf8(m.bytes).unwrap(), LAYOUT.replace("@normal", "@easy").replace("\"y\": 9", "\"y\": 7"));
  assert!(m.conflicts.is_empty());
  // 숫자를 다시 쓰면서 생긴 작은 차이와 순서는 바꾼 것이 아니다
  let base = r#"[{"id":1,"name":"a","y":0.707106769,"n":1414892188}]"#;
  assert_eq!(merge(base, &[r#"[{"name":"a","id":1,"y":0.7071068,"n":1414892188}]"#, base]).bytes, base.as_bytes());
  assert_ne!(merge(base, &[&base.replace("188", "189"), base]).bytes, base.as_bytes());
}

#[test]
fn a_position_is_one_value() {
  let a = LAYOUT.replace("\"y\": 9", "\"y\": 7");
  let b = LAYOUT.replace("\"x\": 1, \"y\": 9", "\"x\": 5, \"y\": 9");
  let m = merge(LAYOUT, &[&a, LAYOUT, &b]);
  let c = &m.conflicts[0];
  assert_eq!((m.conflicts.len(), &c.item[..], c.field.as_deref()), (1, &["Hell".to_string()][..], Some("rect")));
  assert_eq!(c.options.iter().map(|o| (o.kind, o.skins.clone())).collect::<Vec<_>>(), [(PartKind::Original, vec![]), (PartKind::Value, vec![0]), (PartKind::Value, vec![2])]);
  assert_eq!(serde_json::from_str::<Value>(c.options[1].value.as_ref().unwrap()).unwrap(), json!({ "x": 1, "y": 7 }));
  assert_eq!(parse(&m)["children"][1]["fields"]["rect"], json!({ "x": 5, "y": 9 }));
  for (n, want) in [(0, json!({ "x": 1, "y": 9 })), (1, json!({ "x": 1, "y": 7 }))] {
    let picked = merge_with(LAYOUT, &[&a, LAYOUT, &b], &[(0, &c.options[n].id)]);
    assert_eq!((parse(&picked)["children"][1]["fields"]["rect"].clone(), &picked.conflicts), (want, &m.conflicts));
  }
}

#[test]
fn a_removed_item_stays_removed() {
  let only_hell = r#"{"type":"Panel","name":"Difficulty","fields":{"anchor":{"x":0.5,"y":0.5}},"children":[{"type":"Button","name":"Hell","fields":{"rect":{"x":1,"y":9},"text":"@hell"}}]}"#;
  let b = LAYOUT.replace("@hell", "@fire");
  let m = merge(LAYOUT, &[only_hell, &b]);
  assert!(m.conflicts.is_empty());
  assert_eq!(names(&parse(&m)["children"]), ["Hell"]);
  assert_eq!(parse(&m)["children"][0]["fields"]["text"], "@fire");
}

#[test]
fn asks_when_one_removes_what_another_changed() {
  let base = r#"[{"id":1,"name":"pillar","components":[{"type":"TransformComponent","name":"t","scale":{"y":1.0}}]},{"id":2,"name":"wall"}]"#;
  let low = base.replace("1.0", "0.4");
  let gone = r#"[{"id":2,"name":"wall"}]"#;
  let m = merge(base, &[&low, gone]);
  let c = &m.conflicts[0];
  assert_eq!((names(&parse(&m)), &c.item[..], &c.field), (vec!["wall"], &["pillar".to_string()][..], &None));
  assert_eq!(c.options.iter().map(|o| o.kind).collect::<Vec<_>>(), [PartKind::Original, PartKind::Edits, PartKind::Gone]);
  assert_eq!(serde_json::from_str::<Value>(c.options[1].value.as_ref().unwrap()).unwrap(), json!({ "scale": { "y": 0.4 } }));
  assert_eq!(parse(&merge_with(base, &[&low, gone], &[(0, &c.options[1].id)]))[0]["components"][0]["scale"]["y"], 0.4);
  assert_eq!(merge_with(base, &[&low, gone], &[(0, "original")]).bytes, base.as_bytes());
  // 순서를 바꾸면 아래쪽 스킨이 달라진다
  assert_eq!(names(&parse(&merge(base, &[gone, &low]))), ["pillar", "wall"]);
}

#[test]
fn a_preset_with_a_conflict_uses_one_whole_file() {
  let base = r#"[{"id":1,"name":"pillar","y":1.0},{"id":2,"name":"wall","y":1.0},{"id":3,"name":"roof","y":1.0}]"#;
  let run = |skins: &[&str], picks: &[(usize, &str)]| {
    let picks = picks.iter().map(|(n, id)| (*n, id.to_string())).collect();
    preset(Some(base.as_bytes()), &skins.iter().map(|s| s.as_bytes()).collect::<Vec<_>>(), &picks).unwrap()
  };
  // 한쪽은 기둥을 낮추고 지붕을 없앴고, 다른 쪽은 기둥과 벽을 없앴다
  let low = r#"[{"id":1,"name":"pillar","y":0.4},{"id":2,"name":"wall","y":1.0}]"#;
  let gone = r#"[{"id":3,"name":"roof","y":1.0}]"#;
  let m = run(&[low, base, gone], &[]);
  let c = &m.conflicts[0];
  assert_eq!((m.bytes.as_slice(), m.conflicts.len(), c.item.len(), &c.field), (gone.as_bytes(), 1, 0, &None));
  assert_eq!(c.options.iter().map(|o| (o.kind, o.skins.as_slice())).collect::<Vec<_>>(), [(PartKind::File, &[0][..]), (PartKind::File, &[2][..])]);
  assert_eq!(run(&[low, base, gone], &[(0, &c.options[0].id)]).bytes, low.as_bytes());
  assert_eq!(run(&[low, base, gone], &[(0, "예전에 고른 것")]).bytes, gone.as_bytes());

  // 충돌이 없으면 전처럼 합친다
  let roof = r#"[{"id":1,"name":"pillar","y":1.0},{"id":2,"name":"wall","y":1.0}]"#;
  let wall = base.replace("\"wall\",\"y\":1.0", "\"wall\",\"y\":0.5");
  let m = run(&[roof, &wall], &[]);
  assert!(m.conflicts.is_empty());
  assert_eq!(parse(&m), json!([{ "id": 1, "name": "pillar", "y": 1.0 }, { "id": 2, "name": "wall", "y": 0.5 }]));
}

#[test]
fn new_items_with_one_name_can_all_be_kept() {
  let base = r#"{"entities":[{"id":1,"name":"root"}]}"#;
  let with = |more: &str| format!(r#"{{"entities":[{{"id":1,"name":"root"}},{more}]}}"#);
  // root 라는 이름이 하나 더 있어도 번호로 알아본다
  let a = with(r#"{"id":7,"name":"vfx","file":"pillar"},{"id":9,"name":"root"}"#);
  let b = with(r#"{"id":8,"name":"vfx","file":"spark"},{"id":10,"name":"light"}"#);
  let m = merge(base, &[&a, &b]);
  let c = &m.conflicts[0];
  assert_eq!((m.conflicts.len(), c.options.iter().map(|o| o.kind).collect::<Vec<_>>()), (1, vec![PartKind::Value, PartKind::Value, PartKind::Both]));
  let ids = |m: &MergedParts| parse(m)["entities"].as_array().unwrap().iter().map(|e| e["id"].as_u64().unwrap()).collect::<Vec<_>>();
  assert_eq!(ids(&m), [1, 8, 9, 10]);
  assert_eq!(ids(&merge_with(base, &[&a, &b], &[(0, &c.options[0].id)])), [1, 7, 9, 10]);
  assert_eq!(ids(&merge_with(base, &[&a, &b], &[(0, "both")])), [1, 7, 8, 9, 10]);
  // 똑같이 넣었으면 하나만, 번호가 같은데 내용이 다르면 모두 넣을 수 없다
  assert_eq!(ids(&merge(base, &[&a, &a.replace("\"id\":9", "\"id\":11")])), [1, 7, 11]);
  assert_eq!(merge(base, &[&a, &a.replace("pillar", "spark")]).conflicts[0].options.len(), 2);
}

#[test]
fn joins_lists_of_files_and_item_codes() {
  let base = r#"{"dependencies":{"particles":[],"models":[{"path":"a"},{"path":"b"}]}}"#;
  let a = r#"{"dependencies":{"particles":[{"path":"x"}],"models":[{"path":"a"}]}}"#;
  let b = r#"{"dependencies":{"particles":[{"path":"y"},{"path":"X"}],"models":[{"path":"a"},{"path":"b"},{"path":"c"}]}}"#;
  let m = merge(base, &[a, b]);
  assert_eq!(parse(&m), json!({ "dependencies": { "particles": [{ "path": "X" }, { "path": "y" }], "models": [{ "path": "a" }, { "path": "c" }] } }));

  let base = r#"[{"hax":{"asset":"hand"}},{"axe":{"asset":"axe"}}]"#;
  let m = merge(base, &[&base.replace("hand", "one"), &base.replace("hand", "two").replace(":\"axe\"", ":\"big\"")]);
  assert_eq!(parse(&m), json!([{ "hax": { "asset": "two" } }, { "axe": { "asset": "big" } }]));
  assert_eq!((&m.conflicts[0].item[..], &m.conflicts[0].field), (&["hax".to_string()][..], &None));
}

#[test]
fn asks_about_the_whole_list_when_twins_do_not_match() {
  let list = |items: &[(&str, u32)]| format!("{{\"children\":[{}]}}", items.iter().map(|(n, v)| format!(r#"{{"name":"{n}","v":{v}}}"#)).collect::<Vec<_>>().join(","));
  let base = list(&[("s", 1), ("a", 1), ("s", 2)]);
  let a = list(&[("s", 1), ("a", 1)]);
  let b = list(&[("s", 1), ("a", 5), ("s", 2)]);
  let m = merge(&base, &[&a, &b]);
  assert_eq!((m.conflicts.len(), m.conflicts[0].field.as_deref()), (1, Some("children")));
  assert_eq!(m.bytes, b.as_bytes());
  // 개수가 같으면 나온 차례로 짝짓는다
  let c = list(&[("s", 1), ("a", 1), ("s", 3)]);
  let m = merge(&base, &[&b, &c]);
  assert_eq!((m.bytes, m.conflicts.len()), (list(&[("s", 1), ("a", 5), ("s", 3)]).into_bytes(), 0));
}

#[test]
fn follows_a_changed_order() {
  let list = |names: &[&str]| format!("{{\"children\":[{}]}}", names.iter().map(|n| format!(r#"{{"name":"{n}","v":1}}"#)).collect::<Vec<_>>().join(","));
  let base = list(&["a", "b", "c", "d"]);
  let moved = list(&["c", "a", "b", "d"]);
  let edited = base.replace(r#""a","v":1"#, r#""a","v":2"#);
  let m = merge(&base, &[&moved, &edited]);
  let v = parse(&m);
  assert_eq!((names(&v["children"]), &v["children"][1]["v"], m.conflicts.len()), (vec!["c", "a", "b", "d"], &json!(2), 0));
  assert_eq!(names(&parse(&merge(&base, &[&moved, &list(&["a", "d"])]))["children"]), ["a", "d"]);
  assert_eq!(merge(&base, &[&moved, &list(&["d", "c", "b", "a"])]).conflicts.len(), 1);
}

#[test]
fn puts_new_items_where_the_skin_had_them() {
  let base = "{\n  \"children\": [\n    { \"name\": \"a\" },\n    { \"name\": \"b\" }\n  ]\n}";
  let first = base.replace("{ \"name\": \"a\" }", "{ \"name\": \"x\" }, { \"name\": \"a\" }, { \"name\": \"y\" }");
  let last = base.replace("{ \"name\": \"b\" }", "{ \"name\": \"b\" }, { \"name\": \"z\" }");
  let m = merge(base, &[&first, &last]);
  assert_eq!(names(&parse(&m)["children"]), ["x", "a", "y", "b", "z"]);
  assert!(String::from_utf8(m.bytes).unwrap().contains("\n    { \"name\": \"z\" }"));
  // 모두 지우고 새로 넣은 스킨과 하나만 지운 스킨
  let none = "{\"children\":[{\"name\":\"n\"}]}";
  let m = merge(base, &[none, &base.replace("{ \"name\": \"a\" },", "")]);
  assert_eq!(names(&parse(&m)["children"]), ["n"]);
}

#[test]
fn merges_a_file_the_game_does_not_have() {
  let m = parts(None, &[br#"{"a":1,"b":1}"#, br#"{"b":2,"c":3}"#], &Default::default()).unwrap();
  assert_eq!((parse(&m), m.conflicts.len()), (json!({ "a": 1, "b": 2, "c": 3 }), 1));
}

#[test]
fn says_which_file_is_broken_and_where() {
  let broken = |skin: &str| parts(Some(b"{}"), &[b"{\"a\":1}", skin.as_bytes()], &Default::default()).unwrap_err();
  for bad in ["{\n\"a\": }", "{\n\"a\": 1 \"b\": 2}", "{\n\"a\": 01}", "{\n\"a\": nope}", "{\n\"a\": 1, \"a\": 2}", "{\n"] {
    assert_eq!(broken(bad), Broken { skin: Some(1), line: 2 }, "{bad}");
  }
  assert_eq!(broken(&"[".repeat(100_000)).skin, Some(1));
}

#[test]
fn knows_which_files_it_can_merge() {
  for ok in ["global/ui/layouts/a.json", "global/ui/layouts/controller/a.json", "hd/items/items.json"] {
    assert!(is_parts(ok), "{ok}");
  }
  for no in ["global/excel/a.json", "local/lng/strings/ui.json", "hd/a.sprite", "global/ui/a.json"] {
    assert!(!is_parts(no), "{no}");
  }
  assert!(is_preset("hd/env/preset/act3/travincal/travn.json"));
  assert!(!is_preset("hd/env/vis/a.json") && !is_preset("hd/env/preset/a.model"));
}
