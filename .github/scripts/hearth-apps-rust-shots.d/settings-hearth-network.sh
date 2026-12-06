# Settings › Hearth network (docs/mockups/hearth-network, approved Dec 5 and 6, 2026): the four boards next to the
# mockups, at 100 % and 150 %. A pretend Hearth Link (HEARTH_LINK_BIN) answers net.status / status / net.check for
# each board: off, turning on (its three steps), on with your devices, on but it couldn't start.
# Sourced by hearth-apps-rust-test.sh.
look steam dark
FN=/tmp/fake-link-net
mkdir -p "$FN"
cat > "$FN/hearth-link" <<'PY'
#!/usr/bin/python3
import json, os, sys
a = sys.argv[1:]
board = os.environ.get("FAKE_NET", "off")
PEERS = [{"id": "pc1", "name": "chris-hearth", "host": "chris-hearth.hearth", "address": "10.77.203.88", "connected": True, "relay": False},
         {"id": "pc3", "name": "living-room-tv", "host": "living-room-tv.hearth", "address": "10.77.9.140", "connected": True, "relay": False},
         {"id": "pc2", "name": "chris-hearth-legiongo", "host": "chris-hearth-legiongo.hearth", "address": "10.77.118.7", "connected": False, "relay": None}]
NET = {"on": board in ("on", "problem"), "running": board == "on", "clash": "tun0" if board == "problem" else None, "setup": "needed" if board == "off" else "ready", "device": board == "on",
       "name": "hearth0", "kind": "laptop", "address": "10.77.41.12", "host": "chris-hearth-laptop.hearth", "names": board == "on",
       "namesPort": 5354, "range": "10.77.0.0/16", "mtu": 1100, "peers": PEERS, "sent": 12, "got": 9}
STATUS = {"me": {"id": "me0", "name": "chris-hearth-laptop"}, "settings": {},
  "peers": [{"id": "pc1", "name": "chris-hearth", "relation": "mine", "online": True},
            {"id": "pc3", "name": "living-room-tv", "relation": "mine", "online": True, "kind": "tv"},
            {"id": "pc2", "name": "chris-hearth-legiongo", "relation": "mine", "online": False, "kind": "handheld"},
            {"id": "pc4", "name": "dad-hearth", "relation": "family", "familySide": "member", "online": True}]}
CHECK = {"at": 1796500000000, "me": NET, "devices": [
  {"id": "pc1", "name": "chris-hearth", "host": "chris-hearth.hearth", "address": "10.77.203.88", "answers": True, "ms": 4.2, "relay": False, "network": True,
   "offers": {"files": True, "remote": True, "homeServer": True}},
  {"id": "pc3", "name": "living-room-tv", "host": "living-room-tv.hearth", "address": "10.77.9.140", "answers": True, "ms": 6.1, "relay": False, "network": True,
   "offers": {"files": False, "remote": False, "homeServer": False}},
  {"id": "pc2", "name": "chris-hearth-legiongo", "host": "chris-hearth-legiongo.hearth", "address": "10.77.118.7", "answers": False}]}
if a[:1] == ["call"]:
    c = a[1] if len(a) > 1 else ""
    print(json.dumps({"status": STATUS, "net.status": NET, "net.check": CHECK}.get(c, {})))
    sys.exit(0)
print("{}")
PY
chmod +x "$FN/hearth-link"
HN="HEARTH_LINK_BIN=$FN/hearth-link HEARTH_SHELL_DIR=$ROOT/hosts/linux/desktop/shell"
run settings-hearth-network-1-off hearth-settings 0 env $HN FAKE_NET=off "$BIN/hearth-settings-app" --page hearth-network
run settings-hearth-network-2-setup hearth-settings 0 env $HN FAKE_NET=off HEARTH_NET_STEP=2 "$BIN/hearth-settings-app" --page hearth-network
run settings-hearth-network-3-on hearth-settings 0 env $HN FAKE_NET=on HEARTH_NET_CHECKED=1 "$BIN/hearth-settings-app" --page hearth-network
run settings-hearth-network-4-problem hearth-settings 0 env $HN FAKE_NET=problem "$BIN/hearth-settings-app" --page hearth-network
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
run settings-hearth-network-9-off-150 hearth-settings 0 env $HN FAKE_NET=off "$BIN/hearth-settings-app" --page hearth-network
run settings-hearth-network-9-setup-150 hearth-settings 0 env $HN FAKE_NET=off HEARTH_NET_STEP=2 "$BIN/hearth-settings-app" --page hearth-network
run settings-hearth-network-9-on-150 hearth-settings 0 env $HN FAKE_NET=on HEARTH_NET_CHECKED=1 "$BIN/hearth-settings-app" --page hearth-network
run settings-hearth-network-9-problem-150 hearth-settings 0 env $HN FAKE_NET=problem "$BIN/hearth-settings-app" --page hearth-network
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.5
