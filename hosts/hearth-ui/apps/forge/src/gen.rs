//! Hearth Forge's generators (docs/mockups/checklists/forge-generators.md; boards forge-generators/01-characters.png,
//! 02-clothing.png, 03-weapons-items.png and 04-monsters.png): Characters, Clothing, Weapons & items and Monsters.
//!
//! Each makes things two ways. Random + sliders: Roll 6 runs the built-in helper (helper/forge_gen.py) on this device
//! (instant, free): weapons, items and monsters are made from parts there (monsters rigged, with their moves), and
//! characters and outfits are recipes for the anime game's character creator, drawn by the creator itself. Type it
//! (AI): Make reads the words into the sliders and sends the words to the Nvidia PC's service (Hunyuan3D), or to
//! Tripo3D with your key when the PC is off, its cost asked first. Everything made is kept in
//! ~/Hearth/Forge/<characters|clothing|weapons|items|monsters>/ with its words, locks and settings; each generator's
//! choices are remembered (forge.json, "gen.<name>"). Every character is an adult and always clothed.
//!
//! Monsters are made by AI by default (the owner, Dec 21, 2026: the parts monsters looked "fake like toys"): Roll 6
//! and Make send the settings to the Nvidia PC (POST /monsters), which makes each one start to end in its queue (a
//! concept picture, Hunyuan3D 2.1 or TRELLIS.2 with PBR textures, UniRig or Puppeteer, its moves); each finished one
//! is brought into ~/Hearth/Forge/monsters (forge_gen.py adopt) and shown as its real textured model. The parts
//! generator stays as Quick sketch: picked on the tab, or offered with Try again when the PC is off or can't.

use crate::rig;
use crate::view3d::{self, Cam, Look, Mesh};
use crate::{forge, App, Msg};
use hearth_oss::w::{self, Sz, Tg};
use hearth_ui::run;
use hearth_ui::ui::{self, t, tb};
use hearth_ui::Pal;
use iced::widget::canvas::Cache;
use iced::widget::{canvas as canvas_w, column, container, image, mouse_area, responsive, row, scrollable, Column, Row, Space};
use iced::{mouse, Color, Element, Length, Padding, Task};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

type E<'a> = Element<'a, Msg>;

/// The generators, as the tabs name them (the page names).
pub const GENS: [(&str, &str); 4] = [("characters", "Characters"), ("clothing", "Clothing"), ("weapons", "Weapons & items"), ("monsters", "Monsters")];

pub fn is_gen(page: &str) -> bool {
    GENS.iter().any(|(k, _)| *k == page)
}

