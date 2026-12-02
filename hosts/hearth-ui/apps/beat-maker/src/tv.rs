//! Hearth Beat Maker's controller view (the approved board docs/mockups/controller-views/14-beat-maker.png, checklist
//! docs/mockups/checklists/controller-views.md): Beat, Song, Piano roll and Instruments, drawn with the shared kit
//! (hearth_oss_kit_a::tv). Steps on and off with the D-pad and A, play with ☰, the tempo and swing, mute and solo,
//! notes moved and taken out, each instrument's knobs. It switches on by itself when a controller is used and back
//! with the mouse, touch or keys.

use crate::song::{Body, Song};
use crate::{App, Msg};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use hearth_ui::ui::{t, tb};
use iced::widget::text::Wrapping;
use iced::widget::{column, container, row, Column, Row, Space};
use iced::{Color, Length, Task};

const NAMES: [&str; 4] = ["Beat", "Song", "Piano roll", "Instruments"];
const KNOBS: [&str; 4] = ["Cutoff", "Warmth", "Attack", "Reverb"];
const NOTE: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

fn beat(song: &Song, pat: Option<usize>) -> Option<(&Vec<crate::song::Row>, usize, f32)> {
    match song.patterns.get(pat?).map(|p| &p.body) {
        Some(Body::Beat { rows, steps, swing }) => Some((rows, *steps, *swing)),
        _ => None,
    }
}

fn rows(a: &App) -> usize {
    match a.tv_page {
        // the rows, then "+ Add a row"
        0 => beat(&a.song, a.beat_pat).map(|b| b.0.len() + 1).unwrap_or(0),
        1 => 2 + a.song.tracks.len(),
        2 => a.notes().map(|n| n.len()).unwrap_or(0),
        _ => KNOBS.len() + 1,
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
        Did::Close => crate::update(a, Msg::Quit),
        Did::Moved => hearth_ui::follow::follow(),
        Did::Press(b) => act(a, b),
    };
    Task::batch([first, r])
}

