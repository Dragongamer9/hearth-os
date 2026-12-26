# The Hearth Store's own things (apps/STORE.md): the list of programs that go beside the system (hearth-extra), what this Hearth takes
# besides what's made for it, the services Home server's pages and the AI engines turn on (git is the programs part's). Run by build.sh.
st_repo="$(cd "$here/../.." && pwd)"
mkdir -p "$root/usr/share/hearth/store" "$root/etc/hearth/services" "$root"/usr/lib/systemd/{system,user} "$root/etc/containers"
cp "$here/apps/extras.json" "$here/apps/also-for.json" "$root/usr/share/hearth/store/"
cp "$here/apps/extras.service" "$root/etc/hearth/services/extras.service"
install -m755 "$out/target/x86_64-unknown-linux-musl/release/hearth-extra" "$root/bin/hearth-extra"
# Their commands have a place in /usr/bin, where Hearth's helpers and services look for them. Until one is on this PC its name leads
# nowhere, so it counts as not there, and none of them can ever stand in front of a program of the system's.
for c in $(python3 -c 'import json,sys; print(*[c for e in json.load(open(sys.argv[1]))["extras"] for c in e["put"]["commands"]])' "$here/apps/extras.json"); do
  if [ -e "$root/bin/$c" ] || [ -L "$root/bin/$c" ]; then echo "::error title=The Store::the system has a $c of its own: take it out of apps/extras.json"; exit 1; fi
  ln -s "/run/hearth/extras/bin/$c" "$root/bin/$c"
done
# Hearth's root helpers can be run: a few aren't marked so in the repository (Debian's build marks them all), and Home server's was one.
mkdir -p "$root/usr/libexec/nimbus"
for f in "$st_repo"/os/system_files/usr/libexec/nimbus/*; do [ -x "$f" ] || [ "$(head -c2 "$f")" != '#!' ] || install -m755 "$f" "$root/usr/libexec/nimbus/"; done
# What a container may be made from, and where names without a place are looked for: the usual answers, as on Debian (Podman reads them).
printf '{"default": [{"type": "insecureAcceptAnything"}]}\n' > "$root/etc/containers/policy.json"
printf 'unqualified-search-registries = ["docker.io"]\n' > "$root/etc/containers/registries.conf"
# People's containers are kept in a place of this Hearth's own. Podman here is newer than Debian's, and the two use one home folder on a PC
# that has both (MOVE-FROM-DEBIAN.md): an older Podman mustn't find lists a newer one has written. What the apps keep isn't in there.
printf '[storage]\ndriver = "overlay"\nrunroot = "/run/containers/storage"\ngraphroot = "/var/lib/containers/storage"\nrootless_storage_path = "$HOME/.local/share/hearth/containers/storage"\n' > "$root/etc/containers/storage.conf"
# Home server's own drives open under here (layout.rs, hearth-drives kept).
mkdir -p "$root/var/mnt"
# Services that start only when a person turns them on in Settings, as on Debian: Home server, its apps, the AI engines, remote play.
for f in "$st_repo"/os/system_files/usr/lib/systemd/system/hearth-{ollama,jellyfin,home-server,ai-share,server-dns,server-rules,lancache,dns-client,remote-desktop}*.{service,timer}; do [ -f "$f" ] && cp "$f" "$root/usr/lib/systemd/system/"; done
for f in "$st_repo"/os/system_files/usr/lib/systemd/user/hearth-{ai-share,home-assistant,home-server-web,vaultwarden,nextcloud,taildrop,server-mode-web,comfyui,kokoro,colibri,voice-studio,vnc}*.{service,timer}; do [ -f "$f" ] && cp "$f" "$root/usr/lib/systemd/user/"; done
# Claude Desktop, once somebody got it (Settings › Claude), is brought up to date once a day, as on Debian.
cp "$st_repo"/os/system_files/usr/lib/systemd/user/hearth-claude-update.{service,timer} "$root/usr/lib/systemd/user/"
mkdir -p "$root/usr/lib/systemd/user/timers.target.wants"; ln -sfn ../hearth-claude-update.timer "$root/usr/lib/systemd/user/timers.target.wants/hearth-claude-update.timer"
# An .rpm opened from anywhere gets the same plain words as a .deb.
f="$root/usr/share/applications/hearth-install-package.desktop"
[ -f "$f" ] && sed -i 's#^MimeType=#MimeType=application/x-rpm;application/x-redhat-package-manager;#; s/^Comment=.*/Comment=What a .deb or .rpm file is, and what to use instead/' "$f"
echo "::notice title=The Store::$(python3 -c 'import json,sys; print(", ".join(e["name"] for e in json.load(open(sys.argv[1]))["extras"]))' "$here/apps/extras.json") can be put beside the system; $(ls "$root/usr/lib/systemd/system" | wc -l) and $(ls "$root/usr/lib/systemd/user" | wc -l) services to turn on"
