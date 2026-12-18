# Restore points (Dec 12, 2026; the owner's Legion Go: ~440 GB held by the snapshots of /var/home, Storage never showed
# it): Settings › System › Storage's Restore points section and its page, at 100 % and 150 %, Free space now's and a
# point's Delete's confirmations, and Task Manager › Disk's "What's using space". CI has no btrfs, so the pages read a
# made-up answer of hearth-storage-helper restore-points list (HEARTH_SYSTEM_FIXTURE / HEARTH_TM_FIXTURES, never set on
# a PC): a 476 GB drive with 14 GB free, 31 points (one kept) holding about 440 GB, like his.
RPFIX=/tmp/rp-fixture
rm -rf "$RPFIX" && mkdir -p "$RPFIX/tm"
python3 - "$RPFIX" <<'PY'
import json, os, sys, time
d = sys.argv[1]
G = 1000 ** 3
names = ['2026-12-01_0900'] + ['2026-12-%02d_2300' % day for day in range(5, 11)] + \
        ['2026-12-11_%02d00' % h for h in range(15, 24)] + ['2026-12-12_%02d00' % h for h in range(0, 15)]
pts, upto = [], 0
for i, n in enumerate(names):
    alone = [0.4, 1.1, 0.2, 3.5, 0.8, 0.3, 12.6][i] * G if i < 7 else (0.05 + (i % 5) * 0.03) * G
    upto += alone + (380 * G if n == '2026-12-11_1900' else 0)       # the game deleted that evening: held by every older point
    kind = 'kept' if i == 0 else 'daily' if i < 7 else 'hourly'
    pts.append({'name': n, 'kept': i == 0, 'at': 0, 'kind': kind, 'alone': int(alone), 'upto': int(upto),
                'protected': 'newest' if n == names[-1] else ''})
total = int(upto)
size, free = 476 * G, 14 * G
rp = {'ok': True, 'available': True, 'points': pts, 'count': len(pts), 'oldest': names[0], 'newest': names[-1], 'kept': 1,
      'total': total, 'sizeState': 'ready', 'measuredAt': int(time.time()), 'why': '',
      'drive': {'size': size, 'free': free, 'freePct': round(100.0 * free / size, 1), 'low': True},
      'settings': {'autoFree': True, 'minFreePct': 10, 'capOn': False, 'capPct': 20}, 'timer': 'hourly',
      'retention': 'Keeps 24 hourly + 14 daily', 'warn': True, 'held': total,
      'freeing': None, 'lastAuto': None, 'autoDue': True, 'soon': False, 'linePct': 10, 'lineFree': int(size * 0.1)}
open(os.path.join(d, 'rp'), 'w').write(json.dumps(rp))
open(os.path.join(d, 'tm', 'rp.json'), 'w').write(json.dumps(rp))
# after Free space now: the space coming back, the limit turned on, and one auto-drop told
rp2 = dict(rp, freeing={'names': names[1:-1], 'soFar': 212 * G, 'since': int(time.time()) - 90},
           settings={'autoFree': True, 'minFreePct': 10, 'capOn': True, 'capPct': 20},
           lastAuto={'at': int(time.time()) - 3600, 'removed': names[1:4], 'freed': 5 * G, 'why': 'low'})
open(os.path.join(d, 'rp2'), 'w').write(json.dumps(rp2))
# the heads-up before it gets low (Dec 17): 62 GB free (13%), 120 GB held, nothing removed yet; Delete all old ones
free3 = 62 * G
rp3 = dict(rp, total=120 * G, held=120 * G, warn=False, soon=True, autoDue=False,
           drive={'size': size, 'free': free3, 'freePct': round(100.0 * free3 / size, 1), 'low': False})
open(os.path.join(d, 'rp3'), 'w').write(json.dumps(rp3))
disk = {'value': {'drives': [{'name': 'Hearth (C:)', 'mount': '/', 'size': size, 'used': size - free, 'free': free, 'games': True}],
                  'games': [{'title': 'Universe at War', 'size': 18 * G, 'store': 'Steam', 'drive': 'C:'},
                            {'title': 'Battle for Middle-earth II', 'size': 9 * G, 'store': 'Hearth', 'drive': 'C:'}],
                  'warn': {'on': True, 'gb': 15}, 'low': [{'name': 'Hearth (C:)', 'free': free}]}}
open(os.path.join(d, 'disk'), 'w').write(json.dumps(disk))
open(os.path.join(d, 'oldf'), 'w').write(json.dumps({'folders': []}))
# Task Manager › Disk: hearth-hwset space's rows (its Restore points row counts a folder: 0.2 GB) and the rest
space = {'rows': [{'id': 'games', 'label': 'Games', 'bytes': 27 * G}, {'id': 'versions', 'label': 'Hearth versions kept (to go back)', 'bytes': 6 * G},
                  {'id': 'swap', 'label': 'Swap file (hibernation)', 'bytes': 16 * G},
                  {'id': 'restore', 'label': 'Restore points', 'bytes': int(0.2 * G), 'snapshots': len(names)},
                  {'id': 'temp', 'label': 'Temporary files & caches', 'bytes': 3 * G, 'clean': True}]}