fn act(a: &mut App, b: P) -> Task<Msg> {
    let f = a.look.focus;
    let next = b != P::Left;
    if b == P::Menu {
        return crate::update(a, Msg::Play);
    }
    if b == P::Y && a.tv_page <= 1 {
        return crate::update(a, Msg::SaveTv);
    }
    match (a.tv_page, b) {
        (0, P::Left | P::Right) => {
            let steps = beat(&a.song, a.beat_pat).map(|x| x.1).unwrap_or(16).max(1);
            a.tv_step = tv::turn(a.tv_step.min(steps - 1), steps, next);
            Task::none()
        }
        (0, P::A) => {
            if f + 1 == rows(a) {
                return crate::update(a, Msg::AddRow);
            }
            let s = a.tv_step;
            crate::update(a, Msg::Step(f, s))
        }
        // board 14: X changes the row's sound (the next drum)
        (0, P::X) if f + 1 < rows(a) => crate::update(a, Msg::NextSound(f)),
        (1, P::Left | P::Right) if f == 0 => crate::update(a, Msg::Bpm(if next { 5 } else { -5 })),
        (1, P::A | P::Left | P::Right) if f == 1 => crate::update(a, Msg::Swing),
        (1, P::A) => crate::update(a, Msg::Mute(f - 2)),
        (1, P::X) if f >= 2 => crate::update(a, Msg::Solo(f - 2)),
        (2, P::Left | P::Right) => {
            let g = a.grid;
            match a.notes().and_then(|n| n.get(f)).map(|x| (x.key, x.start)) {
                Some((k, s)) => crate::update(a, Msg::MoveNote(f, k, (s + if next { g } else { -g }).max(0.0))),
                None => Task::none(),
            }
        }
        (2, P::A) => match a.notes().and_then(|n| n.get(f)).map(|x| (x.key, x.start)) {
            // A: a step higher
            Some((k, s)) => crate::update(a, Msg::MoveNote(f, k + 1, s)),
            None => Task::none(),
        },
        (2, P::Y) => match a.notes().and_then(|n| n.get(f)).map(|x| (x.key, x.start)) {
            Some((k, s)) => crate::update(a, Msg::MoveNote(f, k - 1, s)),
            None => Task::none(),
        },
        (2, P::X) => crate::update(a, Msg::DelNote(f)),
        (3, P::Left | P::Right) if f < KNOBS.len() => {
            let v = a.song.tracks.get(a.sel_track).map(|t| t.inst.knobs[f]).unwrap_or(0.5);
            crate::update(a, Msg::Knob(f, v + if next { 0.05 } else { -0.05 }))
        }
        (3, P::A | P::Left | P::Right) | (3, P::X) => {
            let n = a.song.tracks.len();
            let to = tv::turn(a.sel_track, n, b != P::Left);
            crate::update(a, Msg::PickTrack(to))
        }
        (_, P::B) => {
            if a.playing.is_some() {
                crate::update(a, Msg::Stop)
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

fn cell<'a>(a: &'a App, on: bool, here: bool, now: bool, w: f32) -> E<'a, Msg> {
    let p = a.p;
    let bg = if on { p.accent } else if now { hearth_ui::Pal::mix(p.panel, Color::WHITE, 0.12) } else { hearth_ui::Pal::mix(p.panel, Color::BLACK, 0.15) };
    container(Space::new()).width(Length::Fixed(w)).height(Length::Fixed(w)).style(hearth_ui::ui::boxed(bg, 6.0, here.then_some((Color::WHITE, 2.5)))).into()
}

fn playing<'a>(a: &'a App, fit: Fit) -> E<'a, Msg> {
    let p = a.p;
    let swing = beat(&a.song, a.beat_pat).map(|b| b.2).unwrap_or(0.0);
    let pat = a.beat_pat.and_then(|i| a.song.patterns.get(i)).map(|x| x.name.clone()).unwrap_or_default();
    tv::tile(&p, fit, true, column![
        tv::label(&p, fit, if a.playing.is_some() { "Playing" } else { "Stopped" }),
        tv::kv(&p, fit, "Tempo", format!("{:.0} BPM", a.song.bpm)),
        tv::kv(&p, fit, "Pattern", pat),
        tv::kv(&p, fit, "Swing", format!("{:.0}%", swing)),
        tv::buttons(&p, fit, &[("☰", if a.playing.is_some() { "Stop" } else { "Play" }), ("Y", "Save")], Some(0)),
    ]
    .spacing(10.0))
}

fn beat_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new();
    let pat = a.beat_pat.and_then(|i| a.song.patterns.get(i)).map(|x| x.name.clone()).unwrap_or_else(|| "Pattern".into());
    c = c.push(tv::label(&p, fit, &format!("Beat · {pat}")));
    let now_step = a.playing.as_ref().map(|_| ((a.pos * 16.0) as usize) % 16);
    match beat(&a.song, a.beat_pat) {
        Some((rws, steps, _)) => {
            let w = if fit.compact { 24.0 } else { 34.0 };
            for (r, rw) in rws.iter().enumerate() {
                let sel = a.look.focus == r;
                let mut cells = Row::new().spacing(if fit.compact { 4.0 } else { 6.0 }).align_y(iced::Center);
                for (i, h) in rw.hits.iter().take(steps).enumerate() {
                    if i > 0 && i % 4 == 0 {
                        cells = cells.push(Space::new().width(Length::Fixed(4.0)));
                    }
                    cells = cells.push(cell(a, *h > 0, sel && i == a.tv_step, now_step == Some(i), w));
                }
                let line = row![container(tb(rw.name.clone(), fit.s(17.0), p.text).wrapping(Wrapping::None)).width(Length::Fixed(if fit.compact { 80.0 } else { 110.0 })), cells].spacing(12.0).align_y(iced::Center);
                c = c.push(tv::item(&p, fit, sel, line));
            }
            c = c.push(tv::line(&p, fit, a.look.focus == rws.len(), "+ Add a row", tv::value(&p, fit, "A")));
        }
        None => c = c.push(tv::words(&p, fit, "No beat pattern in this song yet.")),
    }
    (tv::list(c), Some(tv::tiles(vec![playing(a, fit)])), vec![("A", "Step on / off"), ("☰", "Play"), ("X", "Sound")])
}

