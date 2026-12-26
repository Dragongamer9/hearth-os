# The license of everything in it, to read in /usr/share/licenses (LIST.txt first), as sources/sources.py collected them. Sourced by build.sh.
# Without them, or with a part that came after they were collected, there's no system: it couldn't be given to anybody.
lic_now="$(python3 -B "$here/sources/sources.py" stamp)"; lic_kept="$(cat "$sys/usr/share/licenses/.made-from" 2>/dev/null || echo nothing)"
if [ "$lic_now" != "$lic_kept" ]; then
  echo "error: the licenses kept ($lic_kept) aren't those of what's in the lists now ($lic_now): run scratch-sources.yml, and put \"RUN licenses-built\" in BUILT"; exit 1
fi
mkdir -p "$root/usr/share/licenses"; cp -a "$sys/usr/share/licenses/." "$root/usr/share/licenses/"
echo "::notice title=Licenses::$(ls "$root/usr/share/licenses" | wc -l) parts, $(ls "$root/usr/share/licenses/rust" | wc -l) Rust parts, $(du -sm "$root/usr/share/licenses" | cut -f1) MB"
