# The Settings redesign (docs/mockups/settings-cleanup, approved Nov 23, 2026): Home and every section's front page
# (cats/sections.rs, cats/ai.rs), with the values this CI PC has (hearth-settings-values reads them; none are made up),
# to put next to the mockups. Sourced by hearth-apps-rust-test.sh.
look steam dark
SEC_ENV="HEARTH_SHELL_DIR=$ROOT/hosts/linux/desktop/shell"
# Home is measured at rest too (first frame, memory, CPU): the run needs one measurement. The pictures are named
# settings-sections-* so the workflow's "only" filter (it matches picture names) posts them.
run settings-sections-01-home hearth-settings 20 env "$SEC_ENV" "$BIN/hearth-settings-app" --page home
n=2
for s in system net bt link pers apps gaming ai accounts hs privacy a11y updates; do
  run "settings-sections-$(printf %02d $n)-$s" hearth-settings 0 env "$SEC_ENV" "$BIN/hearth-settings-app" --page "sec-$s"
  n=$((n + 1))
done

# Every Hearth feature in its own section (red flag 24, docs/mockups/settings-sections-w11): the new sections' front
# pages and the single-page ones (Couch, Desk and Away, Memory, Hearth Store, Logitech G15), side list and all.
n=20
for s in sec-time sec-gamemode sec-remote sec-help couch-desk-away memory store g15; do
  run "settings-sections-$n-hearth-${s#sec-}" hearth-settings 0 env "$SEC_ENV" "$BIN/hearth-settings-app" --page "$s"
  n=$((n + 1))
done
# the same at 150 % (red flag 16)
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
run settings-sections-30-system-150 hearth-settings 0 env "$SEC_ENV" "$BIN/hearth-settings-app" --page sec-system
run settings-sections-31-remote-150 hearth-settings 0 env "$SEC_ENV" "$BIN/hearth-settings-app" --page sec-remote
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.5

# Settings › Keyboard (the keyboard under the text, board 4): Where it opens, Bigger with a controller, Look, Open by itself
run settings-sections-15-keyboard-osk hearth-settings 0 env "$SEC_ENV" "$BIN/hearth-settings-app" --page keyboard:osk
