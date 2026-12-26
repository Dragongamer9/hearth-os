# The Settings redesign (docs/mockups/settings-cleanup, approved Nov 23, 2026): Home and every section's front page
# (cats/sections.rs, cats/ai.rs), with the values this CI PC has (hearth-settings-values reads them; none are made up),
# to put next to the mockups. Sourced by hearth-apps-rust-test.sh.
look steam dark
SEC_ENV="HEARTH_SHELL_DIR=$ROOT/hosts/linux/desktop/shell"
# Home is measured at rest too (first frame, memory, CPU): the run needs one measurement. The pictures are named
# settings-sections-* so the workflow's "only" filter (it matches picture names) posts them.
run settings-sections-01-home hearth-settings 20 env "$SEC_ENV" "$BIN/hearth-settings-app" --page home
n=2
for s in system bt net pers apps accounts time a11y privacy updates link remote ai hs help; do
  run "settings-sections-$(printf %02d $n)-$s" hearth-settings 0 env "$SEC_ENV" "$BIN/hearth-settings-app" --page "sec-$s"
  n=$((n + 1))
done
# docs/mockups/settings-rework (Dec 22, 2026): the pages put together (one part open), Gaming & Game Mode, Rooms
n=40
for s in sound push-to-talk power storage memory startup clipboard about drivers bluetooth printers region appearance glass desktop-layout windows firebox game-mode savedgames claude ai-models saves-sync family rooms; do
  run "settings-sections-$n-$s" hearth-settings 0 env "$SEC_ENV" "$BIN/hearth-settings-app" --page "$s"
  n=$((n + 1))
