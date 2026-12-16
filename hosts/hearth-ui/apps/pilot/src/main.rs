//! hearth-pilot: tell your PC what to do, by voice, and watch it do it (docs/PILOT.md).
//!
//!   hearth-pilot                 the app: Home (today, do it again, this week), Games and Settings (window.rs)
//!   hearth-pilot settings|games  the app, open on that page
//!   hearth-pilot bar             the voice bar: the overlay and the engine (bar.rs, engine.rs); started by `talk`
//!   hearth-pilot talk            start listening (Super+Space runs this); `talk-end` when the key is let go
//!   hearth-pilot stop            stop whatever it's doing, at once
//!   hearth-pilot do TEXT         do this, as if you'd said it
//!   hearth-pilot answer yes|no   answer the card it's showing
//!   hearth-pilot play GAME       play a game (as "play Balatro" said out loud)
//!   hearth-pilot numbers on|off  the green numbers over what it can press
//!   hearth-pilot wake-sync       the wake word was turned on or off: startup follows it (wake.rs)
//!   hearth-pilot see             what it reads from the window in front, as the brain gets it (no AI)
//!   hearth-pilot brain-get|brain-check|brain-remove|brain-state|brain-start|brain-cancel   the game brain (nitro.rs): download it, try it, remove it
//!
//! Nothing is heard until you hold the key (or say the wake word, if you turned it on), and what you say is heard on
//! this PC.

mod act;
mod bar;
mod brain;
mod engine;
mod files;
mod game;
mod hands;
mod history;
mod link;
mod nitro;
mod pad;
mod prefs;
mod reflex;
mod see;
mod voice;
mod wake;
mod window;

use hearth_ui::app;
use link::Cmd;

const HELP: &str = "Tell your PC what to do, by voice, and watch it do it.\n\
    (nothing)          open the app\n\
    settings | games   open the app on that page\n\
    talk | talk-end    start listening / you let go of the key\n\
    stop               stop what it's doing\n\
    do TEXT            do this, as if you'd said it\n\
    answer yes|no      answer the card it's showing\n\
    play GAME          play a game\n\
    numbers on|off     the green numbers over what it can press\n\
    see                what it reads from the window in front\n\
    click-speed N      clicks N times in the screen's bottom right corner and says how fast (Skydive: about 300 a minute)\n\
    brain-get [--cpu]  download the game brain (NVIDIA's NitroGen) and check it (--cpu: PyTorch for the processor, for tests)\n\
    brain-check [N] [--cpu]  load the game brain and plan moves from a test picture N times; prints the timings\n\
    brain-remove       remove the game brain and everything it downloaded\n\
    brain-state        the game brain's state as JSON (for the Settings apps)\n\
    brain-start        start the download in the background, after the license was agreed to (the Settings apps)\n\
    brain-cancel       stop the download (what's downloaded of the model is kept)\n\
    wake-sync          after the wake word was turned on or off: startup follows it\n\
    bar [--show talk|listen|see|ask|game]   the voice bar (--show: a sample, for pictures)";

fn fail(why: &str) -> ! {
    eprintln!("hearth-pilot: {why}");
    std::process::exit(1)
}

fn main() {
    if app::handle_cli("hearth-pilot", HELP) {
        return;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = args.iter().skip(1).cloned().collect::<Vec<_>>().join(" ");
    let cmd = match args.first().map(String::as_str) {
        None | Some("settings") | Some("games") | Some("window") => {
            if let Err(e) = window::run() {
                fail(&format!("the window couldn't open: {e}"));
            }
            return;
        }
        Some("bar") => {
            let show = args.iter().position(|a| a == "--show").and_then(|i| args.get(i + 1)).map(String::as_str);
            std::process::exit(bar::run(show));
        }
        Some("wake-sync") => {
            // Hearth Settings says which it saved (its write may not have landed yet); otherwise the file says
            let on = match rest.trim() {
                "on" => Some(true),
                "off" => Some(false),
                _ => None,
            };
            if let Err(e) = wake::sync(on) {
                fail(&e);
            }
            return;
        }
        Some("click-speed") => {
            // the owner, Dec 15: "Blazing fast". Real clicks through the same virtual pointer jobs use.
            let n: u32 = rest.trim().parse().unwrap_or(20).clamp(1, 200);
            let t0 = std::time::Instant::now();
            for i in 0..n {
                if let Err(e) = hearth_helper::tools::screen::click_share(0.995, 0.995) {
                    fail(&format!("click {} of {n} didn't happen: {e}", i + 1));
                }
            }
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            println!("{n} clicks in {ms:.0} ms: {:.0} ms a click, {:.0} a minute", ms / n as f64, n as f64 * 60_000.0 / ms);
            hearth_helper::tools::screen::finish();
            return;
        }
        Some("brain-get") => {
            if let Err(e) = nitro::get(args.iter().any(|a| a == "--cpu")) {
                fail(&e);
            }
            println!("The game brain is ready.");
            return;
        }
        Some("brain-check") => {
            let n = args.iter().skip(1).find_map(|a| a.parse::<usize>().ok()).unwrap_or(3);
            match nitro::check(if args.iter().any(|a| a == "--cpu") { "cpu" } else { "auto" }, n) {
                Ok(out) => println!("{out}"),
                Err(e) => fail(&e),
            }
            return;
        }
        Some("brain-state") => {
            println!("{}", nitro::state_json(&nitro::have()));
            return;
        }
        Some("brain-start") => {
            if let Err(e) = nitro::start_get() {
                fail(&e);
            }
            return;
        }
        Some("brain-cancel") => {
            nitro::cancel();
            return;
        }
        Some("brain-remove") => {
            if let Err(e) = nitro::remove() {
                fail(&e);
            }
            return;
        }
        Some("see") => {
            let s = see::read();
            if !s.found {
                fail(&s.why);
            }
            print!("{}", see::lines(&s));
            return;
        }
        Some(word) => match link::parse(format!("{word} {rest}").trim()) {
            Some(c) => c,
            None => fail(&format!("there's no command \"{word}\" (hearth-pilot --help lists them)")),
        },
    };
    if let Err(e) = link::send(&cmd) {
        fail(&e);
    }
    if matches!(cmd, Cmd::Talk) {
        eprintln!("hearth-pilot: listening");
    }
}
