//! KWin's own settings, as Mantel's KwinSettings.qml / KwinGate.qml read and change them: through
//! hearth-kwin-settings (status, get, set FILE with {group: {key: value or null}} on its stdin), which writes only the
//! keys changed here (kwinrc, kdeglobals, kaccessrc) and asks KWin to read them again. Nothing is written when a page
//! opens. Changes show at once and are saved together half a second later (a slider moves in small steps).
//!
//! Fedora edition: KDE Plasma runs on KWin, so the helper is told HEARTH_WM=kwin (kit::helper_env) and these pages
//! are live there; Mantel on KWin (Debian) sets it itself. Anywhere else they show greyed, with why.
//!
//! And the five pages of Personalization that are KWin's (SetKwinEffects/Desktops/Tiling/Edges/Windows.qml).

use super::kit::{self, dropdown, iact, irow_if, pick_dialog, slide, small, Ic};
use crate::widgets::*;
use hearth_ui::run;
use hearth_ui::ui::{self, t, t1, G};
use crate::widgets::btn;
use hearth_ui::Pal;
use iced::widget::{column, container, row, Column, Row, Space};
use iced::{Element, Length, Padding, Task};
use serde_json::{json, Map, Value};

type E<'a> = Element<'a, KMsg>;

#[derive(Default)]
pub struct Kw {
    pub st: Option<Value>,
    pub files: Map<String, Value>,
    pub bad: Map<String, Value>,
    pending: Map<String, Value>,
    flushing: bool,
    pub saving: u32,
    pub msg: String,
    pub msg_bad: bool,
    pub asking: bool,
    pub pick: Option<String>,
    // Virtual desktops
    pub ds: Value,
    pub names: Vec<String>,
    // Tiling
    pub outs: Vec<Value>,
    pub layouts: Map<String, Value>,
    pub padding: f32,
    pub screen: usize,
    pub skip: usize,
    tiles_due: bool,
    gap_due: bool,
}

