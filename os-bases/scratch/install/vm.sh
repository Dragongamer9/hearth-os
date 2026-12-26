# For the install worker's tests (tests.d/70-*.sh, 71-*.sh): virtual PCs with steps of their own. Sourced with $1 the
# build folder.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"; out="$(realpath "$1")"
# BIG=1: a test that keeps whole drives and every write to them. On the build machine's second drive, where there's room.
free_on() { df -Pk "$1" 2>/dev/null | awk 'NR==2{print $4}'; }
if [ -n "${BIG:-}" ] && [ ! -e "${out:?}/install-test" ] && [ -d /mnt ] && [ "$(free_on /mnt)" -gt "$(free_on "$out")" ]; then
  sudo mkdir -p /mnt/install-test; sudo chown "$(id -u):$(id -g)" /mnt/install-test; ln -s /mnt/install-test "$out/install-test"; fi
w="${out:?}/install-test"; mkdir -p "$w"; echo "$(($(free_on "$w") >> 20)) GB free for this test"
# (the log that was written last, the one that matters, comes last: only the end is seen in a run's notes)
fail() {
  echo "FAILED: $*"; local l
  ls -tr "$w"/*.txt 2>/dev/null | while read -r l; do echo "--- $(basename "$l")"; tail -30 "$l" | cut -c1-400; done
  echo "FAILED: $*"; exit 1
}

# A command that fails without a word: which one, and where (the last line is what a run's notes show).
set -E; trap 'c=$?; echo; echo "STOPPED ($c) at $(basename "${BASH_SOURCE[0]}") line $LINENO: $BASH_COMMAND"' ERR

# The system the tests start: Hearth as built, with a key made here in place of the owner's (nothing signed here can ever
# be used by a real Hearth, and the owner's key is never near this).
test_system() {
  [ -s "$w/system.sqfs" ] && [ "$w/system.sqfs" -nt "$out/initramfs.cpio.gz" ] && return
  openssl genpkey -algorithm ed25519 -out "$w/key.pem" 2>/dev/null
  openssl pkey -in "$w/key.pem" -pubout -outform DER | tail -c 32 | xxd -p -c 64 > "$w/key.pub"
  rm -f "${w:?}/system.sqfs"
  mksquashfs "$out/root" "$w/system.sqfs" -all-root ${TEST_PACK:--comp zstd -Xcompression-level 3} -noappend -quiet \
    -p "usr/share/hearth/store/catalog-key.pub f 644 0 0 cat $w/key.pub" -wildcards -e usr/share/hearth/store/catalog-key.pub 'usr/share/hearth/layers/*'
}

# The same without the big files nothing in the install's own steps uses, for what's slow in QEMU: $w/little.sqfs.
little_system() {
  [ -s "$w/little.sqfs" ] && [ "$w/little.sqfs" -nt "$out/initramfs.cpio.gz" ] && return
  rm -f "${w:?}/little.sqfs"
  find "$out/root" -xdev -type f -size +2M ! -path '*/bin/*' ! -name 'libc.so*' ! -name 'libcrypto*' ! -name 'libpython*' ! -name 'libstdc*' -printf '%P\n' > "$w/big"
  find "$out/root/bin/" "$out/root/usr/bin/" -maxdepth 1 -type f -size +25M ! -name 'python*' -printf '%p\n' 2>/dev/null | sed "s#^$out/root/##" >> "$w/big"
  mksquashfs "$out/root" "$w/little.sqfs" -all-root -comp zstd -Xcompression-level 3 -noappend -quiet -ef "$w/big"
  echo "a system of $(du -m "$w/little.sqfs" | cut -f1) MB for what's slow here"
}

# Smaller still, for the tests that keep every write a virtual PC makes: only what starting, installing, updating and mending need: $w/tiny.sqfs.
tiny_system() {
  [ -s "$w/tiny.sqfs" ] && [ "$w/tiny.sqfs" -nt "$out/initramfs.cpio.gz" ] && return
  rm -f "${w:?}/tiny.sqfs"
  find "$out/root" -xdev -type f -size +1M ! -path '*/bin/*' ! -path "$out/root/init" ! \( -name '*.so*' -size -5M \) ! -name 'libc.so*' ! -name 'libcrypto*' ! -name 'libpython*' ! -name 'libstdc*' ! -path '*/python3*' -printf '%P\n' > "$w/big"
  find "$out/root/bin/" "$out/root/usr/bin/" -maxdepth 1 -type f -size +12M ! -name 'python*' ! -name 'hearth-*' ! -name coreutils ! -name brush -printf '%p\n' 2>/dev/null | sed "s#^$out/root/##" >> "$w/big"
  for d in usr/lib/firmware usr/lib32 usr/lib/qt6 usr/lib/hearth-browser usr/share/icons usr/share/fonts usr/share/nimbus usr/share/hearth/proton usr/share/hearth/layers usr/share/locale usr/lib/locale usr/share/doc usr/share/licenses usr/lib/dri usr/lib/gtk-3.0 usr/share/X11 usr/lib/gstreamer-1.0; do
    [ ! -e "$out/root/$d" ] || (cd "$out/root" && find "$d" -mindepth 1 -maxdepth 1) >> "$w/big"; done
  sort -u -o "$w/big" "$w/big"
  # (cat, sync and all the ordinary commands are one big program: without it a test's steps go wrong in silence)
  ! grep -qxE '(usr/)?bin/(coreutils|brush|jq|sh)' "$w/big" || { echo "FAILED: the small system would miss $(grep -xE '(usr/)?bin/(coreutils|brush|jq|sh)' "$w/big" | tr '\n' ' ')"; exit 1; }
  mksquashfs "$out/root" "$w/tiny.sqfs" -all-root -comp zstd -Xcompression-level 3 -noappend -quiet -ef "$w/big"
  echo "a system of $(du -m "$w/tiny.sqfs" | cut -f1) MB for what keeps every write"
}

