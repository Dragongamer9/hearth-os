# The Hearth Store's own things (apps/STORE.md): its lists, the names kept for programs beside the system, git, NSS. The Store with real
# items is tests.d/52-store.sh.
bad=0; no() { echo "$*"; bad=1; }
python3 - <<'P' || bad=1
import json
x = json.load(open("/usr/share/hearth/store/extras.json"))["extras"]; a = json.load(open("/usr/share/hearth/store/also-for.json"))
print(len(x), "programs can be put beside the system; this Hearth also takes", ", ".join(a["os"]), "and knows", len(a["builtIn"]), "built-in versions")
P
for c in tailscale tailscaled podman syncthing ludusavi restic rclone hearth-ai; do
  [ -L "/usr/bin/$c" ] || no "no place for $c"; [ -e "/usr/bin/$c" ] && no "$c is there without having been got"; command -v "$c" >/dev/null && no "$c counts as there"
done
[ "$(hearth-extra status)" = "{}" ] || no "hearth-extra status: $(hearth-extra status)"
hearth-extra install nothing </dev/null | grep -q 'has no "nothing"' || no "hearth-extra doesn't say what it doesn't have"
su -s /bin/sh -c 'hearth-extra remove tailscale' nobody 2>&1 | grep -q 'only an administrator' || no "somebody who isn't an administrator can change it"
for f in /usr/libexec/nimbus/*; do [ "$(head -c2 "$f")" != '#!' ] || [ -x "$f" ] || no "$f can't be run"; done
for u in hearth-ollama hearth-jellyfin hearth-home-server-services; do [ -f "/usr/lib/systemd/system/$u.service" ] || no "no $u.service"; done
[ -e /usr/lib/systemd/user/timers.target.wants/hearth-claude-update.timer ] || no "Claude wouldn't be kept up to date"
d="$(mktemp -d)"; (cd "$d" && git init -q . && echo hi > f && git add f && git -c user.name=a -c user.email=a@b commit -qm one && git log --oneline | grep -q one) || no "git doesn't work"
[ -x /usr/libexec/git-core/git-remote-https ] || no "git can't use https"; rm -rf "$d"
python3 -c '
import ctypes
n = ctypes.CDLL("libnss3.so"); s = ctypes.CDLL("libssl3.so")
assert n.NSS_NoDB_Init(None) == 0, "NSS does not start"
m = n.SECMOD_LoadUserModule if hasattr(n, "SECMOD_LoadUserModule") else None
print("NSS starts")' || no "NSS (Electron apps, Chrome) doesn't start"
exit $bad