#[derive(Debug, Clone)]
pub enum GMsg {
    Kinds(Option<Value>),
    Loaded(&'static str, Vec<(String, Value)>),
    Mode(&'static str),
    Words(String),
    Set(&'static str, Value),
    Toggle(&'static str, String),
    Lock(&'static str),
    Roll,
    Rolled(&'static str, run::Output),
    Make,
    WordsRead(&'static str, run::Output),
    MadeOne(&'static str, run::Output),
    TripoYes,
    TripoNo,
    Queued(&'static str, Result<Value, String>),
    Pick(String),
    Mesh(String, Option<Mesh>, Option<Value>, Option<Value>, Vec<([u16; 4], [f32; 4])>),
    Pic(String, Option<Vec<u8>>),
    Pictured(String, run::Output),
    Menu(String),
    Send(&'static str),
    Sent(Result<String, String>),
    Play(String),
    Frame,
    View(&'static str),
    Light(String),
    Turn,
    Again,
    Change(String),
    ChangeGo,
    Reroll(&'static str),
    CreatorFolder,
    CreatorPicked(Option<String>),
    SetField(&'static str, String),
    TurnMade(String, run::Output),
    PieceQueued(usize, Result<Value, String>),
    PieceAdopted(usize, run::Output),
    TurnLoaded(String, Vec<Vec<u8>>),
    DragStart,
    DragEnd,
    DragTo(f32),
    Zoom(f32),
    /// The Nvidia PC's answer to AI monsters (Roll: true), or why not.
    MonstersQueued(bool, Result<Value, String>),
    /// The fallback card's buttons: the same again, the parts generator now, or keep waiting (the PC's playing).
    TryAgain,
    QuickSketch,
    KeepWaiting,
    /// A made monster's model.glb read for the viewport (its real textures), or why it can't be.
    Full(String, Result<Arc<crate::full::Full>, String>),
    OpenViewer,
}

/// Why AI monsters can't be made right now, with what to do: Try again (when it could work again), Quick sketch (the
/// parts generator, now, from these settings), or Keep waiting (they're queued; the PC's playing).
#[derive(Debug, Clone)]
pub struct Fallback {
    pub why: String,
    pub roll: bool,
    pub retry: bool,
    pub settings: Option<Value>,
}

#[derive(Default)]
pub struct GenState {
    pub kinds: Value,
    pub items: HashMap<String, Value>,
    pub rolled: HashMap<&'static str, Vec<String>>,
    pub picked: HashMap<&'static str, String>,
    pub meshes: HashMap<String, Mesh>,
    pub rigs: HashMap<String, (Value, Value, Vec<([u16; 4], [f32; 4])>)>,
    pub caches: HashMap<String, Cache>,
    pub pics: HashMap<String, iced::widget::image::Handle>,
    pub asked: std::collections::HashSet<String>,
    pub drawing: Vec<String>,
    pub busy: Option<&'static str>,
    pub said: String,
    pub words: HashMap<&'static str, String>,
    pub play: Option<String>,
    pub t: f32,
    pub turning: bool,
    pub tripo_ask: Option<&'static str>,
    pub making: HashMap<&'static str, String>,
    pub menu: Option<String>,
    pub change: Option<String>,
    pub cache: Cache,
    pub face: bool,
    /// A drawn character's turn: its frames per look and light (turn/<look>-<light>[-still]), where it's at
    /// (in frames), the drag under way and how close (1: whole).
    pub turns: HashMap<String, Vec<iced::widget::image::Handle>>,
    pub turn_at: f32,
    pub drag: bool,
    pub last_x: Option<f32>,
    pub zoom: f32,
    /// An outfit being made by the AI, one garment per piece its words name, each worn into the same outfit.
    pub outfit: Option<OutfitJob>,
    /// AI monsters that can't be made right now: why, and Try again / Quick sketch.
    pub fallback: Option<Fallback>,
    /// The picked AI monster's model.glb itself (its real textures), by its folder, and why one couldn't be drawn.
    pub full: Option<(String, Arc<crate::full::Full>)>,
    pub full_why: HashMap<String, String>,
    /// When this window opened (seconds): a monster that failed before it isn't brought up again.
    pub since: i64,
}

pub struct OutfitJob {
    pub pieces: Vec<PieceJob>,
    pub dir: Option<String>,
    pub adopting: bool,
}

pub struct PieceJob {
    pub piece: String,
    pub word: String,
    pub id: Option<String>,
    pub done: bool,
    pub took: Option<f32>,
    pub at: std::time::Instant,
}

const TURN_FRAMES: usize = 24;

/// The picked drawn one's turn folder for the look, light and physics in use (None: not a drawn page, Textures or
/// the face).
fn turn_dir(a: &App, g: &str) -> Option<String> {
    if !matches!(g, "characters" | "clothing") || a.gn.face {
        return None;
    }
    let v = settings(a, g);
    let look = { let x = s(&v, "view"); if x.is_empty() { "real".to_string() } else { x } };
    if look == "textures" {
        return None;
    }
    let light = { let x = s(&v, "light"); if x.is_empty() { "stage".to_string() } else { x } };
    let still = settings(a, "characters").get("physics").and_then(Value::as_bool) == Some(false);
    let (d, _) = picked(a, g)?;
    Some(Path::new(d).join("turn").join(format!("{look}-{light}{}", if still { "-still" } else { "" })).to_string_lossy().to_string())
}

/// The turn for what's shown: loaded if it's drawn, else drawn by the creator (once) and then loaded.
fn want_turn(a: &mut App, g: &'static str) -> Task<Msg> {
    let Some(dir) = turn_dir(a, g) else { return Task::none() };
    if a.gn.turns.contains_key(&dir) {
        return Task::none();
    }
    let last = Path::new(&dir).join(format!("turn-{:02}.png", TURN_FRAMES - 1));
    if last.is_file() {
        if !a.gn.asked.insert(format!("{dir}#load")) {
            return Task::none();
        }
        let d2 = dir.clone();
        return Task::perform(
            forge::bg(move || (0..TURN_FRAMES).filter_map(|i| std::fs::read(Path::new(&d2).join(format!("turn-{i:02}.png"))).ok()).collect::<Vec<_>>()),
            move |b| Msg::Gen(GMsg::TurnLoaded(dir.clone(), b.unwrap_or_default())),
        );
    }
    if !a.gn.asked.insert(format!("{dir}#turn")) {
        return Task::none();
    }
    let Some((d, _)) = picked(a, g) else { return Task::none() };
    let d = d.clone();
    let name = Path::new(&dir).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
    let mut bits = name.split('-');
    let (look, light) = (bits.next().unwrap_or("real").to_string(), bits.next().unwrap_or("stage").to_string());
    let still = name.ends_with("-still");
    a.gn.said = "The character creator is turning it…".into();
    let argv = helper(&["turn", &d, "--look", &look, "--light", &light, "--physics", if still { "off" } else { "on" }], &a.pref("creatorDir", ""));
    Task::perform(run::spawn(argv), move |o| Msg::Gen(GMsg::TurnMade(dir.clone(), o)))
}

// ------------------------------------------------------------------ settings

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}
fn f(v: &Value, k: &str, d: f64) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(d)
}
fn arr<'v>(v: &'v Value, k: &str) -> Vec<&'v Value> {
    v.get(k).and_then(Value::as_array).map(|a| a.iter().collect()).unwrap_or_default()
}

/// The generator's own choices (forge.json "gen.<page>"), the defaults filled in.
pub fn settings(a: &App, g: &str) -> Value {
    let mut v = a.prefs.get(&format!("gen.{g}")).cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
    let d = match g {
        "characters" => json!({"kind": "Any", "height": 0.55, "build": 0.4, "bust": 0.45, "hips": 0.5, "variety": 0.7, "eyes": "#7fd8ff", "hair_colours": ["#eeeef2", "#1a1a26"], "extras": [], "face": "Soft", "physics": true}),
        "clothing" => json!({"style": "Goth", "material": "Satin", "pattern": "Stripes", "colours": ["#111111", "#e8e4f0", "#6b1e2e"], "frills": 0.7, "skirt": 0.3, "wear": 0.1, "pieces": {}}),
        "weapons" => json!({"group": "weapons", "kind": "Sword", "blade": "Moon steel", "guard_mat": "Gold", "grip_mat": "Leather", "rarity": 3, "element": "Ice", "length": 0.5, "width": 0.4, "curve": 0.1, "guard": 0.6, "grip": 0.4, "engraving": 0.5, "gems": 0.3}),
        _ => json!({"kind": "Spider (Taratect)", "plan": "8 legs", "skin": "Chitin", "parts": ["Extra eyes", "Fangs", "Armour plates"], "size": 0.35, "scary": 0.75, "rank": 3, "element": "None", "maker": "ai"}),
    };
    for (k, x) in d.as_object().cloned().unwrap_or_default() {
        if v.get(&k).is_none() {
            v[k] = x;
        }
    }
    v
}

fn save(a: &mut App, g: &str, v: Value) {
    if let Err(e) = a.prefs.set(&format!("gen.{g}"), v) {
        a.gn.said = e;
    }
}

fn locks(v: &Value) -> Vec<String> {
    arr(v, "locks").iter().filter_map(|x| x.as_str().map(str::to_string)).collect()
}

/// Which helper group a page rolls ("weapons" or "items" for the Weapons & items page).
fn group(a: &App, g: &str) -> String {
    if g == "weapons" {
        let v = settings(a, g);
        if s(&v, "group") == "items" { "items".into() } else { "weapons".into() }
    } else {
        g.to_string()
    }
}

fn gen_py() -> PathBuf {
    let _ = forge::helper();
    forge::data().join("forge_gen.py")
}

fn helper(args: &[&str], creator: &str) -> Vec<String> {
    let mut v = vec!["python3".to_string(), "-I".to_string(), gen_py().to_string_lossy().to_string()];
    v.extend(args.iter().map(|x| x.to_string()));
    if !creator.is_empty() {
        v.push("--creator".into());
        v.push(creator.to_string());
    }
    v
}

fn kind_dir(g: &str) -> PathBuf {
    forge::forge_dir().join(g)
}

/// The newest six in a kind's folder (what was rolled last time), each with its gen.json.
fn newest(g: &'static str) -> Vec<(String, Value)> {
    let mut out: Vec<(std::time::SystemTime, String, Value)> = Vec::new();
    for dir in if g == "weapons" { vec![kind_dir("weapons"), kind_dir("items")] } else { vec![kind_dir(g)] } {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path().join("gen.json");
            let Ok(b) = std::fs::read(&p) else { continue };
            let Ok(v) = serde_json::from_slice::<Value>(&b) else { continue };
            let at = std::fs::metadata(&p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            out.push((at, e.path().to_string_lossy().to_string(), v));
        }
    }
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.into_iter().take(6).map(|(_, p, v)| (p, v)).collect()
}

pub fn open(a: &mut App, g: &'static str) -> Task<Msg> {
    let mut t = Vec::new();
    if a.gn.since == 0 {
        a.gn.since = hearth_oss::now();
    }
    if a.gn.kinds.is_null() && a.gn.asked.insert("kinds".into()) {
        let argv = helper(&["kinds"], &a.pref("creatorDir", ""));
        t.push(Task::perform(run::spawn(argv), |o| Msg::Gen(GMsg::Kinds(o.json()))));
    }
    if !a.gn.rolled.contains_key(g) {
        t.push(Task::perform(forge::bg(move || newest(g)), move |r| Msg::Gen(GMsg::Loaded(g, r.unwrap_or_default()))));
    }
    t.push(load_for(a, g));
    Task::batch(t)
}

/// The picked one's model (its preview, rig and moves) or pictures, once.
fn load_for(a: &mut App, g: &'static str) -> Task<Msg> {
    let mut t = Vec::new();
    for d in a.gn.rolled.get(g).cloned().unwrap_or_default() {
        let path = PathBuf::from(&d);
        if matches!(g, "characters" | "clothing") {
            for f in ["picture.png", "face.png"] {
                let key = format!("{d}/{f}");
                if path.join(f).is_file() && a.gn.asked.insert(key.clone()) {
                    let p = path.join(f);
                    t.push(Task::perform(forge::bg(move || std::fs::read(&p).ok()), move |b| Msg::Gen(GMsg::Pic(key.clone(), b.flatten()))));
                }
            }
            // the outfit's own material maps (the helper takes them out of its pieces when it draws it)
            if let Some(m) = a.gn.items.get(&d).and_then(|v| v.get("maps")).and_then(Value::as_object) {
                for x in m.values() {
                    let f = s(x, "file");
                    if !f.is_empty() && Path::new(&f).is_file() && a.gn.asked.insert(f.clone()) {
                        let key = f.clone();
                        t.push(Task::perform(forge::bg(move || std::fs::read(&f).ok()), move |b| Msg::Gen(GMsg::Pic(key.clone(), b.flatten()))));
                    }
                }
            }
            if !path.join("picture.png").is_file() && !a.gn.drawing.contains(&d) && a.gn.asked.insert(format!("{d}/draw")) {
                a.gn.drawing.push(d.clone());
            }
        } else if a.gn.asked.insert(format!("{d}/preview")) {
            let d2 = d.clone();
            t.push(Task::perform(
                forge::bg(move || {
                    let rd = |f: &str| std::fs::read(Path::new(&d2).join(f)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
                    let mesh = rd("preview.json").and_then(|j| Mesh::from_preview(&j));
                    let w = rd("preview-rig.json").map(|w| rig::weights_of(&w)).unwrap_or_default();
                    (d2.clone(), mesh, rd("rig.json"), rd("moves.json"), w)
                }),
                |r| match r {
                    Some((d, m, rj, mj, w)) => Msg::Gen(GMsg::Mesh(d, m, rj, mj, w)),
                    None => Msg::Gen(GMsg::Kinds(None)),
                },
            ));
            // Show the glow off: the same model without it
            if path.join("preview-plain.json").is_file() {
                let p = path.join("preview-plain.json");
                let key = format!("{d}#plain");
                t.push(Task::perform(forge::bg(move || std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|j| Mesh::from_preview(&j))), move |m| Msg::Gen(GMsg::Mesh(key.clone(), m.flatten(), None, None, Vec::new()))));
            }
        }
    }
    t.push(draw_next(a));
    if g == "weapons" {
        t.push(held_for(a));
    }
    t.push(want_full(a, g));
    Task::batch(t)
}

/// Monsters made by AI (made: "ai" with its model.glb): the picked one's model.glb itself read for the viewport, so
/// it shows with its real textures (full.rs, as Make a model does), once; drawn by the processor it stays the preview.
fn want_full(a: &mut App, g: &str) -> Task<Msg> {
    if g != "monsters" || !hearth_ui::app::gpu_started() || crate::full::broken() {
        return Task::none();
    }
    let Some((d, it)) = picked(a, g).map(|(d, v)| (d.clone(), v.clone())) else { return Task::none() };
    if s(&it, "made") != "ai" || a.gn.full.as_ref().map(|f| f.0 == d).unwrap_or(false) || a.gn.full_why.contains_key(&d) {
        return Task::none();
    }
    let glb = Path::new(&d).join("model.glb");
    if !glb.is_file() || !a.gn.asked.insert(format!("{d}#full")) {
        return Task::none();
    }
    let key = d.bytes().fold(1469598103934665603u64, |h, c| (h ^ c as u64).wrapping_mul(1099511628211));
    let d2 = d.clone();
    Task::perform(
        forge::bg(move || -> Result<Arc<crate::full::Full>, String> {
            let b = std::fs::read(&glb).map_err(|e| format!("its model.glb couldn't be read ({e})"))?;
            crate::full::load(&b, key).map(Arc::new)
        }),
        move |r| Msg::Gen(GMsg::Full(d2.clone(), r.unwrap_or_else(|| Err("it stopped while reading".into())))),
    )
}

/// The monster settings' maker: "ai" (the Nvidia PC, the default) or "sketch" (Quick sketch: from parts, here).
fn maker(a: &App) -> String {
    let m = s(&settings(a, "monsters"), "maker");
    if m == "sketch" { m } else { "ai".into() }
}

/// AI monsters asked of the Nvidia PC's Forge service: six rolled (the locks kept) or the settings as they are, each
/// made start to end in its queue; or why not, with Try again and Quick sketch.
fn monster_ai(a: &mut App, roll: bool, from: Option<Value>) -> Task<Msg> {
    a.gn.fallback = None;
    let v = from.clone().unwrap_or_else(|| settings(a, "monsters"));
    if a.up != Some(true) {
        a.gn.said.clear();
        a.gn.fallback = Some(Fallback { why: "The Nvidia PC isn't reachable (it's off, asleep or not set up), so AI monsters can't be made right now.".into(), roll, retry: true, settings: from });
        return Task::none();
    }
    let mut v = v;
    v["roll"] = json!(hearth_oss::now() % 1_000_000_007);
    let body = json!({"settings": v, "n": if roll { 6 } else { 1 }, "roll": roll, "model": a.pref("monsterModel", "hunyuan3d-2.1"), "rigger": a.pref("monsterRigger", "unirig")});
    let b = a.base.clone();
    a.gn.said = if roll { "Asking the Nvidia PC for six monsters…".into() } else { "Asking the Nvidia PC…".into() };
    Task::perform(forge::bg(move || forge::post_json(&b, "/monsters", &body)), move |r| Msg::Gen(GMsg::MonstersQueued(roll, r.unwrap_or_else(|| Err("it stopped".into())))))
}

/// Quick sketch: the monster from parts here and now (the generator before AI): six rolled, or the settings as they
/// are.
fn quick_sketch(a: &mut App, roll: bool, from: Option<Value>) -> Task<Msg> {
    a.gn.fallback = None;
    let mut v = from.unwrap_or_else(|| settings(a, "monsters"));
    v["roll"] = json!(hearth_oss::now() % 1_000_000_007);
    let file = forge::data().join(if roll { "gen-monsters.json" } else { "gen-monsters-sketch.json" });
    if hearth_ui::settings_file::write_json(&file, &v).is_err() {
        a.gn.said = "Hearth Forge's own folder can't be written (~/.local/share/hearth/forge).".into();
        return Task::none();
    }
    a.gn.busy = Some("monsters");
    a.gn.said = "Sketching from parts…".into();
    if roll {
        let argv = helper(&["roll", "monsters", &file.to_string_lossy(), "--n", "6"], &a.pref("creatorDir", ""));
        return Task::perform(run::spawn(argv), |o| Msg::Gen(GMsg::Rolled("monsters", o)));
    }
    let argv = helper(&["make", "monsters", &file.to_string_lossy()], &a.pref("creatorDir", ""));
    Task::perform(run::spawn(argv), |o| Msg::Gen(GMsg::MadeOne("monsters", o)))
}

/// One character or outfit drawn by the creator at a time (each is the creator's own render).
/// The picked weapon in a character's hand (In a hand): its picture, drawn by the creator once and kept beside it.
fn held_for(a: &mut App) -> Task<Msg> {
    let v = settings(a, "weapons");
    let hand = s(&v, "hand");
    let Some((d, _)) = picked(a, "weapons").map(|(d, x)| (d.clone(), x.clone())) else { return Task::none() };
    if hand.is_empty() {
        return Task::none();
    }
    let who = Path::new(&hand).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
    let file = Path::new(&d).join(format!("held-{who}.png"));
    let key = file.to_string_lossy().to_string();
    if file.is_file() {
        if a.gn.asked.insert(key.clone()) {
            return Task::perform(forge::bg(move || std::fs::read(&file).ok()), move |b| Msg::Gen(GMsg::Pic(key.clone(), b.flatten())));
        }
        return Task::none();
    }
    if !a.gn.asked.insert(format!("{key}#draw")) {
        return Task::none();
    }
    a.gn.said = "The character creator is putting it in her hand…".into();
    let argv = helper(&["held", &d, &hand], &a.pref("creatorDir", ""));
    Task::perform(run::spawn(argv), |o| Msg::Gen(GMsg::MadeOne("weapons", o)))
}

fn draw_next(a: &mut App) -> Task<Msg> {
    if a.gn.drawing.first().map(|d| a.gn.asked.contains(&format!("{d}/drawing"))).unwrap_or(true) {
        return Task::none();
    }
    let d = a.gn.drawing[0].clone();
    a.gn.asked.insert(format!("{d}/drawing"));
    let argv = helper(&["picture", &d, "--size", "600x900"], &a.pref("creatorDir", ""));
    Task::perform(run::spawn(argv), move |o| Msg::Gen(GMsg::Pictured(d.clone(), o)))
}

fn picked<'a>(a: &'a App, g: &str) -> Option<(&'a String, &'a Value)> {
    let gk = GENS.iter().find(|(k, _)| *k == g).map(|(k, _)| *k)?;
    let d = a.gn.picked.get(gk).or_else(|| a.gn.rolled.get(gk).and_then(|r| r.first()))?;
    a.gn.items.get(d).map(|v| (d, v))
}

// ------------------------------------------------------------------ update

pub fn update(a: &mut App, m: GMsg) -> Task<Msg> {
    let g: &'static str = GENS.iter().map(|(k, _)| *k).find(|k| *k == a.page).unwrap_or("weapons");
    match m {
        GMsg::Kinds(v) => {
            if let Some(v) = v {
                a.gn.kinds = v;
            }
        }
        GMsg::Loaded(gg, list) => {
            let ds: Vec<String> = list.iter().map(|(d, _)| d.clone()).collect();
            for (d, v) in list {
                a.gn.items.insert(d, v);
            }
            a.gn.rolled.insert(gg, ds);
            return load_for(a, gg);
        }
        GMsg::Mode(md) => {
            let mut v = settings(a, g);
            v["mode"] = json!(md);
            save(a, g, v);
        }
        GMsg::Words(x) => {
            a.gn.words.insert(g, x.clone());
            let mut v = settings(a, g);
            v["words"] = json!(x);
            save(a, g, v);
        }
        GMsg::Set(k, x) => {
            a.gn.menu = None;
            let mut v = settings(a, g);
            // the weapon and item rows share the Weapons & items page: picking from one picks its group
            if g == "weapons" && k == "kind" {
                let kind = x.as_str().unwrap_or("");
                let items = arr(&a.gn.kinds, "items").iter().any(|i| i.as_str() == Some(kind));
                v["group"] = json!(if items { "items" } else { "weapons" });
            }
            if g == "monsters" && k == "kind" {
                if let Some(km) = a.gn.kinds.pointer(&format!("/monsters/{}", x.as_str().unwrap_or(""))) {
                    v["plan"] = km.get("plan").cloned().unwrap_or(Value::Null);
                    v["skin"] = km.get("skin").cloned().unwrap_or(Value::Null);
                    v["parts"] = km.get("parts").cloned().unwrap_or(json!([]));
                }
            }
            v[k] = x.clone();
            save(a, g, v);
            if g == "weapons" && k == "hand" {
                return held_for(a);
            }
            if g == "clothing" && k == "everyone" && x.as_bool() == Some(true) {
                return fit_now(a);
            }
            // Physics shown on the turning character: the turn with the swing, or held still
            if k == "physics" && (a.gn.turning || !a.gn.turns.is_empty()) {
                return want_turn(a, g);
            }
        }
        GMsg::SetField(k, x) => {
            a.gn.menu = None;
            let Some((d, _)) = picked(a, g).map(|(d, v)| (d.clone(), v.clone())) else { return Task::none() };
            let argv = helper(&["set", &d, k, &x], &a.pref("creatorDir", ""));
            return Task::perform(run::spawn(argv), move |o| Msg::Gen(GMsg::MadeOne(g, o)));
        }
        GMsg::Toggle(k, item) => {
            let mut v = settings(a, g);
            let mut list: Vec<String> = arr(&v, k).iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
            if let Some(i) = list.iter().position(|x| *x == item) {
                list.remove(i);
            } else {
                list.push(item);
            }
            v[k] = json!(list);
            save(a, g, v);
        }
        GMsg::Lock(k) => {
            let mut v = settings(a, g);
            let mut l = locks(&v);
            if let Some(i) = l.iter().position(|x| x == k) {
                l.remove(i);
            } else {
                l.push(k.to_string());
            }
            v["locks"] = json!(l);
            save(a, g, v);
        }
        GMsg::Roll => {
            if a.gn.busy.is_some() {
                return Task::none();
            }
            // monsters: six made by AI on the Nvidia PC unless Quick sketch is picked
            if g == "monsters" {
                return if maker(a) == "ai" { monster_ai(a, true, None) } else { quick_sketch(a, true, None) };
            }
            let mut v = settings(a, g);
            v["roll"] = json!(hearth_oss::now() % 1_000_000_007);
            let file = forge::data().join(format!("gen-{g}.json"));
            if hearth_ui::settings_file::write_json(&file, &v).is_err() {
                a.gn.said = "Hearth Forge's own folder can't be written (~/.local/share/hearth/forge).".into();
                return Task::none();
            }
            a.gn.busy = Some(g);
            a.gn.said = "Rolling…".into();
            let grp = group(a, g);
            let argv = helper(&["roll", &grp, &file.to_string_lossy(), "--n", "6"], &a.pref("creatorDir", ""));
            return Task::perform(run::spawn(argv), move |o| Msg::Gen(GMsg::Rolled(g, o)));
        }
        GMsg::Rolled(gg, o) => {
            a.gn.busy = None;
            let j = o.json().unwrap_or(Value::Null);
            if !o.ok || j.get("ok").and_then(Value::as_bool) != Some(true) {
                a.gn.said = format!("The roll didn't work: {}", j.get("error").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| o.why()));
                return Task::none();
            }
            let made: Vec<String> = arr(&j, "made").iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
            for d in &made {
                if let Some(v) = std::fs::read(Path::new(d).join("gen.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
                    a.gn.items.insert(d.clone(), v);
                }
            }
            a.gn.said = format!("Rolled {} · nothing paid", made.len());
            if let Some(d) = made.first() {
                a.gn.picked.insert(gg, d.clone());
            }
            a.gn.rolled.insert(gg, made);
            a.gn.play = None;
            a.gn.cache.clear();
            return load_for(a, gg);
        }
        GMsg::Pick(d) => {
            // the picked one's choices come into the left side (lock what you like, roll the rest); the words,
            // locks and how you make things stay yours
            if let Some(st) = a.gn.items.get(&d).and_then(|x| x.get("settings")).cloned().filter(Value::is_object) {
                let mut v = settings(a, g);
                for (k, x) in st.as_object().cloned().unwrap_or_default() {
                    if !matches!(k.as_str(), "locks" | "words" | "mode" | "view" | "light" | "roll" | "seed" | "name" | "_rolled" | "story" | "on" | "hand" | "everyone" | "glow" | "physics" | "maker") {
                        v[k] = x;
                    }
                }
                if g == "characters" {
                    if let Some(kr) = st.get("kind_rolled") {
                        v["kind"] = kr.clone();
                    }
                }
                if g == "weapons" {
                    let items = arr(&a.gn.kinds, "items").iter().any(|i| i.as_str() == st.get("kind").and_then(Value::as_str));
                    v["group"] = json!(if items { "items" } else { "weapons" });
                }
                save(a, g, v);
            }
            a.gn.picked.insert(g, d);
            if g == "clothing" && settings(a, g).get("everyone").and_then(Value::as_bool) == Some(true) && a.gn.items.get(a.gn.picked.get(g).map(String::as_str).unwrap_or("")).map(|x| x.get("fit").is_none()).unwrap_or(false) {
                return fit_now(a);
            }
            if g == "weapons" {
                a.gn.cache.clear();
                return held_for(a);
            }
            a.gn.play = None;
            a.gn.t = 0.0;
            a.gn.cache.clear();
            if g == "monsters" {
                return want_full(a, g);
            }
        }
        GMsg::Mesh(d, m, rj, mj, w) => {
            if let Some(m) = m {
                a.gn.meshes.insert(d.clone(), m);
            }
            if let (Some(rj), Some(mj)) = (rj, mj) {
                a.gn.rigs.insert(d.clone(), (rj, mj, w));
            }
            a.gn.caches.entry(d).or_default().clear();
            a.gn.cache.clear();
        }
        GMsg::Pic(k, b) => {
            if let Some(b) = b {
                a.gn.pics.insert(k, iced::widget::image::Handle::from_bytes(b));
            }
        }
        GMsg::Pictured(d, o) => {
            a.gn.drawing.retain(|x| *x != d);
            let j = o.json().unwrap_or(Value::Null);
            if !o.ok {
                a.gn.said = format!("The character creator couldn't draw it: {}", j.get("error").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| o.why()));
            } else if arr(&j, "made").is_empty() {
                a.gn.said = "The anime game's character creator wasn't found, so these can't be drawn yet: Find the creator…".into();
            }
            for f in ["picture.png", "face.png"] {
                a.gn.asked.remove(&format!("{d}/{f}"));
            }
            let gg: &'static str = if d.contains("/clothing/") { "clothing" } else { "characters" };
            return load_for(a, gg);
        }
        GMsg::Make => return make(a, g),
        GMsg::WordsRead(gg, o) => {
            // the words read into the sliders; then the character is made from them (the parts), or the words go
            // to the AI
            if let Some(v) = o.json().filter(Value::is_object) {
                let mut cur = settings(a, gg);
                for (k, x) in v.as_object().cloned().unwrap_or_default() {
                    if !locks(&cur).contains(&k) {
                        cur[k] = x;
                    }
                }
                save(a, gg, cur);
            }
            if gg == "monsters" {
                return if maker(a) == "ai" { monster_ai(a, false, None) } else { quick_sketch(a, false, None) };
            }
            if gg == "characters" {
                let file = forge::data().join("gen-characters.json");
                let _ = hearth_ui::settings_file::write_json(&file, &settings(a, gg));
                a.gn.busy = Some(gg);
                let argv = helper(&["make", "characters", &file.to_string_lossy()], &a.pref("creatorDir", ""));
                return Task::perform(run::spawn(argv), move |o| Msg::Gen(GMsg::MadeOne(gg, o)));
            }
            return ai_make(a, gg);
        }
        GMsg::MadeOne(gg, o) => {
            a.gn.busy = None;
            let j = o.json().unwrap_or(Value::Null);
            let Some(d) = j.get("made").and_then(Value::as_str).map(str::to_string) else {
                a.gn.said = format!("It couldn't be made: {}", j.get("error").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| o.why()));
                return Task::none();
            };
            let mut extra = Task::none();
            if let Some(v) = std::fs::read(Path::new(&d).join("gen.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
                // a character's words asked for a piece the parts don't have (a crown, a cape, a sword): made by the
                // AI now, then worn or held (after_made brings it to her)
                if gg == "characters" {
                    if let Some(ex) = v.pointer("/settings/extraPiece").filter(|x| x.is_object()).cloned() {
                        if a.gn.asked.insert(format!("piece:{d}")) {
                            extra = piece_make(a, &d, &ex);
                        }
                    }
                }
                a.gn.items.insert(d.clone(), v);
            }
            let list = a.gn.rolled.entry(gg).or_default();
            list.retain(|x| *x != d);
            list.insert(0, d.clone());
            list.truncate(6);
            a.gn.picked.insert(gg, d);
            if a.gn.said.is_empty() || a.gn.said.ends_with('…') {
                a.gn.said = "Done.".into();
            }
            // its pictures or model again (a name rolled again keeps them; a new one is drawn)
            let dd = a.gn.picked.get(gg).cloned().unwrap_or_default();
            for f in ["picture.png", "face.png", "preview", "draw", "drawing"] {
                a.gn.asked.remove(&format!("{dd}/{f}"));
            }
            if !dd.is_empty() {
                a.gn.pics.retain(|k, _| !k.starts_with(&format!("{dd}/")));
                a.gn.turns.retain(|k, _| !k.starts_with(&format!("{dd}/")));
                a.gn.asked.retain(|k| !(k.starts_with(&format!("{dd}/turn")) || k.starts_with(&format!("{dd}/map-"))));
            }
            // a picture of it in someone's hand, just drawn
            let held = format!("{dd}/held-");
            a.gn.asked.retain(|k| !(k.starts_with(&held) && !k.ends_with("#draw")));
            return Task::batch([load_for(a, gg), extra]);
        }
        GMsg::TripoYes => {
            a.gn.tripo_ask = None;
            a.gn.fallback = None;
            return tripo(a, g);
        }
        GMsg::TripoNo => a.gn.tripo_ask = None,
        GMsg::Queued(gg, r) => match r {
            Ok(j) => {
                if let Some(id) = j.get("id").and_then(Value::as_str) {
                    a.gn.making.insert(gg, id.to_string());
                    a.open = id.to_string();
                }
                a.gn.said = "On the Nvidia PC: it's in the queue.".into();
                return Task::batch([crate::ping(&a.base), crate::load_made(&a.base)]);
            }
            Err(e) => a.gn.said = format!("It couldn't be started: {e}"),
        },
        GMsg::Menu(k) => a.gn.menu = if a.gn.menu.as_deref() == Some(k.as_str()) { None } else { Some(k) },
        GMsg::Send("drop-weapon") => {
            // a monster's weapon drop, made in Weapons & items from its numbers
            let Some((_, v)) = picked(a, g) else { return Task::none() };
            let mut ws = v.pointer("/numbers/weapon/settings").cloned().unwrap_or(Value::Null);
            if ws.is_null() {
                return Task::none();
            }
            ws["name"] = v.pointer("/numbers/weapon/name").cloned().unwrap_or(Value::Null);
            let file = forge::data().join("gen-weapons-drop.json");
            let _ = hearth_ui::settings_file::write_json(&file, &ws);
            a.page = "weapons";
            a.gn.busy = Some("weapons");
            let t0 = open(a, "weapons");
            let argv = helper(&["make", "weapons", &file.to_string_lossy()], &a.pref("creatorDir", ""));
            return Task::batch([t0, Task::perform(run::spawn(argv), |o| Msg::Gen(GMsg::MadeOne("weapons", o)))]);
        }
        GMsg::Send(target) => return send(a, g, target),
        GMsg::Sent(r) => a.gn.said = r.unwrap_or_else(|e| format!("It couldn't be sent: {e}")),
        GMsg::Play(mv) => {
            a.gn.play = if a.gn.play.as_deref() == Some(mv.as_str()) { None } else { Some(mv) };
            a.gn.t = 0.0;
            a.gn.cache.clear();
        }
        GMsg::Frame => {
            a.gn.t += 0.066;
            if a.gn.turning {
                a.cam.yaw += 0.04;
                a.gn.turn_at = (a.gn.turn_at + 0.35) % TURN_FRAMES as f32;
            }
            a.gn.cache.clear();
        }
        GMsg::View(k) => {
            if k == "face" {
                a.gn.face = !a.gn.face;
            } else {
                let mut v = settings(a, g);
                v["view"] = json!(k);
                save(a, g, v);
                a.gn.cache.clear();
                return want_turn(a, g);
            }
        }
        GMsg::Light(l) => {
            a.gn.menu = None;
            let mut v = settings(a, g);
            v["light"] = json!(l);
            save(a, g, v);
            a.gn.cache.clear();
            return want_turn(a, g);
        }
        GMsg::Turn => {
            a.gn.turning = !a.gn.turning;
            return want_turn(a, g);
        }
        GMsg::PieceQueued(i, r) => match r {
            Ok(j) => {
                if let (Some(id), Some(job)) = (j.get("id").and_then(Value::as_str), a.gn.outfit.as_mut()) {
                    if let Some(p) = job.pieces.get_mut(i) {
                        p.id = Some(id.to_string());
                        p.at = std::time::Instant::now();
                    }
                }
                a.gn.said = "On the Nvidia PC: each piece in the queue.".into();
                return Task::batch([crate::ping(&a.base), crate::load_made(&a.base)]);
            }
            Err(e) => {
                a.gn.said = format!("It couldn't be started: {e}");
                if let Some(job) = a.gn.outfit.as_mut() {
                    if i < job.pieces.len() {
                        job.pieces.remove(i);
                    }
                    if job.pieces.is_empty() {
                        a.gn.outfit = None;
                    }
                }
            }
        },
        GMsg::PieceAdopted(i, o) => {
            let made = o.json().and_then(|j| j.get("made").and_then(Value::as_str).map(str::to_string));
            let mut all = false;
            if let Some(job) = a.gn.outfit.as_mut() {
                job.adopting = false;
                if let Some(p) = job.pieces.get_mut(i) {
                    p.done = true;
                    p.took = Some(p.at.elapsed().as_secs_f32());
                }
                if made.is_some() && job.dir.is_none() {
                    job.dir = made.clone();
                }
                all = job.pieces.iter().all(|p| p.done);
            }
            if all {
                a.gn.outfit = None;
            }
            let next = outfit_next(a);
            return Task::batch([Task::done(Msg::Gen(GMsg::MadeOne("clothing", o))), next]);
        }
        GMsg::TurnMade(dir, o) => {
            if !o.ok {
                let j = o.json().unwrap_or(Value::Null);
                a.gn.said = format!("The character creator couldn't turn it: {}", j.get("error").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| o.why()));
                a.gn.asked.remove(&format!("{dir}#turn"));
                a.gn.turning = false;
                return Task::none();
            }
            a.gn.said.clear();
            return want_turn(a, g);
        }
        GMsg::TurnLoaded(dir, frames) => {
            if frames.len() == TURN_FRAMES {
                a.gn.turns.insert(dir, frames.into_iter().map(iced::widget::image::Handle::from_bytes).collect());
            } else {
                a.gn.asked.remove(&format!("{dir}#load"));
                a.gn.said = "Its turn couldn't be read: Turn it to draw it again.".into();
            }
        }
        GMsg::DragStart => {
            a.gn.drag = true;
            a.gn.turning = false;
            return want_turn(a, g);
        }
        GMsg::DragEnd => a.gn.drag = false,
        GMsg::DragTo(x) => {
            if a.gn.drag {
                if let Some(l) = a.gn.last_x {
                    a.gn.turn_at -= (x - l) / 14.0;
                }
            }
            a.gn.last_x = Some(x);
        }
        GMsg::Zoom(dy) => a.gn.zoom = (a.gn.zoom.max(1.0) + dy * 0.15).clamp(1.0, 3.0),
        GMsg::MonstersQueued(roll, r) => match r {
            Ok(j) if j.get("ok").and_then(Value::as_bool) == Some(true) => {
                let n = arr(&j, "ids").len();
                a.gn.said = if n == 1 { "On the Nvidia PC: your monster is in its queue (picture, shape, textures, rig, moves).".into() } else { format!("On the Nvidia PC: {n} monsters in its queue, made one after another (picture, shape, textures, rig, moves).") };
                if j.get("playing").and_then(Value::as_bool) == Some(true) {
                    a.gn.fallback = Some(Fallback { why: "The Nvidia PC is busy with a game: your monsters wait in its queue until you stop playing.".into(), roll, retry: false, settings: None });
                }
                return Task::batch([crate::ping(&a.base), crate::load_made(&a.base)]);
            }
            Ok(j) => {
                a.gn.said.clear();
                let why = j.get("error").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| "the Nvidia PC couldn't start it".into());
                a.gn.fallback = Some(Fallback { why: format!("AI monsters can't be made yet: {why}."), roll, retry: true, settings: None });
            }
            Err(e) => {
                a.gn.said.clear();
                a.gn.fallback = Some(Fallback { why: format!("The Nvidia PC couldn't start it: {e}."), roll, retry: true, settings: None });
            }
        },
        GMsg::TryAgain => {
            let Some(fb) = a.gn.fallback.take() else { return Task::none() };
            return Task::batch([crate::ping(&a.base), monster_ai(a, fb.roll, fb.settings)]);
        }
        GMsg::QuickSketch => {
            let Some(fb) = a.gn.fallback.take() else { return quick_sketch(a, false, None) };
            return quick_sketch(a, fb.roll, fb.settings);
        }
        GMsg::KeepWaiting => a.gn.fallback = None,
        GMsg::Full(d, r) => match r {
            Ok(f) => {
                a.gn.full_why.remove(&d);
                if picked(a, "monsters").map(|(x, _)| *x == d).unwrap_or(false) {
                    a.gn.full = Some((d, f));
                    a.gn.cache.clear();
                } else {
                    a.gn.asked.remove(&format!("{d}#full"));
                }
            }
            Err(e) => {
                a.gn.full_why.insert(d, e);
            }
        },
        GMsg::OpenViewer => {
            let Some((d, _)) = picked(a, g).map(|(d, v)| (d.clone(), v.clone())) else { return Task::none() };
            a.gn.said = "Opening it in a viewer…".into();
            return Task::perform(
                forge::bg(move || -> Result<String, String> {
                    let f = Path::new(&d).join("model.glb");
                    if !f.is_file() {
                        return Err("Its model.glb isn't here: Make again to make it anew.".into());
                    }
                    let o = run::blocking(&run::args(&["xdg-mime", "query", "default", "model/gltf-binary"]));
                    if o.ok && !o.out.trim().is_empty() {
                        run::detached(&["xdg-open", &f.to_string_lossy()]);
                        return Ok(format!("Opened in your 3D viewer ({}).", o.out.trim()));
                    }
                    if hearth_oss::which(&["hearth-3d"], &[]).is_some() {
                        return Ok("hearth3d".into());
                    }
                    Err("There's no viewer for .glb files on this device: get Hearth 3D from the Hearth Store (or a glTF viewer such as F3D), then Open in viewer again.".into())
                }),
                |r| match r.unwrap_or_else(|| Err("it stopped".into())) {
                    Ok(s) if s == "hearth3d" => Msg::Gen(GMsg::Send("hearth3d")),
                    other => Msg::Gen(GMsg::Sent(other)),
                },
            );
        }
        GMsg::Again => {
            // the picked one again with a new seed, every choice the same
            let Some((_, v)) = picked(a, g) else { return Task::none() };
            let mut st = v.get("settings").cloned().unwrap_or(Value::Null);
            st["seed"] = json!(hearth_oss::now() % 1_000_000_007);
            st["name"] = Value::Null;
            st["_rolled"] = Value::Null;
            let file = forge::data().join(format!("gen-{g}-again.json"));
            let _ = hearth_ui::settings_file::write_json(&file, &st);
            let grp = group(a, g);
            let grp = if g == "weapons" { s(v, "kind") } else { grp };
            let grp = if grp.is_empty() { group(a, g) } else { grp };
            a.gn.busy = Some(g);
            let argv = helper(&["make", &grp, &file.to_string_lossy()], &a.pref("creatorDir", ""));
            return Task::perform(run::spawn(argv), move |o| Msg::Gen(GMsg::MadeOne(g, o)));
        }
        GMsg::Change(x) => a.gn.change = Some(x),
        GMsg::ChangeGo => {
            let Some(c) = a.gn.change.take().filter(|c| !c.trim().is_empty()) else { return Task::none() };
            // the words change the picked one's sliders (the rest kept), then it's made again
            let Some((_, v)) = picked(a, g) else { return Task::none() };
            let base_settings = v.get("settings").cloned().unwrap_or(Value::Null);
            let file = forge::data().join(format!("gen-{g}-change.json"));
            let _ = hearth_ui::settings_file::write_json(&file, &base_settings);
            let grp = group(a, g);
            a.gn.busy = Some(g);
            let argv = helper(&["change", &grp, &file.to_string_lossy(), &c], &a.pref("creatorDir", ""));
            return Task::perform(run::spawn(argv), move |o| Msg::Gen(GMsg::MadeOne(g, o)));
        }
        GMsg::Reroll(what) => {
            let Some((d, _)) = picked(a, g) else { return Task::none() };
            let d = d.clone();
            let argv = helper(&["reroll", &d, what], &a.pref("creatorDir", ""));
            return Task::perform(run::spawn(argv), move |o| Msg::Gen(GMsg::MadeOne(g, o)));
        }
        GMsg::CreatorFolder => {
            // the creator's own character (the .vrm beside its mods folder): its folder is the creator's
            return Task::perform(hearth_oss_kit_a::pick_file("The character creator's character (.vrm, beside its mods folder)", &["*.vrm"]), |p| Msg::Gen(GMsg::CreatorPicked(p)));
        }
        GMsg::CreatorPicked(p) => {
            if let Some(p) = p.and_then(|p| Path::new(&p).parent().map(|d| d.to_string_lossy().to_string())) {
                if !Path::new(&p).join("mods").is_dir() {
                    a.gn.said = format!("{p} has no mods folder, so it isn't the character creator's: Find the creator…");
                    return Task::none();
                }
                let _ = a.prefs.set("creatorDir", json!(p));
                a.gn.kinds = Value::Null;
                a.gn.asked.clear();
                a.gn.drawing.clear();
                a.gn.said = "The character creator's folder is set.".into();
                return open(a, g);
            }
        }
    }
    Task::none()
}

/// Try it on everyone: the picked outfit checked on the newest characters (the creator's fit check).
fn fit_now(a: &mut App) -> Task<Msg> {
    let Some((d, _)) = picked(a, "clothing").map(|(d, v)| (d.clone(), v.clone())) else { return Task::none() };
    a.gn.said = "Trying it on everyone…".into();
    a.gn.busy = Some("clothing");
    let argv = helper(&["fitcheck", &d], &a.pref("creatorDir", ""));
    Task::perform(run::spawn(argv), |o| Msg::Gen(GMsg::MadeOne("clothing", o)))
}

/// Make: the words read into the sliders by the helper first (so what it used is shown), then the AI.
fn make(a: &mut App, g: &'static str) -> Task<Msg> {
    let words = s(&settings(a, g), "words");
    // a monster is made from its sliders alone too (the words add to them)
    if g == "monsters" && words.trim().is_empty() {
        return if maker(a) == "ai" { monster_ai(a, false, None) } else { quick_sketch(a, false, None) };
    }
    if words.trim().is_empty() {
        a.gn.said = "Say what to make first (Describe it).".into();
        return Task::none();
    }
    let grp = group(a, g);
    let argv = helper(&["words", &grp, &words], &a.pref("creatorDir", ""));
    a.gn.said = "Reading your words…".into();
    Task::perform(run::spawn(argv), move |o| Msg::Gen(GMsg::WordsRead(g, o)))
}

/// The ask the service and Tripo3D get: the words, made into a picture and then a model (words → picture), with the
/// generator's own settings kept beside it.
fn ai_ask(a: &App, g: &str) -> Value {
    let v = settings(a, g);
    let words = s(&v, "words");
    let lead = match g {
        "clothing" => "A single garment or outfit laid out on its own, no body, game-ready, ",
        "monsters" => "A full-body creature in a neutral standing pose, game-ready, ",
        _ => "A single game-ready prop on its own, ",
    };
    let title = words.split([',', '.']).next().unwrap_or("").trim().to_string();
    json!({"title": ui::fit(if title.is_empty() { "Made from words" } else { &title }, 60), "mode": "picture", "words": format!("{lead}{words}"), "model": a.model().id,
           "detail": "high", "textures": "pbr", "textureSize": "2k", "realSize": "", "seed": hearth_oss::now() % 99_991, "gen": g, "genSettings": v})
}

/// A character's extra piece: the words for it alone, made on the Nvidia PC, kept with whom it's for.
fn piece_make(a: &mut App, d: &str, ex: &Value) -> Task<Msg> {
    let what = s(ex, "what");
    if a.up != Some(true) {
        a.gn.said = format!("Her {what} is made on the Nvidia PC, which isn't reachable: Make again when it's on.");
        return Task::none();
    }
    let mut ask = ai_ask(a, "characters");
    let held = s(ex, "as") == "hold";
    ask["title"] = json!(format!("{} for {}", what[..1.min(what.len())].to_uppercase() + what.get(1..).unwrap_or(""), Path::new(d).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default()));
    ask["words"] = json!(format!("{} {} on its own, game-ready, matching: {}", if held { "A single" } else { "A single wearable" }, what, s(ex, "words")));
    ask["genSettings"] = json!({"for": d, "extraPiece": ex});
    let b = a.base.clone();
    a.gn.said = format!("Making her {what} on the Nvidia PC…");
    Task::perform(forge::bg(move || forge::post_json(&b, "/make", &ask)), |r| Msg::Gen(GMsg::Queued("characters", r.unwrap_or_else(|| Err("it stopped".into())))))
}

/// An outfit from words: each piece the words name made by the AI on its own, then worn into one outfit.
fn outfit_make(a: &mut App) -> Task<Msg> {
    let v = settings(a, "clothing");
    let mut list: Vec<(String, String)> = arr(&v, "aiPieces").iter().map(|x| (s(x, "piece"), s(x, "word"))).filter(|(p, _)| !p.is_empty()).collect();
    if list.is_empty() {
        list.push(("Top".into(), String::new()));
    }
    let words = s(&v, "words");
    let mut t = Vec::new();
    let mut job = OutfitJob { pieces: Vec::new(), dir: None, adopting: false };
    for (i, (piece, word)) in list.into_iter().enumerate() {
        let mut ask = ai_ask(a, "clothing");
        let what = if word.is_empty() { piece.to_lowercase() } else { word.clone() };
        ask["words"] = json!(format!("A single {what} on its own, laid out flat, no body, game-ready, matching: {words}"));
        let mut st = v.clone();
        st["aiPiece"] = json!(piece);
        ask["genSettings"] = st;
        let b = a.base.clone();
        t.push(Task::perform(forge::bg(move || forge::post_json(&b, "/make", &ask)), move |r| Msg::Gen(GMsg::PieceQueued(i, r.unwrap_or_else(|| Err("it stopped".into()))))));
        job.pieces.push(PieceJob { piece, word, id: None, done: false, took: None, at: std::time::Instant::now() });
    }
    a.gn.outfit = Some(job);
    a.gn.said = "Asking the Nvidia PC…".into();
    Task::batch(t)
}

/// The next made piece of the outfit worn into it (one at a time, so they all land in the same outfit).
fn outfit_next(a: &mut App) -> Task<Msg> {
    let Some(job) = a.gn.outfit.as_ref() else { return Task::none() };
    if job.adopting {
        return Task::none();
    }
    let dir = job.dir.clone();
    let mut pick = None;
    let mut failed = None;
    for (i, p) in job.pieces.iter().enumerate() {
        let Some(id) = p.id.as_ref().filter(|_| !p.done) else { continue };
        let Some(it) = a.item(id) else { continue };
        if let Some(e) = it.pointer("/done/error").and_then(Value::as_str) {
            if failed.is_none() {
                failed = Some((i, format!("The {} couldn't be made: {e}", p.piece.to_lowercase())));
            }
            continue;
        }
        if it.pointer("/done/ok").and_then(Value::as_bool) == Some(true) {
            pick = Some((i, id.clone(), it.clone()));
            break;
        }
    }
    if let Some((i, f)) = failed {
        // a piece that didn't work is left out (the pack's piece stays); the rest carry on
        a.gn.said = f;
        if let Some(job) = a.gn.outfit.as_mut() {
            if let Some(p) = job.pieces.get_mut(i) {
                p.done = true;
            }
            if job.pieces.iter().all(|p| p.done) {
                a.gn.outfit = None;
            }
        }
    }
    let Some((i, id, it)) = pick else { return Task::none() };
    let mut st = it.pointer("/ask/genSettings").cloned().filter(Value::is_object).unwrap_or_else(|| settings(a, "clothing"));
    if let Some(d) = dir {
        st["into"] = json!(d);
    }
    let file = forge::data().join("gen-clothing-adopt.json");
    let _ = hearth_ui::settings_file::write_json(&file, &st);
    if let Some(job) = a.gn.outfit.as_mut() {
        job.adopting = true;
    }
    let (b, creator) = (a.base.clone(), a.pref("creatorDir", ""));
    Task::perform(
        forge::bg(move || -> run::Output {
            match forge::ensure_local(&b, &id) {
                Ok(d) => run::blocking(&helper(&["adopt", "clothing", &file.to_string_lossy(), &d.to_string_lossy()], &creator)),
                Err(e) => run::Output { ok: false, code: 1, out: json!({"ok": false, "error": e}).to_string(), err: String::new() },
            }
        }),
        move |o| Msg::Gen(GMsg::PieceAdopted(i, o.unwrap_or(run::Output { ok: false, code: -1, out: String::new(), err: "it stopped".into() }))),
    )
}

fn ai_make(a: &mut App, g: &'static str) -> Task<Msg> {
    if a.up != Some(true) {
        // the PC is off: Tripo3D with your key, its cost asked first
        a.gn.tripo_ask = Some(g);
        a.gn.said = String::new();
        return Task::none();
    }
    let m = a.model().clone();
    if !a.installed(&m.id) {
        a.gn.said = format!("Get {} on the Nvidia PC first (All models ›).", m.name);
        return Task::none();
    }
    if g == "clothing" {
        return outfit_make(a);
    }
    let ask = ai_ask(a, g);
    let b = a.base.clone();
    a.gn.said = "Asking the Nvidia PC…".into();
    Task::perform(forge::bg(move || forge::post_json(&b, "/make", &ask)), move |r| Msg::Gen(GMsg::Queued(g, r.unwrap_or_else(|| Err("it stopped".into())))))
}

fn tripo(a: &mut App, g: &'static str) -> Task<Msg> {
    let ask = ai_ask(a, g);
    let t = crate::tripo_make_with(a, ask);
    // its folder (named by tripo_make_with): brought into the generator's own when it's made
    if !a.open.is_empty() {
        a.gn.making.insert(g, a.open.clone());
    }
    t
}

pub fn tripo_cost(a: &App, g: &str) -> u64 {
    let c = &a.cat.tripo_costs;
    let base = c.get("pbr").and_then(Value::as_u64).unwrap_or(30);
    // a monster is rigged by Tripo3D too; an outfit's pieces are made one by one
    match g {
        "monsters" => base + c.get("rig").and_then(Value::as_u64).unwrap_or(25) + c.get("animate").and_then(Value::as_u64).unwrap_or(10),
        "clothing" => base * 3,
        "characters" => base * 2,
        _ => base,
    }
}

// ------------------------------------------------------------------ sending

fn send(a: &mut App, g: &'static str, target: &'static str) -> Task<Msg> {
    let Some((d, v)) = picked(a, g).map(|(d, v)| (d.clone(), v.clone())) else {
        a.gn.said = "Roll or make one first.".into();
        return Task::none();
    };
    let creator = a.pref("creatorDir", "");
    let o3de = a.pref("o3deProject", "");
    let physics: &'static str = if settings(a, "characters").get("physics").and_then(Value::as_bool).unwrap_or(true) { "on" } else { "off" };
    a.gn.said = "Getting it ready…".into();
    Task::perform(
        forge::bg(move || -> Result<String, String> {
            let dir = PathBuf::from(&d);
            let name = s(&v, "name");
            let slug: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>().split('-').filter(|x| !x.is_empty()).collect::<Vec<_>>().join("-");
            let slug = if slug.is_empty() { "made".to_string() } else { slug };
            let model = if dir.join("animated.glb").is_file() { dir.join("animated.glb") } else { dir.join("model.glb") };
            let game = |folder: &str| -> Result<String, String> {
                // the anime game's own folder for what Forge makes (~/Hearth/Neverdeep/<folder>): the model, its
                // card and numbers; the game reads them from there
                let to = hearth_ui::paths::home().join("Hearth/Neverdeep").join(folder).join(&slug);
                std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
                for f in ["gen.json", "model.glb", "animated.glb", "rigged.glb", "picture.png", "face.png", "moves.json", "rig.json"] {
                    if dir.join(f).is_file() {
                        std::fs::copy(dir.join(f), to.join(f)).map_err(|e| e.to_string())?;
                    }
                }
                Ok(format!("In Neverdeep's {folder}: {}", to.display()))
            };
            let creator_cmd = |args: &[&str]| -> Result<String, String> {
                let mut argv = vec!["python3".to_string(), "-I".to_string(), gen_py().to_string_lossy().to_string()];
                argv.extend(args.iter().map(|x| x.to_string()));
                if !creator.is_empty() {
                    argv.push("--creator".into());
                    argv.push(creator.clone());
                }
                let o = run::blocking(&argv);
                let j = o.json().unwrap_or(Value::Null);
                if o.ok && j.get("ok").and_then(Value::as_bool) == Some(true) { Ok(s(&j, "file")) } else { Err(j.get("error").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| o.why())) }
            };
            match target {
                "creator" => Ok(format!("In the character creator: {} (open it there to keep editing).", creator_cmd(&["send-character", &d, "--physics", physics])?)),
                "hero" => Ok(format!("Your hero in Neverdeep: {}", creator_cmd(&["send-character", &d, "--as", "hero", "--physics", physics])?)),
                "npcs" => game("people"),
                "outfits" => Ok(format!("In the creator's Outfit list: {}", creator_cmd(&["send-outfit", &d])?)),
                "pack" => Ok(format!("In your clothing pack (a mod others can use): {}", creator_cmd(&["send-outfit", &d, "--as", "pack"])?)),
                "loot" => game("loot"),
                "hand" => {
                    let r = game("hero-gear")?;
                    Ok(format!("{r} (your hero holds it)"))
                }
                "shop" => game("shop"),
                "labyrinth" => game("monsters"),
                "reborn" => game("reborn-as"),
                "o3de" => {
                    let out = dir.join("exports").join(format!("{slug}.fbx"));
                    let o = run::blocking(&forge::helper_argv(&["export-rigged", &d, "fbx", &out.to_string_lossy(), "--from", "animated.glb", "--engine", "o3de"]));
                    if !o.ok {
                        return Err(o.json().and_then(|j| j.get("error").and_then(Value::as_str).map(str::to_string)).unwrap_or_else(|| o.why()));
                    }
                    match if o3de.is_empty() { forge::find_project("project.json", "noclip") } else { Some(PathBuf::from(&o3de)) } {
                        Some(p) => Ok(format!("In Noclip Protocol: {}", forge::copy_into(&out, &p.join("Assets/Forge"), &format!("{slug}.fbx"))?.display())),
                        None => Ok(format!("Saved {} (Noclip Protocol's O3DE project wasn't found: set it in Settings).", out.display())),
                    }
                }
                "hearth3d" => {
                    if !model.is_file() {
                        return Err("a character or outfit is opened in the character creator, not Hearth 3D".into());
                    }
                    run::detached(&["hearth-3d", &model.to_string_lossy()]);
                    Ok(format!("Opened in Hearth 3D ({}).", model.display()))
                }
                "vrm" => {
                    let out = creator_cmd(&["export-vrm", &d])?;
                    Ok(format!("Saved: {out}"))
                }
                "fbx" => {
                    let out = dir.join("exports").join(format!("{slug}.fbx"));
                    let o = run::blocking(&forge::helper_argv(&["export-rigged", &d, "fbx", &out.to_string_lossy(), "--from", if dir.join("animated.glb").is_file() { "animated.glb" } else { "model.glb" }, "--engine", "any"]));
                    if o.ok { Ok(format!("Saved: {}", out.display())) } else { Err(o.json().and_then(|j| j.get("error").and_then(Value::as_str).map(str::to_string)).unwrap_or_else(|| o.why())) }
                }
                _ => {
                    let out = hearth_ui::paths::home().join("Downloads").join(format!("{slug}.glb"));
                    if !model.is_file() {
                        let out = creator_cmd(&["export-vrm", &d])?;
                        return Ok(format!("Saved: {out}"));
                    }
                    std::fs::create_dir_all(out.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
                    std::fs::copy(&model, &out).map_err(|e| e.to_string())?;
                    Ok(format!("Saved: {}", out.display()))
                }
            }
        }),
        |r| Msg::Gen(GMsg::Sent(r.unwrap_or_else(|| Err("it stopped".into())))),
    )
}

// ------------------------------------------------------------------ drawing

fn cap<'a>(p: &Pal, x: &str) -> E<'a> {
    container(tb(x.to_uppercase(), 11.0, p.muted)).padding(Padding { top: 12.0, right: 0.0, bottom: 6.0, left: 0.0 }).into()
}
fn card<'a>(p: &Pal, inner: impl Into<E<'a>>) -> E<'a> {
    crate::glass::inner_card(p, inner)
}
/// A "Send it to" row: "Name · what it makes" as the boards write it (the name bold, what it makes after it).
fn target<'a>(p: &Pal, label: &str, m: Msg) -> E<'a> {
    let (name, what) = label.split_once(" · ").unwrap_or((label, ""));
    crate::k::target(p, name, what, m)
}
fn seg_of<'a>(p: &Pal, items: &[String], cur: &str, k: &'static str) -> E<'a> {
    crate::k::seg(p, items.iter().map(|x| (x.clone(), x == cur, Some(Msg::Gen(GMsg::Set(k, json!(x)))))).collect())
}
fn strs(v: &Value, k: &str) -> Vec<String> {
    arr(v, k).iter().filter_map(|x| x.as_str().map(str::to_string)).collect()
}
fn lock<'a>(p: &Pal, v: &Value, key: &'static str) -> E<'a> {
    let k = key;
    let on = locks(v).iter().any(|x| x == k);
    crate::k::click(container(ui::glyph(if on { ui::G::Lock } else { ui::G::Unlock }, if on { p.accent } else { p.muted }, 14.0, 1.6)).width(Length::Fixed(22.0)), Msg::Gen(GMsg::Lock(k)), 6.0)
}
/// A slider with its lock, its name and what it means now (in US units where it's a size).
fn slider<'a>(p: &Pal, v: &Value, k: &'static str, name: &str, shown: String) -> E<'a> {
    let x = f(v, k, 0.5) as f32;
    row![
        lock(p, v, k),
        container(t(name.to_string(), 13.0, p.text)).width(Length::Fixed(110.0)),
        crate::k::adjust(
            iced::widget::slider(0.0..=1.0f32, x, move |n| Msg::Gen(GMsg::Set(k, json!((n * 100.0).round() / 100.0)))).step(0.01).style(w::slider_style(p, 1.0)).width(Length::Fill),
            Msg::Gen(GMsg::Set(k, json!(((x - 0.05).max(0.0) * 100.0).round() / 100.0))),
            Msg::Gen(GMsg::Set(k, json!(((x + 0.05).min(1.0) * 100.0).round() / 100.0))),
        ),
        container(t(shown, 12.0, p.muted)).width(Length::Fixed(80.0)).align_x(iced::alignment::Horizontal::Right),
    ]
    // a row of its own height: the sliders under a row of chips sat against it
    .height(Length::Fixed(24.0))
    .spacing(8.0)
    .align_y(iced::Center)
    .into()
}
fn piece<'a>(a: &'a App, v: &Value, lk: &'static str, label: &str, text: String, menu: Option<Vec<(String, bool, Msg)>>, swatches: Vec<String>) -> E<'a> {
    let p = a.p;
    let key = format!("piece:{lk}");
    let mut r = row![lock(&p, v, lk), container(tb(label.to_uppercase(), 11.0, p.muted)).width(Length::Fixed(60.0)), t(text, 13.0, p.text), Space::new().width(Length::Fill)].spacing(6.0).align_y(iced::Center);
    for sw in swatches {
        r = r.push(w::swatch(w::hex(&sw), 22.0, 22.0, 6.0));
    }
    if menu.is_some() {
        r = r.push(t("▾", 12.0, p.muted));
    }
    let boxed = container(r).padding(Padding { top: 6.0, right: 10.0, bottom: 6.0, left: 6.0 }).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(8.0), Some((p.line, 1.0))));
    let mut c = Column::new().push(crate::k::click(boxed, Msg::Gen(GMsg::Menu(key.clone())), p.r(8.0)));
    if a.gn.menu.as_deref() == Some(key.as_str()) {
        if let Some(items) = menu {
            c = c.push(crate::k::menu(&p, items, 0.0));
        }
    }
    container(c).padding(Padding { top: 6.0, right: 0.0, bottom: 0.0, left: 0.0 }).into()
}

