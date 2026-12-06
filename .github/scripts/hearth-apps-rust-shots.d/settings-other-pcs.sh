# Settings for your other PCs (docs/mockups/settings-other-pcs, approved Dec 5, 2026): the boards next to the mockups.
# A pretend Hearth Link (HEARTH_LINK_BIN): your PCs, Update all's progress, changes made from elsewhere; `on PC -- …`
# runs Settings' programs right here (as the other PC would), or says the PC didn't answer when it's "asleep".
# Sourced by hearth-apps-rust-test.sh.
look steam dark
FL=/tmp/fake-link
mkdir -p "$FL"
cat > "$FL/hearth-link" <<'PY'
#!/usr/bin/python3
import json, os, subprocess, sys
a = sys.argv[1:]
STATUS = {"me": {"id": "me0", "name": "chris-hearth-laptop"}, "settings": {"remoteSettings": True},
  "peers": [{"id": "pc1", "name": "chris-hearth", "relation": "mine", "online": True, "canWake": True, "lastSeen": 1},
            {"id": "pc2", "name": "chris-hearth-legiongo", "relation": "mine", "online": os.environ.get("FAKE_ASLEEP") != "pc2", "canWake": True, "kind": "handheld", "lastSeen": 1796500000000},
            {"id": "pc3", "name": "living-room-tv", "relation": "mine", "online": True, "kind": "tv"},
            {"id": "pc4", "name": "dad-hearth", "relation": "family", "familySide": "member", "online": True}]}
APPS = {"devices": [
  {"me": True, "name": "chris-hearth-laptop", "state": "running", "apps": [
    {"app": "hearth-store-app", "name": "Hearth Store", "from": "1.18.6", "to": "1.18.7", "state": "downloading", "pct": 62},
    {"app": "hearth-settings-app", "name": "Settings", "from": "1.18.4", "to": "1.18.5", "state": "waiting", "pct": 0},
    {"app": "mantel", "name": "Mantel", "to": "1.18.3", "state": "done", "pct": 100, "note": "up to date"}]},
  {"name": "chris-hearth", "state": "running", "apps": [
    {"app": "hearth-pc-remote-play", "name": "PC Remote Play", "from": "1.18.7", "to": "1.18.8", "state": "installing", "pct": 88},
    {"app": "hearth-files-app", "name": "Files", "to": "1.18.2", "state": "done", "pct": 100, "note": "up to date"}]},
  {"name": "chris-hearth-legiongo", "state": "waking"}]}
if a[:1] == ["call"]:
    c = a[1] if len(a) > 1 else ""
    out = {"status": STATUS, "apps.status": APPS if os.environ.get("FAKE_APPS") else {"devices": []}, "apps.update": APPS,
           "settings.changes": {"changes": [{"at": 1796500000000, "from": "chris-hearth", "what": "change Night light"}, {"at": 1796490000000, "from": "chris-hearth", "what": "change Sound"}]},
           "peer.wake": {"sent": 1}}.get(c, {})
    print(json.dumps(out)); sys.exit(0)
if a[:1] == ["on"]:
    pc = a[1]
    if pc == os.environ.get("FAKE_ASLEEP"):
        print("chris-hearth-legiongo didn't answer", file=sys.stderr); sys.exit(1)
    cmd = a[a.index("--") + 1:]
    home, shell = os.environ.get("HOME", ""), os.environ.get("HEARTH_SHELL_DIR", "/usr/share/nimbus/desktop/shell")
    cmd = [w.replace("@SHELL@", shell).replace("@HOME@", home) for w in cmd]
    sys.exit(subprocess.run(cmd).returncode)
print("{}")
PY
chmod +x "$FL/hearth-link"
OPC="HEARTH_LINK_BIN=$FL/hearth-link HEARTH_SHELL_DIR=$ROOT/hosts/linux/desktop/shell"
run settings-other-pcs-1-devices hearth-settings 0 env $OPC FAKE_APPS= "$BIN/hearth-settings-app" --page sec-link
run settings-other-pcs-2-other hearth-settings 0 env $OPC "$BIN/hearth-settings-app" --page sec-system --pc pc1
run settings-other-pcs-3-pick hearth-settings 0 env $OPC "$BIN/hearth-settings-app" --page sec-system --pc pc1 --pc-open
# asleep: once awake (what it has is kept), then asleep
run settings-other-pcs-4a-awake hearth-settings 0 env $OPC "$BIN/hearth-settings-app" --page sec-system --pc pc2
run settings-other-pcs-4-asleep hearth-settings 0 env $OPC FAKE_ASLEEP=pc2 "$BIN/hearth-settings-app" --page sec-system --pc pc2
run settings-other-pcs-5-family hearth-settings 0 env $OPC HEARTH_PCS_PENDING="change Desktop layout" HEARTH_PCS_ROW="Desktop layout" "$BIN/hearth-settings-app" --page sec-pers --pc pc4
run settings-other-pcs-6-saved hearth-settings 0 env $OPC HEARTH_PCS_SAVED="Turn the screen off after: 10 minutes" HEARTH_PCS_ROW="Turn the screen off after" "$BIN/hearth-settings-app" --page power --pc pc1
run settings-other-pcs-7-updates hearth-settings 0 env $OPC FAKE_APPS=1 "$BIN/hearth-settings-app" --page sec-updates
# an asleep PC in the list and in the picker (Asleep, Wake, "picking it wakes it")
run settings-other-pcs-1b-devices-asleep hearth-settings 0 env $OPC FAKE_APPS= FAKE_ASLEEP=pc2 "$BIN/hearth-settings-app" --page sec-link
run settings-other-pcs-3b-pick-asleep hearth-settings 0 env $OPC FAKE_ASLEEP=pc2 "$BIN/hearth-settings-app" --page sec-system --pc pc1 --pc-open
# every board again at 150 %
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
run settings-other-pcs-9-devices-150 hearth-settings 0 env $OPC FAKE_APPS= FAKE_ASLEEP=pc2 "$BIN/hearth-settings-app" --page sec-link
run settings-other-pcs-9-pick-150 hearth-settings 0 env $OPC "$BIN/hearth-settings-app" --page sec-system --pc pc1 --pc-open
run settings-other-pcs-9-asleep-150 hearth-settings 0 env $OPC FAKE_ASLEEP=pc2 "$BIN/hearth-settings-app" --page sec-system --pc pc2
run settings-other-pcs-9-family-150 hearth-settings 0 env $OPC HEARTH_PCS_PENDING="change Desktop layout" HEARTH_PCS_ROW="Desktop layout" "$BIN/hearth-settings-app" --page sec-pers --pc pc4
run settings-other-pcs-9-saved-150 hearth-settings 0 env $OPC HEARTH_PCS_SAVED="Turn the screen off after: 10 minutes" HEARTH_PCS_ROW="Turn the screen off after" "$BIN/hearth-settings-app" --page power --pc pc1
run settings-other-pcs-9-updates-150 hearth-settings 0 env $OPC FAKE_APPS=1 "$BIN/hearth-settings-app" --page sec-updates
run settings-other-pcs-8-other-150 hearth-settings 0 env $OPC "$BIN/hearth-settings-app" --page sec-system --pc pc1
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.5
