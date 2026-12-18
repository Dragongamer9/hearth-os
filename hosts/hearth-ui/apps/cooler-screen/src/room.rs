//! Ithil's room on her face (the Ithil room boards, docs/mockups/cooler-screen-ithil; checklist
//! docs/mockups/checklists/cooler-screen-ithil.md): her log cabin with Ithil in it, in her two looks (orange, black)
//! and two styles (realistic, anime).
//!
//! The pictures are the boards' own renders of her 3D cabin (hearth-workspace hearth/mockups/2026-12-17-ithil-room-3d:
//! cabin.py for the realistic style, one picture for each thing she does; draw2d.py for the anime style, the painted
//! room with her drawing on top at each time of day), 640 x 480 like the cooler's screen, built into the app so the
//! Store's copy has them wherever it runs (red flag 13). No new art: the orange look is April's model and drawing,
//! the black look is the same recoloured, until Ithil has a model of her own.
//!
//! What she does: her words take her to "say" (she turns and tells you) while the bubble shows; asleep in Hearth AI or
//! at night she sleeps in her chair; in the morning tea, in the evening reading by the fire; in the day her desk while
//! Hearth AI has her on a job, else the desk and the easel in turn. "What she does there" can keep her at one of them.

use crate::conf::Conf;
use crate::data::Data;

/// The realistic pictures (look, what she does) and the anime ones (look, time of day).
const ART: &[(&str, &[u8])] = &[
    ("real-orange-tea", include_bytes!("../art/ithil/real-orange-tea.jpg")),
    ("real-orange-desk", include_bytes!("../art/ithil/real-orange-desk.jpg")),
    ("real-orange-paint", include_bytes!("../art/ithil/real-orange-paint.jpg")),
    ("real-orange-read", include_bytes!("../art/ithil/real-orange-read.jpg")),
    ("real-orange-say", include_bytes!("../art/ithil/real-orange-say.jpg")),
    ("real-orange-sleep", include_bytes!("../art/ithil/real-orange-sleep.jpg")),
    ("real-black-tea", include_bytes!("../art/ithil/real-black-tea.jpg")),
    ("real-black-desk", include_bytes!("../art/ithil/real-black-desk.jpg")),
    ("real-black-paint", include_bytes!("../art/ithil/real-black-paint.jpg")),
    ("real-black-read", include_bytes!("../art/ithil/real-black-read.jpg")),
    ("real-black-say", include_bytes!("../art/ithil/real-black-say.jpg")),
    ("real-black-sleep", include_bytes!("../art/ithil/real-black-sleep.jpg")),
    ("anime-orange-morning", include_bytes!("../art/ithil/anime-orange-morning.jpg")),
    ("anime-orange-day", include_bytes!("../art/ithil/anime-orange-day.jpg")),
    ("anime-orange-evening", include_bytes!("../art/ithil/anime-orange-evening.jpg")),
    ("anime-orange-night", include_bytes!("../art/ithil/anime-orange-night.jpg")),
    ("anime-black-morning", include_bytes!("../art/ithil/anime-black-morning.jpg")),
    ("anime-black-day", include_bytes!("../art/ithil/anime-black-day.jpg")),
    ("anime-black-evening", include_bytes!("../art/ithil/anime-black-evening.jpg")),
    ("anime-black-night", include_bytes!("../art/ithil/anime-black-night.jpg")),
];

/// The local hour (0–23).
pub fn hour(d: &Data) -> u32 {
    ((d.now + d.offset_min * 60).rem_euclid(86_400) / 3600) as u32
}

/// Is she saying something now (her words are newer than the bubble's time)?
pub fn says_now(c: &Conf, d: &Data) -> bool {
    c.ithil_bubble > 0 && d.ithil.is_some() && d.now * 1000 - d.ithil_at <= c.ithil_bubble as i64 * 1000
}

/// What she's doing: one of tea, desk, paint, read, say, sleep (conf::DOINGS).
pub fn doing(c: &Conf, d: &Data) -> &'static str {
    if says_now(c, d) {
        return "say";
    }
    if let Some((id, _)) = crate::conf::DOINGS.iter().find(|x| x.0 == c.ithil_doing && x.0 != "auto") {
        return *id;
    }
    if d.ithil_state.as_deref() == Some("asleep") {
        return "sleep";
    }
    match hour(d) {
        6..=9 => "tea",
        10..=16 if d.ithil_state.as_deref() == Some("awake") && d.ithil_doing.is_some() => "desk",
        // the desk and the easel in turn, 20 minutes each
        10..=16 => ["desk", "paint"][((d.now / 1200).rem_euclid(2)) as usize],
        17..=21 => "read",
        _ => "sleep",
    }
}

