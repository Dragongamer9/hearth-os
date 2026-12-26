//! hearth-library: Hearth's own list of your games, without a window, for Hearth Sync (hosts/decky-hearth-sync), which keeps the
//! ones that aren't Steam's in Steam's library. On the Debian edition `nimbus` answers this; that's Hearth's older Game Mode
//! with its web view, which isn't in this system, so the same code (hosts/hearth-core) answers here on its own.
//!
//!   hearth-library --list-games [--with-cloud]   the installed games as one line of JSON
//!   hearth-library --play-now ID                 plays one, and ends when it has closed (what its Steam shortcut runs)
//!
//! Cloud games need the older Game Mode's window, so they're not on the list here, whatever is asked.

use hearth_core::desktop_games;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--list-games") => println!("{}", desktop_games::list_now()),
        Some("--play-now") => std::process::exit(desktop_games::play_now(args.get(1).map(String::as_str).unwrap_or(""))),
        _ => {
            eprintln!("usage: hearth-library --list-games | --play-now ID");
            std::process::exit(2);
        }
    }
}
