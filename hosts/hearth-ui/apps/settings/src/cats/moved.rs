//! Hearth OS from scratch beside the Hearth OS on Debian it came from (os-bases/scratch/MOVE-FROM-DEBIAN.md; Mantel's MoveRows.qml and
//! MoveServerRows.qml): keep using this one or go back (Updates), and how far a home server that moved is (Home server), until every step is
//! done. hearth-move answers both; on every other PC its files aren't there, nothing is asked and nothing shows.

use crate::cats::hs::kit::*;
use crate::widgets::sz;
use hearth_ui::ui::{self, t};
use hearth_ui::Pal;
use iced::widget::{column, container, Row};
use iced::Length;
use serde_json::{json, Value};

pub fn beside() -> Rd {
    rd("beside", H::Sh, &["[ -f /data/system/home.json ] && exec pkexec /bin/hearth-move status || echo null"])
}

pub fn server() -> Rd {
    rd("moved", H::Sh, &["[ -f /data/system/server-finish.json ] && exec pkexec /bin/hearth-move finish --state || echo null"])
}

/// A home server that moved and isn't all there yet: its page looks again every few seconds.
pub fn going(st: &St) -> bool {
    let m = st.get("moved");
    b(m, "lines.0") && !b(m, "done")
}

pub fn choose<'a>(p: &Pal, st: &'a St, rs: &mut Rows<'a, Msg>) {
    let m = st.get("beside");
    if b(m, "error") {
        rs.add(h(p, "Two Hearths on this PC"));
        rs.add(words_c(format!("Which Hearth starts first can't be told: {}.", s(m, "error")), p.danger));
        return;
    }
    if !b(m, "beside") {
        return;
    }
    let first = at(m, "first");
    rs.add(h(p, "Two Hearths on this PC"));
    let (title, sub) = match first {
        Value::Bool(true) => ("This Hearth starts first", "The Hearth from before is still on this PC"),
        Value::Bool(false) => ("The next start is the Hearth from before", "It stays that way until you choose. Nothing is decided by itself."),
        _ => ("This PC doesn't say which Hearth starts next", "It stays that way until you choose. Nothing is decided by itself."),
    };
    rs.add(r("info", title).sub(sub).el(p));
    if first != &Value::Bool(true) {
        let a = act(H::Sh, &["exec pkexec /bin/hearth-move keep"]).ok("This Hearth starts first from now on").secs(120);
        rs.add(r("check", "Keep using this one").sub("It starts from now on. The Hearth from before stays on this PC").on(a.msg()).el(p));
    }
    if st.lb("sureBack") {
        let a = act(H::Sh, &["pkexec /bin/hearth-move back && systemctl reboot && echo '{}'"]).set("sureBack", json!(false)).wait("Restarting into the Hearth from before…").secs(180);
        rs.add(r("restart", "Go back and restart now").sub("Save what's open first. What you added in this Hearth's browser and its own apps stays here; your files are the same ones").on(a.msg()).el(p));
        rs.add(r("close", "Stay here").on(lv("sureBack", json!(false))).el(p));
    } else {
        rs.add(r("back", "Go back").sub("Restarts into the Hearth from before").on(lv("sureBack", json!(true))).el(p));
    }
}

pub fn finish<'a>(p: &Pal, st: &'a St, rs: &mut Rows<'a, Msg>) {
    if !going(st) {
        return;
    }
    rs.add(h(p, "Finish moving your home server"));
    rs.add(words(p, "Most of it happens by itself. Without internet it waits, says so here, and goes on by itself."));
    for l in arr(st.get("moved"), "lines") {
        let state = s(l, "state");
        let icon = match state.as_str() {
            "on" => "check",
            "getting" => "update",
            _ => "warn",
        };
        let mut row = r(icon, s(l, "title")).sub(s(l, "text"));
        let (here, all) = (n(l, "here"), n(l, "all"));
        if state == "you" {
            row = row.value("Sign in").chev().on(act(H::Hs, &["ts-signin"]).store("tslogin").wait("Asking Tailscale for a sign-in link…").secs(60).msg());
        } else if all > 0.0 {
            row = row.value(format!("{} of {} MB", (here / 1e6).round(), (all / 1e6).round()));
        } else if state == "on" {
            row = row.chip(s(l, "value"), ck("ok"));
        } else {
            row = row.value(s(l, "value"));
        }
        rs.add(row.el(p));
        if all > 0.0 {
            rs.add(meter(p, here / all, false));
        }
        let login = st.get("tslogin");
        if state == "you" && b(login, "authUrl") {
            let mut w = Row::new().spacing(18.0).align_y(iced::Center);
            let q = st.get("qrtext");
            if q.is_string() {
                w = w.push(container(qr(&s(q, ""), 200.0)).padding(10.0).style(ui::boxed(iced::Color::WHITE, p.r(12.0), None)));
            }
            let url = s(login, "authUrl");
            let c = column![t("Scan it with your phone and sign in there, or open the page here. This goes on by itself then.", sz(14.0), p.text), t(url.clone(), sz(13.0), p.muted)].spacing(6.0).width(Length::Fill);
            rs.add(w.push(c).into());
            rs.add(r("globe", "Open it here").on(Msg::Detached(sv(&["xdg-open", &url]))).el(p));
        }
    }
}

/// Tailscale's link as a picture to scan, drawn here (qrencode).
pub fn code(st: &St) -> Vec<Rd> {
    let l = st.get("tslogin");
    if b(l, "authUrl") { vec![Rd { slot: "qrtext".into(), h: H::Sh, args: vec!["qrencode -t ASCII -m 1 -- \"$1\"".into(), "sh".into(), s(l, "authUrl")] }] } else { Vec::new() }
}
