//! Reliability history's controller view (the approved board docs/mockups/controller-views/20-reliability.png,
//! checklist docs/mockups/checklists/controller-views.md): Days and Weeks, drawn with the shared kit
//! (hearth_oss_kit_a::tv). ◀ ▶ picks a day, Up and Down its events, A shows one's details, X sends its logs. It
//! switches on by itself when a controller is used and back with the mouse, touch or keys.

use crate::{s, App, Msg};
use hearth_oss_kit_a::pad::Button as P;
use hearth_oss_kit_a::tv::{self, Did, Fit, Frame};
use hearth_oss_kit_a::{rgb, E};
use hearth_ui::ui::t;
use iced::widget::{column, container, Column, Row, Space};
use iced::{Length, Task};
use serde_json::Value;

const NAMES: [&str; 2] = ["Days", "Weeks"];

pub fn press(a: &mut App, b: P) -> Task<Msg> {
    let mut first = Task::none();
    if a.look.pressed() {
        first = tv::after(6, Msg::ToastOff);
    }
    if !a.look.on {
        return first;
    }
    if a.details.is_some() && matches!(b, P::B | P::A) {
        return Task::batch([first, crate::update(a, Msg::CloseDetails)]);
    }
    let n = a.events().len();
    let page = if a.weeks { 1 } else { 0 };
    let r = match tv::press(&mut a.look, b, page, NAMES.len(), n) {
        Did::Page(i) => crate::update(a, Msg::Weeks(i == 1)),
        Did::Close => crate::update(a, Msg::Close),
        Did::Moved => hearth_ui::follow::follow(),
        Did::Press(b) => match b {
            P::Left | P::Right => {
                let rows = a.rows().len();
                if rows == 0 {
                    return first;
                }
                let to = (a.sel as i64 + if b == P::Right { 1 } else { -1 }).clamp(0, rows as i64 - 1) as usize;
                a.look.focus = 0;
                crate::update(a, Msg::PickDay(to))
            }
            P::A => crate::update(a, Msg::Details(a.look.focus)),
            P::X => crate::update(a, Msg::Send(a.look.focus)),
            P::B => crate::update(a, Msg::Weeks(false)),
            _ => Task::none(),
        },
    };
    Task::batch([first, r])
}

pub fn view(a: &App) -> E<'_, Msg> {
    let p = a.p;
    tv::view(p, move |fit: Fit| {
        let rows = a.rows();
        // the days as bars: how steady each was (10 is steady), the picked one lit
        let shown: Vec<(usize, &Value)> = rows.iter().enumerate().rev().take(14).collect::<Vec<_>>().into_iter().rev().collect();
        let mut bars = Row::new().spacing(if fit.compact { 6.0 } else { 10.0 }).align_y(iced::alignment::Vertical::Bottom);
        let h = if fit.compact { 120.0 } else { 180.0 };
        for (i, r) in &shown {
            let score = r.get("score").and_then(Value::as_f64).unwrap_or(10.0) as f32;
            let on = *i == a.sel;
            let c = if on { p.accent } else { hearth_ui::Pal::mix(p.panel, p.text, 0.25) };
            let bar = container(Space::new()).width(Length::Fill).height(Length::Fixed((h * score / 10.0).max(6.0))).style(hearth_ui::ui::boxed(c, 6.0, None));
            let lab = a.day_label(*i, &rows);
            bars = bars.push(column![bar, t(lab, fit.s(12.0), if on { p.accent } else { p.muted })].spacing(6.0).align_x(iced::Center).width(Length::FillPortion(1)));
        }
        let days = tv::tile(&p, fit, true, column![tv::label(&p, fit, if a.weeks { "The last weeks · ◀ ▶ to pick a week" } else { "The last 14 days · ◀ ▶ to pick a day" }), container(bars).height(Length::Fixed(h + 30.0))].spacing(12.0));
        let cur = a.cur();
        let day = cur.as_ref().map(|r| a.long_day(r)).unwrap_or_default();
        let mut evs = Column::new().push(tv::label(&p, fit, &day));
        let list = a.events();
        for (i, e) in list.iter().enumerate() {
            evs = evs.push(tv::line2(&p, fit, a.look.focus == i, s(e, "t"), s(e, "s"), tv::value(&p, fit, "")));
        }
        if list.is_empty() {
            evs = evs.push(tv::words(&p, fit, "Nothing went wrong that day."));
        }
        evs = evs.push(tv::buttons(&p, fit, &[("A", "Details"), ("X", "Send logs")], Some(0)));
        // board 20: the days on the left (a lit tile), the picked day's events beside it with Details and Send logs
        let left = tv::list(Column::new().push(days));
        let details = a.details.as_ref().map(|d| {
            let mut c = column![tv::label(&p, fit, "Details"), tv::big(&p, fit, s(d, "t")), tv::words(&p, fit, s(d, "s"))].spacing(8.0);
            if let Some(lines) = d.get("lines").and_then(Value::as_array) {
                for l in lines.iter().take(12) {
                    c = c.push(tv::words(&p, fit, l.as_str().unwrap_or("").to_string()));
                }
            }
            c = c.push(tv::words(&p, fit, if a.sending { "Sending…".to_string() } else { a.send_msg.clone() }));
            tv::tile(&p, fit, false, c)
        });
        let right = Some(tv::tiles([tv::tile(&p, fit, false, evs.spacing(8.0))].into_iter().chain(details).collect()));
        Frame { mark: ("RH", rgb("#9be36b"), rgb("#2a8f7a")), name: "Reliability history", sub: "How steady this device has been".into(), pages: tv::names(&NAMES), page: if a.weeks { 1 } else { 0 }, left, right, hints: vec![("◀ ▶", "Day"), ("A", "Details"), ("X", "Send logs")], toast: a.look.toast, said: String::new() }
    })
}