fn song_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let swing = beat(&a.song, a.beat_pat).map(|b| b.2).unwrap_or(0.0);
    let mut c = Column::new()
        .push(tv::label(&p, fit, &a.song.name))
        .push(tv::line(&p, fit, f == 0, "Tempo", tv::choice(&p, fit, format!("{:.0} BPM", a.song.bpm))))
        .push(tv::line(&p, fit, f == 1, "Swing", tv::choice(&p, fit, format!("{:.0}%", swing))))
        .push(tv::sep(&p, fit, "Tracks"));
    for (i, tr) in a.song.tracks.iter().enumerate() {
        let st = if tr.solo { "Solo" } else if tr.mute { "Muted" } else { "" };
        c = c.push(tv::line2(&p, fit, f == i + 2, tr.name.clone(), tr.inst.name.clone(), tv::value(&p, fit, st)));
    }
    (tv::list(c), Some(tv::tiles(vec![playing(a, fit)])), vec![("A", "Mute"), ("X", "Solo"), ("☰", "Play")])
}

fn roll_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let mut c = Column::new().push(tv::label(&p, fit, "Piano roll · its notes"));
    match a.notes() {
        Some(ns) if !ns.is_empty() => {
            for (i, n) in ns.iter().enumerate() {
                let name = format!("{}{}", NOTE[(n.key.rem_euclid(12)) as usize], n.key / 12 - 1);
                c = c.push(tv::line(&p, fit, a.look.focus == i, name, tv::choice(&p, fit, format!("beat {:.2} · {:.2} long", n.start + 1.0, n.len))));
            }
        }
        _ => c = c.push(tv::words(&p, fit, "No notes in this pattern.")),
    }
    let right = tv::tiles(vec![tv::tile(&p, fit, false, column![tv::label(&p, fit, "A note"), tv::words(&p, fit, "◀ ▶ moves it by the grid · A a step higher · Y a step lower · X takes it out")].spacing(8.0))]);
    (tv::list(c), Some(right), vec![("◀ ▶", "Move"), ("A", "Higher"), ("Y", "Lower"), ("X", "Take out")])
}

fn inst_page(a: &App, fit: Fit) -> Parts<'_> {
    let p = a.p;
    let f = a.look.focus;
    let Some(tr) = a.song.tracks.get(a.sel_track) else { return (tv::list(Column::new().push(tv::words(&p, fit, "No tracks yet."))), None, vec![]) };
    let mut c = Column::new().push(tv::label(&p, fit, &format!("{} · {}", tr.name, tr.inst.name)));
    for (k, name) in KNOBS.iter().enumerate() {
        c = c.push(tv::line(&p, fit, f == k, *name, row![tv::meter::<Msg>(&p, tr.inst.knobs[k]), t(format!("{:.0}%", tr.inst.knobs[k] * 100.0), fit.s(16.0), p.accent)].spacing(12.0).width(Length::Fixed(260.0)).align_y(iced::Center)));
    }
    c = c.push(tv::line(&p, fit, f == KNOBS.len(), "The next track's instrument", tv::choice(&p, fit, a.song.tracks.get((a.sel_track + 1) % a.song.tracks.len().max(1)).map(|t| t.name.clone()).unwrap_or_default())));
    let right = tv::tiles(vec![tv::tile(&p, fit, false, column![tv::label(&p, fit, "Its sound"), tv::words(&p, fit, tr.inst.sub.clone())].spacing(8.0))]);
    (tv::list(c), Some(right), vec![("◀ ▶", "Turn it"), ("X", "Next track")])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit| {
        let (left, right, hints) = match a.tv_page {
            1 => song_page(a, fit),
            2 => roll_page(a, fit),
            3 => inst_page(a, fit),
            _ => beat_page(a, fit),
        };
        let sub = format!("{} · {:.0} BPM · built on LMMS", a.song.name, a.song.bpm);
        Frame { mark: ("BM", rgb("#ff6a8a"), rgb("#b03a5a")), name: "Hearth Beat Maker", sub, pages: tv::names(&NAMES), page: a.tv_page, left, right, hints, toast: a.look.toast, said: a.said.clone() }
    })
}
