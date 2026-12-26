# Tests: the Python helper and the Rust one, side by side

`pair.py` runs a helper twice, each in its own empty home with the same files, stand-in programs and input, and
compares what it printed, its exit code and every file it left. `test_switch.py` is about which one runs and the way back.
CI runs all of them (`.github/workflows/hearth-helpers.yml`); a missing build fails, it never skips.

## Moving a program

1. Write down what the Python one does and who calls it (`docs/RUST-MOVE.md` has the table).
2. `src/<name>.rs` (or a folder), a `mod` line and one line in `PROGRAMS` in `src/main.rs`.
3. In the Python file, right after its description: the hand-over, as in hearth-posture (with its `except ImportError`: a
   helper copied somewhere on its own still runs). A shell script: see hearth-screen-power.
4. `test/test_<name>.py` with `same(...)` for every command, wrong use, missing and damaged files. Give `check=` where both
   could be wrong the same way.

Rules for a module:
- Print with `out!` / `out_raw!`, JSON with `common::json::dumps` (exactly Python's). Never `println!`.
- Settings only through `common::settings` (atomic, `.bak`, merge on write).
- Other programs through `common::run` (a list of arguments, a time limit, never a shell).
- No `unwrap` on anything from outside; a crash is still answered by the Python one, and that copy isn't used again
  for that program until the next sign-in.
- One that stays says so (`stays`), waits with `common::evdev::wait` (or calls `busy::idle()` before and `busy::busy()`
  after its own wait), and holds devices only by open files, so its end lets go of everything.
- One that does a thing twice when run twice must do its printing and its change last: after a crash the Python one
  does the whole thing again.
