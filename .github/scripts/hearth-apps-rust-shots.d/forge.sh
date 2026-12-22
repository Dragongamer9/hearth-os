# Hearth Forge (hosts/hearth-ui/apps/forge; checklist docs/mockups/checklists/hearth-forge.md): boards 01-make and
# 02-models against hearth-forge.py's own service (serve, on 127.0.0.1:8191) over forge-fixture.py's made-up folder:
# the lantern made (its preview by the helper's own code), the board's other made models, two waiting (the service
# waits as it does while you play: a pretend "gamescope" runs), the four installed models, a pretend RTX 5070 and a
# pretend Tripo3D with 2,275 credits. Nothing is downloaded or made here. Sourced by hearth-apps-rust-test.sh inside
# its headless screen; run() pictures each one.
FFX=/tmp/forge-fx
FDIR="$ROOT/.github/scripts/hearth-apps-rust-shots.d"
FH="$ROOT/hosts/hearth-ui/apps/forge/helper/hearth-forge.py"
# its helper's own tests first (hosts/linux/test/test_hearth_forge.py: every model's runner with fakes, Get, the
# runtimes, splats, the make flow): a notice when they pass, each failure as an error
if (cd "$ROOT" && python3 -W ignore -m unittest -v hosts/linux/test/test_hearth_forge.py) >/tmp/forge-tests.log 2>&1; then
  echo "::notice title=forge tests::$(grep -c ' ... ok$' /tmp/forge-tests.log) passed · $(tail -n 3 /tmp/forge-tests.log | tr '\n' ' ')"
else
  grep -E '^(FAIL|ERROR):' /tmp/forge-tests.log | head -20 | while read -r l; do echo "::error title=forge tests::$l"; done
  echo "::error title=forge tests::$(grep -E -B2 -A12 '^(FAIL|ERROR):' /tmp/forge-tests.log | tail -c 3500 | tr '\n' '|')"
fi
python3 "$FDIR/forge-fixture.py" make "$FFX" || echo "::error title=forge fixture::it couldn't be made"
FA="$BIN/hearth-forge-app"
FENV="XDG_DATA_HOME=$FFX/data XDG_CONFIG_HOME=$FFX/config HEARTH_FORGE_DIR=$FFX/Forge HEARTH_FORGE_TRIPO=http://127.0.0.1:8199 PATH=$FFX/bin:$PATH"
"$FFX/bin/gamescope" 3600 &
fg=$!
python3 "$FDIR/forge-fixture.py" tripo 8199 >/tmp/forge-tripo.log 2>&1 &
ft=$!
env PATH="$FFX/bin:$PATH" HEARTH_FORGE_HF=http://127.0.0.1:8199 HEARTH_FORGE_DIR="$FFX/Forge" XDG_STATE_HOME="$FFX/state" HEARTH_FORGE_DATA="$FFX/data/hearth/forge" python3 "$FH" serve >/tmp/forge-serve.log 2>&1 &
fs=$!
sleep 2
python3 -c "import urllib.request; print(urllib.request.urlopen('http://127.0.0.1:8191/status', timeout=5).read()[:200])" >/tmp/forge-status.json 2>&1 || echo "::error title=forge service::it doesn't answer: $(tail -c 800 /tmp/forge-serve.log | tr '\n' '|')"
swaymsg output HEADLESS-1 mode 1920x1080 >/dev/null 2>&1 || swaymsg output HEADLESS-1 resolution 1920x1080 >/dev/null 2>&1 || true
SHOT_WAIT=5 run forge-1-make hearth-forge 0 env $FENV "$FA"
SHOT_WAIT=4 run forge-2-models hearth-forge 0 env $FENV "$FA" --page models
SHOT_WAIT=4 run forge-3-made hearth-forge 0 env $FENV "$FA" --page made
SHOT_WAIT=4 run forge-4-waiting hearth-forge 0 env $FENV "$FA" --page waiting
SHOT_WAIT=4 run forge-5-settings hearth-forge 0 env $FENV "$FA" --page settings
# a Get that stops, with what fixes it under the model (red flag 20): Stable Fast 3D asks for its licence and your key
# (the pretend Hugging Face says 401), Lyra 2.0 needs parts Hearth hasn't prebuilt and this runner has no CUDA compiler
for m in stable-fast-3d lyra-2; do
  python3 -c "import sys, urllib.request; urllib.request.urlopen(urllib.request.Request('http://127.0.0.1:8191/models/%s/get' % sys.argv[1], data=b'{}', method='POST'), timeout=5)" "$m" || echo "::warning title=forge get::$m: no answer"
