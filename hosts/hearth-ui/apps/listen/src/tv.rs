//! Hearth Listen's controller view (the approved board docs/mockups/controller-views/04-listen.png, checklist
//! docs/mockups/checklists/controller-views.md): Recordings, Live captions and Settings, drawn with the shared kit
//! (hearth_oss_kit_a::tv). It switches on by itself when a controller is used and back with the mouse, touch or keys.

use crate::{whisper, App, Msg};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use hearth_ui::ui::t;
use iced::widget::{column, row, Column};
use iced::Task;

const NAMES: [&str; 3] = ["Recordings", "Live captions", "Settings"];
const WHERE: [(&str, &str); 3] = [("top", "Top"), ("bottom", "Bottom"), ("window", "Window")];
const FROM: [(&str, &str); 3] = [("mic", "Mic"), ("playing", "What's playing"), ("both", "Both")];
const SIZES: [f32; 8] = [12.0, 16.0, 20.0, 24.0, 28.0, 32.0, 36.0, 40.0];
const TOGGLES: [(&str, &str, bool); 3] = [("voices", "Tell voices apart", true), ("punctuation", "Commas and capitals", true), ("translate", "Translate into English", false)];

fn mmss(s: f64) -> String {
    let s = s.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn rows(a: &App) -> usize {
    match a.tv_page {
        0 => a.recs.len(),
        1 => 4,
        _ => 3 + TOGGLES.len(),
    }
}

pub fn press(a: &mut App, b: P) -> Task<Msg> {
    let mut first = Task::none();
    if a.look.pressed() {
        first = tv::after(6, Msg::ToastOff);
    }
    if !a.look.on {
        return first;
    }
    let n = rows(a);
    let r = match tv::press(&mut a.look, b, a.tv_page, NAMES.len(), n) {
        Did::Page(i) => {
            a.tv_page = i;
            Task::none()
        }
        Did::Close => crate::update(a, Msg::Close),
        Did::Moved => {
            // the recording the controller is on shows on the right
            let pick = if a.tv_page == 0 { a.recs.get(a.look.focus).map(|r| r.id.clone()) } else { None };
            let t = pick.map(|id| crate::update(a, Msg::Pick(id))).unwrap_or(Task::none());
            Task::batch([t, hearth_ui::follow::follow()])
        }
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

/// The line being heard now, and the next or the one before.
fn line_at(a: &App, next: Option<bool>) -> Option<f64> {
    let r = a.rec()?;
    let now = r.segs.iter().rposition(|s| s.t0 <= a.pos + 0.05).unwrap_or(0);
    let i = match next {
        None => now,
        Some(true) => (now + 1).min(r.segs.len().saturating_sub(1)),
        Some(false) => now.saturating_sub(1),
    };
    r.segs.get(i).map(|s| s.t0)
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    match (a.tv_page, b) {
        (0, P::A) => crate::update(a, Msg::Play),
        (0, P::Left | P::Right) => match line_at(a, Some(b == P::Right)) {
            Some(t) => crate::update(a, Msg::Seek(t)),
            None => Task::none(),
        },
        (_, P::Y) => crate::update(a, Msg::Record),
        (0, P::X) | (1, P::X) => crate::update(a, Msg::Captions),
        (0, P::Menu) => crate::update(a, Msg::SendVs),
        (1, P::A | P::Left | P::Right) => {
            let next = b != P::Left;
            match f {
                0 => crate::update(a, Msg::Captions),
                1 => {
                    let cur = a.prefs.s("captionsWhere", "bottom");
                    let i = WHERE.iter().position(|w| w.0 == cur).unwrap_or(1);
                    crate::update(a, Msg::CapWhere(WHERE[tv::turn(i, 3, next)].0))
                }
                2 => {
                    let i = SIZES.iter().position(|s| (*s - a.cap_size).abs() < 2.0).unwrap_or(4);
                    let s = SIZES[(i as i64 + if next { 1 } else { -1 }).clamp(0, SIZES.len() as i64 - 1) as usize];
                    let t = crate::update(a, Msg::CapSize(s));
                    Task::batch([t, crate::update(a, Msg::CapSizeDone)])
                }
                _ => {
                    let cur = a.prefs.s("captionsFrom", "playing");
                    let i = FROM.iter().position(|w| w.0 == cur).unwrap_or(1);
                    crate::update(a, Msg::CapListen(FROM[tv::turn(i, 3, next)].0))
                }
            }
        }
        (2, P::A | P::Left | P::Right) => {
            let next = b != P::Left;
            match f {
                0 => {
                    let cur = a.model();
                    let i = whisper::MODELS.iter().position(|m| m.0 == cur).unwrap_or(0);
                    let id = whisper::MODELS[tv::turn(i, whisper::MODELS.len(), next)].0.to_string();
                    crate::update(a, Msg::Model(id))
                }
                1 => {
                    let on = a.prefs.b("gpu", true) && !a.gpu.is_empty();
                    crate::update(a, Msg::RunsOn(!on))
                }
                2 => {
                    let cur = a.prefs.s("language", "auto");
                    let i = whisper::LANGS.iter().position(|l| l.0 == cur).unwrap_or(0);
                    let l = whisper::LANGS[tv::turn(i, whisper::LANGS.len(), next)].0.to_string();
                    crate::update(a, Msg::Lang(l))
                }
                k => crate::update(a, Msg::Toggle(TOGGLES[(k - 3).min(TOGGLES.len() - 1)].0)),
            }
        }
        (_, P::B) => {
            if a.playing() {
                crate::update(a, Msg::Play)
            } else {
                a.tv_page = 0;
                a.look.focus = 0;
                Task::none()
            }
        }
        _ => Task::none(),
    }
}

type Parts<'a> = (E<'a, Msg>, Option<E<'a, Msg>>, Vec<(&'static str, &'static str)>);

fn recordings(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Recordings"));
    for (i, r) in a.recs.iter().enumerate() {
        let sub = format!("{} · {}{}", hearth_ui::time::when(r.when), mmss(r.secs), if r.busy.is_empty() { String::new() } else { format!(" · {}", r.busy) });
        c = c.push(tv::line2(&p, fit, a.look.focus == i, r.title.clone(), sub, tv::value(&p, fit, r.source.clone())));
    }
    if a.recs.is_empty() {
        c = c.push(tv::words(&p, fit, "Nothing recorded yet: Y records now."));
    }
    let recording = a.recording.is_some();
    c = c.push(tv::buttons(&p, fit, &[("Y", if recording { "Stop recording" } else { "Record now" }), ("X", "Live captions")], recording.then_some(0)));
    let mut said = Column::new().spacing(10.0).push(tv::label(&p, fit, "What was said"));
    if let Some(r) = a.rec() {
        let now = line_at(a, None).unwrap_or(-1.0);
        for s in r.segs.iter().take(if fit.compact { 6 } else { 9 }) {
            let who = if s.voice <= 1 { "You".to_string() } else { format!("Voice {}", s.voice) };
            let here = (s.t0 - now).abs() < 0.01;
            said = said.push(row![t(mmss(s.t0), fit.s(14.0), if here { p.accent } else { p.muted }), t(format!("{who} · {}", s.text.trim()), fit.s(16.0), if here { p.text } else { p.muted })].spacing(12.0));
        }
        if r.segs.is_empty() {
            said = said.push(tv::words(&p, fit, if r.busy.is_empty() { "No words yet." } else { "Being made into words…" }));
        }
    }
    said = said.push(tv::buttons(&p, fit, &[("A", if a.playing() { "Pause" } else { "Play from here" }), ("☰", "Send to Voice Studio")], Some(0)));
    said = said.push(tv::words(&p, fit, "◀ ▶ the line before or after"));
    (tv::list(c), Some(tv::tiles(vec![tv::tile(&p, fit, true, said)])), vec![("A", "Play"), ("Y", "Record"), ("X", "Captions")])
}

fn captions(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let wh = a.prefs.s("captionsWhere", "bottom");
    let from = a.prefs.s("captionsFrom", "playing");
    let c = Column::new()
        .push(tv::line(&p, fit, f == 0, "Captions for anything playing", tv::on_off(&p, a.prefs.b("captions", false))))
        .push(tv::line(&p, fit, f == 1, "Where", tv::choice(&p, fit, WHERE.iter().find(|w| w.0 == wh).map(|w| w.1).unwrap_or("Bottom"))))
        .push(tv::line(&p, fit, f == 2, "Size", tv::choice(&p, fit, format!("{} px", a.cap_size as i32))))
        .push(tv::line(&p, fit, f == 3, "Listen to", tv::choice(&p, fit, FROM.iter().find(|w| w.0 == from).map(|w| w.1).unwrap_or("What's playing"))));
    let right = tv::tiles(vec![tv::tile(&p, fit, false, column![tv::label(&p, fit, "Live captions"), tv::words(&p, fit, "Words for anything playing or the mic, on this PC: nothing leaves it.")].spacing(8.0))]);
    (tv::list(c), Some(right), vec![("A", "Change"), ("◀ ▶", "Change"), ("X", "Captions")])
}

fn settings(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let model = a.model();
    let m = whisper::MODELS.iter().find(|m| m.0 == model).map(|m| format!("{}{}", m.1, if whisper::have_model(m.0) { "" } else { " · get it" })).unwrap_or(model.clone());
    let gpu_on = a.prefs.b("gpu", true) && !a.gpu.is_empty();
    let lang = a.prefs.s("language", "auto");
    let mut c = Column::new()
        .push(tv::line(&p, fit, f == 0, "Model", tv::choice(&p, fit, m)))
        .push(tv::line(&p, fit, f == 1, "Runs on", tv::choice(&p, fit, if gpu_on { format!("Nvidia PC · {}", a.gpu) } else { "This PC · processor only".into() })))
        .push(tv::line(&p, fit, f == 2, "Language", tv::choice(&p, fit, whisper::LANGS.iter().find(|l| l.0 == lang).map(|l| l.1).unwrap_or("Automatic"))));
    for (i, (k, name, d)) in TOGGLES.iter().enumerate() {
        c = c.push(tv::line(&p, fit, f == 3 + i, *name, tv::on_off(&p, a.prefs.b(k, *d))));
    }
    let right = tv::tiles(vec![tv::tile(&p, fit, false, column![tv::label(&p, fit, "Kept"), tv::words(&p, fit, "Your choices are kept and never change by themselves.")].spacing(8.0))]);
    (tv::list(c), Some(right), vec![("A", "Change"), ("◀ ▶", "Change")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = match a.tv_page {
            1 => captions(a, fit),
            2 => settings(a, fit),
            _ => recordings(a, fit),
        };
        Frame { mark: ("LI", rgb("#8ad1c2"), rgb("#3e8f80")), name: "Hearth Listen", sub: "Speech to words on this PC".into(), pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.said.clone() }
    })
}