pack() { # NAME: $w/NAME.d as a small disk, $w/NAME.steps
  rm -f "${w:?}/$1.steps"; truncate -s $((64 + $(du -sm "$w/$1.d" | cut -f1) * 5 / 4))M "$w/$1.steps"; mkfs.ext4 -q -d "$w/$1.d" "$w/$1.steps"
}
steps() { # NAME (run.sh's steps on stdin) [FILES...]
  rm -rf "${w:?}/$1.d"; mkdir -p "$w/$1.d"; cat > "$w/$1.d/run.sh"
  local f; for f in "${@:2}"; do cp -r "$f" "$w/$1.d/"; done
  pack "$1"
}

layer() { # ID VERSION FOLDER: a system part, into $w/store
  mkdir -p "$w/store"; rm -f "${w:?}/store/$1-$2.sqfs"
  mksquashfs "$3" "$w/store/$1-$2.sqfs" -all-root -comp zstd -noappend -quiet
}

catalog() { # ID=VERSION...: the Store's list with these, signed with the test's key
  python3 - "$w/store" "$@" <<'PY'
import hashlib, json, sys
d = sys.argv[1]
v = []
for a in sys.argv[2:]:
    i, ver = a.split("=")
    b = open(f"{d}/{i}-{ver}.sqfs", "rb").read()
    v.append({"id": i, "name": i, "version": ver, "os": "scratch", "url": f"https://example.invalid/{i}-{ver}.sqfs", "sha256": hashlib.sha256(b).hexdigest(), "size": len(b)})
json.dump({"serial": 1, "apps": [], "layers": v}, open(f"{d}/catalog.json", "w"))
PY
  openssl pkeyutl -sign -inkey "$w/key.pem" -rawin -in "$w/store/catalog.json" | xxd -p -c 200 > "$w/store/catalog.json.sig"
}

# A log's text, with the kernel's own messages that landed in the middle of another line taken out of it.
# Several can land in one place, one after the other: all of them go.
said() { perl -0pe 's/(?<=[^\n])(?:\[ *\d+\.\d{6}\] [^\n]*\n)+//g' "$w/$1.txt"; }
has() { grep -qF -- "$2" <<<"$(said "$1")" || fail "$1 doesn't say: $2"; }
hasnt() { ! grep -qF -- "$2" <<<"$(said "$1")" || fail "$1 says: $2"; }

# (Several kernel messages one right after the other can land inside a line; only the first used to be taken out. So the
# reading itself is tried before it's relied on.)
printf 'INSTALLED-[    1.234567] first one\n[    1.234568] second one\nAND-KEPT\nnext line\n[    2.000000] its own line\n' > "$w/said-check.txt"
has said-check INSTALLED-AND-KEPT; has said-check "[    2.000000] its own line"; rm -f "${w:?}/said-check.txt"
