//! hearth-helpers: Hearth OS's own helper programs, in Rust, in one file (docs/RUST-MOVE.md).
//!
//! It acts as the program it's started as (`/…/shell/hearth-posture watch`: the name in argv[0]) or as its first
//! argument (`hearth-helpers hearth-posture watch`). The old Python program of the same name stays where it is and
//! stays what everyone calls: it hands over to this one when it's there and healthy (desktop/shell/hearth_rust.py),
//! and takes over again by itself when this one crashes, hangs or is killed (switch.rs).
//!
//! Adding a program: a folder (or file) of its own under src/, a `mod` line and one line in PROGRAMS here, the
//! hand-over in the Python file, a side-by-side test in test/. Rules every module keeps: test/README.md.

mod common;
mod desk;
mod py;
mod switch;

mod files;
mod kbd_lights;
mod posture;
mod screen_power;
mod settings_io;

pub struct Program {
    pub name: &'static str,
    /// The program: its arguments (without its own name) in, its exit code out.
    pub run: fn(&[String]) -> i32,
    /// True when it keeps running with these arguments (a watcher, a service): it then runs under a small keeper that
    /// starts the Python one at once if it dies (switch.rs). False: it does one thing, and nothing it prints is
    /// let out before it's done, so the Python one can still answer in its place.
    pub stays: fn(&[String]) -> bool,
}

fn never(_: &[String]) -> bool { false }

/// One line a program, in alphabetical order.
#[rustfmt::skip]
const PROGRAMS: &[Program] = &[
    Program { name: "hearth-files", run: files::main, stays: never },
    Program { name: "hearth-kbd-lights", run: kbd_lights::run, stays: never },
    Program { name: "hearth-menu", run: desk::menu::main, stays: never },
    Program { name: "hearth-notify", run: desk::notify::main, stays: never },
    Program { name: "hearth-phone", run: desk::phone::main, stays: never },
    Program { name: "hearth-posture", run: posture::run, stays: posture::stays },
    Program { name: "hearth-printq", run: desk::printq::main, stays: never },
    Program { name: "hearth-saves", run: desk::saves::main, stays: never },
    Program { name: "hearth-screen-power", run: screen_power::run, stays: never },
    Program { name: "hearth-services", run: desk::services::main, stays: never },
    Program { name: "hearth_drive_letters", run: files::letters::main, stays: never },
    Program { name: "hearth_settings_io", run: settings_io::main, stays: never },
];

fn base(p: &str) -> &str { p.rsplit('/').next().unwrap_or(p) }

fn main() {
    let args: Vec<String> = std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect();
    let find = |n: &str| PROGRAMS.iter().find(|p| p.name == n);
    let me = args.first().map(|a| base(a)).unwrap_or("");
    let (prog, rest) = match (find(me), args.get(1)) {
        (Some(p), _) => (p, &args[1..]),
        (None, Some(a)) if a == "--check" => {
            // hearth_rust.py asks this once for each new copy of this file, before it trusts it with anything.
            println!("hearth-helpers ok {}", PROGRAMS.iter().map(|p| p.name).collect::<Vec<_>>().join(" "));
            return;
        }
        (None, Some(a)) if find(base(a)).is_some() => (find(base(a)).unwrap(), &args[2..]),
        _ => {
            eprintln!("usage: hearth-helpers PROGRAM [its arguments]   or   hearth-helpers --check\nprograms: {}",
                      PROGRAMS.iter().map(|p| p.name).collect::<Vec<_>>().join(" "));
            std::process::exit(2);
        }
    };
    let stays = (prog.stays)(rest);
    switch::begin(prog.name, rest, stays);
    #[cfg(feature = "test-crash")]
    switch::crash_when_asked();
    let code = (prog.run)(rest);
    common::out::finish(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_table_is_sorted_and_has_each_program_once() {
        let names: Vec<_> = PROGRAMS.iter().map(|p| p.name).collect();
        let mut s = names.clone();
        s.sort();
        s.dedup();
        assert_eq!(names, s);
    }
}