/// The tabs under the title bar on every page: Make a model · the four generators · All models.
pub fn tabs_row<'a>(a: &App) -> E<'a> {
    let p = a.p;
    let mut items: Vec<(String, bool, Option<Msg>)> = vec![("Make a model".into(), matches!(a.page, "make" | "rig" | "animate" | "rigged"), Some(Msg::Page("make")))];
    for (k, l) in GENS {
        items.push((l.to_string(), a.page == k, Some(Msg::Page(k))));
    }
    items.push(("All models".into(), a.page == "models", Some(Msg::Page("models"))));
    container(w::tabs(&p, items)).padding(Padding { top: 8.0, right: 14.0, bottom: 0.0, left: 14.0 }).width(Length::Fill).into()
}

fn how<'a>(a: &App, v: &Value) -> E<'a> {
    let md = { let m = s(v, "mode"); if m.is_empty() { if a.page == "clothing" { "ai".to_string() } else if a.page == "weapons" { "roll".to_string() } else { "both".to_string() } } else { m } };
    crate::k::seg(&a.p, [("ai", "Type it (AI)"), ("roll", "Random + sliders"), ("both", "Both")].iter().map(|(k, l)| (l.to_string(), md == *k, Some(Msg::Gen(GMsg::Mode(k))))).collect())
}
fn mode(a: &App, v: &Value) -> String {
    let m = s(v, "mode");
    if !m.is_empty() {
        return m;
    }
    match a.page {
        "clothing" => "ai".into(),
        "weapons" => "roll".into(),
        _ => "both".into(),
    }
}
fn words<'a>(a: &'a App, v: &Value, hint: &str, note: &str) -> E<'a> {
    let p = a.p;
    let g: &'static str = GENS.iter().map(|(k, _)| *k).find(|k| *k == a.page).unwrap_or("weapons");
    let cur = a.gn.words.get(g).cloned().unwrap_or_else(|| s(v, "words"));
    let mut c = column![cap(&p, "Describe it"), w::input(&p, hint, &cur, 13.0, |x| Msg::Gen(GMsg::Words(x))).on_submit(Msg::Gen(GMsg::Make)).padding(10.0)];
    if !note.is_empty() {
        c = c.push(container(t(note.to_string(), 12.0, p.muted)).padding(Padding { top: 6.0, right: 0.0, bottom: 0.0, left: 0.0 }));
    }
    c.into()
}
fn go<'a>(a: &'a App, what: &str) -> E<'a> {
    let p = a.p;
    let g: &'static str = GENS.iter().map(|(k, _)| *k).find(|k| *k == a.page).unwrap_or("weapons");
    let busy = a.gn.busy.is_some();
    let roll_label = if a.gn.busy == Some(g) { "Rolling…" } else { "Roll 6" };
    let roll_inner = container(row![ui::glyph(ui::G::Dice, p.text, 16.0, 1.6), tb(roll_label, 15.0, p.text)].spacing(8.0).align_y(iced::Center))
        .center_x(Length::Fill)
        .center_y(Length::Fixed(44.0))
        .style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(10.0), Some((p.line, 1.0))));
    let roll: E<'a> = if busy { roll_inner.into() } else { crate::k::click(roll_inner, Msg::Gen(GMsg::Roll), p.r(10.0)) };
    // a laptop at 150 %: the panel is narrow and "Make the monster" was cut off
    let make_label = if a.size.width < 1500.0 { "✦ Make it".to_string() } else { format!("✦ Make {what}") };
    let make = crate::k::chip_x(&p, make_label, true, false, Sz::Lg, (!busy).then_some(Msg::Gen(GMsg::Make)));
    let how_line = match (g, g == "monsters" && maker(a) == "ai") {
        ("monsters", true) => "Roll: six made by AI on the Nvidia PC, one after another · Make: this one · free",
        ("monsters", false) => "Quick sketch: Roll and Make from parts here, instant and free",
        _ => "Roll: from parts, instant and free · Make: AI on the Nvidia PC first, free",
    };
    let mut c = column![
        row![container(roll).width(Length::FillPortion(2)), container(make).width(Length::FillPortion(3))].spacing(8.0),
        container(t(how_line, 12.0, p.muted)).width(Length::Fill).center_x(Length::Fill).padding(Padding { top: 8.0, right: 0.0, bottom: 0.0, left: 0.0 }),
    ];
    let cost = tripo_cost(a, g);
    let bal = a.tripo.map(|b| format!("{} credits · ", forge::commas(b))).unwrap_or_default();
    c = c.push(container(column![t("If the PC is off: Tripo3D (your key)", 13.0, p.text), t(format!("{bal}this one {cost} credits, asked first"), 12.0, p.muted)]).padding(Padding { top: 8.0, right: 0.0, bottom: 0.0, left: 0.0 }));
    if a.gn.tripo_ask == Some(g) {
        c = c.push(card(&p, column![
            t(format!("The Nvidia PC isn't reachable. Make it with Tripo3D for {cost} credits?"), 13.0, p.text),
            row![crate::k::chip(&p, format!("Make it with Tripo3D ({cost})"), true, Sz::Md, Some(Msg::Gen(GMsg::TripoYes))), crate::k::chip(&p, "Not now", false, Sz::Md, Some(Msg::Gen(GMsg::TripoNo)))].spacing(8.0),
        ].spacing(8.0)));
    }
    if !a.gn.said.is_empty() && is_gen(a.page) {
        let mut r = Row::new().push(t(a.gn.said.clone(), 12.0, p.text)).spacing(8.0).align_y(iced::Center);
        if a.gn.said.contains("Find the creator") {
            r = r.push(crate::k::chip(&p, "Find the creator…", false, Sz::Sm, Some(Msg::Gen(GMsg::CreatorFolder))));
        }
        c = c.push(container(r).padding(Padding { top: 8.0, right: 0.0, bottom: 0.0, left: 0.0 }));
    }
    c.into()
}