done
sleep 3
python3 -c "import json, urllib.request; s = json.load(urllib.request.urlopen('http://127.0.0.1:8191/status', timeout=5)); [print('::notice title=forge get %s::%s' % (k, json.dumps(s['models'][k]['getting'])[:400])) for k in ('stable-fast-3d', 'lyra-2')]" || true
SHOT_WAIT=4 run forge-23-get-problems hearth-forge 0 env $FENV "$FA" --page models
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
SHOT_WAIT=4 run forge-23-get-problems-150 hearth-forge 0 env $FENV "$FA" --page models
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.5
SHOT_WAIT=5 run forge-6-edit-window hearth-forge 0 env $FENV HEARTH_ARRANGE_OPEN=forge:window HEARTH_ARRANGE_PICK=view "$FA"
# Rig it, Animate it, Your rigged models (boards forge-rig-animate/01-rig, 02-animate, 03-any-body): the Backrooms
# crawler made 2 minutes ago, as board 1's picker says
python3 -c 'import json,os,sys,time
for f in ("ask.json","done.json"):
    p=os.path.join(sys.argv[1],f); j=json.load(open(p)); j["at"]=int(time.time())-120; json.dump(j,open(p,"w"))' "$FFX/Forge/backrooms-crawler"
SHOT_WAIT=6 run forge-8-rig hearth-forge 0 env $FENV "$FA" --page rig --open backrooms-crawler
SHOT_WAIT=6 run forge-9-animate hearth-forge 0 env $FENV "$FA" --page animate --open backrooms-crawler
SHOT_WAIT=7 run forge-10-rigged hearth-forge 0 env $FENV "$FA" --page rigged --open backrooms-crawler
# the generators (boards forge-generators/01-characters … 04-monsters): six of each rolled by the helper itself into the
# Forge folder, characters and outfits drawn by a stand-in creator that hands back pictures the real one drew
python3 "$FDIR/forge-gen-fixture.py" "$FFX/Forge" "$FFX/creator" || echo "::error title=forge generators fixture::it couldn't be made"
GENV="$FENV HEARTH_CREATOR_DIR=$FFX/creator"
SHOT_WAIT=6 run forge-11-characters hearth-forge 0 env $GENV "$FA" --page characters
SHOT_WAIT=6 run forge-12-clothing hearth-forge 0 env $GENV "$FA" --page clothing
SHOT_WAIT=6 run forge-13-weapons hearth-forge 0 env $GENV "$FA" --page weapons
SHOT_WAIT=6 run forge-14-monsters hearth-forge 0 env $GENV "$FA" --page monsters
# The Liquid Glass look (the owner, Dec 20: "lets do it"; boards docs/mockups/forge-liquid-glass, checklist
# forge-liquid-glass.md): every page with Glass on (the Hearth look, dark) at 100 % and at 150 % on a 1080p screen, beside
# its board; then Glass off (solid panels), light, a handheld at 200 % (one panel at a time, its tabs), the keys' focus
# ring, and the finished model itself on the graphics card (lavapipe: HEARTH_RENDERER=gpu), its texture on it.
GLJ=/tmp/forge-glass-desktop.json
GENV2="$GENV HEARTH_DESKTOP_JSON=$GLJ"
# drawn as on the owner's PCs: with the graphics card (lavapipe here: HEARTH_RENDERER=gpu); fg_cpu: with the CPU (tiny-skia)
fg_page() { n=$1; shift; SHOT_WAIT=7 run "forge-glass-$n" hearth-forge 0 env $GENV2 HEARTH_RENDERER=gpu "$FA" "$@"; }
fg_cpu() { n=$1; shift; SHOT_WAIT=6 run "forge-glass-cpu-$n" hearth-forge 0 env $GENV2 HEARTH_RENDERER=cpu "$FA" "$@"; }
printf '{"look": "hearth", "mode": "dark", "glassMaterial": "on"}\n' > "$GLJ"
for sc in 1 1.5; do
  swaymsg output HEADLESS-1 resolution 1920x1080 scale $sc >/dev/null 2>&1; sleep 0.6
  tag=100; [ "$sc" = 1.5 ] && tag=150
  fg_page "$tag-01-make"
  fg_page "$tag-02-characters" --page characters
  fg_page "$tag-03-clothing" --page clothing
  fg_page "$tag-04-weapons" --page weapons
  fg_page "$tag-05-monsters" --page monsters
  fg_page "$tag-06-models" --page models
  fg_page "$tag-07-rig" --page rig --open backrooms-crawler
  fg_page "$tag-08-animate" --page animate --open backrooms-crawler
  fg_page "$tag-09-settings" --page settings
