//! ~/.config/hearth/firebox.conf, which Mantel writes (FireboxLink.qml) and Firebox only reads: the blur's strength and
//! quality, which windows bring their own frame, window animations, the dwell ring's color.

use std::sync::RwLock;

#[derive(Debug, Clone, PartialEq)]
pub struct FireboxConf {
    /// 0 (off) to 100
    pub blur: i32,
    /// auto, full or light
    pub quality: String,
    /// Windows with this app id have their own top row and buttons (Mantel's): no frame from Firebox. Empty: none do.
    pub own_frames: String,
    /// App ids that start with this get glass without asking. Empty: none do.
    pub apps: String,
    /// off, fast, normal or slow
    pub animations: String,
    pub reduce_motion: bool,
    pub ring: Option<String>,
}

impl Default for FireboxConf {
    fn default() -> Self {
        FireboxConf {
            blur: 25,
            quality: "auto".into(),
            own_frames: String::new(),
            apps: "hearth-".into(),
            animations: "normal".into(),
            reduce_motion: false,
            ring: None,
        }
    }
}

pub fn parse(text: &str) -> FireboxConf {
    let mut c = FireboxConf::default();
    for (k, v) in text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())) {
        match k {
            "blur" => c.blur = v.parse().map_or(c.blur, |b: i32| b.clamp(0, 100)),
            "quality" if ["auto", "full", "light"].contains(&v) => c.quality = v.into(),
            "own_frames" => c.own_frames = v.into(),
            "apps" => c.apps = v.into(),
            "animations" if ["off", "fast", "normal", "slow"].contains(&v) => c.animations = v.into(),
            "reduce_motion" => c.reduce_motion = v == "1" || v == "true",
            "ring" if v.starts_with('#') => c.ring = Some(v.into()),
            _ => {}
        }
    }
    c
}

static NOW: RwLock<Option<FireboxConf>> = RwLock::new(None);

/// Reads it again (at start and on SIGHUP). A file that isn't there is the defaults.
pub fn reload() {
    let path = crate::session::config_home().join("hearth/firebox.conf");
    let c = std::fs::read_to_string(path).map(|t| parse(&t)).unwrap_or_default();
    *NOW.write().unwrap() = Some(c);
}

pub fn get() -> FireboxConf {
    if let Some(c) = NOW.read().unwrap().as_ref() {
        return c.clone();
    }
    reload();
    NOW.read().unwrap().clone().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_mantel_writes() {
        let c = parse("blur=60\nquality=light\nown_frames=org.quickshell\nring=#ff8a3d\nanimations=fast\nreduce_motion=1");
        assert_eq!((c.blur, c.quality.as_str(), c.own_frames.as_str()), (60, "light", "org.quickshell"));
        assert_eq!((c.animations.as_str(), c.reduce_motion, c.ring.as_deref()), ("fast", true, Some("#ff8a3d")));
        // nonsense is as if it weren't there
        assert_eq!(parse("blur=lots\nquality=best\nanimations=wild\nhello"), FireboxConf::default());
        assert_eq!(parse("blur = 400\napps=").blur, 100);
        assert_eq!(parse("apps=").apps, "");
    }
}