done
# Home server and an app's settings in their own windows, an old page's name, and the search finding an app's settings
run settings-sections-70-home-server-window hearth-settings 0 env "$SEC_ENV" "$BIN/hearth-settings-app" --window hs --page hs-overview
run settings-sections-71-home-server-backups hearth-settings 0 env "$SEC_ENV" "$BIN/hearth-settings-app" --page hs-backups
run settings-sections-72-cooler-window hearth-settings 0 env "$SEC_ENV" "$BIN/hearth-settings-app" --page cooler-screen
run settings-sections-73-helper-window hearth-settings 0 env "$SEC_ENV" "$BIN/hearth-settings-app" --page hearth-helper
run settings-sections-74-old-kwin-page hearth-settings 0 env "$SEC_ENV" "$BIN/hearth-settings-app" --page kwin-effects
run settings-sections-75-search hearth-settings 0 env "$SEC_ENV" "$BIN/hearth-settings-app" --find backup
# everything a PC can have: the handheld, Thunderbolt and drawing tablet rows
run settings-sections-76-system-all hearth-settings 0 env "$SEC_ENV" HEARTH_SETTINGS_ALL=1 "$BIN/hearth-settings-app" --page sec-system
run settings-sections-77-tablet hearth-settings 0 env "$SEC_ENV" HEARTH_SETTINGS_ALL=1 "$BIN/hearth-settings-app" --page tablet
# On Firebox: push to talk, and the typing help with sticky and slow keys on (kaccessrc, as Settings writes it)
run settings-sections-85-push-to-talk-firebox hearth-settings 0 env "$SEC_ENV" FIREBOX_KEY_PAIRS=1 "$BIN/hearth-settings-app" --page push-to-talk
KEYS_HOME=/tmp/sec-keys && rm -rf "$KEYS_HOME" && mkdir -p "$KEYS_HOME"
printf '[Keyboard]\nStickyKeys=true\nSlowKeys=true\nSlowKeysDelay=400\n\n[Mouse]\nMouseKeys=true\n' > "$KEYS_HOME/kaccessrc"
run settings-sections-86-typing-help hearth-settings 0 env "$SEC_ENV" FIREBOX_ACCESS=1 XDG_CONFIG_HOME="$KEYS_HOME" "$BIN/hearth-settings-app" --page accessibility:from:22
# A mouse's extra buttons and dwell click (Dec 23, 2026): on Firebox (FIREBOX_POINTER, as it tells its apps), then greyed
# with what they need on stock labwc; the settings are ones saved before
PT=/tmp/sec-pointer
rm -rf "$PT" && mkdir -p "$PT/nimbus"
printf '[ButtonRebinds][Mouse]\nExtraButton1=Key,Ctrl+C\nExtraButton3=Key,Meta+Tab\n' > "$PT/kcminputrc"
XDG_CONFIG_HOME="$PT" python3 -B "$ROOT/hosts/linux/desktop/shell/hearth-access" set '{"dwellClick": true, "dwellDelay": 1200, "dwellClickType": "double"}' > /dev/null || echo "::error title=dwell::its settings weren't saved"
chmod -R a+rwX "$PT"
run settings-sections-78-mouse-buttons hearth-settings 0 env "$SEC_ENV" XDG_CONFIG_HOME="$PT" FIREBOX_POINTER=1 "$BIN/hearth-settings-app" --page mouse:buttons
run settings-sections-79-mouse-press hearth-settings 0 env "$SEC_ENV" XDG_CONFIG_HOME="$PT" FIREBOX_POINTER=1 "$BIN/hearth-settings-app" --page mouse-buttons:press
run settings-sections-80-mouse-labwc hearth-settings 0 env "$SEC_ENV" XDG_CONFIG_HOME="$PT" "$BIN/hearth-settings-app" --page mouse:buttons
run settings-sections-81-mouse-page hearth-settings 0 env "$SEC_ENV" XDG_CONFIG_HOME="$PT" FIREBOX_POINTER=1 "$BIN/hearth-settings-app" --page mouse
run settings-sections-82-dwell hearth-settings 0 env "$SEC_ENV" XDG_CONFIG_HOME="$PT" FIREBOX_POINTER=1 "$BIN/hearth-settings-app" --page accessibility:from:23
run settings-sections-83-dwell-labwc hearth-settings 0 env "$SEC_ENV" XDG_CONFIG_HOME="$PT" "$BIN/hearth-settings-app" --page accessibility:from:23
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
run settings-sections-84-mouse-buttons-150 hearth-settings 0 env "$SEC_ENV" XDG_CONFIG_HOME="$PT" FIREBOX_POINTER=1 "$BIN/hearth-settings-app" --page mouse:buttons
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.5
# Your devices with Tailscale and Hearth Link as one list (board 3): a pretend Hearth Link answering for this CI PC
FAKE_SHELL=/tmp/sec-shell
rm -rf "$FAKE_SHELL" && mkdir -p "$FAKE_SHELL"
for f in "$ROOT"/hosts/linux/desktop/shell/*; do ln -s "$f" "$FAKE_SHELL/$(basename "$f")"; done
rm -f "$FAKE_SHELL/hearth-link-settings"
cat > "$FAKE_SHELL/hearth-link-settings" <<'PY'
#!/usr/bin/python3
# Settings runs its helpers with python3, so the pretend one is Python too.
import sys
STATUS = r'''{"me": {"id": "aaaa1111aaaa1111", "name": "Living room PC", "kind": "desktop", "ticket": "hearth1..."},
 "peers": [{"id": "bbbb2222bbbb2222", "name": "Ally", "relation": "mine", "online": true},
           {"id": "cccc3333cccc3333", "name": "Dad's PC", "relation": "family", "familySide": "member", "online": false, "lastSeen": 1}],
 "nearby": [], "settings": {"tailscale": true, "sync": true},
 "tailnet": [{"host": "ally", "os": "linux", "online": true, "ips": ["100.64.0.2"], "paired": {"id": "bbbb2222bbbb2222", "name": "Ally", "relation": "mine"}, "kind": null},
             {"host": "dads-pc", "os": "linux", "online": false, "ips": ["100.64.0.3"], "paired": {"id": "cccc3333cccc3333", "name": "Dad's PC", "relation": "family", "familySide": "member"}, "kind": "family"},
             {"host": "pixel-8", "os": "android", "online": true, "ips": ["100.64.0.4"], "paired": null, "kind": null},
             {"host": "work-laptop", "os": "windows", "online": false, "ips": ["100.64.0.5"], "paired": null, "kind": null}]}'''
print(STATUS if sys.argv[1:2] == ['status'] else '{}')
PY
chmod +x "$FAKE_SHELL/hearth-link-settings"
run settings-sections-28-your-devices hearth-settings 0 env HEARTH_SHELL_DIR="$FAKE_SHELL" "$BIN/hearth-settings-app" --page link
# the same at 150 % (red flag 16)
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
run settings-sections-30-system-150 hearth-settings 0 env "$SEC_ENV" "$BIN/hearth-settings-app" --page sec-system
run settings-sections-31-remote-150 hearth-settings 0 env "$SEC_ENV" "$BIN/hearth-settings-app" --page sec-remote
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.5

# Settings › Keyboard (the keyboard under the text, board 4): Where it opens, Bigger with a controller, Look, Open by itself
run settings-sections-15-keyboard-osk hearth-settings 0 env "$SEC_ENV" "$BIN/hearth-settings-app" --page keyboard:osk
# On a Firebox with window animations: their row under Reduce motion
run settings-sections-90-window-animations hearth-settings 0 env "$SEC_ENV" FIREBOX_MOTION=1 "$BIN/hearth-settings-app" --page sec-a11y
