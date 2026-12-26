# Hearth Settings › Home server › Services › AI pictures: LTX-2.5 (video with sound) beside Wan 2.2, scrolled to by the
# focus: ready to add, and on a PC that can't run it.
S="$BIN/hearth-settings-app"
J="$ROOT/.github/scripts/hearth-apps-rust-shots.d/settings-hs-home.json"
python3 - "$J" <<'PY'
import sys
s = open(sys.argv[1]).read()
no = 'LTX-2.5 needs a graphics card with at least 12 GB of memory (this one has 8.0 GB)'
assert s.count('"cant": ""') == 1
open('/tmp/settings-ltx-cant.json', 'w').write(s.replace('"cant": ""', '"cant": "%s"' % no))
PY
run settings-ltx-1-add hearth-settings 0 env HEARTH_SETTINGS_FIXTURES="$J" "$S" --page hs-services:x:pictures --focus "LTX-2.5's terms"
run settings-ltx-2-cant hearth-settings 0 env HEARTH_SETTINGS_FIXTURES=/tmp/settings-ltx-cant.json "$S" --page hs-services:x:pictures --focus "Stop it while I play"
