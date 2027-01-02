//! What the person sees of an installer: what it is and its licence first, then how far it is, and what it says at the end.

use std::sync::{atomic::Ordering::SeqCst, mpsc};

use super::{work::Told, Fail, Session, ABSENT, HERE, STOP};
use crate::{run, user::{self, dialog::{self, page}, msg}};

/// Something to read, with OK.
pub fn say(head: &str, t: &str, good: bool) { unsafe { dialog::say(0, &if t.is_empty() { head.to_string() } else { format!("{head}\n\n{t}") }, "Brackhorn", if good { 0x40 } else { 0x10 }); } }

/// Before it begins. False: it isn't wanted.
pub fn first(s: &mut Session, going: bool) -> bool {
    let (name, v, maker) = (s.name(), s.p("ProductVersion"), s.p("Manufacturer"));
    if going { return unsafe { page::ask(&name, &format!("Take off {name}?"), "What it put on this PC goes. What you made with it stays.", "", "Take off") } }
    // (its licence is a text on one of the pages it has for its own windows)
    let long = s.db.rows("Control").into_iter().filter(|r| r.t("Type") == "ScrollableText").map(|r| r.t("Text")).find(|t| t.trim().len() > 20).unwrap_or_default();
    // (looked at ahead, to say how big it is: the steps themselves do it again)
    let size = { s.find_dirs(); let _ = s.choose(); let n: i64 = s.db.rows("File").iter().filter(|r| s.to(&r.t("Component_")) == HERE).map(|r| r.n("FileSize") as i64).sum(); let gone = s.comps.values().any(|c| c.1 == ABSENT); if gone { 0 } else { n } };
    for d in s.db.rows("Directory").iter().map(|r| r.t("Directory")).collect::<Vec<_>>() { if !s.before.contains(&d) { s.props.remove(&d); } }
    (s.dirs, s.feats, s.comps) = Default::default();
    let size = if size > 0 { format!("It takes {} on this PC.", if size >= 1 << 30 { format!("{:.1} GB", size as f64 / (1u64 << 30) as f64) } else { format!("{} MB", (size >> 20).max(1)) }) } else { String::new() };
    let who = [if v.is_empty() { String::new() } else { format!("Version {v}") }, maker].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ");
    let says = [who, size, if long.is_empty() { String::new() } else { "Installing it means that you agree to this:".into() }].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
    unsafe { page::ask(&name, &format!("Install {name}?"), &says, &long, "Install") }
}

/// Does it in a thread of its own, with a window that says how far it is when that's wanted.
pub fn meanwhile<T: Send + 'static>(name: &str, going: bool, show: bool, f: impl FnOnce(Option<Box<dyn Fn(Told) + Send>>) -> Result<T, Fail> + Send + 'static) -> Result<T, Fail> {
    if !show { return f(None) }
    let (tx, rx) = mpsc::channel();
    let (end_tx, end) = mpsc::channel();
    let me = user::me();
    std::thread::Builder::new().stack_size(16 << 20).spawn(move || { unsafe { run::at_home(); } let r = f(Some(Box::new(move |t| { let _ = tx.send(t); msg::nudge(me); }))); let _ = end_tx.send(r); msg::nudge(me); }).map_err(|e| Fail { code: super::FAILED, said: e.to_string() })?;
    let got = std::cell::RefCell::new(None);
    unsafe {
        page::while_it_goes(name, &if going { format!("Taking off {name}") } else { format!("Installing {name}") }, || {
            let t = rx.try_iter().last()?;
            Some((if t.what == "\u{1}" { String::new() } else { t.what }, (t.part * 1000 / t.of.max(1)).min(1000) as u32))
        }, &|| STOP.store(true, SeqCst), &|| { if got.borrow().is_none() { *got.borrow_mut() = end.try_recv().ok(); } got.borrow().is_some() });
    }
    // (its window can go before it's done, when the program is told to end: it's waited for all the same)
    match got.into_inner() { Some(r) => r, None => end.recv().unwrap_or_else(|_| super::fail("The installer stopped working.")) }
}
