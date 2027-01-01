#!/usr/bin/env bash
# The Developer tools used inside the finished system, as a person and with no more in the environment than a background job has.
#   test.sh OUT FOLDER      OUT: a finished build; FOLDER: has developer-tools and, for cargo, rust (a toolchain)
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; r="$(realpath "$1")/root"; f="$(realpath "$2")"; bad=0
for c in $(cat "$here/commands"); do { sudo test -e "$r/usr/bin/$c" || sudo test -L "$r/usr/bin/$c"; } && { echo "WRONG: the system has a $c of its own"; bad=1; }; done
sudo mount --bind "$r" "$r"; sudo mount --make-private "$r"
trap 'sudo umount -R "$r" 2>/dev/null' EXIT
sudo mount -t proc proc "$r/proc"; sudo mount --bind /dev "$r/dev"; for t in run tmp home; do sudo mount -t tmpfs tmpfs "$r/$t"; done
sudo mkdir -p "$r/run/hearth/extras/at" "$r/run/hearth/extras/bin" "$r/run/data/developer-tools/1/files" "$r/run/rust" "$r/home/sam"; sudo chown 1000:1000 "$r/home/sam"; sudo chmod 1777 "$r/tmp"
sudo mount --bind "$f/developer-tools" "$r/run/data/developer-tools/1/files"; sudo mount -o remount,ro,bind "$r/run/data/developer-tools/1/files"; sudo mount --bind "$f/rust" "$r/run/rust"
sudo ln -s /run/data/developer-tools/1/files "$r/run/hearth/extras/at/developer-tools"
for c in $(cat "$here/commands"); do sudo ln -s "/run/hearth/extras/at/developer-tools/bin/$c" "$r/run/hearth/extras/bin/$c"; done
if [ -L "$r/etc/resolv.conf" ]; then t="$(readlink "$r/etc/resolv.conf")"; case "$t" in /*) ;; *) t="/etc/$t";; esac; sudo mkdir -p "$r$(dirname "$t")"; sudo cp /etc/resolv.conf "$r$t"; else sudo mount --bind /etc/resolv.conf "$r/etc/resolv.conf"; fi
sudo cp "$here/inside.sh" "$r/tmp/inside.sh"
sudo chroot --userspec=1000:1000 "$r" /usr/bin/env -i HOME=/home/sam USER=sam PATH=/run/hearth/extras/bin:/usr/local/bin:/usr/bin:/bin bash /tmp/inside.sh || bad=1
exit $bad
