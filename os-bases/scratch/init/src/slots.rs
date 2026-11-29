//! The system slots, from hearth-init's side: once Hearth has started properly from a slot that was being tried,
//! it becomes the good one; a failed update is reported. The state lives on the EFI partition (`\hearth\state`,
//! written by hearth-boot too), written backup first so it's never lost.

use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub good: String,
    pub trying: Option<String>,
    pub tries: u32,
    pub failed: Option<String>,
}

impl State {
    pub fn parse(text: &str) -> Option<State> {
        let mut s = State::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "good" if v == "a" || v == "b" => s.good = v.into(),
                "trying" if v == "a" || v == "b" => s.trying = Some(v.into()),
                "tries" => s.tries = v.parse().unwrap_or(0),
                "failed" if v == "a" || v == "b" => s.failed = Some(v.into()),
                _ => {}
            }
        }
        (!s.good.is_empty()).then_some(s)
    }

    pub fn text(&self) -> String {
        let mut t = format!("good={}\n", self.good);
        if let Some(x) = &self.trying {
            t += &format!("trying={x}\ntries={}\n", self.tries);
        }
        if let Some(x) = &self.failed {
            t += &format!("failed={x}\n");
        }
        t
    }
}

/// The block device with this GPT partition name (from the kernel's /sys).
pub fn partition_named(name: &str) -> Option<String> {
    for e in std::fs::read_dir("/sys/class/block").ok()?.flatten() {
        let uevent = std::fs::read_to_string(e.path().join("uevent")).unwrap_or_default();
        if uevent.lines().any(|l| l == format!("PARTNAME={name}")) {
            return Some(format!("/dev/{}", e.file_name().to_string_lossy()));
        }
    }
    None
}

pub fn read(dir: &Path) -> Option<State> {
    ["state", "state.bak"].iter().find_map(|f| std::fs::read_to_string(dir.join(f)).ok().and_then(|t| State::parse(&t)))
}

pub fn write(dir: &Path, s: &State) -> std::io::Result<()> {
    let t = s.text();
    std::fs::write(dir.join("state.bak"), &t)?;
    std::fs::write(dir.join("state"), &t)?;
    unsafe { libc::sync() };
    Ok(())
}

/// What's said after starting: whether this slot was an update that's now kept, or a failed one.
pub fn started(state: &mut State, slot: &str) -> (bool, Vec<String>) {
    let mut said = Vec::new();
    let mut changed = false;
    if state.trying.as_deref() == Some(slot) {
        said.push(format!("the update in slot {slot} started fine: it's the main one now (slot {} is kept as the one to go back to)", state.good));
        state.good = slot.into();
        state.trying = None;
        state.tries = 0;
        state.failed = None;
        changed = true;
    } else if let Some(f) = state.failed.clone() {
        said.push(format!("UPDATE-FELL-BACK: the update in slot {f} didn't start, so Hearth went back to slot {slot}"));
    } else {
        said.push(format!("running slot {slot} (the main one)"));
    }
    (changed, said)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tried_slot_that_starts_is_kept() {
        let mut s = State::parse("good=a\ntrying=b\ntries=0\n").unwrap();
        let (changed, said) = started(&mut s, "b");
        assert!(changed && s.good == "b" && s.trying.is_none(), "{said:?}");
        let mut s = State::parse("good=a\nfailed=b\n").unwrap();
        let (changed, said) = started(&mut s, "a");
        assert!(!changed && said[0].contains("UPDATE-FELL-BACK"));
        assert_eq!(State::parse(&s.text()), Some(s));
        assert!(State::parse("garbage").is_none());
    }
}