#[derive(Debug, Clone)]
pub enum KMsg {
    Status(run::Output),
    Got(run::Output),
    Set(&'static str, Value),
    Flush,
    Saved(String, run::Output),
    Shortcut(&'static str),
    Did(run::Output),
    Open(String),
    Close,
    // Virtual desktops
    DesktopsGot(run::Output),
    Desktops(Value),
    Name(usize, String),
    NameSave(usize),
    // Tiling
    Outputs(run::Output),
    Screen(usize),
    Preset(usize),
    ColWidth(usize, f32),
    ColRows(usize, usize),
    ColRemove(usize),
    ColAdd,
    Gap(f32),
    TilesFlush,
    TilesSaved(run::Output),
    Go(&'static str),
}

fn helper(args: &[&str]) -> Vec<String> {
    kit::job("hearth-kwin-settings", args)
}

impl Kw {
    /// Reads KWin's status (and, when it's live, its settings). `page` asks for that page's own reads too.
    pub fn open(&mut self, page: &str) -> Task<KMsg> {
        self.msg.clear();
        let mut t = vec![];
        if self.st.is_none() && !self.asking {
            self.asking = true;
            t.push(Task::perform(kit::run_in(helper(&["status"]), String::new()), KMsg::Status));
        } else if self.keys() {
            t.push(Task::perform(kit::run_in(helper(&["get"]), String::new()), KMsg::Got));
        }
        match page {
            "kwin-desktops" => t.push(Task::perform(kit::run_in(helper(&["desktops"]), String::new()), KMsg::DesktopsGot)),
            "kwin-tiling" => t.push(Task::perform(kit::run_in(helper(&["outputs"]), String::new()), KMsg::Outputs)),
            _ => {}
        }
        Task::batch(t)
    }

    pub fn ready(&self) -> bool {
        self.st.is_some()
    }
    pub fn live(&self) -> bool {
        self.st.as_ref().map(|s| kit::b_of(s, "live")).unwrap_or(false)
    }
    /// Sticky, slow, bounce, toggle and mouse keys work here: KWin's, or Firebox's (kaccessrc on both).
    pub fn keys(&self) -> bool {
        self.live() || self.st.as_ref().map(|s| kit::b_of(s, "keys")).unwrap_or(false)
    }
    pub fn running(&self) -> bool {
        self.st.as_ref().map(|s| kit::b_of(s, "running")).unwrap_or(false)
    }
    pub fn preview(&self) -> bool {
        self.st.as_ref().map(|s| kit::b_of(s, "preview")).unwrap_or(false)
    }
    pub fn version(&self) -> String {
        self.st.as_ref().map(|s| kit::s_of(s, "version")).unwrap_or_default()
    }
    /// KWin's version as a number (6.3 → 603), 0 when not known.
    pub fn ver(&self) -> u32 {
        let v = self.version();
        let mut it = v.split('.');
        match (it.next().and_then(|x| x.parse::<u32>().ok()), it.next().and_then(|x| x.parse::<u32>().ok())) {
            (Some(a), Some(b)) => a * 100 + b,
            _ => 0,
        }
    }

    // ---- reading (values are KDE's text: "true", "4", "0.5")
    pub fn v(&self, file: &str, group: &str, key: &str) -> Option<String> {
        self.files.get(file).and_then(|f| f.get(group)).and_then(|g| g.get(key)).map(|x| match x {
            Value::String(s) => s.clone(),
            o => o.to_string(),
        })
    }
    pub fn s(&self, file: &str, group: &str, key: &str, d: &str) -> String {
        self.v(file, group, key).unwrap_or_else(|| d.to_string())
    }
    pub fn b(&self, file: &str, group: &str, key: &str, d: bool) -> bool {
        match self.v(file, group, key) {
            Some(x) if !x.is_empty() => x.eq_ignore_ascii_case("true") || x == "1",
            _ => d,
        }
    }
    pub fn n(&self, file: &str, group: &str, key: &str, d: f64) -> f64 {
        self.v(file, group, key).and_then(|x| x.trim().parse::<f64>().ok()).unwrap_or(d)
    }
    pub fn list(&self, file: &str, group: &str, key: &str, d: &[i64]) -> Vec<i64> {
        match self.v(file, group, key) {
            Some(x) => x.split(',').filter_map(|s| s.trim().parse::<i64>().ok()).collect(),
            None => d.to_vec(),
        }
    }
    /// An effect is on: what you chose, else KWin's own default (status.defaults).
    pub fn effect_on(&self, id: &str) -> bool {
        let d = self.st.as_ref().and_then(|s| s.get("defaults")).and_then(|d| d.get(id)).and_then(Value::as_bool).unwrap_or(false);
        self.b("kwinrc", "Plugins", &format!("{id}Enabled"), d)
    }
    /// KWin has this effect (when KWin can be asked; otherwise every KWin 6 effect is offered).
    pub fn has_effect(&self, id: &str) -> bool {
        match self.st.as_ref().and_then(|s| s.get("effects")).and_then(Value::as_array) {
            Some(l) => l.iter().any(|x| x.as_str() == Some(id)),
            None => true,
        }
    }
    pub fn has_script(&self, id: &str) -> bool {
        match self.st.as_ref().and_then(|s| s.get("scripts")).and_then(Value::as_array) {
            Some(l) => l.iter().any(|x| x.as_str() == Some(id)),
            None => true,
        }
    }

    fn take(&mut self, g: &Value) {
        self.files = g.get("files").and_then(Value::as_object).cloned().unwrap_or_default();
        self.bad = g.get("bad").and_then(Value::as_object).cloned().unwrap_or_default();
    }

    /// Shown at once; saved with the others half a second later.
    fn set_many(&mut self, file: &'static str, groups: &Value) -> Task<KMsg> {
        let Some(gs) = groups.as_object() else { return Task::none() };
        let f = self.files.entry(file.to_string()).or_insert_with(|| json!({}));
        let pend = self.pending.entry(file.to_string()).or_insert_with(|| json!({}));
        for (g, kv) in gs {
            let Some(kv) = kv.as_object() else { continue };
            if !f.get(g).map(|x| x.is_object()).unwrap_or(false) {
                f[g] = json!({});
            }
            if !pend.get(g).map(|x| x.is_object()).unwrap_or(false) {
                pend[g] = json!({});
            }
            for (k, val) in kv {
                if let Some(fo) = f[g].as_object_mut() {
                    match val {
                        Value::Null => {
                            fo.remove(k);
                        }
                        Value::Bool(b) => {
                            fo.insert(k.clone(), Value::String(if *b { "true".into() } else { "false".into() }));
                        }
                        Value::String(s) => {
                            fo.insert(k.clone(), Value::String(s.clone()));
                        }
                        o => {
                            fo.insert(k.clone(), Value::String(o.to_string()));
                        }
                    }
                }
                pend[g][k] = val.clone();
            }
        }
        if self.flushing {
            return Task::none();
        }
        self.flushing = true;
        Task::perform(run::after(500), |_| KMsg::Flush)
    }

    pub fn update(&mut self, m: KMsg) -> Task<KMsg> {
        match m {
            KMsg::Status(o) => {
                self.asking = false;
                match kit::answer(&o) {
                    Ok(v) if v.is_object() => {
                        self.st = Some(v);
                        if self.keys() {
                            return Task::perform(kit::run_in(helper(&["get"]), String::new()), KMsg::Got);
                        }
                    }
                    Ok(_) => self.st = Some(json!({"live": false})),
                    Err(e) => {
                        self.st = Some(json!({"live": false, "error": e}));
                        self.say(&e, true);
                    }
                }
            }
            KMsg::Got(o) => match kit::answer(&o) {
                Ok(v) => self.take(&v),
                Err(e) => self.say(&e, true),
            },
            KMsg::Set(file, groups) => {
                if !(self.live() || (file == "kaccessrc" && self.keys())) {
                    return Task::none();
                }
                return self.set_many(file, &groups);
            }
            KMsg::Flush => {
                self.flushing = false;
                let p = std::mem::take(&mut self.pending);
                let mut t = vec![];
                for (file, groups) in p {
                    self.saving += 1;
                    let f2 = file.clone();
                    t.push(Task::perform(kit::run_in(helper(&["set", &file]), groups.to_string()), move |o| KMsg::Saved(f2.clone(), o)));
                }
                return Task::batch(t);
            }
            KMsg::Saved(_file, o) => {
                self.saving = self.saving.saturating_sub(1);
                match kit::answer(&o) {
                    Ok(r) => {
                        if r.get("files").is_some() {
                            self.take(&r);
                        }
                        let reloaded = kit::b_of(&r, "reloaded");
                        if reloaded || !self.running() {
                            self.msg.clear();
                        } else {
                            self.say("Saved. KWin uses it from the next time you sign in.", false);
                        }
                    }
                    Err(e) => {
                        self.say(&e, true);
                        return Task::perform(kit::run_in(helper(&["get"]), String::new()), KMsg::Got);
                    }
                }
            }
            KMsg::Shortcut(n) => return Task::perform(kit::run_in(helper(&["shortcut", n]), String::new()), KMsg::Did),
            KMsg::Did(o) => {
                if let Err(e) = kit::answer(&o) {
                    self.say(&e, true);
                }
            }
            KMsg::Open(id) => self.pick = Some(id),
            KMsg::Close => self.pick = None,
            KMsg::DesktopsGot(o) => match kit::answer(&o) {
                Ok(v) => {
                    self.names = kit::arr(&v, "desktops").iter().map(|d| kit::s_of(d, "name")).collect();
                    self.ds = v;
                }
                Err(e) => self.say(&e, true),
            },
            KMsg::Desktops(change) => {
                if !self.live() {
                    return Task::none();
                }
                self.saving += 1;
                return Task::perform(kit::run_in(helper(&["desktops-set"]), change.to_string()), |o| KMsg::Saved("desktops".into(), o)).chain(Task::perform(kit::run_in(helper(&["desktops"]), String::new()), KMsg::DesktopsGot));
            }
            KMsg::Name(i, s) => {
                if i < self.names.len() {
                    self.names[i] = s;
                }
            }
            KMsg::NameSave(i) => {
                let ds = kit::arr(&self.ds, "desktops");
                if let (Some(d), Some(n)) = (ds.get(i), self.names.get(i)) {
                    if *n != kit::s_of(d, "name") {
                        let id = { let x = kit::s_of(d, "id"); if x.is_empty() { (i + 1).to_string() } else { x } };
                        let mut names = Map::new();
                        names.insert(id, Value::String(n.clone()));
                        return self.update(KMsg::Desktops(json!({ "names": names })));
                    }
                }
            }
            KMsg::Outputs(o) => match kit::answer(&o) {
                Ok(v) => {
                    self.outs = kit::arr(&v, "outputs").into_iter().cloned().collect();
                    self.padding = v.get("padding").and_then(|x| x.as_f64().or_else(|| x.as_str().and_then(|s| s.parse().ok()))).unwrap_or(4.0) as f32;
                    self.layouts.clear();
                    for o in &self.outs {
                        if let Some(l) = o.get("layout").filter(|l| l.is_object()) {
                            self.layouts.insert(kit::s_of(o, "uuid"), l.clone());
                        }
                    }
                    if self.screen >= self.outs.len() {
                        self.screen = 0;
                    }
                }
                Err(e) => self.say(&e, true),
            },
            KMsg::Screen(i) => {
                let mut t = vec![];
                if self.tiles_due || self.gap_due {
                    t.push(self.tiles_save());
                }
                self.screen = i;
                return Task::batch(t);
            }
            KMsg::Preset(i) => return self.edit(|l| l["columns"] = presets()[i].1.clone()),
            KMsg::ColWidth(i, v) => {
                return self.edit(move |l| {
                    let cols = l["columns"].as_array_mut().unwrap();
                    let n = cols.len();
                    let old = cols[i]["width"].as_f64().unwrap_or(0.0);
                    let nv = (v as f64).clamp(0.1, 0.9);
                    let rest = 1.0 - old;
                    let nrest = 1.0 - nv;
                    for (j, c) in cols.iter_mut().enumerate() {
                        let w = c["width"].as_f64().unwrap_or(0.0);
                        c["width"] = json!(if j == i { nv } else if rest > 0.0 { w / rest * nrest } else { nrest / (n as f64 - 1.0).max(1.0) });
                    }
                })
            }
            KMsg::ColRows(i, n) => return self.edit(move |l| l["columns"][i]["rows"] = if n > 1 { json!(vec![1.0; n]) } else { json!([]) }),
            KMsg::ColRemove(i) => {
                return self.edit(move |l| {
                    if let Some(a) = l["columns"].as_array_mut() {
                        if a.len() > 1 {
                            a.remove(i);
                        }
                    }
                })
            }
            KMsg::ColAdd => {
                return self.edit(|l| {
                    if let Some(a) = l["columns"].as_array_mut() {
                        let n = a.len().max(1) as f64;
                        a.push(json!({"width": 1.0 / n, "rows": []}));
                    }
                })
            }
            KMsg::Gap(v) => {
                if !self.live() {
                    return Task::none();
                }
                self.padding = (v * 64.0).round();
                let first = !self.tiles_due && !self.gap_due;
                self.gap_due = true;
                if first {
                    return Task::perform(run::after(600), |_| KMsg::TilesFlush);
                }
            }
            KMsg::TilesFlush => return self.tiles_save(),
            KMsg::TilesSaved(o) => {
                self.saving = self.saving.saturating_sub(1);
                match kit::answer(&o) {
                    Ok(r) => {
                        if kit::b_of(&r, "live") || !self.running() {
                            self.msg.clear();
                        } else {
                            self.say("Saved. KWin uses it from the next time you sign in.", false);
                        }
                    }
                    Err(e) => self.say(&e, true),
                }
            }
            KMsg::Go(_) => {}
        }
        Task::none()
    }

    fn say(&mut self, s: &str, bad: bool) {
        self.msg = s.to_string();
        self.msg_bad = bad;
    }

    fn out(&self) -> Option<&Value> {
        self.outs.get(self.screen)
    }
    pub fn lay(&self) -> Value {
        self.out().and_then(|o| self.layouts.get(&kit::s_of(o, "uuid"))).cloned().unwrap_or_else(default_layout)
    }
    fn edit(&mut self, f: impl FnOnce(&mut Value)) -> Task<KMsg> {
        if !self.live() {
            return Task::none();
        }
        let Some(o) = self.out() else { return Task::none() };
        let uuid = kit::s_of(o, "uuid");
        let mut l = self.lay();
        if !l["columns"].is_array() {
            l = default_layout();
        }
        f(&mut l);
        let ws: Vec<f64> = l["columns"].as_array().unwrap().iter().map(|c| c["width"].as_f64().unwrap_or(0.0).max(0.05)).collect();
        let w = norm(&ws);
        for (i, c) in l["columns"].as_array_mut().unwrap().iter_mut().enumerate() {
            c["width"] = json!(w[i]);
            let rows: Vec<f64> = c["rows"].as_array().map(|r| r.iter().map(|h| h.as_f64().unwrap_or(0.0).max(0.05)).collect()).unwrap_or_default();
            c["rows"] = if rows.len() > 1 { json!(norm(&rows)) } else { json!([]) };
        }
        self.layouts.insert(uuid, l);
        let first = !self.tiles_due && !self.gap_due;
        self.tiles_due = true;
        if first {
            Task::perform(run::after(600), |_| KMsg::TilesFlush)
        } else {
            Task::none()
        }
    }
    fn tiles_save(&mut self) -> Task<KMsg> {
        let Some(o) = self.out().cloned() else { return Task::none() };
        let uuid = kit::s_of(&o, "uuid");
        let name = { let n = kit::s_of(&o, "name"); if n.is_empty() { "-".to_string() } else { n } };
        let mut t = vec![];
        if std::mem::take(&mut self.tiles_due) {
            self.saving += 1;
            let l = self.lay();
            t.push(Task::perform(kit::run_in(helper(&["tiles-set", &uuid, &name]), l.to_string()), KMsg::TilesSaved));
        }
        if std::mem::take(&mut self.gap_due) {
            self.saving += 1;
            t.push(Task::perform(kit::run_in(helper(&["tiles-set", &uuid, &name]), json!({"padding": self.padding}).to_string()), KMsg::TilesSaved));
        }
        Task::batch(t)
    }
}

fn norm(l: &[f64]) -> Vec<f64> {
    let t: f64 = l.iter().sum::<f64>();
    let t = if t > 0.0 { t } else { 1.0 };
    l.iter().map(|x| (x / t * 1000.0).round() / 1000.0).collect()
}
fn default_layout() -> Value {
    json!({"columns": [{"width": 0.25, "rows": []}, {"width": 0.5, "rows": []}, {"width": 0.25, "rows": []}]})
}
fn presets() -> Vec<(&'static str, Value)> {
    vec![
        ("Halves", json!([{"width": 0.5, "rows": []}, {"width": 0.5, "rows": []}])),
        ("Thirds", json!([{"width": 1, "rows": []}, {"width": 1, "rows": []}, {"width": 1, "rows": []}])),
        ("Wide middle", json!([{"width": 0.25, "rows": []}, {"width": 0.5, "rows": []}, {"width": 0.25, "rows": []}])),
        ("Big left", json!([{"width": 0.66, "rows": []}, {"width": 0.34, "rows": [0.5, 0.5]}])),
        ("Quarters", json!([{"width": 0.5, "rows": [0.5, 0.5]}, {"width": 0.5, "rows": [0.5, 0.5]}])),
    ]
}

// ------------------------------------------------------------------ the pieces of a KWin page
pub fn set(file: &'static str, group: &str, key: &str, v: Value) -> KMsg {
    KMsg::Set(file, json!({ group: { key: v } }))
}
fn effect(id: &str, on: bool) -> KMsg {
    set("kwinrc", "Plugins", &format!("{id}Enabled"), json!(on))
}

/// The top of a KWin page (KwinGate.qml): why it's greyed, a preview note, a file that couldn't be read.
pub fn gate<'a>(p: &Pal, kw: &Kw, what: &str) -> kit::Col<'a, KMsg> {
    let mut c = kit::Col::new(kw.skip);
    if !kw.ready() {
        return c.push(small(p, "Asking KWin…"));
    }
    if !kw.live() {
        c = c.push(kit::banner(p, Ic::Window, "Needs KWin", format!("{what} are KWin's, the window manager KDE Plasma runs on. This desktop isn't on KWin now, so they're shown greyed: nothing here is changed until it is."), false, Some(("Your desktop", KMsg::Go("your-desktop")))));
    }
    if kw.preview() {
        c = c.push(kit::banner(p, Ic::G(G::Info), "Preview", "KWin isn't running: these show what's saved, and KWin reads them when it starts.", false, None));
    }
    if !kw.bad.is_empty() {
        let why: Vec<String> = kw.bad.values().filter_map(|v| v.as_str().map(String::from)).collect();
        c = c.push(kit::banner(p, Ic::Warn, "A KWin settings file couldn't be read", format!("{}. Hearth won't write over it; nothing in it was lost.", why.join(" · ")), true, None));
    }
    c
}
fn heading<'a>(p: &Pal, kw: &Kw, s: &str) -> E<'a> {
    head(p, if kw.saving > 0 { format!("{s} · saving…") } else { s.to_string() })
}
fn msg_line<'a>(p: &Pal, kw: &Kw) -> Option<E<'a>> {
    if kw.msg.is_empty() { None } else { Some(kit::said(p, &kw.msg, kw.msg_bad)) }
}

/// A switch row for a key.
pub fn sw<'a>(p: &Pal, kw: &Kw, i: Ic, title: impl Into<String>, sub: impl Into<String>, on: bool, msg: KMsg, usable: bool) -> E<'a> {
    let ok = usable && kw.live();
    irow_if(p, ok, i, title, sub, switch(p, on, if ok { Some(msg) } else { None }))
}
fn eff_sub(kw: &Kw, id: &str, text: &str) -> String {
    if kw.has_effect(id) { text.to_string() } else { format!("{text}. Not in this KWin") }
}
fn eff_sw<'a>(p: &Pal, kw: &Kw, i: Ic, title: &str, id: &str, text: &str) -> E<'a> {
    let on = kw.effect_on(id);
    sw(p, kw, i, title, eff_sub(kw, id, text), on, effect(id, !on), kw.has_effect(id))
}
/// Choices side by side for a key.
pub fn ch<'a, V: PartialEq + Clone>(p: &Pal, kw: &Kw, i: Ic, title: impl Into<String>, sub: impl Into<String>, opts: &[(&str, V)], cur: &V, to: impl Fn(V) -> KMsg, usable: bool) -> E<'a> {
    let ok = usable && kw.live();
    let items = opts.iter().map(|(l, v)| (l.to_string(), v == cur, if ok { Some(to(v.clone())) } else { None })).collect();
    irow_if(p, ok, i, title, sub, seg(p, items))
}
/// A slider for a number.
pub fn sl<'a>(p: &Pal, kw: &Kw, i: Ic, title: impl Into<String>, sub: impl Into<String>, v: f32, step: f32, value: String, to: impl Fn(f32) -> KMsg + 'a, usable: bool) -> E<'a> {
    let ok = usable && kw.live();
    let ctl: E<'a> = if ok { slide(p, v.clamp(0.0, 1.0), 0.0..=1.0, step, value, to) } else { t1(value, sz(13.0), p.muted).into() };
    irow_if(p, ok, i, title, sub, ctl)
}
fn dd<'a>(p: &Pal, kw: &Kw, i: Ic, title: impl Into<String>, sub: impl Into<String>, label: String, id: &str) -> E<'a> {
    let ok = kw.live();
    irow_if(p, ok, i, title, sub, dropdown(p, label, if ok { Some(KMsg::Open(id.to_string())) } else { None }))
}
fn link<'a>(p: &Pal, title: &str, sub: &str, to: &'static str) -> E<'a> {
    let i = match to { "kwin-desktops" => Ic::Desktops, "kwin-edges" => Ic::G(G::Display), _ => Ic::Window };
    kit::ilink(p, i, title, sub, "", KMsg::Go(to))
}

// ------------------------------------------------------------------ Window effects
