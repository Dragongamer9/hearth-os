//! What the programs that change this PC (the installer, updates, the move, Recovery, the Store's parts, accounts) tell the one log
//! (../../LOGS.md): what they were asked by its word, that they began and how that ended, with the error a person sees word for word.

use hearth_log::{Event, Level};
use std::time::Instant;

pub struct Did {
    part: &'static str,
    what: String,
    reads: bool,
    since: Instant,
}

/// `reads`: the words that only look. They're a line only when they fail. `ids`: the words whose further words are names of Hearth's own (a part, a
/// slot), and so may be written; anybody else's (a network, a person, a file) never are.
pub fn begin(part: &'static str, args: &[String], reads: &[&str], ids: &[&str]) -> Did {
    let word = args.first().map_or("", String::as_str);
    let own = |w: &&String| w.len() <= 60 && w.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    let mut what: Vec<String> = Some(word.to_string()).filter(|w| own(&w)).into_iter().collect();
    if ids.contains(&word) {
        what.extend(args[1..].iter().filter(own).cloned());
    }
    let d = Did { part, what: what.join(" "), reads: reads.contains(&word) || word.is_empty(), since: Instant::now() };
    if !d.reads {
        hearth_log::say(part, Level::Info, &format!("{} begins", d.what));
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let why = p.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        hearth_log::say(part, Level::Crash, &format!("it broke: {why}{}", p.location().map(|l| format!(" at {}:{}", l.file(), l.line())).unwrap_or_default()));
        before(p);
    }));
    d
}

impl Did {
    fn line(&self, wrong: Option<&str>) -> Option<Event> {
        let ms = self.since.elapsed().as_millis() as u64;
        match wrong {
            Some(e) => Some(Event::new(self.part, Level::Error, &self.what).ended(e).took(ms)),
            None if self.reads => None,
            None => Some(Event::new(self.part, Level::Info, &self.what).ended("done").took(ms)),
        }
    }
    pub fn end<T>(self, r: &Result<T, String>) {
        if let Some(e) = self.line(r.as_ref().err().map(String::as_str)) {
            hearth_log::event(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_asked_and_how_it_ended_without_names() {
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let d = begin("recovery", &v(&["wifi-connect", "Smith Home", "hunter22"]), &["scan"], &["update"]);
        let l = d.line(Some("The password isn't right")).unwrap();
        assert_eq!((l.what.as_str(), l.ended.as_str(), l.level), ("wifi-connect", "The password isn't right", Level::Error));
        assert_eq!(d.line(None).unwrap().ended, "done");
        let d = begin("updates", &v(&["install", "base", "kernel-2"]), &["status"], &["install"]);
        assert_eq!(d.what, "install base kernel-2");
        let d = begin("updates", &v(&["status", "--json"]), &["status"], &["install"]);
        assert!(d.line(None).is_none() && d.line(Some("x")).is_some(), "what only looks is a line when it fails");
    }
}
