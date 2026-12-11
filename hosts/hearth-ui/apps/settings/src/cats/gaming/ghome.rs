//! Gaming: your games, their stores and saves (Windows 11's Gaming, a standard section). Game Mode has its own page
//! under Hearth (landing.rs; the owner, Dec 9, 2026: one Game Mode page), which the first row opens. Light mode while
//! you play is the Home server's own key (hearth-home-server). Opening it only reads.

use crate::cats::apps::kit::*;
use crate::shared::Shared;
use crate::widgets::*;
use hearth_ui::ui::G;
use iced::Task;
use serde_json::Value;

#[derive(Default)]
pub struct St {
    pub hs: Value,
    pub msg: String,
}

#[derive(Debug, Clone)]
pub enum M {
    Go(&'static str),
    Hs(Res),
    Light(bool),
    LightDone(Res),
}

pub fn open(_sh: &mut Shared, st: &mut St) -> Task<M> {
    st.msg.clear();
    read(py("hearth-home-server", &["status"], 30), M::Hs)
}

pub fn update(sh: &mut Shared, st: &mut St, m: M) -> Task<M> {
    match m {
        M::Go(id) => sh.go(id),
        M::Hs(r) => st.hs = r.v,
        M::Light(on) => {
            sh.reread_history = true;
            return read(py("hearth-home-server", &["set", "lightMode", if on { "on" } else { "off" }], 60), M::LightDone);
        }
        M::LightDone(r) => {
            if !r.ok {
                st.msg = r.err;
            }
            return read(py("hearth-home-server", &["status"], 30), M::Hs);
        }
    }
    Task::none()
}

pub fn view<'a>(sh: &'a Shared, st: &'a St) -> E<'a, M> {
    let p = sh.p;
    let mut v = crate::secs::SecVec::new();
    v.push(r(G::Pad, "Game Mode has its own page", "Which Game Mode, what this PC starts in, Decky and the startup animation").value("Open Game Mode").chev().on(M::Go("game-mode")).view(&p));
    if !st.msg.is_empty() {
        v.push(words(&p, st.msg.clone(), true));
    }
    v.push(head(&p, "Your games"));
    v.push(link_row(&p, G::Store, "Games & stores", "Epic Games, GOG and Xbox accounts, library sources, mods and saves", M::Go("games")));
    v.push(link_row(&p, G::Update, "Saved games", "Every game's saves, backed up and put back (Ludusavi)", M::Go("savedgames")));
    v.push(link_row(&p, G::Drive, "Game storage", "Games by size, moving games between drives, low space warning · System › Storage", M::Go("storage")));
    v.push(link_row(&p, G::Play, "Remote play", "Stream this PC's games to your phone or TV, play another PC here, or use this PC from anywhere", M::Go("remote")));
    v.push(link_row(&p, G::Users, "Family and friends", "Let family and friends connect to this PC with Moonlight, and connect to theirs", M::Go("family")));
    let cfg = go(&st.hs, "settings");
    if !cfg.is_null() {
        let on = not_false(cfg, "lightMode");
        v.push(sw(&p, G::Server, "Light mode while you play", "Home server jobs wait while a game runs. Sharing keeps working.", on, Some(M::Light(!on))));
    }
    v.push(head(&p, "Friends"));
    v.push(link_row(&p, G::Users, "Discord", "Which Discord the bar opens, what you're playing on Discord, friends joining", M::Go("discord")));
    page(v)
}