open(os.path.join(d, 'tm', 'space.json'), 'w').write(json.dumps(space))
open(os.path.join(d, 'tm', 'drives.json'), 'w').write(json.dumps({'drives': [{'name': 'nvme0n1', 'kind': 'NVMe', 'trim': True}]}))
open(os.path.join(d, 'tm', 'hw.json'), 'w').write(json.dumps({'home': {'fs': 'btrfs', 'commit': '30', 'compress': 'on'}, 'saved': {'disk.snapshots': 'hourly'}}))
PY
NEWEST=2026-12-12_1400
export HEARTH_SYSTEM_FIXTURE="$RPFIX"
run rp-1-storage hearth-settings 0 "$BIN/hearth-settings-app" --page storage
run rp-2-restore-points hearth-settings 0 "$BIN/hearth-settings-app" --page restore-points
HEARTH_SYSTEM_SHOW=text:rpdel=older:$NEWEST run rp-3-free-space-now hearth-settings 0 "$BIN/hearth-settings-app" --page restore-points
HEARTH_SYSTEM_SHOW=text:rpdel=2026-12-11_1900 run rp-4-delete-a-point hearth-settings 0 "$BIN/hearth-settings-app" --page restore-points
# the page's lower part: every point (the screen made taller, pictured in pieces, as settings-system.sh does)
if swaymsg output HEADLESS-1 resolution 1280x2400 >/dev/null 2>&1; then
  sleep 0.5
  "$BIN/hearth-settings-app" --page restore-points >/tmp/rp-tall.log 2>&1 &
  pid=$!
  for i in $(seq 1 600); do mapped hearth-settings && break; kill -0 $pid 2>/dev/null || break; sleep 0.005; done
  sleep 2.5
  grim -g "0,800 1280x800" "$ROOT/shots/rp-2-restore-points-2.png" 2>/dev/null
  grim -g "0,1600 1280x800" "$ROOT/shots/rp-2-restore-points-3.png" 2>/dev/null
  kill $pid 2>/dev/null; wait $pid 2>/dev/null; sleep 0.3
  swaymsg output HEADLESS-1 resolution 1280x800 >/dev/null 2>&1; sleep 0.5
fi
# after Free space now: freeing as it goes, the last auto-drop, the limit on
mkdir -p /tmp/rp-fixture-2 && cp "$RPFIX"/* /tmp/rp-fixture-2/ 2>/dev/null; cp "$RPFIX/rp2" /tmp/rp-fixture-2/rp
HEARTH_SYSTEM_FIXTURE=/tmp/rp-fixture-2 run rp-5-freeing hearth-settings 0 "$BIN/hearth-settings-app" --page restore-points
# the heads-up before space runs low, and Delete all old restore points (the newest's Delete greyed out, saying why)
mkdir -p /tmp/rp-fixture-3 && cp "$RPFIX"/* /tmp/rp-fixture-3/ 2>/dev/null; cp "$RPFIX/rp3" /tmp/rp-fixture-3/rp
HEARTH_SYSTEM_FIXTURE=/tmp/rp-fixture-3 run rp-7-heads-up hearth-settings 0 "$BIN/hearth-settings-app" --page restore-points
HEARTH_SYSTEM_FIXTURE=/tmp/rp-fixture-3 run rp-8-storage-heads-up hearth-settings 0 "$BIN/hearth-settings-app" --page storage
# System Restore says where the snapshots of your files are, with Manage in Settings
HEARTH_RP_LIST="$RPFIX/rp" run rp-9-system-restore hearth-restore 0 "$BIN/hearth-system-restore"
HEARTH_RP_LIST="$RPFIX/rp3" run rp-9b-system-restore-heads-up hearth-restore 0 "$BIN/hearth-system-restore"
# 150 %: a 1080p screen at 1.5 (1280 x 720 points)
swaymsg output HEADLESS-1 resolution 1920x1080 scale 1.5 >/dev/null 2>&1; sleep 0.6
run rp-150-1-storage hearth-settings 0 "$BIN/hearth-settings-app" --page storage
run rp-150-2-restore-points hearth-settings 0 "$BIN/hearth-settings-app" --page restore-points
HEARTH_SYSTEM_SHOW=text:rpdel=older:$NEWEST run rp-150-3-free-space-now hearth-settings 0 "$BIN/hearth-settings-app" --page restore-points
swaymsg output HEADLESS-1 resolution 1280x800 scale 1 >/dev/null 2>&1; sleep 0.5
unset HEARTH_SYSTEM_FIXTURE
# Task Manager › Disk › Health & settings: Restore points' real size, Manage, and the warning
mkdir -p /tmp/rp-tm-cfg/nimbus
HEARTH_TM_FIXTURES="$RPFIX/tm" XDG_CONFIG_HOME=/tmp/rp-tm-cfg run rp-6-task-manager-disk hearth-tasks 0 "$BIN/hearth-task-manager" --page performance:disk --tab settings
