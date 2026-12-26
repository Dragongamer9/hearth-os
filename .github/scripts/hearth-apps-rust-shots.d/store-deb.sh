# Hearth AI as a .deb (docs/HEARTH-STORE.md "Apps that come as a .deb"): a PC on Hearth OS 1.18, Debian, that still has
# her AppImage 0.5.0 (the Update that moves it over, its steps), and one with the .deb 1.18.1 (her page, Uninstall,
# Check and repair). dpkg is a stand-in; nothing is installed. Sourced by hearth-apps-rust-test.sh.
SF=/tmp/store-fixture
[ -f "$SF/catalog.json" ] || python3 "$ROOT/.github/scripts/hearth-store-fixture.py" "$SF" "$ROOT/os/system_files/usr/share/hearth/store/catalog.json" || echo "::error title=store fixture::it couldn't be made"
if ! type store_home >/dev/null 2>&1; then
  STORE_LOOK="$HOME/.local/share/nimbus/desktop.json"
  store_home() { # NAME [WORLD]
    export HOME_BEFORE_STORE="${HOME_BEFORE_STORE:-$HOME}"
    export HOME="$SF/$1" XDG_DATA_HOME="$SF/$1/data" XDG_CONFIG_HOME="$SF/$1/config" XDG_CACHE_HOME="$SF/$1/cache"
    export HEARTH_DESKTOP_JSON="$STORE_LOOK" HEARTH_STORE_FIXTURE="$SF/${2:-.}" HEARTH_STORE_CATALOG="$SF/catalog.json"
  }
  store_done() {
    export HOME="$HOME_BEFORE_STORE"
    unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME HEARTH_DESKTOP_JSON HEARTH_STORE_FIXTURE HEARTH_STORE_CATALOG HOME_BEFORE_STORE
  }
fi
DW="$SF/deb-world"
rm -rf "$DW" "$SF/home-deb"
mkdir -p "$DW/root/usr/bin" "$DW/root/usr/libexec/nimbus" "$DW/root/opt/Hearth AI" "$DW/bin" "$SF/home-deb/data" "$SF/home-deb/config" "$SF/home-deb/cache"
[ -e "$SF/fuse" ] && cp -a "$SF/fuse" "$DW/"
echo '{"hearth": "1.18", "edition": "Debian edition"}' > "$DW/this-pc.json"
touch "$DW/root/usr/bin/dpkg-query" "$DW/root/usr/libexec/nimbus/hearth-admin"
printf '#!/bin/sh\nexit 0\n' > "$DW/root/opt/Hearth AI/hearth-ai"; chmod +x "$DW/root/opt/Hearth AI/hearth-ai"
printf '#!/bin/sh\n[ "$1" = -W ] || exit 0\n[ -s "%s/version" ] || exit 1\nprintf "ii \\t%%s" "$(cat "%s/version")"\n' "$DW" "$DW" > "$DW/bin/dpkg-query"
printf '#!/bin/sh\nexit 0\n' > "$DW/bin/dpkg"
chmod +x "$DW/bin/dpkg-query" "$DW/bin/dpkg"
python3 - "$ROOT/os/system_files/usr/share/hearth/store/catalog.json" "$SF" "$DW" <<'PY'
import hashlib, json, os, sys
d = json.load(open(sys.argv[1])); sf, w = sys.argv[2], sys.argv[3]
for a in d["apps"]:
    if a["id"] == "hearth-ai":
        a["pictures"] = ["file://" + os.path.join(sf, "pics", "ai-%d.png" % i) for i in (1, 2, 3)]
json.dump(d, open(os.path.join(w, "catalog.json"), "w"), indent=1)
r = json.load(open(os.path.join(sf, "releases.json")))
name = "Hearth-AI-1.18.1-amd64.deb"
open(os.path.join(w, name), "wb").write(b"pretend .deb\n")
open(os.path.join(w, "sums.txt"), "w").write("%s  %s\n" % (hashlib.sha256(b"pretend .deb\n").hexdigest(), name))
r["hearth-ai"] = {"tag_name": "v1.18.1", "draft": False, "prerelease": False, "published_at": "2026-12-24T18:00:00Z", "html_url": "https://github.com/Hearth-Organization/Hearth-AI/releases/tag/v1.18.1",
                  "body": "- Every Hearth app on your own devices can reach her over the Hearth network.\n- She updates herself from Settings.\n",
                  "assets": [{"name": name, "size": 310000000, "browser_download_url": "file://" + os.path.join(w, name)},
                             {"name": "SHA256SUMS.txt", "size": 99, "browser_download_url": "file://" + os.path.join(w, "sums.txt")}]}
json.dump(r, open(os.path.join(w, "releases.json"), "w"), indent=1)
PY
DEB_PATH="$PATH"
store_home home-a deb-world
export HEARTH_STORE_CATALOG="$DW/catalog.json" HEARTH_STORE_ROOT="$DW/root" PATH="$DW/bin:$PATH"
run store-deb-1-move-app-page hearth-store 0 "$BIN/hearth-store-app" --page apps --app hearth-ai
run store-deb-2-move-steps hearth-store 0 "$BIN/hearth-store-app" --demo-progress-app hearth-ai --demo-progress 62
"$BIN/hearth-store-app" --check > /tmp/store-deb-check.log 2>&1 || echo "::error title=store --check (.deb)::$(tail -c 800 /tmp/store-deb-check.log | tr '\n' '|')"
grep -q '"deb:hearth-ai"' "$XDG_CACHE_HOME/hearth/hearth-store/releases.json" || echo "::error title=store --check (.deb)::her .deb release wasn't noted"
store_done
store_home home-deb deb-world
export HEARTH_STORE_CATALOG="$DW/catalog.json"
run store-deb-3-get hearth-store 0 "$BIN/hearth-store-app" --page apps --app hearth-ai
echo 1.18.1 > "$DW/version"
run store-deb-4-installed hearth-store 0 "$BIN/hearth-store-app" --page apps --app hearth-ai
run store-deb-5-uninstall hearth-store 0 "$BIN/hearth-store-app" --page apps --app hearth-ai --show uninstall:hearth-ai
run store-deb-6-repair hearth-store 0 "$BIN/hearth-store-app" --page repair:hearth-ai
store_done
export PATH="$DEB_PATH"
unset HEARTH_STORE_ROOT DEB_PATH