/// AI monsters that can't be made right now (red flags 20 and 22): what went wrong in plain words and what to do now,
/// at the top of the Monsters panel (never cut off under its foot at 150 % and 200 %).
fn fallback_card<'a>(a: &'a App) -> Option<E<'a>> {
    let p = a.p;
    let fb = a.gn.fallback.as_ref()?;
    let cost = tripo_cost(a, "monsters");
    let mut btns = Row::new().spacing(8.0);
    if fb.retry {
        btns = btns.push(crate::k::chip(&p, "Try again", true, Sz::Md, Some(Msg::Gen(GMsg::TryAgain))));
    }
    btns = btns.push(crate::k::chip(&p, if fb.roll { "Quick sketch 6 now" } else { "Quick sketch now" }, !fb.retry, Sz::Md, Some(Msg::Gen(GMsg::QuickSketch))));
    if fb.retry && !fb.roll && a.up != Some(true) {
        btns = btns.push(crate::k::chip(&p, format!("Tripo3D ({cost})"), false, Sz::Md, Some(Msg::Gen(GMsg::TripoYes))));
    }
    if !fb.retry {
        btns = btns.push(crate::k::chip(&p, "Keep waiting", false, Sz::Md, Some(Msg::Gen(GMsg::KeepWaiting))));
    }
    Some(card(&p, column![
        t(fb.why.clone(), 13.0, p.text),
        t("Quick sketch makes it from parts on this device: instant and free, simpler to look at.", 12.0, p.muted),
        btns.wrap().vertical_spacing(6.0),
    ].spacing(8.0)))
}

