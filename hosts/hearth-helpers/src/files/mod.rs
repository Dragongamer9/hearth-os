//! hearth-files in Rust: the file work behind Hearth Files, the same commands and answers as the Python one
//! (its description at the top of desktop/shell/hearth-files is the list). A command that isn't here yet is done by the
//! Python one, in the same process; docs/RUST-MOVE.md says which.
pub mod appimage;
pub mod archive;
pub mod base;
pub mod desktop;
pub mod letters;
pub mod misc;
pub mod ops;
pub mod trash;

use crate::obj;
use crate::py::{self, json::{self, J}};
use base::{fail, Bad, Res};

/// None: not one of ours (yet).
fn command(c: &str, rest: &[String]) -> Option<Res> {
    let r: Vec<&str> = rest.iter().map(String::as_str).collect();
    // Hearth Storage's hearth:// folders go through Hearth Link: the Python one's, for now.
    if r.iter().any(|a| a.starts_with("hearth://")) { return None; }
    let last = rest.len().saturating_sub(1);
    Some(match (c, &r[..]) {
        ("list", a) => misc::list(a.iter().find(|x| **x != "--hidden").unwrap_or(&""), a.contains(&"--hidden")),
        ("letter-set", [k, l]) => letters::set_letter(k, l).map(|v| obj! {"ok" => true, "key" => *k, "letter" => v.get("letter").clone()}),
        ("mkdir", [p]) => ops::mkdir(p),
        ("rename", [p, n]) => ops::rename(p, n),
        ("trash", [_, ..]) => trash::trash(rest),
        ("restore", [_, ..]) => trash::restore(rest),
        ("untrash", [_, ..]) => trash::untrash(rest),
        ("link", [_, .., d]) if r.len() >= 2 => ops::links(&rest[..last], d),
        ("empty-trash", _) => trash::empty(),
        ("delete", [_, ..]) => ops::delete(rest),
        ("copy" | "move", [_, _, ..]) => {
            let (mut decide, mut default, mut plain, mut i) = (obj! {}, "rename", Vec::new(), 0);
            while i < r.len() {
                match (r[i], r.get(i + 1)) {
                    ("--decide", Some(j)) => { match json::loads(j) { Some(v) => decide = v, None => return Some(fail("--decide takes JSON")) } i += 2; }
                    ("--default", Some(w @ (&"rename" | &"replace" | &"skip"))) => { default = w; i += 2; }
                    (p, _) => { plain.push(p.to_string()); i += 1; }
                }
            }
            if plain.len() < 2 { return None; }
            ops::transfer(&plain[..plain.len() - 1], &plain[plain.len() - 1], c == "move", &decide, default)
        }
        ("conflicts", [_, .., d]) if r.len() >= 2 => ops::conflicts(&rest[..last], d),
        ("info", [p]) => misc::info(p),
        ("props", [_, ..]) => misc::props(rest),
        ("count", [_, ..]) => misc::count(rest),
        ("checksum", [a, p]) => misc::checksum(a, p),
        ("chmod", [p, m]) => ops::chmod(p, m),
        ("apps", [p]) => desktop::apps(p, false),
        ("apps", [p, a]) => desktop::apps(p, *a == "--all"),
        ("open", [p]) => desktop::open(p, None),
        ("open", [p, a]) => desktop::open(p, Some(a)),
        ("set-default", [p, a]) => desktop::set_default(p, a),
        ("new-file", [p]) => ops::new_file(p),
        ("templates", _) => misc::templates(),
        ("from-template", [t, f]) => ops::from_template(t, f, None),
        ("from-template", [t, f, n]) => ops::from_template(t, f, Some(n)),
        ("batch-rename", [p, _, ..]) => ops::batch_rename(p, &rest[1..]),
        ("bookmarks", _) => misc::bookmarks(),
        ("bookmark-add", [p]) => misc::bookmark_add(p, ""),
        ("bookmark-add", [p, l]) => misc::bookmark_add(p, l),
        ("bookmark-remove", [p]) => misc::bookmark_remove(p),
        ("prefs", _) => Ok(misc::prefs()),
        ("prefs-set", [t]) => misc::prefs_set(t),
        ("peek", [p]) => misc::peek(p),
        ("terminal", [p]) => desktop::terminal(p),
        ("appimage-info", [p]) => appimage::info(p),
        ("appimage-run", [p]) => appimage::run(p, false),
        ("appimage-run", [p, "--trust"]) => appimage::run(p, true),
        ("appimage-menu-remove", [p]) => appimage::menu_remove(p),
        ("open-plan", [p]) => desktop::open_plan(p),
        ("run", [p]) => desktop::run_file(p, false),
        ("run", [p, "--terminal"]) => desktop::run_file(p, true),
        ("make-runnable", [p]) => desktop::make_runnable(p),
        ("open-text", [p]) => desktop::open_text(p, false),
        ("open-text", [p, "--readonly"]) => desktop::open_text(p, true),
        ("desktop-launch", [p]) => desktop::launch(p),
        ("open-choice", [p]) => desktop::open_choice(p, None),
        ("open-choice", [p, w]) => desktop::open_choice(p, Some(w)),
        _ => return None,
    })
}

pub fn main(a: &[String]) -> i32 {
    let a = py::args(a);
    let (c, rest) = match a.split_first() { Some((c, r)) => (c.as_str(), r), None => ("", &a[..]) };
    match (c, rest) {
        ("watch", [p]) if !p.starts_with("hearth://") => return misc::watch(p, false),
        ("watch", [o, p]) if o == "--once" && !p.starts_with("hearth://") => return misc::watch(p, true),
        _ => {}
    }
    let r = match command(c, rest) {
        Some(r) => r,
        None => {
            crate::switch::leave_to_python();
            py::say("error: This part of Hearth Files needs its Python helper, which isn't here");
            return 1;
        }
    };
    let words = match r {
        Ok(v) => { let v: J = v; py::say(&v.dumps()); return 0; }
        Err(Bad::Fail(w)) => w,
        Err(Bad::Os(n, f)) => base::friendly(n, f.as_deref()),
        Err(Bad::Cancelled) => { py::say(&obj! {"cancelled" => true}.dumps()); return 0; }
    };
    py::say(&format!("error: {words}"));
    1
}
