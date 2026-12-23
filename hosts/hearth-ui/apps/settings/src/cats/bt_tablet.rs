//! System › Drawing tablet (listed only on a PC with a pen): the screen the pen draws on, the tablet turned round, what
//! the pen's two buttons do, and the pen as a plain mouse for apps that don't know pens; and which screen a
//! touchscreen's touches go to. labwc's own settings (hearth-system tablet / tablet-set: merged into
//! ~/.config/nimbus/tablet.json, then labwc reloaded). Until Dec 22, 2026 this page worked only on KWin, which Hearth
//! doesn't run any more. Opening it writes nothing.

use crate::cats::net::kit::{self, *};
use crate::shared::Shared;
use crate::widgets::*;
use hearth_ui::ui::G;
use iced::Task;
use serde_json::{json, Value};

const HS: &str = "hearth-system";

#[derive(Default)]
pub struct S {
    pub got: Option<Value>,
    pub open: &'static str,
    pub say: Say,
}

#[derive(Debug, Clone)]
pub enum M {
    Got(Res),
    Set(Value),
    Done(Res),
    Open(&'static str),
}

pub fn open(_sh: &mut Shared, s: &mut S, _part: &str) -> Task<M> {
    s.say.clear();
    s.open = "";
    Task::perform(kit::job(HS, kit::a(&["tablet"]), String::new()), M::Got)
}

pub fn update(_sh: &mut Shared, s: &mut S, m: M) -> Task<M> {
    match m {
        M::Got(r) => match r {
            Res::Ok(v) => s.got = Some(v),
            Res::Err(e) => s.say.bad(e),
        },
        M::Set(v) => {
            s.open = "";
            // shown at once; what the helper says it saved replaces it
            if let (Some(Value::Object(g)), Value::Object(ch)) = (s.got.as_mut(), &v) {
                for (k, x) in ch {
                    g.insert(k.clone(), x.clone());
                }
            }
            return Task::perform(kit::job(HS, kit::a(&["tablet-set"]), v.to_string()), M::Done);
        }
        M::Done(r) => match r {
            Res::Ok(v) => {
                s.say.clear();
                s.got = Some(v);
            }
            Res::Err(e) => {
                s.say.bad(e);
                return Task::perform(kit::job(HS, kit::a(&["tablet"]), String::new()), M::Got);
            }
        },
        M::Open(k) => s.open = if s.open == k { "" } else { k },
    }
    Task::none()
}

const JOBS: &[(&str, &str)] = &[("Right", "Right-click"), ("Middle", "Middle-click"), ("Side", "Back")];

pub fn view<'a>(sh: &'a Shared, s: &'a S) -> E<'a, M> {
    let p = sh.p;
    let mut c = crate::secs::Plain::new(0).spacing(10.0);
    let Some(v) = &s.got else {
        return c.push(words(&p, "Looking for a pen…")).push(said(&p, &s.say)).into();
    };
    let pens = kit::strs(v, "pens");
    let touch = kit::strs(v, "touchscreens");
    let screens: Vec<(String, String)> = kit::ar(v, "screens").iter().map(|o| (kit::st(o, "name"), kit::st(o, "label"))).collect();
    let label = |n: &str| -> String { if n.is_empty() { "Every screen".into() } else { screens.iter().find(|x| x.0 == n).map(|x| x.1.clone()).unwrap_or_else(|| format!("{n} (not connected)")) } };
    let list = |key: &'static str, cur: &str| -> Vec<(String, bool, M)> {
        let mut o = vec![("Every screen".to_string(), cur.is_empty(), M::Set(json!({ key: "" })))];
        o.extend(screens.iter().map(|(n, l)| (l.clone(), cur == n, M::Set(json!({ key: n })))));
        o
    };
    c = c.push(head(&p, "Pen"));
    c = c.push(words(&p, if pens.is_empty() { "No drawing tablet is connected now. What you choose is kept for when one is.".to_string() } else { format!("Connected: {}", pens.join(", ")) }));
    let cur = kit::st(v, "screen");
    c = c.push(dropdown(&p, G::Display, "Screen it draws on", "The whole tablet covers this screen", label(&cur), s.open == "screen", M::Open("screen"), list("screen", &cur)));
    let turn = kit::nu(v, "rotate").unwrap_or(0.0) as i64;
    c = c.push(choice(&p, G::Update, "Tablet turned", "Upside down is for left-handed use", [(0, "No"), (90, "90°"), (180, "Upside down"), (270, "270°")].iter().map(|&(n, l)| (l.to_string(), turn == n, Some(M::Set(json!({ "rotate": n }))))).collect()));
    for (key, title) in [("button1", "Pen's lower button"), ("button2", "Pen's upper button")] {
        let now = kit::st(v, key);
        c = c.push(choice(&p, G::Grid, title, "", JOBS.iter().map(|&(j, l)| (l.to_string(), now == j, Some(M::Set(json!({ key: j }))))).collect()));
    }
    let mouse = kit::bo(v, "mouse");
    c = c.push(switch_row(&p, G::Mouse, "Use the pen as a mouse", "For apps that don't know pens. Pressure isn't sent while it's on", mouse, true, M::Set(json!({ "mouse": !mouse }))));
    if !touch.is_empty() {
        c = c.push(head(&p, "Touchscreen"));
        let cur = kit::st(v, "touchScreen");
        c = c.push(dropdown(&p, G::Display, "Screen it's on", "With more than one screen, touches go to this one", label(&cur), s.open == "touch", M::Open("touch"), list("touchScreen", &cur)));
    }
    if !kit::bo(v, "live") {
        c = c.push(words(&p, "Used from the next time Desktop Mode starts."));
    }
    c.push(said(&p, &s.say)).into()
}

pub fn back(s: &mut S) -> bool {
    !std::mem::take(&mut s.open).is_empty()
}