fn side<'a>(a: &'a App) -> E<'a> {
    let p = a.p;
    let g = a.page;
    let v = settings(a, g);
    let md = mode(a, &v);
    // the boards show the words and the parts on every page: the mode puts what you'll use first (Random + sliders:
    // the words last, "Or just say it")
    let words_first = md != "roll";
    let sliders = true;
    let k = &a.gn.kinds;
    hearth_ui::keynav::group("forge-left");
    let mut c = Column::new();
    let mut foot: Option<E<'a>> = None;
    match g {
        "characters" => {
            c = c.push(w::h2(&p, "Make a character")).push(ui::gap(1.0, 10.0)).push(how(a, &v));
            let say = words(a, &v, "A calm adult elf swordswoman with long silver hair…", "AI picks the hair, outfit, body and colours from your words, and makes any piece the parts don't have");
            let mut say = Some(say);
            if words_first {
                c = c.push(say.take().unwrap());
            }
            c = c.push(cap(&p, "Kind")).push(seg_of(&p, &strs(k, "characterKinds"), &s(&v, "kind"), "kind"));
            if sliders {
                let hair: Vec<(String, bool, Msg)> = arr(k, "hair").iter().map(|h| (format!("{} · {}", s(h, "label"), s(h, "pack")), s(h, "path") == s(&v, "hair"), Msg::Gen(GMsg::Set("hair", json!(s(h, "path")))))).collect();
                let outfits: Vec<(String, bool, Msg)> = arr(k, "outfits").iter().map(|h| (format!("{} · {}", s(h, "label"), s(h, "pack")), s(h, "path") == s(&v, "outfit"), Msg::Gen(GMsg::Set("outfit", json!(s(h, "path")))))).collect();
                let label = |p0: &str| -> String { Path::new(p0).file_stem().map(|x| x.to_string_lossy().replace("AvatarSample_", "")).unwrap_or_else(|| "rolled".into()) };
                let hc: Vec<String> = strs(&v, "hair_colours");
                c = c.push(cap(&p, "Lock what you like · roll the rest"))
                    .push(piece(a, &v, "hair", "Hair", label(&s(&v, "hair")), Some(hair), hc.clone()))
                    .push(piece(a, &v, "outfit", "Outfit", label(&s(&v, "outfit")), Some(outfits), vec![]))
                    .push(piece(a, &v, "face", "Face", format!("{} · eyes", s(&v, "face")), Some(["Soft", "Sharp", "Round", "Cool"].iter().map(|x| (x.to_string(), s(&v, "face") == *x, Msg::Gen(GMsg::Set("face", json!(x))))).collect()), vec![s(&v, "eyes")]))
                    .push(piece(a, &v, "extras", "Extras", { let e = strs(&v, "extras"); if e.is_empty() { "none".into() } else { e.join(" · ") } }, Some(["ears", "tail", "wings", "horns", "elf ears"].iter().map(|x| (x.to_string(), strs(&v, "extras").iter().any(|y| y == x), Msg::Gen(GMsg::Toggle("extras", x.to_string())))).collect()), vec![]));
                let h_in = 60.0 + f(&v, "height", 0.55) * 14.0;
                c = c.push(cap(&p, "Body"))
                    .push(slider(&p, &v, "height", "Height", format!("{} ft {} in", (h_in as i64) / 12, (h_in as i64) % 12)))
                    .push(slider(&p, &v, "build", "Build", ["slim", "slim", "average", "athletic", "strong"][((f(&v, "build", 0.4) * 4.0).round() as usize).min(4)].to_string()))
                    .push(slider(&p, &v, "bust", "Bust", format!("{:.2}", 0.6 + 1.4 * f(&v, "bust", 0.45).powf(1.1))))
                    .push(slider(&p, &v, "hips", "Hips", format!("{:.2}", 0.8 + 0.4 * f(&v, "hips", 0.5))))
                    .push(cap(&p, "How wild"))
                    .push(slider(&p, &v, "variety", "Variety", ["tame", "a little", "some", "wild", "anything"][((f(&v, "variety", 0.7) * 4.0).round() as usize).min(4)].to_string()));
            }
            if let Some(x) = say.take() {
                c = c.push(x);
            }
            c = c.push(container(t("Always an adult · always clothed", 12.0, p.muted)).padding(Padding { top: 8.0, right: 0.0, bottom: 4.0, left: 0.0 }));
            foot = Some(go(a, "the character"));
        }
        "clothing" => {
            c = c.push(w::h2(&p, "Make clothing")).push(ui::gap(1.0, 10.0)).push(how(a, &v));
            let mut say = Some(words(a, &v, "Gothic striped corset dress with black lace trim…", "AI makes each piece as a real 3D garment and fits it to our body; the parts fill in what it skips"));
            if words_first {
                c = c.push(say.take().unwrap());
            }
            if sliders {
                c = c.push(cap(&p, "An outfit is made and worn whole"));
                let outfits = arr(k, "outfits");
                let pieces = v.get("pieces").cloned().unwrap_or(json!({}));
                for (pk, lk) in [("Top", "Top"), ("Bottom", "Bottom"), ("Legs", "Legs"), ("Feet", "Feet"), ("Neck", "Neck"), ("Head", "Head")] {
                    let cur = s(&pieces, pk);
                    let shown = if cur.is_empty() { "rolled".to_string() } else { Path::new(&cur).file_stem().map(|x| format!("from {}", x.to_string_lossy().replace("AvatarSample_", "outfit "))).unwrap_or_default() };
                    let items: Vec<(String, bool, Msg)> = outfits.iter().map(|o| {
                        let mut np = pieces.clone();
                        np[pk] = json!(s(o, "path"));
                        (format!("{} · {}", s(o, "label"), s(o, "pack")), s(o, "path") == cur, Msg::Gen(GMsg::Set("pieces", np)))
                    }).collect();
                    let lkk: &'static str = match lk { "Top" => "Top", "Bottom" => "Bottom", "Legs" => "Legs", "Feet" => "Feet", "Neck" => "Neck", _ => "Head" };
                    c = c.push(piece(a, &v, lkk, pk, shown, Some(items), vec![]));
                }
                c = c.push(cap(&p, "Style")).push(seg_of(&p, &strs(k, "styles"), &s(&v, "style"), "style"))
                    .push(cap(&p, "Material")).push(seg_of(&p, &strs(k, "cloth"), &s(&v, "material"), "material"));
                let cols = strs(&v, "colours");
                let mut sw = Row::new().spacing(6.0);
                for (i, col) in cols.iter().enumerate() {
                    let next = ["#111111", "#e8e4f0", "#6b1e2e", "#1e2a4a", "#f0e8d0", "#b02a30", "#2a1a3a", "#6a4a2a", "#3a5a3a", "#c8a050", "#d870a0"];
                    let at = next.iter().position(|x| x == col).map(|x| (x + 1) % next.len()).unwrap_or(0);
                    let mut nc = cols.clone();
                    nc[i] = next[at].to_string();
                    sw = sw.push(crate::k::click(w::swatch(w::hex(col), 22.0, 22.0, 6.0), Msg::Gen(GMsg::Set("colours", json!(nc))), 8.0));
                }
                c = c.push(cap(&p, "Pattern and colours")).push(row![seg_of(&p, &strs(k, "patterns"), &s(&v, "pattern"), "pattern"), Space::new().width(Length::Fill), sw].align_y(iced::Center))
                    .push(slider(&p, &v, "frills", "Frills", ["none", "a few", "some", "lots", "lots"][((f(&v, "frills", 0.7) * 4.0).round() as usize).min(4)].to_string()))
                    .push(slider(&p, &v, "skirt", "Skirt length", ["mini", "short", "knee", "long", "floor"][((f(&v, "skirt", 0.3) * 4.0).round() as usize).min(4)].to_string()))
                    .push(slider(&p, &v, "wear", "Wear", ["new", "worn", "old", "ragged", "ragged"][((f(&v, "wear", 0.1) * 4.0).round() as usize).min(4)].to_string()));
            }
            if let Some(x) = say.take() {
                c = c.push(x);
            }
            foot = Some(go(a, "the outfit"));
        }
        "weapons" => {
            c = c.push(w::h2(&p, "Make weapons and items")).push(ui::gap(1.0, 10.0)).push(how(a, &v));
            let mut say = Some(words(a, &v, "Or just say it: a cursed black axe with a screaming skull", ""));
            if words_first {
                c = c.push(say.take().unwrap());
            }
            let kind = s(&v, "kind");
            let main_w = ["Sword", "Greatsword", "Dagger", "Spear", "Axe", "Bow", "Staff"];
            let weapons = strs(k, "weapons");
            let more: Vec<String> = weapons.iter().filter(|x| !main_w.contains(&x.as_str())).cloned().collect();
            let mut items: Vec<(String, bool, Option<Msg>)> = main_w.iter().map(|x| (x.to_string(), kind == *x, Some(Msg::Gen(GMsg::Set("kind", json!(x)))))).collect();
            let more_on = more.contains(&kind);
            items.push((if more_on { format!("{kind} ▾") } else { "More ▾".into() }, more_on, Some(Msg::Gen(GMsg::Menu("more".into())))));
            let mut wc = Column::new().push(crate::k::seg_k(&p, items, 11.0));
            if a.gn.menu.as_deref() == Some("more") {
                wc = wc.push(crate::k::menu(&p, more.iter().map(|x| (x.clone(), *x == kind, Msg::Gen(GMsg::Set("kind", json!(x))))).collect(), 160.0));
            }
            c = c.push(cap(&p, "Weapon")).push(wc).push(cap(&p, "Item")).push(seg_of(&p, &strs(k, "items"), &kind, "kind"));
            if sliders {
                let lens = k.pointer(&format!("/lengths/{kind}")).and_then(Value::as_array).cloned().unwrap_or_default();
                let (lo, hi) = (lens.first().and_then(Value::as_f64).unwrap_or(26.0), lens.get(1).and_then(Value::as_f64).unwrap_or(44.0));
                let inches = lo + (hi - lo) * f(&v, "length", 0.5);
                let len = if inches >= 12.0 { format!("{} ft {} in", (inches.round() as i64) / 12, (inches.round() as i64) % 12) } else { format!("{:.0} in", inches) };
                c = c.push(cap(&p, "Shape"))
                    .push(slider(&p, &v, "length", "Length", len))
                    .push(slider(&p, &v, "width", "Blade width", format!("{:.1} in", 1.0 + 2.6 * f(&v, "width", 0.4))))
                    .push(slider(&p, &v, "curve", "Curve", ["straight", "slight", "curved", "curved", "hooked"][((f(&v, "curve", 0.1) * 4.0).round() as usize).min(4)].to_string()))
                    .push(slider(&p, &v, "guard", "Guard", ["small", "plain", "wide", "wide, swept", "huge"][((f(&v, "guard", 0.6) * 4.0).round() as usize).min(4)].to_string()))
                    .push(slider(&p, &v, "grip", "Grip", if f(&v, "grip", 0.4) > 0.7 { "two hands".to_string() } else { "one hand".to_string() }));
                let mats = |key: &str, list: &str| -> Vec<(String, bool, Msg)> {
                    strs(k, list).into_iter().map(|x| (x.clone(), s(&v, key) == x, Msg::Gen(GMsg::Set(match key { "blade" => "blade", "guard_mat" => "guard_mat", _ => "grip_mat" }, json!(x))))).collect()
                };
                let made_of = format!("{} · {} guard · {} grip ▾", s(&v, "blade"), s(&v, "guard_mat").to_lowercase(), s(&v, "grip_mat").to_lowercase());
                let mut mc = Column::new().push(crate::k::click(container(t(made_of, 13.0, p.text)).padding(Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 10.0 }).center_y(Length::Fixed(32.0)).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.bg, p.r(8.0), Some((p.line, 1.0)))), Msg::Gen(GMsg::Menu("madeof".into())), 8.0));
                if a.gn.menu.as_deref() == Some("madeof") {
                    mc = mc.push(row![crate::k::menu(&p, mats("blade", "metals"), 0.0), crate::k::menu(&p, mats("guard_mat", "guards"), 0.0), crate::k::menu(&p, mats("grip_mat", "grips"), 0.0)].spacing(6.0));
                }
                let rar = strs(k, "rarities");
                let cur_r = rar.get(f(&v, "rarity", 3.0) as usize).cloned().unwrap_or_default();
                c = c.push(cap(&p, "Made of")).push(mc)
                    .push(cap(&p, "Rarity")).push(crate::k::seg(&p, rar.iter().enumerate().map(|(i, x)| (x.clone(), *x == cur_r, Some(Msg::Gen(GMsg::Set("rarity", json!(i)))))).collect()))
                    .push(cap(&p, "Element")).push(seg_of(&p, &strs(k, "elements"), &s(&v, "element"), "element"))
                    .push(slider(&p, &v, "engraving", "Engraving", ["none", "a line", "runes", "runes", "covered"][((f(&v, "engraving", 0.5) * 4.0).round() as usize).min(4)].to_string()))
                    .push(slider(&p, &v, "gems", "Gems", format!("{}", (f(&v, "gems", 0.3) * (f(&v, "rarity", 3.0) + 1.0).min(4.0)).round() as i64)));
            }
            if let Some(x) = say.take() {
                c = c.push(x);
            }
            foot = Some(go(a, "the weapon"));
        }
        _ => {
            c = c.push(w::h2(&p, "Make monsters")).push(ui::gap(1.0, 10.0));
            if let Some(fc) = fallback_card(a) {
                c = c.push(fc).push(ui::gap(1.0, 10.0));
            }
            c = c.push(how(a, &v));
            // made by AI on the Nvidia PC (the default since the owner's Dec 21, 2026), or Quick sketch from parts here
            let mk = maker(a);
            let mm = if a.pref("monsterModel", "hunyuan3d-2.1") == "trellis-2" { "TRELLIS.2" } else { "Hunyuan3D 2.1" };
            c = c.push(cap(&p, "Made with")).push(crate::k::seg(&p, vec![
                (format!("AI ({mm})"), mk == "ai", Some(Msg::Gen(GMsg::Set("maker", json!("ai"))))),
                ("Quick sketch".to_string(), mk == "sketch", Some(Msg::Gen(GMsg::Set("maker", json!("sketch"))))),
            ]));
            let note = if mk == "ai" { "AI draws it, makes it in 3D with real textures, rigs it and gives it its moves; the numbers come from these settings" } else { "Made from parts on this device: instant and free, simpler to look at" };
            let mut say = Some(words(a, &v, "A labyrinth spider monster, black chitin with red markings…", note));
            if words_first {
                c = c.push(say.take().unwrap());
            }
            c = c.push(cap(&p, "Body")).push(seg_of(&p, &strs(k, "plans"), &s(&v, "plan"), "plan"));
            if sliders {
                let kind = s(&v, "kind");
                let kinds: Vec<String> = k.get("monsters").and_then(Value::as_object).map(|o| o.keys().cloned().collect()).unwrap_or_default();
                let n = kinds.len();
                let mut kc = Column::new().push(crate::k::click(container(t(format!("{kind} · {n} kinds ▾"), 13.0, p.text)).padding(Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 10.0 }).center_y(Length::Fixed(32.0)).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, p.bg, p.r(8.0), Some((p.line, 1.0)))), Msg::Gen(GMsg::Menu("mkind".into())), 8.0));
                if a.gn.menu.as_deref() == Some("mkind") {
                    kc = kc.push(scrollable(crate::k::menu(&p, kinds.iter().map(|x| (x.clone(), *x == kind, Msg::Gen(GMsg::Set("kind", json!(x))))).collect(), 0.0)).height(Length::Fixed(260.0)));
                }
                let have = strs(&v, "parts");
                let mut pr = Row::new().spacing(6.0);
                let mut prs = Column::new().spacing(6.0);
                for (i, part) in strs(k, "parts").into_iter().enumerate() {
                    if i == 5 {
                        prs = prs.push(pr);
                        pr = Row::new().spacing(6.0);
                    }
                    pr = pr.push(crate::k::chip(&p, part.clone(), have.contains(&part), Sz::Sm, Some(Msg::Gen(GMsg::Toggle("parts", part.clone())))));
                }
                prs = prs.push(pr);
                let ranks = strs(k, "ranks");
                let cur_rank = ranks.get(f(&v, "rank", 3.0) as usize).cloned().unwrap_or_default();
                let ft = 1.0 + 59.0 * f(&v, "size", 0.35).powf(2.2);
                c = c.push(cap(&p, "Kind")).push(kc)
                    .push(cap(&p, "Parts")).push(prs)
                    .push(cap(&p, "Skin")).push(seg_of(&p, &strs(k, "skins"), &s(&v, "skin"), "skin"))
                    .push(slider(&p, &v, "size", "Size", format!("{ft:.0} ft {}", if matches!(s(&v, "plan").as_str(), "2 legs" | "Flying") { "tall" } else { "across" })))
                    .push(slider(&p, &v, "scary", "Scary", ["cute", "odd", "mean", "nasty", "horrifying"][((f(&v, "scary", 0.75) * 4.0).round() as usize).min(4)].to_string()))
                    .push(cap(&p, "Rank")).push(crate::k::seg(&p, ranks.iter().enumerate().map(|(i, x)| (x.clone(), *x == cur_rank, Some(Msg::Gen(GMsg::Set("rank", json!(i)))))).collect()))
                    .push(row![cap(&p, "Element"), Space::new().width(Length::Fill), lock(&p, &v, "element")].align_y(iced::Center))
                    .push(seg_of(&p, &strs(k, "elements"), &s(&v, "element"), "element"));
            }
            if let Some(x) = say.take() {
                c = c.push(x);
            }
            foot = Some(go(a, "the monster"));
        }
    }
    let _ = &p;
    crate::glass::side(a, "forge-left", 370.0, c.into(), foot)
}

