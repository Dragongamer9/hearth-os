One shell file per app or Settings category, sourced by hearth-apps-rust-test.sh inside its headless screen:
`run NAME APP_ID REST BINARY ARGS...` starts the app, pictures it as shots/NAME.png (posted by the pictures job as
SHOT notices) and, with REST > 0, measures it at rest. `look LOOK MODE` sets Hearth's look first.

The files run in three shards side by side (hearth-apps-rust.yml's `run` matrix, `HEARTH_SHARD`): every third file in
name order goes to the same shard, so files must not rely on each other. The two that do (settings-zgame-mode and
settings-zlabwc read settings-system's answers; zz-scale pictures helper's pretend home) are kept in their file's
shard by the list in hearth-apps-rust-test.sh; a new file that needs another's leftovers goes on that list.
