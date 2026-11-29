//! hearth-files (Rust): the file work behind Hearth Files. The same commands, arguments and JSON answers as the
//! Python hearth-files (hosts/linux/desktop/shell/hearth-files): one JSON line, or "error: ..." and exit 1.
//! Ported in stages; PARITY.md lists every command and which ones are done. Anything that changes files only works
//! in your home folder, on USB drives and SD cards (/run/media/$USER, /media/$USER) and in /tmp.

mod files;
mod transfer;

#[path = "../../hearth-core/src/settings_file.rs"]
#[allow(dead_code)]
mod settings_file;

/// What settings_file.rs needs from its crate.
mod paths {
    pub fn home() -> std::path::PathBuf {
        crate::files::home().into()
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match files::run(&args) {
        Ok(v) => println!("{v}"),
        Err(files::Fail::Usage) => {
            println!("{}", files::USAGE);
            std::process::exit(2);
        }
        Err(files::Fail::Say(e)) => {
            println!("error: {e}");
            std::process::exit(1);
        }
    }
}