done
# Monsters made by AI (the owner, Dec 21, 2026: "Yes do it for the monsters"): a stand-in Nvidia PC (CI has no graphics
# card) with Roll's six in its queue, the second one's textures being painted; then one that couldn't be made, with
# Try again and Quick sketch (red flag 20). The newest monster in the folder is an AI one: its real textures shown.
for sc in 1 1.5; do
  swaymsg output HEADLESS-1 resolution 1920x1080 scale $sc >/dev/null 2>&1; sleep 0.6
  tag=100; [ "$sc" = 1.5 ] && tag=150
  for mode in making failed; do
    python3 "$FDIR/forge-gen-fixture.py" busy 8196 "$mode" >/tmp/forge-busy.log 2>&1 &
    fb=$!
    sleep 1
    n=24; [ "$mode" = failed ] && n=25
    SHOT_WAIT=7 run "forge-glass-$tag-$n-monsters-$mode" hearth-forge 0 env $GENV2 HEARTH_RENDERER=gpu HEARTH_FORGE_LOCAL=http://127.0.0.1:8196 "$FA" --page monsters
    kill $fb 2>/dev/null; wait $fb 2>/dev/null
  done
done
swaymsg output HEADLESS-1 resolution 1920x1080 scale 1 >/dev/null 2>&1; sleep 0.6
fg_page "100-10-made" --page made
fg_page "100-11-waiting" --page waiting
fg_page "100-12-rigged" --page rigged --open backrooms-crawler
SHOT_WAIT=6 run forge-glass-100-13-focus hearth-forge 0 env $GENV2 HEARTH_FORGE_FOCUS=9 "$FA"
fg_cpu "100-14-make"
fg_cpu "100-14-characters" --page characters
grep -h "hearth-ui: renderer\|hearth-forge:" /tmp/forge-glass-100-01-make.log 2>/dev/null | head -3 | while read -r l; do echo "::notice title=forge glass gpu::$l"; done
printf '{"look": "hearth", "mode": "dark", "glassMaterial": "off"}\n' > "$GLJ"
fg_page "100-15-glass-off"
printf '{"look": "hearth", "mode": "dark", "glassMaterial": "on", "reduceSeeThrough": true}\n' > "$GLJ"
fg_page "100-16-reduce-see-through"
printf '{"look": "hearth", "mode": "light", "glassMaterial": "on"}\n' > "$GLJ"
fg_page "100-17-light"
printf '{"look": "hearth", "mode": "dark", "glassMaterial": "on"}\n' > "$GLJ"
swaymsg output HEADLESS-1 resolution 1280x800 scale 2 >/dev/null 2>&1; sleep 0.6
fg_page "200-18-handheld"
fg_page "200-19-handheld-models" --page models
swaymsg output HEADLESS-1 resolution 1920x1080 scale 1 >/dev/null 2>&1; sleep 0.6
# Found by itself over the Hearth network (docs/TAILSCALE-MOVE.md): nothing on this PC (HEARTH_FORGE_LOCAL is a closed
# port), one of your devices, chris-hearth.hearth, answers (its address here is this runner's own service)
mkdir -p "$FFX/net"
printf '%s' '{"on": true, "running": true, "address": "10.77.41.12", "host": "chris-hearth-laptop.hearth", "peers": [{"id": "pc1", "name": "chris-hearth", "host": "chris-hearth.hearth", "address": "127.0.0.1", "connected": true, "relay": false}]}' > "$FFX/net/net.json"
NETFX="HEARTH_FORGE_LOCAL=http://127.0.0.1:9 HEARTH_NET_FIXTURE=$FFX/net"
SHOT_WAIT=7 run forge-21-found-on-hearth-network hearth-forge 0 env $FENV $NETFX "$FA"
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
SHOT_WAIT=7 run forge-21-found-on-hearth-network-150 hearth-forge 0 env $FENV $NETFX "$FA"
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.5
kill $fs $fg 2>/dev/null; wait $fs $fg 2>/dev/null
# none of your PCs answers: a plain message and Try again
SHOT_WAIT=8 run forge-22-none-answers hearth-forge 0 env $FENV $NETFX "$FA"
swaymsg output HEADLESS-1 scale 1.5 >/dev/null 2>&1; sleep 0.5
SHOT_WAIT=8 run forge-22-none-answers-150 hearth-forge 0 env $FENV $NETFX "$FA"
swaymsg output HEADLESS-1 scale 1 >/dev/null 2>&1; sleep 0.5
# the Nvidia PC not reachable: what to do about it
SHOT_WAIT=4 run forge-7-no-service hearth-forge 0 env $FENV "$FA"
kill $ft 2>/dev/null; wait $ft 2>/dev/null
[ -e "$FFX/config/nimbus/forge.json" ] && echo "::error title=forge settings::opening Hearth Forge wrote forge.json by itself: $(cat "$FFX/config/nimbus/forge.json")"
[ -s "$FFX/data/hearth/forge/hearth-forge.py" ] || echo "::error title=forge helper::the app didn't write its helper next to it"
swaymsg output HEADLESS-1 mode 1280x800 >/dev/null 2>&1 || swaymsg output HEADLESS-1 resolution 1280x800 >/dev/null 2>&1 || true
# at rest with nothing being made (no service: nothing asks again), measured on the usual screen
run forge-0-at-rest hearth-forge 20 env $FENV "$FA"