fn look_of(v: &Value) -> Look {
    match s(v, "view").as_str() {
        "clay" => Look::Clay,
        "wire" => Look::Wire,
        "textures" => Look::Shape,
        _ => Look::Real,
    }
}

/// Board: the model behind (its 3D model, or the character creator's own turn of a drawn one), and the middle over
/// it: the view bar, the note, its card, its state and the cards under it.
fn middle<'a>(a: &'a App) -> (Option<E<'a>>, E<'a>) {
    let p = a.p;
    hearth_ui::keynav::group("forge-middle");
    crate::glass::part(a, 1);
    let g = a.page;
    let v = settings(a, g);
    let pick = picked(a, g);
    let drawn = matches!(g, "characters" | "clothing");
    let view = { let x = s(&v, "view"); if x.is_empty() { "real".to_string() } else { x } };
    let light = { let x = s(&v, "light"); if x.is_empty() { "stage".to_string() } else { x } };
    let why = "a character is drawn by the character creator, in its own anime look";
    let views = crate::k::seg(&p, [("real", "Real"), ("clay", "Clay"), ("wire", "Wire"), ("textures", "Textures")].iter().map(|(k, l)| (l.to_string(), view == *k, Some(Msg::Gen(GMsg::View(k))))).collect());
    let mut light_c = Column::new().push(crate::k::chip(&p, format!("Light: {light} ▾"), false, Sz::Sm, Some(Msg::Gen(GMsg::Menu("light".into())))));
    if a.gn.menu.as_deref() == Some("light") {
        light_c = light_c.push(crate::k::menu(&p, view3d::LIGHTS.iter().map(|l| (l.0.to_string(), l.0 == light, Msg::Gen(GMsg::Light(l.0.to_string())))).collect(), 140.0));
    }
    let extra: E<'a> = match g {
        "characters" => crate::k::chip(&p, if a.gn.face { "Face · Whole body" } else { "Whole body / Face" }, a.gn.face, Sz::Sm, Some(Msg::Gen(GMsg::View("face")))),
        "clothing" => {
            let chars = a.gn.rolled.get("characters").cloned().unwrap_or_default();
            let on = s(&v, "on");
            let name_of = |d: &str| a.gn.items.get(d).map(|x| s(x, "name")).unwrap_or_default();
            let mut cc = Column::new().push(crate::k::chip(&p, format!("On: {} ▾", if on.is_empty() { "the base".to_string() } else { name_of(&on) }), false, Sz::Sm, Some(Msg::Gen(GMsg::Menu("on".into())))));
            if a.gn.menu.as_deref() == Some("on") {
                let mut items = vec![("The base character".to_string(), on.is_empty(), Msg::Gen(GMsg::Set("on", json!(""))))];
                items.extend(chars.iter().map(|d| (name_of(d), *d == on, Msg::Gen(GMsg::Set("on", json!(d))))));
                cc = cc.push(crate::k::menu(&p, items, 180.0));
            }
            cc.into()
        }
        "weapons" => {
            let chars = a.gn.rolled.get("characters").cloned().unwrap_or_default();
            let on = s(&v, "hand");
            let name_of = |d: &str| a.gn.items.get(d).map(|x| s(x, "name")).unwrap_or_default();
            let mut cc = Column::new().push(crate::k::chip(&p, format!("In a hand: {} ▾", if on.is_empty() { "nobody".to_string() } else { name_of(&on) }), false, Sz::Sm, Some(Msg::Gen(GMsg::Menu("hand".into())))));
            if a.gn.menu.as_deref() == Some("hand") {
                let mut items = vec![("On its own".to_string(), on.is_empty(), Msg::Gen(GMsg::Set("hand", json!(""))))];
                items.extend(chars.iter().map(|d| (name_of(d), *d == on, Msg::Gen(GMsg::Set("hand", json!(d))))));
                cc = cc.push(crate::k::menu(&p, items, 180.0));
            }
            cc.into()
        }
        _ => {
            let walk = a.gn.play.as_deref() == Some("Walk");
            let walk_c = crate::k::chip(&p, if walk { "❚❚ Walk" } else { "▶ Walk" }, walk, Sz::Sm, Some(Msg::Gen(GMsg::Play("Walk".into()))));
            // an AI monster's model.glb in the system's 3D viewer (or Hearth 3D), as Make a model's Open in viewer
            let glb = pick.map(|(d, x)| s(x, "made") == "ai" && Path::new(d).join("model.glb").is_file()).unwrap_or(false);
            row![walk_c, crate::k::chip(&p, "Open in viewer", false, Sz::Sm, glb.then_some(Msg::Gen(GMsg::OpenViewer)))].spacing(8.0).into()
        }
    };
    let mut change_c = Column::new().push(crate::k::chip(&p, "Change it with words…", false, Sz::Sm, pick.is_some().then_some(Msg::Gen(GMsg::Change(String::new())))));
    if let Some(cw) = &a.gn.change {
        change_c = change_c.push(w::input(&p, "make it red and longer", cw, 13.0, |x| Msg::Gen(GMsg::Change(x))).on_submit(Msg::Gen(GMsg::ChangeGo)).width(Length::Fixed(260.0)).padding(8.0));
    }
    let tools: Element<'_, Msg> = crate::glass::tools(
        a,
        Element::from(views),
        vec![
            Element::from(extra),
            Element::from(crate::k::chip(&p, "↻ Turn it", a.gn.turning, Sz::Sm, Some(Msg::Gen(GMsg::Turn)))),
            Element::from(light_c),
            Element::from(crate::k::chip(&p, "Make again", false, Sz::Sm, pick.is_some().then_some(Msg::Gen(GMsg::Again)))),
            Element::from(change_c),
        ],
    );
    let _ = why;
    let drawn_note = t("", 1.0, p.muted);
    // the viewport: the model (with its move playing), or the creator's picture of the character
    let stage: E<'a> = match pick {
        Some((d, it)) if drawn && view == "textures" => {
            // its material maps, as they are in its files
            let m = it.get("maps").cloned().unwrap_or(Value::Null);
            let mut row_m = Row::new().spacing(12.0);
            let mut any = false;
            for (k, label) in [("colour", "Colour"), ("rough", "Roughness"), ("normal", "Normal")] {
                let x = m.get(k).cloned().unwrap_or(Value::Null);
                let f = s(&x, "file");
                if let Some(h) = a.gn.pics.get(&f).filter(|_| !f.is_empty()) {
                    any = true;
                    row_m = row_m.push(column![image(h.clone()).content_fit(iced::ContentFit::Contain).width(Length::Fill).height(Length::Fill), t(format!("{label} · {}", s(&x, "from")), 12.0, p.muted)].spacing(6.0).width(Length::Fill));
                }
            }
            if any {
                container(row_m).padding(16.0).width(Length::Fill).height(Length::Fill).into()
            } else {
                let _ = d;
                container(t(if m.is_null() { "Its textures are shown once the creator has drawn it" } else { "No texture maps in its files: it's plain colours" }, 13.0, p.muted)).center(Length::Fill).into()
            }
        }
        Some((d, _)) if drawn => {
            // the creator's turn of it (Turn it, dragging, Real/Clay/Wire, Light), or its picture before that
            let frames = turn_dir(a, g).and_then(|dir| a.gn.turns.get(&dir));
            let h = match frames {
                Some(f) if !f.is_empty() => Some(f[(a.gn.turn_at.round() as i64).rem_euclid(f.len() as i64) as usize].clone()),
                _ if view == "real" && light == "stage" => a.gn.pics.get(&format!("{d}/{}", if a.gn.face { "face.png" } else { "picture.png" })).cloned(),
                _ => None,
            };
            let busy = turn_dir(a, g).is_some_and(|dir| a.gn.asked.contains(&format!("{dir}#turn")) && !a.gn.turns.contains_key(&dir));
            let body: E<'a> = match h {
                Some(h) => {
                    let z = a.gn.zoom.max(1.0);
                    responsive(move |size: iced::Size| {
                        container(image(h.clone()).content_fit(iced::ContentFit::Contain).width(Length::Fixed(size.width * z)).height(Length::Fixed(size.height * z)))
                            .center(Length::Fill)
                            .clip(true)
                            .into()
                    })
                    .into()
                }
                None => container(t(if busy { "The character creator is turning it…" } else if a.gn.drawing.contains(d) { "The character creator is drawing it…" } else { "No picture yet" }, 13.0, p.muted)).center(Length::Fill).into(),
            };
            mouse_area(body)
                .on_press(Msg::Gen(GMsg::DragStart))
                .on_release(Msg::Gen(GMsg::DragEnd))
                .on_exit(Msg::Gen(GMsg::DragEnd))
                .on_move(|pt| Msg::Gen(GMsg::DragTo(pt.x)))
                .on_scroll(|d| Msg::Gen(GMsg::Zoom(match d {
                    mouse::ScrollDelta::Lines { y, .. } => y,
                    mouse::ScrollDelta::Pixels { y, .. } => y / 40.0,
                })))
                .interaction(mouse::Interaction::Grab)
                .into()
        }
        Some((d, _)) if g == "weapons" && !s(&v, "hand").is_empty() => {
            let who = Path::new(&s(&v, "hand")).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            match a.gn.pics.get(&Path::new(d).join(format!("held-{who}.png")).to_string_lossy().to_string()) {
                Some(h) => image(h.clone()).content_fit(iced::ContentFit::Contain).width(Length::Fill).height(Length::Fill).into(),
                None => container(t("The character creator is putting it in her hand…", 13.0, p.muted)).center(Length::Fill).into(),
            }
        }
        Some((d, _)) => {
            let glow = v.get("glow").and_then(Value::as_bool).unwrap_or(true);
            let mesh = if g == "weapons" && !glow { a.gn.meshes.get(&format!("{d}#plain")).or_else(|| a.gn.meshes.get(d)) } else { a.gn.meshes.get(d) };
            let ov = match (mesh, a.gn.rigs.get(d), a.gn.play.as_deref()) {
                (Some(m), Some((rj, mj, wts)), Some(mv)) => arr(mj, "moves").into_iter().find(|x| s(x, "name") == mv).and_then(|x| rig::posed(m, rj, wts, x, a.gn.t)),
                _ => None,
            };
            let li = view3d::LIGHTS.iter().position(|l| l.0 == light).unwrap_or(4);
            // an AI monster standing still: its model.glb itself with its real textures (full.rs) over the room; while
            // a move plays, the posed preview (its rig moves the preview's points)
            let fm = a.gn.full.as_ref().filter(|f| f.0 == *d && ov.is_none() && a.gn.play.is_none() && matches!(view.as_str(), "real" | "clay")).map(|f| f.1.clone());
            let room = canvas_w(view3d::Viewport { rig: ov, on_rig: None, mesh: if fm.is_some() { None } else { mesh }, cam: a.cam, look: look_of(&v), light: li, floor: true, cache: &a.gn.cache, on_cam: Msg::Cam }).width(Length::Fill).height(Length::Fill);
            match fm {
                Some(f) => {
                    let l = view3d::LIGHTS[li];
                    let lin = |c: u8| (c as f32 / 255.0).powf(2.2);
                    let prog = crate::full::Program { full: f, cam: a.cam, look: if view == "clay" { 1 } else { 0 }, light: [lin(l.1[0]), lin(l.1[1]), lin(l.1[2]), l.4] };
                    iced::widget::Stack::with_children(vec![room.into(), iced::widget::Shader::new(prog).width(Length::Fill).height(Length::Fill).into()]).width(Length::Fill).height(Length::Fill).into()
                }
                None => room.into(),
            }
        }
        None => container(t("Roll 6, or describe it and Make it", 13.0, p.muted)).center(Length::Fill).into(),
    };
    // its card and state
    let it = pick.map(|(_, x)| x.clone()).unwrap_or(Value::Null);
    let cd = it.get("card").cloned().unwrap_or(Value::Null);
    let card_el: E<'a> = if cd.is_null() {
        Space::new().into()
    } else {
        crate::glass::card(a, column![tb(s(&cd, "name"), 13.0, p.text), t([s(&cd, "line1"), s(&cd, "line2"), s(&cd, "line3"), s(&cd, "line4")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n"), 12.0, p.muted)].spacing(6.0), 260.0)
    };
    let note: E<'a> = crate::glass::note(a, "Drag to turn it · scroll to zoom");
    let (state, steps) = state_line(a, g, &it);
    let bottom_right: E<'a> = match g {
        "characters" => row![t("Physics", 12.0, p.muted), crate::k::sw(&p, v.get("physics").and_then(Value::as_bool).unwrap_or(true), Some(Msg::Gen(GMsg::Set("physics", json!(!v.get("physics").and_then(Value::as_bool).unwrap_or(true))))))].spacing(8.0).align_y(iced::Center).into(),
        "clothing" => row![t("Try it on everyone", 12.0, p.muted), crate::k::sw(&p, v.get("everyone").and_then(Value::as_bool).unwrap_or(false), Some(Msg::Gen(GMsg::Set("everyone", json!(!v.get("everyone").and_then(Value::as_bool).unwrap_or(false))))))].spacing(8.0).align_y(iced::Center).into(),
        "weapons" => row![t("Show the glow", 12.0, p.muted), crate::k::sw(&p, v.get("glow").and_then(Value::as_bool).unwrap_or(true), Some(Msg::Gen(GMsg::Set("glow", json!(!v.get("glow").and_then(Value::as_bool).unwrap_or(true))))))].spacing(8.0).align_y(iced::Center).into(),
        _ => {
            let made: Vec<String> = it.get("movesMade").and_then(Value::as_array).map(|x| x.iter().filter_map(|y| y.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let mut r = Row::new().spacing(6.0);
            for mv in ["Idle", "Walk", "Run", "Attack", "Hit", "Die"] {
                let name = if mv == "Walk" && !made.iter().any(|x| x == "Walk") { made.iter().find(|x| matches!(x.as_str(), "Slither" | "Crawl" | "Fly")).cloned().unwrap_or(mv.to_string()) } else if mv == "Run" && !made.iter().any(|x| x == "Run") { continue } else { mv.to_string() };
                let have = made.iter().any(|x| *x == name);
                r = r.push(crate::k::chip(&p, name.clone(), a.gn.play.as_deref() == Some(name.as_str()), Sz::Sm, have.then_some(Msg::Gen(GMsg::Play(name.clone())))));
            }
            r.into()
        }
    };
    let tg = if steps.contains("…") { Tg::Warn } else { Tg::Ok };
    // a narrower window (a laptop at 150 %): the state on its own line and the moves under it, so neither is cut off
    let bottom: E<'a> = if a.size.width >= 1500.0 {
        row![w::tag(&p, state, tg), ui::gap(10.0, 1.0), t(steps, 12.0, p.text), Space::new().width(Length::Fill), bottom_right].align_y(iced::Center).into()
    } else {
        column![row![w::tag(&p, state, tg), ui::gap(10.0, 1.0), t(steps, 12.0, p.text)].align_y(iced::Center), bottom_right].spacing(6.0).into()
    };
    let _ = drawn_note;
    let over = crate::glass::over(a, row![note, Space::new().width(Length::Fill), card_el].into(), bottom.into());
    crate::glass::part(a, 2);
    let below: E<'a> = container(cards_below(a, g, &it)).height(Length::Fixed(176.0)).into();
    let stage: E<'a> = container(stage).width(Length::Fill).height(Length::Fill).style(ui::boxed(Color::from_rgb8(0x1e, 0x1b, 0x22), 0.0, None)).into();
    let (bg, mid) = crate::glass::split_stage(stage);
    (bg, crate::glass::middle(a, tools.into(), over, Some(below), mid))
}

fn state_line(a: &App, g: &str, it: &Value) -> (String, String) {
    if a.gn.busy == Some(GENS.iter().map(|(k, _)| *k).find(|k| *k == g).unwrap_or("weapons")) {
        return ("MAKING".into(), "Rolling from parts…".into());
    }
    if let (true, Some(job)) = (g == "clothing", a.gn.outfit.as_ref()) {
        // each piece the AI makes, ✓ as it's worn; the outfit's other pieces come from the packs (6 in all)
        let n = job.pieces.len();
        let done = job.pieces.iter().filter(|p| p.done).count();
        let names: Vec<String> = job.pieces.iter().map(|p| {
            let w = if p.word.is_empty() { p.piece.to_lowercase() } else { p.word.clone() };
            let w = w[..1].to_uppercase() + &w[1..];
            format!("{w} {}", if p.done { "✓" } else { "…" })
        }).collect();
        let took: Vec<f32> = job.pieces.iter().filter_map(|p| p.took).collect();
        let each = if took.is_empty() { 180.0 } else { took.iter().sum::<f32>() / took.len() as f32 };
        let left = ((n - done) as f32 * each / 60.0).ceil().max(1.0);
        return ("MAKING".into(), format!("{} · {} of 6 · about {left:.0} min left", names.join(" · "), 6usize.saturating_sub(n) + done));
    }
    if let Some(id) = a.gn.making.get(GENS.iter().map(|(k, _)| *k).find(|k| *k == g).unwrap_or("weapons")) {
        if let Some(m) = a.item(id) {
            if m.pointer("/done/ok").and_then(Value::as_bool) != Some(true) {
                let st = m.pointer("/done/error").and_then(Value::as_str).map(|e| format!("It didn't work: {e}")).unwrap_or_else(|| "On the Nvidia PC: words → picture → model…".into());
                return ("MAKING".into(), st);
            }
        }
    }
    if g == "monsters" {
        if let Some(x) = monster_queue_line(a) {
            return x;
        }
    }
    if it.is_null() {
        return ("READY".into(), "Nothing made yet".into());
    }
    let steps = it.get("steps").cloned().unwrap_or(Value::Null);
    match g {
        "monsters" if !steps.is_null() && s(it, "made") == "ai" => {
            let line = [("picture", "Picture"), ("shape", "shape"), ("textures", "textures"), ("rig", "rig"), ("moves", "moves")].iter().filter_map(|(k, l)| steps.get(*k).and_then(Value::as_f64).map(|x| format!("{l} {}", took(x)))).collect::<Vec<_>>().join(" · ");
            let mut c = line.chars();
            ("DONE".into(), c.next().map(|x| x.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default())
        }
        "monsters" if !steps.is_null() => ("DONE".into(), format!("Shape {:.1} s · rig {:.1} s · moves {:.1} s", f(&steps, "shape", 0.0), f(&steps, "rig", 0.0), f(&steps, "moves", 0.0))),
        "characters" => ("READY".into(), "All parts from your packs · no AI needed this time".into()),
        "clothing" => ("READY".into(), format!("{} · made from your packs' pieces", s(it, "name"))),
        _ => ("READY".into(), "Grip point and swing arc set for the fighting".into()),
    }
}

/// AI monsters in the Nvidia PC's queue, live from its status (red flag 18): the one being made with each step
/// (✓ done, … now), which of its batch it is, and about how long until the queue's monsters are all made.
fn monster_queue_line(a: &App) -> Option<(String, String)> {
    if a.up != Some(true) {
        return None;
    }
    let q: Vec<&Value> = arr(&a.status, "queue").into_iter().filter(|x| x.get("monster").and_then(Value::as_bool) == Some(true)).collect();
    if q.is_empty() {
        return None;
    }
    let n = q.len();
    let more = if n > 1 { format!(" · {} more after it", n - 1) } else { String::new() };
    let run = a.status.get("running").filter(|r| !r.is_null() && q.iter().any(|x| x.get("id") == r.get("id")));
    let Some(r) = run else {
        let playing = a.status.get("playing").and_then(Value::as_bool) == Some(true);
        let what = if n == 1 { "1 monster".to_string() } else { format!("{n} monsters") };
        return Some(("WAITING".into(), if playing { format!("{what} in the Nvidia PC's queue · waiting while you play…") } else { format!("{what} in the Nvidia PC's queue · starting…") }));
    };
    let pl = r.get("pipeline").cloned().unwrap_or(Value::Null);
    let mut parts: Vec<String> = Vec::new();
    let mut each = 0.0;
    for x in arr(&pl, "steps") {
        each += f(x, "est", 60.0);
        let label = s(x, "label");
        match s(x, "state").as_str() {
            "done" => parts.push(format!("{label} ✓")),
            "running" => parts.push(format!("{label} …")),
            "failed" => parts.push(format!("{label} ✗")),
            "skipped" => {}
            _ => parts.push(label),
        }
    }
    let b = pl.get("batch").cloned().unwrap_or(Value::Null);
    let which = match (b.get("i").and_then(Value::as_u64), b.get("n").and_then(Value::as_u64)) {
        (Some(i), Some(nb)) if nb > 1 => format!("Monster {i} of {nb}"),
        _ => s(r, "id"),
    };
    let left = (f(r, "left", 0.0) + each * (n as f64 - 1.0)) / 60.0;
    Some(("MAKING".into(), format!("{which} · {} · about {:.0} min left{more}", parts.join(" · "), left.ceil().max(1.0))))
}

fn cards_below<'a>(a: &'a App, g: &str, it: &Value) -> E<'a> {
    let p = a.p;
    let nums = it.get("numbers").cloned().unwrap_or(Value::Null);
    let stat = |l: &str, v: String| -> E<'a> { row![t(l.to_string(), 13.0, p.text), Space::new().width(Length::Fill), tb(v, 13.0, p.text)].into() };
    let reroll = |what: &'static str| -> E<'a> { crate::k::click(t(" ↻", 13.0, p.accent), Msg::Gen(GMsg::Reroll(what)), 8.0).into() };
    match g {
        "characters" => {
            let st = it.get("settings").cloned().unwrap_or(Value::Null);
            let rec = it.get("recipe").cloned().unwrap_or(Value::Null);
            let made_from = column![
                cap(&p, "Made from"),
                row![t("Base: ", 13.0, p.text), tb(s(&a.gn.kinds, "baseName"), 13.0, p.text), t(" · Hair: ", 13.0, p.text), tb(part_of(a, "hair", &s(&rec, "hair")), 13.0, p.text), t(" · Outfit: ", 13.0, p.text), tb(part_of(a, "outfits", &s(&rec, "outfit")), 13.0, p.text)],
                t(format!("Extras: {} · Colours: {}", if s(&rec, "extras").is_empty() { "none".into() } else { s(&rec, "extras") }, s(&rec, "colors")), 13.0, p.text),
            ]
            .spacing(4.0);
            let story = column![
                cap(&p, "Name and story (optional)"),
                row![
                    t(format!("Name: {}", s(&st, "name")), 13.0, p.text),
                    reroll("name"),
                    t(format!(" · Kind: {} · Class: ", s(&st, "kind_rolled").to_lowercase()), 13.0, p.text),
                    pick_menu(a, "class", s(&st, "class"), strs(&a.gn.kinds, "classes")),
                    t(" · Voice: ", 13.0, p.text),
                    pick_menu(a, "voice", s(&st, "voice"), strs(&a.gn.kinds, "voices")),
                ]
                .align_y(iced::Center),
                row![t(s(&st, "story"), 12.0, p.muted).width(Length::Fill), reroll("story")],
            ]
            .spacing(4.0);
            row![card(&p, made_from), card(&p, story)].spacing(10.0).height(Length::Fill).into()
        }
        "clothing" => {
            let st = it.get("settings").cloned().unwrap_or(Value::Null);
            // its colour, roughness and normal maps, as they are in its files; one it hasn't is said so
            let m = it.get("maps").cloned().unwrap_or(Value::Null);
            let mut maps = Row::new().spacing(8.0);
            for (k, label) in [("colour", "Colour"), ("rough", "Roughness"), ("normal", "Normal")] {
                let x = m.get(k).cloned().unwrap_or(Value::Null);
                let f = s(&x, "file");
                let tile: E<'a> = match a.gn.pics.get(&f) {
                    Some(h) if !f.is_empty() => image(h.clone()).content_fit(crate::glass::cover(iced::ContentFit::Fill)).width(Length::Fill).height(64.0).into(),
                    _ => container(t(if m.is_null() { "Shown once it's drawn" } else { "None" }, 11.0, p.muted)).center_x(Length::Fill).center_y(64.0).style(hearth_oss_kit_a::glass_box(&p, p.text, p.bg, p.r(8.0), Some((p.line, 1.0)))).into(),
                };
                let why = if f.is_empty() { s(&x, "from") } else { label.to_string() };
                maps = maps.push(column![tile, t(why, 11.0, p.muted)].spacing(4.0).width(Length::Fill));
            }
            let fit = it.get("fit").cloned().unwrap_or(Value::Null);
            let fit_line = if fit.is_null() { "Turn on Try it on everyone to check it on each character".to_string() } else { arr(&fit, "who").iter().map(|x| format!("{} {}", s(x, "name"), if x.get("ok").and_then(Value::as_bool) == Some(true) { "✓".to_string() } else { format!("✗ ({})", s(x, "worst")) })).collect::<Vec<_>>().join(" · ") };
            row![card(&p, column![cap(&p, "Its materials (PBR)"), maps]), card(&p, column![cap(&p, "Fit check"), t(fit_line, 13.0, p.text), t(s(&fit, "note"), 12.0, p.muted)].spacing(4.0))].spacing(10.0).height(Length::Fill).into()
        }
        "weapons" => {
            let game = column![
                cap(&p, "In the game"),
                stat("Attack", nums.get("attack").map(|x| x.to_string()).unwrap_or_else(|| "—".into())),
                stat("Speed", format!("{} swings a second", nums.get("speed").map(|x| x.to_string()).unwrap_or_else(|| "—".into()))),
                stat(&format!("{} damage", s(&it.get("settings").cloned().unwrap_or(Value::Null), "element")), s(&nums, "element")),
                row![t("Skill", 13.0, p.text), Space::new().width(Length::Fill), tb(s(&nums, "skill"), 13.0, p.text), reroll("skill")].align_y(iced::Center),
            ]
            .spacing(4.0);
            let where_ = column![
                cap(&p, "Where it shows up"),
                t(format!("Drops from: {}", s(&nums, "drops")), 13.0, p.text),
                t(format!("Shop: {} · Price if sold: {} gold", s(&nums, "shop"), nums.get("price").and_then(Value::as_u64).map(forge::commas).unwrap_or_default()), 13.0, p.text),
                row![t(format!("Description: {}", s(it, "description")), 12.0, p.muted).width(Length::Fill), reroll("description")],
            ]
            .spacing(4.0);
            row![card(&p, game), card(&p, where_)].spacing(10.0).height(Length::Fill).into()
        }
        _ => {
            let game = column![
                cap(&p, "In the game"),
                stat("Level and health", format!("Lv {} · {} HP", nums.get("level").map(|x| x.to_string()).unwrap_or_default(), nums.get("health").and_then(Value::as_u64).map(forge::commas).unwrap_or_default())),
                stat("Attacks", s(&nums, "attacks")),
                stat("Weak to", s(&nums, "weak")),
                stat("Lives on", s(&nums, "floors")),
            ]
            .spacing(4.0);
            let wp = nums.get("weapon").cloned().unwrap_or(Value::Null);
            let drops = strs(&nums, "drops").join(" · ");
            let weapon_link: E<'a> = crate::k::click(t(format!("{} ({}) · made in Weapons & items ›", s(&wp, "name"), s(&wp, "rarity")), 13.0, p.accent), Msg::Gen(GMsg::Send("drop-weapon")), 4.0);
            let dr = column![cap(&p, "Drops"), t(drops, 13.0, p.text), weapon_link, t(format!("XP {} · gold {}", nums.get("xp").map(|x| x.to_string()).unwrap_or_default(), s(&nums, "gold")), 13.0, p.text)].spacing(4.0);
            row![card(&p, game), card(&p, dr)].spacing(10.0).height(Length::Fill).into()
        }
    }
}

/// A choice shown as its value with ▾, opening its list (a character's class, voice).
fn pick_menu<'a>(a: &'a App, k: &'static str, cur: String, items: Vec<String>) -> E<'a> {
    let p = a.p;
    let key = format!("field:{k}");
    let mut c = Column::new().push(crate::k::click(t(format!("{cur} ▾"), 13.0, p.accent), Msg::Gen(GMsg::Menu(key.clone())), 8.0));
    if a.gn.menu.as_deref() == Some(key.as_str()) {
        c = c.push(crate::k::menu(&p, items.into_iter().map(|x| (x.clone(), x == cur, Msg::Gen(GMsg::SetField(k, x)))).collect(), 150.0));
    }
    c.into()
}

/// A part as the board names it: its pack and its letter ("VRoid samples J").
fn part_of(a: &App, list: &str, file: &str) -> String {
    let path = file.strip_prefix("file:").unwrap_or(file);
    if path.is_empty() {
        return "its own".into();
    }
    arr(&a.gn.kinds, list)
        .into_iter()
        .find(|h| s(h, "path") == path)
        .map(|h| format!("{} {}", s(h, "pack").replace('-', " ").split(' ').map(|w| { let mut c = w.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }).collect::<Vec<_>>().join(" ").replace("Vroid", "VRoid"), s(h, "label")))
        .unwrap_or_else(|| Path::new(path).file_stem().map(|x| x.to_string_lossy().replace("AvatarSample_", "")).unwrap_or_default())
}

fn right<'a>(a: &'a App) -> E<'a> {
    let p = a.p;
    let g = a.page;
    hearth_ui::keynav::group("forge-right");
    let targets: Vec<(&str, &'static str)> = match g {
        "characters" => vec![("Character creator · keep editing", "creator"), ("Anime game · people (NPCs)", "npcs"), ("Anime game · your hero", "hero"), ("Hearth 3D · open and keep working", "hearth3d"), ("Save as… .vrm .glb", "vrm")],
        "clothing" => vec![("Character creator · Outfit list", "outfits"), ("Anime game · shop and loot", "shop"), ("Pack: my clothing (a mod others can use)", "pack"), ("Save as… .vrm .glb", "vrm")],
        "weapons" => vec![("Anime game · loot and shops", "loot"), ("Anime game · your hero's hand", "hand"), ("Hearth 3D · open and keep working", "hearth3d"), ("Save as… .glb .fbx", "glb")],
        _ => vec![("Anime game · labyrinth monsters", "labyrinth"), ("Anime game · reborn as (play as it)", "reborn"), ("Noclip Protocol (O3DE) · .fbx", "o3de"), ("Hearth 3D · open and keep working", "hearth3d"), ("Save as… .glb .fbx", "fbx")],
    };
    let mut ts = Column::new().spacing(8.0);
    for (l, k) in targets {
        ts = ts.push(target(&p, l, Msg::Gen(GMsg::Send(k))));
    }
    let gk: &'static str = GENS.iter().map(|(k, _)| *k).find(|k| *k == g).unwrap_or("weapons");
    let rolled = a.gn.rolled.get(gk).cloned().unwrap_or_default();
    let cur = picked(a, g).map(|(d, _)| d.clone()).unwrap_or_default();
    let mut grid = Column::new().spacing(8.0);
    let mut r = Row::new().spacing(8.0);
    for (i, d) in rolled.iter().enumerate() {
        if i > 0 && i % 2 == 0 {
            grid = grid.push(r);
            r = Row::new().spacing(8.0);
        }
        let name = a.gn.items.get(d).map(|x| s(x, "name")).unwrap_or_default();
        let pic: E<'a> = if matches!(g, "characters" | "clothing") {
            match a.gn.pics.get(&format!("{d}/picture.png")) {
                Some(h) => image(h.clone()).content_fit(crate::glass::cover(iced::ContentFit::Contain)).width(Length::Fill).height(Length::Fill).into(),
                None => container(t("drawing…", 11.0, p.muted)).center(Length::Fill).into(),
            }
        } else {
            match (a.gn.meshes.get(d), a.gn.caches.get(d)) {
                (Some(m), Some(cache)) => canvas_w(view3d::Viewport { rig: None, on_rig: None, mesh: Some(m), cam: Cam { yaw: 0.7, pitch: 0.3, zoom: 1.0, pan: (0.0, 0.0) }, look: Look::Real, light: 4, floor: false, cache, on_cam: Msg::Cam }).width(Length::Fill).height(Length::Fill).into(),
                _ => container(Space::new()).width(Length::Fill).height(Length::Fill).into(),
            }
        };
        let tile = container(iced::widget::Stack::with_children(vec![
            pic,
            container(column![Space::new().height(Length::Fill), container(t(name, 10.0, p.text)).padding(Padding { top: 1.0, right: 5.0, bottom: 1.0, left: 5.0 }).style(ui::boxed(Color::from_rgba(0.0, 0.0, 0.0, 0.6), 4.0, None))]).padding(6.0).width(Length::Fill).height(Length::Fill).into(),
        ]))
        .clip(true)
        .width(Length::FillPortion(1))
        .height(Length::Fixed(64.0))
        .style(ui::boxed(Color::from_rgb8(0x1a, 0x16, 0x14), p.r(10.0), Some(if *d == cur { (p.accent, 2.0) } else { (p.line, 1.0) })));
        r = r.push(crate::k::click(tile, Msg::Gen(GMsg::Pick(d.clone())), 8.0));
    }
    for _ in rolled.len() % 2..if rolled.len() % 2 == 0 { 0 } else { 2 } {
        r = r.push(Space::new().width(Length::FillPortion(1)));
    }
    grid = grid.push(r);
    let kept = match g {
        "characters" => "Every character kept in ~/Hearth/Forge/characters with its words, locks and settings · ",
        "clothing" => "Every outfit kept in ~/Hearth/Forge/clothing and shows up in the creator's Outfit tab · ",
        "weapons" => "Every weapon and item kept in ~/Hearth/Forge/weapons and ~/Hearth/Forge/items · ",
        _ => "Every monster kept in ~/Hearth/Forge/monsters with its rig, moves and numbers · ",
    };
    let hint = if g == "weapons" { "Rolling makes the shape from parts at once; AI adds the fine detail (Make) when you want it" } else { "Pick one, lock what you like, roll again." };
    let body = column![
        w::h2(&p, "Send it to"),
        ui::gap(1.0, 10.0),
        ts,
        cap(&p, "Rolled"),
        t(hint, 12.0, p.text),
        cap(&p, "Made lately"),
        grid,
        container(row![t(kept, 12.0, p.muted), crate::k::link(&p, "Edit layout", 12.0, Msg::Describe(hearth_ui::arrange::edit_layout()))].wrap()).padding(Padding { top: 12.0, right: 0.0, bottom: 0.0, left: 0.0 }),
    ];
    crate::glass::side(a, "forge-right", 330.0, body.into(), None)
}

