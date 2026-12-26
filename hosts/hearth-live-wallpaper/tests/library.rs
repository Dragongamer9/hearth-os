//! What the list finds, and what it refuses.
use hearth_live_wallpaper::library::{Library, clean_options, plain};
use hearth_live_wallpaper::settings::Settings;
use hearth_live_wallpaper::turns::List;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

struct Dir(PathBuf);
impl Dir { fn new(n: &str) -> Self { let p = std::env::temp_dir().join(format!("hlw-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&p); std::fs::create_dir_all(&p).unwrap(); Dir(p.canonicalize().unwrap()) } }
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn put(p: PathBuf, b: &str) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, b).unwrap(); }
fn map(v: Value) -> Map<String, Value> { v.as_object().unwrap().clone() }

/// A PC with Debian's Steam and Flatpak's, a second drive, and Wallpaper Engine on it.
fn pc(home: &Path) -> Library {
    let deb = home.join(".steam/debian-installation");
    let flat = home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam");
    let drive = home.join("drive");
    std::fs::create_dir_all(deb.join("steamapps")).unwrap();
    std::os::unix::fs::symlink(&deb, home.join(".steam/steam")).unwrap();
    put(deb.join("steamapps/libraryfolders.vdf"), &format!("\"libraryfolders\"\n{{\n\"1\"\n{{\n\"path\"  \"{}\"\n}}\n}}", drive.display()));
    let w = |l: &Path, id: &str| l.join("steamapps/workshop/content/431960").join(id);
    put(w(&drive, "11").join("project.json"), r#"{"title":"One <script>x</script>","type":"Video","file":"a.mp4","general":{"properties":{"b":{"order":2,"type":"slider","min":0,"max":5,"value":1,"text":"Big"},"a":{"order":1,"type":"bool","value":true},"f":{"type":"file"}}}}"#);
    put(w(&drive, "11").join("a.mp4"), "x");
    put(w(&flat, "12").join("project.json"), r#"{"type":"web","file":"index.html"}"#);
    put(w(&flat, "12").join("index.html"), "x");
    put(w(&drive, "13").join("project.json"), r#"{"title":"P","type":"application","file":"a.exe"}"#);
    put(w(&drive, "14").join("project.json"), r#"{"title":"Out","type":"video","file":"../11/a.mp4"}"#);
    put(w(&drive, "15").join("project.json"), r#"{"title":"Link","type":"web","file":"index.html"}"#);
    std::os::unix::fs::symlink("/etc/passwd", w(&drive, "15").join("index.html")).unwrap();
    put(w(&drive, "16").join("project.json"), r#"{"title":"Mine","dependency":"11","preset":{"b":4}}"#);
    std::fs::create_dir_all(drive.join("steamapps/common/wallpaper_engine/assets")).unwrap();
    Library::new(home)
}
#[test]
fn every_steam_library_once() {
    let d = Dir::new("libs");
    let l = pc(&d.0);
    assert_eq!(l.libraries.len(), 3, "{:?}", l.libraries);
    let v = l.list(&[]);
    let ids: Vec<_> = v["wallpapers"].as_array().unwrap().iter().map(|w| w["id"].as_str().unwrap().to_string()).collect();
    assert_eq!(ids.iter().filter(|i| *i == "11").count(), 1);
    for i in ["11", "12", "13", "14", "15", "16"] { assert!(ids.contains(&i.to_string()), "{i} missing from {ids:?}"); }
    assert_eq!(v["wallpaper_engine"]["installed"], json!(true));
}
#[test]
fn what_cant_play_says_why() {
    let d = Dir::new("why");
    let l = pc(&d.0);
    let why = |i: &str| l.find(i).unwrap().why_not.unwrap_or_default();
    assert!(why("13").contains("Windows program"));
    assert!(why("14").contains("missing"), "a file outside its folder is never opened");
    assert!(why("15").contains("missing"), "nor through a link");
    assert_eq!(why("11"), "");
    let p = l.find("16").unwrap();
    assert_eq!((p.kind, p.preset["b"].clone(), p.base.file_name().unwrap().to_str()), ("video", json!(4), Some("11")));
    for bad in ["../11", "11/../12", "", "we:../x", "99", "relative.mp4", "/", "/etc"] { assert!(l.find(bad).map(|i| i.why_not.is_some()).unwrap_or(true), "{bad}"); }
    assert!(l.find(d.0.to_str().unwrap()).is_err(), "never the whole home folder");
}
#[test]
fn text_from_strangers_is_plain() {
    assert_eq!(plain("a <img src=x onerror=1> b\n\u{7}c", 99), "a b c");
    assert_eq!(plain(&"x".repeat(999), 5), "xxxxx");
}
#[test]
fn options_are_checked() {
    let d = Dir::new("opts");
    let i = pc(&d.0).find("11").unwrap();
    assert_eq!(i.options.iter().map(|o| o["name"].as_str().unwrap()).collect::<Vec<_>>(), ["a", "b"], "in order, and no file option");
    assert!(clean_options(&i, &map(json!({"a": false, "b": 4.5}))).is_ok());
    for bad in [json!({"b": 6}), json!({"a": "yes"}), json!({"zzz": 1}), json!({"b": null})] { assert!(clean_options(&i, &map(bad.clone())).is_err(), "{bad}"); }
}
#[test]
fn settings_stay_and_never_change_by_themselves() {
    let d = Dir::new("set");
    let f = d.0.join("s.json");
    let mut s = Settings::load(f.clone());
    assert!(!f.exists(), "looking writes nothing");
    assert_eq!((s.wanted("DP-1"), s.get("sound"), s.get("pause_on_battery")), (None, json!(false), json!(true)));
    s.play(None, Some("11")).unwrap();
    s.play(Some("DP-2"), Some("12")).unwrap();
    s.play(Some("DP-3"), None).unwrap();
    assert_eq!([s.wanted("DP-1"), s.wanted("DP-2"), s.wanted("DP-3")], [Some("11".into()), Some("12".into()), None]);
    s.set(None, &map(json!({"fps": 60}))).unwrap();
    s.set(Some("11"), &map(json!({"volume": 10}))).unwrap();
    assert!(s.set(None, &map(json!({"fps": 9999}))).is_err() && s.set(None, &map(json!({"nope": 1}))).is_err());
    s.set_options("11", Some(&map(json!({"b": 2})))).unwrap();
    s.set_options("11", Some(&map(json!({"a": false})))).unwrap();
    // another program's own key in the same file is kept
    let mut raw: Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
    raw["later"] = json!({"x": 1});
    std::fs::write(&f, raw.to_string()).unwrap();
    s.favorite("12", true).unwrap();
    let mut t = Settings::load(f.clone());
    assert_eq!((t.get("fps"), t.of("11", "volume"), t.of("12", "volume"), t.map["later"]["x"].clone()), (json!(60), json!(10), json!(50), json!(1)));
    assert_eq!((t.options("11"), t.favorites()), (map(json!({"a": false, "b": 2})), vec!["12".to_string()]));
    // a value from a newer version, or typed by hand, that can't be used: the default is used, the file isn't touched
    let mut raw: Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
    raw["fps"] = json!("fast");
    std::fs::write(&f, raw.to_string()).unwrap();
    assert_eq!(Settings::load(f.clone()).get("fps"), json!(30));
    assert!(std::fs::read_to_string(&f).unwrap().contains("fast"));
    // a list for one screen, and choosing one wallpaper ends it
    t.set_list("DP-1", Some(&List { items: vec!["11".into(), "12".into()], minutes: 10, shuffle: true })).unwrap();
    assert!(t.set_list("DP-1", Some(&List::default())).is_err());
    assert_eq!(t.list("DP-1").unwrap().minutes, 10);
    t.play(Some("DP-1"), Some("12")).unwrap();
    assert_eq!((t.list("DP-1"), t.wanted("DP-1")), (None, Some("12".into())));
    // damaged: put back from the copy, not from defaults
    std::fs::write(&f, "{\"all\": ").unwrap();
    assert!(Settings::load(f).wanted("DP-9").is_some());
}