/// The anime room's time of day.
pub fn moment(d: &Data) -> &'static str {
    match hour(d) {
        5..=9 => "morning",
        10..=16 => "day",
        17..=20 => "evening",
        _ => "night",
    }
}

/// The picture's name for these choices now ("real-orange-desk", "anime-black-evening").
pub fn art_name(c: &Conf, d: &Data) -> String {
    if c.ithil_style == "anime" {
        format!("anime-{}-{}", c.ithil_look, moment(d))
    } else {
        format!("real-{}-{}", c.ithil_look, doing(c, d))
    }
}

/// A picture of her room, 640 x 480 RGBA (opaque, so already premultiplied), decoded once and kept.
pub fn art(name: &str) -> Option<&'static [u8]> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<&'static str, &'static [u8]>>> = OnceLock::new();
    let (key, bytes) = ART.iter().find(|a| a.0 == name)?;
    let cache = CACHE.get_or_init(Default::default);
    let mut m = cache.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(px) = m.get(*key).copied() {
        return Some(px);
    }
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg).ok()?.to_rgba8();
    if img.width() != crate::W || img.height() != crate::H {
        return None;
    }
    // 20 pictures at most, 1.2 MB each: kept for the life of the service like the fonts
    let px: &'static [u8] = Box::leak(img.into_raw().into_boxed_slice());
    m.insert(*key, px);
    Some(px)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(h: i64) -> Data {
        Data { now: 1_796_515_200 + h * 3600, ..Data::default() }
    }

    #[test]
    fn every_picture_is_there_and_the_coolers_size() {
        for look in ["orange", "black"] {
            for st in ["tea", "desk", "paint", "read", "say", "sleep"] {
                assert!(art(&format!("real-{look}-{st}")).is_some(), "real-{look}-{st}");
            }
            for m in ["morning", "day", "evening", "night"] {
                assert_eq!(art(&format!("anime-{look}-{m}")).map(|p| p.len()), Some((crate::W * crate::H * 4) as usize), "anime-{look}-{m}");
            }
        }
    }

    #[test]
    fn her_day() {
        let c = Conf::default();
        assert_eq!(hour(&at(7)), 7);
        assert_eq!(doing(&c, &at(7)), "tea");
        assert!(["desk", "paint"].contains(&doing(&c, &at(12))));
        assert_eq!(doing(&c, &at(19)), "read");
        assert_eq!(doing(&c, &at(23)), "sleep");
        assert_eq!(doing(&c, &at(3)), "sleep");
        let mut job = at(12);
        job.ithil_state = Some("awake".into());
        job.ithil_doing = Some("Fix the Store list".into());
        assert_eq!(doing(&c, &job), "desk", "a job from Hearth AI: at her desk");
        job.ithil_state = Some("asleep".into());
        assert_eq!(doing(&c, &job), "sleep", "asleep in Hearth AI: asleep in her chair");
        assert_eq!((moment(&at(7)), moment(&at(12)), moment(&at(19)), moment(&at(23))), ("morning", "day", "evening", "night"));
    }

    #[test]
    fn her_words_turn_her_round_for_the_bubbles_time() {
        let c = Conf::default();
        let mut d = at(12);
        d.ithil = Some("The coolant's a calm 86°F.".into());
        d.ithil_at = d.now * 1000 - 5_000;
        assert!(says_now(&c, &d));
        assert_eq!(doing(&c, &d), "say");
        d.ithil_at = d.now * 1000 - 16_000;
        assert!(!says_now(&c, &d), "15 seconds, then back to what she was doing");
        let never = Conf::from(&json!({"ithilBubble": 0}));
        d.ithil_at = d.now * 1000;
        assert!(!says_now(&never, &d));
    }

    #[test]
    fn the_switches_pick_the_picture() {
        let d = at(19);
        assert_eq!(art_name(&Conf::default(), &d), "real-orange-read");
        assert_eq!(art_name(&Conf::from(&json!({"ithilLook": "black", "ithilStyle": "anime"})), &d), "anime-black-evening");
        assert_eq!(art_name(&Conf::from(&json!({"ithilDoing": "paint"})), &d), "real-orange-paint", "What she does there keeps her at one");
    }
}
