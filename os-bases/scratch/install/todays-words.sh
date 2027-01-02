#!/usr/bin/env bash
# For the quick workflows: this branch's own words (brand.py has run), Mantel, helpers and apps in a system another run built.   todays-words.sh OUT APPS
# APPS: the folder of built apps (sysroot/.apps of scratch-built-apps). THEIRS in the environment: the commit that system was built from.
set -euo pipefail
s="$(cd "$(dirname "$0")/.." && pwd)"; repo="$(cd "$s/../.." && pwd)"; out="$(realpath "$1")"; apps="$(realpath "$2")"
sudo python3 -B - "$repo" "$out/root" "$THEIRS" <<'PY'
import os, re, subprocess, sys
repo, root, theirs = sys.argv[1:4]
TO = [('hosts/linux/desktop/', 'usr/share/nimbus/desktop/'), ('hosts/linux/session/nimbus-', 'bin/nimbus-'), ('hosts/hearth-tools/desktop/', 'usr/share/applications/'), ('os/system_files/usr/bin/', 'bin/'), ('os/system_files/usr/', 'usr/')]
same = lambda t: re.sub(r'\b[Aa]n? (?=Hearth)', 'a ', re.sub(r'Brackhorn|Hearth OS', 'Hearth', t.replace('brackhorn-', 'hearth-')))
git = lambda *a: subprocess.run(['git', '-c', 'safe.directory=*', '-C', repo, *a], capture_output=True, text=True, check=True).stdout.split('\0')
mine = set(git('diff', '--name-only', '-z', theirs, 'HEAD', '--', 'hosts', 'os'))
n = 0
for f in git('ls-files', '-z', 'hosts/linux/desktop', 'hosts/linux/session', 'hosts/hearth-tools/desktop', 'os/system_files/usr'):
    to = next((b + f[len(a):] for a, b in TO if f.startswith(a)), None)
    if not f or not to or os.path.islink(os.path.join(root, to)) or not os.path.isfile(os.path.join(root, to)):
        continue
    try:
        new, old = (open(p, encoding='utf-8').read() for p in (os.path.join(repo, f), os.path.join(root, to)))
    except UnicodeDecodeError:
        continue
    # (one a part changed while building stays as it is there: only the name may be otherwise, or the file itself was changed here)
    if new != old and (same(new) == same(old) or f in mine):
        open(os.path.join(root, to), 'w', encoding='utf-8').write(new)
        n += 1
print('%d files with today\'s words' % n)
PY
while read -r b _ _ _ start; do
  case "$start" in part) to="usr/libexec/hearth/apps/$b" ;; bin) to="bin/$b" ;; nimbus) to=usr/lib/nimbus/nimbus ;; *) continue ;; esac
  [ -f "$apps/$b" ] && [ -f "$out/root/$to" ] || { echo "error: no $b"; exit 1; }
  sudo install -m755 "$apps/$b" "$out/root/$to"
done < <(grep -vE '^\s*(#|$)' "$s/apps/apps.list")
# the start-up image again, for the tests that start from it (build.sh's own line)
(cd "$out/root" && sudo find . \( -path "./usr/share/hearth/proton/GE-*" -o -path "./usr/share/hearth/layers/*" \) -prune -o -print | sudo cpio -o -H newc --quiet -R 0:0 | gzip -1) > "$out/initramfs.cpio.gz"