/// Boards Characters, Clothing, Weapons and Monsters in the Liquid Glass look: the model behind, the three panels over it.
pub fn page<'a>(a: &'a App) -> crate::glass::Page<'a> {
    crate::glass::only(a, 0, 3);
    let left = side(a);
    crate::glass::only(a, 1, 3);
    let (stage, middle) = middle(a);
    crate::glass::only(a, 2, 3);
    let right = right(a);
    crate::glass::only(a, 0, 0);
    let (bold, after) = credit();
    let names = match a.page {
        "characters" => "Make a character",
        "clothing" => "Make clothing",
        "weapons" => "Make weapons",
        _ => "Make monsters",
    };
    crate::glass::Page { stage, body: crate::glass::Body::Three { left, middle, right, names: [names, "The model", "Send it to"] }, credit: (bold, after) }
}

pub fn credit() -> (&'static str, &'static str) {
    ("generators: AI from your words (Hunyuan3D on the Nvidia PC first, Tripo3D if it's off) and Random + sliders from parts (instant, free)", "")
}

/// Frames are asked for only while a monster's move plays or the model turns.
pub fn ticking(a: &App) -> bool {
    is_gen(a.page) && (a.gn.play.is_some() || a.gn.turning)
}

/// After the made list comes back: a model the Nvidia PC made for a generator (Make), once done, is rigged and given
/// its moves (a monster: UniRig, then Attack, Hit and Die added to its body's own moves), then brought into the
/// generator's own folder with its card and game numbers (forge_gen.py adopt), where its page shows it.
pub fn after_made(a: &mut App) -> Task<Msg> {
    let mut t = vec![outfit_next(a), monsters_made(a)];
    let making: Vec<(&'static str, String)> = a.gn.making.iter().map(|(g, id)| (*g, id.clone())).collect();
    for (g, id) in making {
        let Some(it) = a.item(&id).cloned() else { continue };
        if it.pointer("/done/ok").and_then(Value::as_bool) != Some(true) {
            continue;
        }
        let files: Vec<String> = arr(&it, "files").iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
        let has = |f: &str| files.iter().any(|x| x == f);
        // rigging needs the Nvidia PC (a monster Tripo3D made while it's off comes in as it is, to Rig it later)
        if g == "monsters" && a.up == Some(true) {
            if !has("rig.json") {
                if a.gn.asked.insert(format!("rig:{id}")) {
                    let plan = s(&settings(a, g), "plan");
                    let says = match plan.as_str() { "Snake" => "it has no legs, it's a snake".to_string(), "Slime" => "it has no legs".to_string(), "Flying" => "it has two legs and two wings".to_string(), p => format!("it has {p}") };
                    let (b, id2) = (a.base.clone(), id.clone());
                    a.gn.said = "Made: rigging it on the Nvidia PC…".into();
                    t.push(Task::perform(forge::bg(move || forge::post_json(&b, &format!("/made/{id2}/rig"), &json!({"rigger": "unirig", "bones": "usual", "skin": "natural", "mirror": "mirror", "names": "plain", "says": says}))), move |r| Msg::Gen(GMsg::Queued(g, r.unwrap_or_else(|| Err("it stopped".into())).map(|_| json!({}))))));
                }
                continue;
            }
            if a.gn.asked.insert(format!("moves:{id}")) {
                let (b, id2) = (a.base.clone(), id.clone());
                t.push(Task::perform(
                    forge::bg(move || {
                        for mv in ["Attack", "Hit", "Die"] {
                            forge::post_json(&b, &format!("/made/{id2}/animate"), &json!({"add": {"name": mv, "kind": "auto"}}))?;
                        }
                        Ok(json!({}))
                    }),
                    move |r| Msg::Gen(GMsg::Queued(g, r.unwrap_or_else(|| Err("it stopped".into())))),
                ));
                continue;
            }
            let moves_done = has("moves.json") && forge::made_file(&a.base, &id, "moves.json").and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map(|m| ["Attack", "Hit", "Die"].iter().all(|n| arr(&m, "moves").iter().any(|x| s(x, "name") == *n && s(x, "state") == "made"))).unwrap_or(false);
            if !moves_done {
                continue;
            }
        }
        if !a.gn.asked.insert(format!("adopt:{id}")) {
            continue;
        }
        a.gn.making.remove(g);
        let file = forge::data().join(format!("gen-{g}-adopt.json"));
        let st = it.pointer("/ask/genSettings").cloned().filter(Value::is_object).unwrap_or_else(|| settings(a, g));
        let _ = hearth_ui::settings_file::write_json(&file, &st);
        let (b, id2, grp, creator) = (a.base.clone(), id.clone(), group(a, g), a.pref("creatorDir", ""));
        t.push(Task::perform(
            forge::bg(move || -> run::Output {
                let d = match forge::ensure_local(&b, &id2) {
                    Ok(d) => d,
                    Err(e) => return run::Output { ok: false, code: 1, out: json!({"ok": false, "error": e}).to_string(), err: String::new() },
                };
                for f in ["preview.json", "rig.json", "preview-rig.json", "rigged.glb", "animated.glb", "moves.json", "moves-ask.json", "rig-raw.json"] {
                    if !d.join(f).is_file() {
                        if let Some(x) = forge::made_file(&b, &id2, f) {
                            let _ = std::fs::write(d.join(f), x);
                        }
                    }
                }
                run::blocking(&helper(&["adopt", &grp, &file.to_string_lossy(), &d.to_string_lossy()], &creator))
            }),
            move |o| Msg::Gen(GMsg::MadeOne(g, o.unwrap_or(run::Output { ok: false, code: -1, out: String::new(), err: "it stopped".into() }))),
        ));
    }
    Task::batch(t)
}

/// Monsters the Nvidia PC made by AI (its monster jobs: "pipeline": "monster"), each brought into
/// ~/Hearth/Forge/monsters once it's done (forge_gen.py adopt; adopted.json beside what was made says it's in), with
/// its rig and moves; one that couldn't be made says why, with Try again and Quick sketch. Found from the made list
/// itself, so ones made while Hearth Forge was closed come in when it's opened.
fn monsters_made(a: &mut App) -> Task<Msg> {
    let mut t = Vec::new();
    let mine: Vec<Value> = a.made.iter().filter(|m| m.pointer("/ask/pipeline").and_then(Value::as_str) == Some("monster")).cloned().collect();
    for it in mine {
        let id = s(&it, "id");
        if id.is_empty() {
            continue;
        }
        let ask = it.get("ask").cloned().unwrap_or(Value::Null);
        match it.pointer("/done/ok").and_then(Value::as_bool) {
            Some(true) => {
                // brought in on this device already (each device keeps its own monsters folder)
                if forge::forge_dir().join(&id).join("adopted.json").is_file() || !a.gn.asked.insert(format!("adopt:{id}")) {
                    continue;
                }
                if let Some(why) = it.pointer("/done/rigFailed").and_then(Value::as_str) {
                    a.gn.said = format!("{}: {why}", s(&ask, "title"));
                }
                let file = forge::data().join(format!("gen-monsters-adopt-{}.json", slug_of(&id)));
                let st = ask.get("genSettings").cloned().filter(Value::is_object).unwrap_or_else(|| settings(a, "monsters"));
                let _ = hearth_ui::settings_file::write_json(&file, &st);
                let (b, id2, creator) = (a.base.clone(), id.clone(), a.pref("creatorDir", ""));
                t.push(Task::perform(
                    forge::bg(move || -> run::Output {
                        let d = match forge::ensure_local(&b, &id2) {
                            Ok(d) => d,
                            Err(e) => return run::Output { ok: false, code: 1, out: json!({"ok": false, "error": e}).to_string(), err: String::new() },
                        };
                        for f in ["preview.json", "rig.json", "preview-rig.json", "rigged.glb", "animated.glb", "moves.json", "moves-ask.json", "rig-raw.json", "rig-ask.json"] {
                            if !d.join(f).is_file() {
                                if let Some(x) = forge::made_file(&b, &id2, f) {
                                    let _ = std::fs::write(d.join(f), x);
                                }
                            }
                        }
                        let o = run::blocking(&helper(&["adopt", "monsters", &file.to_string_lossy(), &d.to_string_lossy()], &creator));
                        let _ = std::fs::remove_file(&file);
                        o
                    }),
                    move |o| Msg::Gen(GMsg::MadeOne("monsters", o.unwrap_or(run::Output { ok: false, code: -1, out: String::new(), err: "it stopped".into() }))),
                ));
            }
            Some(false) => {
                let at = it.pointer("/done/at").and_then(Value::as_i64).unwrap_or(0);
                if at >= a.gn.since && a.gn.since > 0 && a.gn.asked.insert(format!("failed:{id}")) {
                    let why = it.pointer("/done/error").and_then(Value::as_str).unwrap_or("it stopped");
                    a.gn.fallback = Some(Fallback { why: format!("{} couldn't be made: {why}", s(&ask, "title")), roll: false, retry: true, settings: ask.get("genSettings").cloned().filter(Value::is_object) });
                }
            }
            None => {}
        }
    }
    Task::batch(t)
}

fn slug_of(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

/// A time in seconds as the state line says it ("41 s", "2.8 min").
fn took(secs: f64) -> String {
    if secs < 90.0 { format!("{secs:.0} s") } else { format!("{:.1} min", secs / 60.0) }
}
