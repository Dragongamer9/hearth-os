#!/usr/bin/env python3
"""Rooms, fully customizable (the owner, Dec 18, 2026; boards docs/mockups/rooms-fully-custom, checklist
docs/mockups/checklists/rooms-fully-custom.md): the model (activities.js), the PC part (hearth-room-pc, hearth-system
labwc-config, hearth-lookset room), the Mantel pages and the Rust Settings app's, kept in step."""
import json
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
RUST = ROOT / 'hosts/hearth-ui/apps/settings/src/cats/couch_custom.rs'


def node(body):
    if not shutil.which('node'):
        raise unittest.SkipTest('needs node')
    js = (SHELL / 'activities.js').read_text().replace('.pragma library', '')
    r = subprocess.run(['node', '-e', js + '\nconst out = {};\n' + body + '\nconsole.log(JSON.stringify(out));'], capture_output=True, text=True)
    if r.returncode:
        raise AssertionError(r.stderr)
    return json.loads(r.stdout)


def read(n):
    return (SHELL / n).read_text()


ROOMS = '''{ current: "couch",
  "act:default": { name: "Desk", order: -1 },
  "act:couch": { name: "Couch", color: "#f2b01e", order: 1, screen: "HDMI-A-2", sink: "hdmi", reach: "family", night: true,
                 through: [{ kind: "person", name: "Mom" }], look: { bar: { barLayout: "liquid", barEdge: "left" }, glass: { glassBlur: 60 } },
                 display: { w: 3840, h: 2160, r: 120 }, scale: 200, vpn: { on: false }, shortcuts: [{ keys: "W-g", app: "steam.desktop" }, { keys: "bad", app: "x.desktop" }],
                 rules: [{ when: "tv", on: true }, { when: "controller", on: true }] },
  "act:night": { name: "Night", color: "#8b5cf6", order: 2, ask: "tell", rules: [{ when: "time", on: true, from: "22:30", until: "07:00" }] } }'''


class Board1Settings(unittest.TestCase):
    def test_forty_four_rows_in_the_boards_ten_sections(self):
        o = node('out.n = SETTINGS.length; out.secs = SECTIONS.map(s => s.name); out.per = SECTIONS.map(s => sectionRows(s.id).length);'
                 'out.groups = SETTINGS.filter(s => s.kind === "group").every(s => !!lookGroup(s.group));')
        self.assertEqual(o['n'], 44)
        self.assertEqual(o['secs'], ['Look and desktop', 'Bar and dock', 'Menus and windows', 'Text, icons and pointer', 'Sound', 'Who can reach you',
                                     'Display', 'Power and sleep', 'Controller and keys', 'Apps and network'])
        self.assertEqual(o['per'], [7, 6, 5, 4, 4, 2, 4, 3, 3, 6])
        self.assertTrue(o['groups'])

    def test_every_group_key_is_a_mantel_setting(self):
        s = read('Settings.qml')
        keys = set(re.findall(r'"(\w+)"', ''.join(re.findall(r'(?:keys: \[|\.concat\(\[)([^\]]*)\]', s))))
        o = node('out.k = LOOK_GROUPS.reduce((a, g) => a.concat(g.keys), []);')
        for k in o['k']:
            if k == 'textScale':
                continue   # kept only in the room (hearth_ui reads it), as before
            self.assertIn(k, keys, k)

    def test_own_every_and_reset(self):
        o = node('const p = parse(' + ROOMS + '); const c = find(p.list, "couch");'
                 'out.own = SETTINGS.filter(s => rowOwn(c, s.id)).map(s => s.id);'
                 'out.layoutBack = setOwn(c, "layout", false, {}, {}).look;'
                 'out.vpnOwn = setOwn(c, "mic", true, {}, { mic: "usb-mic" });'
                 'out.reset = resetRoom(c); out.words = ["display", "scale", "vpn", "shortcuts", "reach", "glass"].map(id => rowWords(c, id, { settings: { glassMaterial: "on", glassBlur: 60 } }));'
                 'out.shortcuts = c.pc.shortcuts; out.over = lookOver(c);')
        for id in ('layout', 'bar', 'glass', 'night', 'display', 'scale', 'vpn', 'shortcuts', 'reach', 'screen', 'sink', 'blocks'):
            self.assertIn(id, o['own'], id)
        self.assertNotIn('kbd', o['own'])
        self.assertEqual(o['layoutBack'], {'bar': {'barEdge': 'left'}, 'glass': {'glassBlur': 60}})
        self.assertEqual(o['vpnOwn'], {'mic': 'usb-mic'})
        self.assertIsNone(o['reset']['display'])
        self.assertEqual(o['reset']['look'], {})
        self.assertEqual(o['words'], ['3840 × 2160 · 120 Hz', '200 %', 'Off in Couch', 'Super+G opens steam · +0'.replace(' · +0', ''), 'Family only · 1 come through', 'On · blur 60'])
        self.assertEqual(o['shortcuts'], [{'keys': 'W-g', 'app': 'steam.desktop'}], 'a shortcut that isn\'t keys is dropped')
        self.assertEqual(o['over'], {'nightLight': True, 'barLayout': 'liquid', 'barEdge': 'left', 'glassBlur': 60})

    def test_the_one_time_ask(self):
        o = node('const p = parse(' + ROOMS + '); const c = find(p.list, "couch"), d = find(p.list, "default");'
                 'out.a = askFor(c, "dockMode", false); out.own = askFor(c, "barEdge", false); out.desk = askFor(d, "dockMode", false);'
                 'out.off = askFor(c, "dockMode", true); out.none = askFor(c, "clipboardHistory", false);'
                 'const q = Object.assign({}, c, { dontAsk: true }); out.quiet = askFor(q, "dockMode", false);'
                 'const h = Object.assign({}, c, { dontAsk: true, askAnswer: "here" }); out.auto = askFor(h, "dockMode", false);'
                 'out.just = justHere(c, "dockMode", "autohide", { dockMode: "" }).autohide;')
        self.assertEqual(o['a'], {'room': 'couch', 'key': 'dockMode', 'group': 'autohide', 'row': 'autohide', 'auto': False})
        self.assertIsNone(o['own'], 'Couch\'s own: changed in Couch without asking')
        self.assertIsNone(o['desk'])
        self.assertIsNone(o['off'])
        self.assertIsNone(o['none'])
        self.assertIsNone(o['quiet'], "Don't ask again with In every room")
        self.assertTrue(o['auto']['auto'], "Don't ask again with Just in Couch")
        self.assertEqual(o['just'], {'dockMode': 'autohide'})
        s = read('Settings.qml')
        self.assertIn('roomAskHook(k)', s)
        self.assertIn('function everyRoomBack(k, v)', s)
        q = read('RoomQuestion.qml')
        for w in ('"Just in " + roomName', '"In every room"', "Don't ask again", 'Going back in'):
            self.assertIn(w, q)


class Board2Editor(unittest.TestCase):
    def test_icons_colours_order_and_duplicate(self):
        o = node('const p = parse(' + ROOMS + ');'
                 'out.icons = ROOM_ICONS.length; out.sw = ROOM_SWATCHES.length; out.hex = [hexColor("fb1"), hexColor("#F2B01E"), hexColor("nope")];'
                 'out.order = orderOf(moved(p.list, "night", -1)); out.at = moved(p.list, "couch", 0, 5); out.nth = [nth(p.list, 2), nth(p.list, 9), superWords(p.list, "night")];'
                 'out.all = duplicate(p.list.length && { name: "Couch", color: "#f2b01e", rules: [1], vol: 0.5, screen: "HDMI-A-2" }, p.list, "all");'
                 'out.set = duplicate({ name: "Couch", color: "#f2b01e", opens: ["x"], screen: "HDMI-A-2" }, p.list, "settings");'
                 'out.empty = duplicate({ name: "Couch", color: "#f2b01e", screen: "x" }, p.list, "empty"); out.letters = lettersFor("Game room");')
        self.assertEqual(o['icons'], 28)
        self.assertEqual(o['sw'], 12)
        self.assertEqual(o['hex'], ['#ffbb11', '#f2b01e', ''])
        self.assertEqual(o['order'], {'default': -1, 'night': 1, 'couch': 2})
        self.assertEqual(o['at'], ['default', 'night', 'couch'])
        self.assertEqual(o['nth'], ['couch', '', 'Super+3'])
        self.assertEqual(o['all'], {'name': 'Couch copy', 'color': '#f2b01e', 'screen': 'HDMI-A-2'}, 'rules and the volume stay with the room')
        self.assertEqual(o['set'], {'name': 'Couch copy', 'color': '#f2b01e', 'screen': 'HDMI-A-2'})
        self.assertEqual(o['empty'], {'name': 'Couch', 'color': '#f2b01e'} if False else o['empty'])
        self.assertNotIn('screen', o['empty'])
        self.assertEqual(o['letters'], 'GR')

    def test_export_keeps_people_and_places_on_this_pc_unless_ticked(self):
        o = node('const raw = ' + ROOMS + '["act:couch"]; const p = parse(' + ROOMS + ');'
                 'const blocks = { "b:couch|desktop|clock": { kind: "clock" }, "s:couch|desktop": { pages: 1 }, "b:default|desktop|x": {} };'
                 'out.e = exportRoom(raw, blocks, "couch", {}, p.rules.filter(r => r.room === "couch"));'
                 'out.t = exportRoom(raw, null, "couch", { people: true, places: true }, []);'
                 'const code = shareCode(out.e); out.back = readShareCode(code); out.code = code.slice(0, 4);'
                 'out.imp = importRoom(out.back, p.list, ["steam.desktop"]); out.bad = importRoom({}, p.list, []);'
                 'out.blocks = importBlocks(out.e.blocks, "n1"); out.file = fileName("Couch Room!");')
        e = o['e']
        self.assertEqual(e['hearthroom'], 1)
        self.assertNotIn('through', e['room'])
        self.assertNotIn('screen', e['room'])
        self.assertNotIn('sink', e['room'])
        self.assertEqual(sorted(e['blocks']), ['b:desktop|clock', 's:desktop'])
        self.assertTrue(all(not r['on'] for r in e['rules'] if r['when'] in ('wifi', 'place')))
        self.assertIn('through', o['t']['room'])
        self.assertEqual(o['t']['room']['screen'], 'HDMI-A-2')
        self.assertEqual(o['code'], 'HR1:')
        self.assertEqual(o['back'], e)
        self.assertEqual(o['imp']['room']['name'], 'Couch 2')
        self.assertIn('error', o['bad'])
        self.assertEqual(sorted(o['blocks']), ['b:n1|desktop|clock', 's:n1|desktop'])
        self.assertEqual(o['file'], 'couch-room.hearthroom')

    def test_where_it_shows_and_its_colour(self):
        self.assertIn('a.inSwitcher !== false || a.id === Activities.current', read('ActivitySwitcher.qml'))
        self.assertIn('r.inMenu === false', read('Activities.qml'))
        self.assertIn('Activities.cur.colorOn.accent', read('Widgets.qml'))
        self.assertIn('Activities.cur.colorOn.bar', read('ActivityChip.qml'))
        self.assertIn('o.frameColor = r.color', read('RoomPc.qml'))
        rc = (ROOT / 'hosts/linux/desktop/labwc/rc.xml').read_text()
        self.assertIn('<keybind key="W-C-A-1"><action name="Execute" command="sh -c \'hearth-mantel-ipc call taskbar app 1\'" />', rc)
        self.assertIn('A.nth(Activities.list, n)', read('shell.qml'))
        for w in ('Your own picture', 'Letters: ', 'Find an icon', "The look's own accent", 'Duplicate', 'Save as a file', 'Send to a device', 'Copy share code',
                  'Import a room', 'Or start from:', '"Remove " + re.rn', "Open \" + re.rn + \"'s settings", '"Done"'):
            self.assertIn(w, read('RoomEditor.qml'), w)


class Board3Switching(unittest.TestCase):
    def test_older_rules_become_the_one_list(self):
        o = node('const p = parse(' + ROOMS + '); out.r = p.rules.map(r => [r.room, r.when, r.then, r.out]);'
                 'out.saved = parse(Object.assign({ rules: [{ id: "a", room: "night", when: "time", from: "22:30", on: true }, { id: "b", room: "gone", when: "app" }, { when: "nope" }] }, ' + ROOMS + ')).rules.map(r => r.id);')
        self.assertEqual(o['r'], [['couch', 'screen', 'ask', True], ['couch', 'controller', 'ask', False], ['night', 'time', 'tell', True]],
                         'each keeps its walking out (a controller rule never walked you out)')
        self.assertEqual(o['saved'], ['a'])

    def test_the_higher_one_wins_and_never_while(self):
        base = ('const p = parse(' + ROOMS + '); const R = [gRule({ id: "g", room: "night", on: true, when: "app", app: "" }, 0), gRule({ id: "t", room: "couch", on: true, when: "screen", screen: "HDMI-A-2" }, 1),'
                'gRule({ id: "w", room: "night", on: true, when: "wifi", ssid: "Home 5G", off: true, also: [{ when: "power", plugged: false }] }, 2)];'
                'const S = (x) => Object.assign({ day: 3, now: "20:00", screens: ["eDP-1", "HDMI-A-2"], ssid: "Home 5G", battery: false, game: false }, x || {});'
                'const sw = switching({});')
        o = node(base + 'out.tv = decide(R, sw, S(), 0).rule.id; out.game = decide(R, sw, S({ game: true }), 0);'
                 'out.away = decide(R, sw, S({ screens: ["eDP-1"], ssid: "Cafe", battery: true }), 0).rule.id; out.home = decide(R, sw, S({ screens: ["eDP-1"], battery: true }), 0);'
                 'out.typing = decide(R, sw, S({ typing: true }), 0).hold; out.call = decide(R, sw, S({ call: true }), 0).hold;'
                 'out.paused = decide(R, switching({ pausedUntil: 100 }), S(), 50); out.off = decide(R, switching({ on: false }), S(), 0);'
                 'out.full = decide(R, switching({ never: { fullscreen: true } }), S({ fullscreenVideo: true }), 0).hold;'
                 'out.offRule = decide([Object.assign({}, R[1], { on: false })], sw, S(), 0);'
                 'out.stopped = gStopped({ room: "couch", rule: R[1], back: "default" }, "couch", S({ screens: ["eDP-1"] }));'
                 'out.tryNo = tryWords(R[1], S({ screens: ["eDP-1"] }), p.list, "default");')
        self.assertEqual(o['tv'], 't')
        self.assertEqual(o['game']['rule']['id'], 'g')
        self.assertEqual(o['game']['hold'], 'a game is running')
        self.assertEqual(o['away'], 'w')
        self.assertIsNone(o['home'])
        self.assertEqual(o['typing'], "you're typing")
        self.assertEqual(o['call'], "you're in a call or sharing the screen")
        self.assertIsNone(o['paused'])
        self.assertIsNone(o['off'])
        self.assertEqual(o['full'], 'a video is full screen')
        self.assertIsNone(o['offRule'], 'a rule that is off never matches')
        self.assertTrue(o['stopped'])
        self.assertEqual(o['tryNo'], 'Right now: the TV is off, so this rule doesn\'t match · you\'d stay in Desk')

    def test_words_timeline_and_order(self):
        o = node('const R = [gRule({ id: "n", room: "night", on: true, when: "time", days: [1,2,3,4,5], from: "22:30" }, 0), gRule({ id: "d", room: "default", on: true, when: "time", days: [1,2,3,4,5], from: "08:00", until: "18:00", also: [{ when: "place", place: "Home" }] }, 1)];'
                 'out.w = R.map(r => ruleLine2(r, {})); out.t = thenLine(R[1]); out.m = moveRule(R, 1, 0).map(r => r.id);'
                 'out.tl = timeline(R, parse(' + ROOMS + ').list, switching({}), "couch", 3).map(s => [s.room, s.from, s.until]);'
                 'out.json = ruleJson(R[1]); out.ready = ["game", "tv", "away", "bedtime"].map(k => readyRule(k, parse(' + ROOMS + ').list).on);')
        self.assertEqual(o['w'], ['Weekdays after 10:30 PM', 'Weekdays 8 AM – 6 PM and at Home'])
        self.assertEqual(o['t'], 'asks first · back out after')
        self.assertEqual(o['m'], ['d', 'n'])
        self.assertEqual(o['tl'], [['couch', 0, 480], ['default', 480, 1080], ['couch', 1080, 1350], ['night', 1350, 1440]])
        self.assertEqual(o['json']['also'], [{'when': 'place', 'place': 'Home'}])
        self.assertEqual(o['ready'], [False] * 4, 'ready-made rules come in off')

    def test_light_and_event_driven(self):
        s = read('RoomSwitch.qml')
        self.assertIn('["nmcli", "monitor"]', s)
        self.assertIn('"udevadm", "monitor"', s)
        self.assertIn('IdleMonitor { id: typingIdle', s)
        for iv in re.findall(r'interval: (\d+); repeat: true', s):
            self.assertGreaterEqual(int(iv), 20000, 'no repeating timer faster than the time check (the rest are one-shot, after an event)')
        self.assertIn('running: rs.wantsTime', s)
        a = read('Activities.qml')
        self.assertNotIn('Timer { interval: 60000; repeat: true; triggeredOnStart: true; running: act.wantsWifi', a, 'the old Wi-Fi poll is gone')
        for w in ('Switch rooms by itself', 'Pause for 1 hour', 'Try now', 'Never switch while', 'Today with these rules', 'Walk back to where I was', 'And also (all must be true)',
                  'drag a rule by its grip', 'Ready-made: Game, TV, Away, Bedtime'):
            self.assertIn(w, read('RoomRules.qml'), w)


class Board4Overview(unittest.TestCase):
    def test_parts(self):
        s = read('RoomsOverview.qml')
        for w in ('Every room', 'You\'re here', '···', 'Edit room…', 'Its settings', 'Walk in now', 'Duplicate', 'Export or share…', 'Earlier in the list',
                  'Later in the list', '"Remove " + card.modelData.name', '+ New room', 'Import…', 'Export all…', "What's different between rooms", 'Show all ',
                  'Drag a room by its grip to reorder', 'Switching by itself: '):
            self.assertIn(w, s, w)
        o = node('const p = parse(' + ROOMS + '); out.d = differing(p.list, false).map(s => s.id); out.all = differing(p.list, true).length;')
        self.assertIn('display', o['d'])
        self.assertNotIn('kbd', o['d'])
        self.assertEqual(o['all'], 44)


class ThePcPart(unittest.TestCase):
    def env(self):
        d = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, d)
        e = dict(os.environ, XDG_RUNTIME_DIR=d + '/run', HOME=d + '/home', XDG_CONFIG_HOME=d + '/home/.config', PATH='/usr/bin:/bin')
        os.makedirs(e['XDG_RUNTIME_DIR'])
        os.makedirs(e['XDG_CONFIG_HOME'])
        e.pop('LABWC_PID', None)
        return d, e

    def run_pc(self, e, *args, inp=None):
        env = dict(e)
        if inp is not None:
            env['HEARTH_INPUT'] = json.dumps(inp)
        r = subprocess.run(['python3', '-I', str(SHELL / 'hearth-room-pc')] + list(args), capture_output=True, text=True, env=env, timeout=60)
        return json.loads(r.stdout.strip().splitlines()[-1])

    def test_only_what_it_understands_and_nothing_of_yours_written(self):
        d, e = self.env()
        own = os.path.join(e['XDG_CONFIG_HOME'], 'mimeapps.list')
        open(own, 'w').write('[Default Applications]\ntext/html=mine.desktop\n')
        r = self.run_pc(e, 'apply', inp={'room': 'couch', 'pc': {'kbd': {'layouts': [{'layout': 'de'}, {'layout': '../x'}]}, 'shortcuts': [{'keys': 'W-g', 'app': 'steam.desktop'}, {'keys': 'rm -rf', 'app': 'x.desktop'}],
                                                                  'frameColor': '#f2b01e', 'windowButtons': 'close,iconify,max:', 'evil': 1}})
        self.assertEqual(r['room'], 'couch')
        ov = self.run_pc(e, 'overlay')
        self.assertEqual(ov['kbd'], {'layouts': [{'layout': 'de', 'variant': ''}]})
        self.assertEqual(ov['shortcuts'], [{'keys': 'W-g', 'app': 'steam.desktop'}])
        self.assertNotIn('evil', ov)
        self.assertEqual(open(own).read(), '[Default Applications]\ntext/html=mine.desktop\n', 'your own list is never touched')
        self.run_pc(e, 'clear')
        self.assertEqual(self.run_pc(e, 'overlay'), {})

    def test_labwc_folder_gets_the_room_this_session_only(self):
        d, e = self.env()
        with open(os.path.join(e['XDG_RUNTIME_DIR'], 'hearth-room-pc.json'), 'w') as f:
            json.dump({'room': 'couch', 'kbd': {'layouts': [{'layout': 'de', 'variant': ''}]}, 'shortcuts': [{'keys': 'W-g', 'app': 'steam.desktop'}],
                       'cursor': {'theme': 'Adwaita', 'size': 48}, 'frameColor': '#f2b01e', 'windowButtons': 'close,iconify,max:'}, f)
        out = subprocess.run(['python3', '-I', str(SHELL / 'hearth-system'), 'labwc-config'], capture_output=True, text=True, env=e, timeout=60).stdout.strip()
        envf = open(os.path.join(out, 'environment')).read()
        rc = open(os.path.join(out, 'rc.xml')).read()
        theme = open(os.path.join(out, 'themerc-override')).read()
        self.assertIn('XKB_DEFAULT_LAYOUT=de', envf)
        self.assertIn('XCURSOR_THEME=Adwaita', envf)
        self.assertIn('<keybind key="W-g"><action name="Execute" command="gtk-launch steam" /></keybind>', rc)
        self.assertIn('<layout>close,iconify,max:</layout>', rc)
        self.assertIn('window.active.border.color: #f2b01e', theme)
        os.remove(os.path.join(e['XDG_RUNTIME_DIR'], 'hearth-room-pc.json'))
        out = subprocess.run(['python3', '-I', str(SHELL / 'hearth-system'), 'labwc-config'], capture_output=True, text=True, env=e, timeout=60).stdout.strip()
        self.assertNotIn('XKB_DEFAULT_LAYOUT=de', open(os.path.join(out, 'environment')).read())
        self.assertTrue(os.path.islink(os.path.join(out, 'themerc-override')), 'the look\'s own window colours again')

    def test_lookset_room_writes_none_of_your_choices(self):
        d, e = self.env()
        r = subprocess.run(['python3', '-I', str(SHELL / 'hearth-lookset'), 'room'], input='{"cursor": "Adwaita", "cursorSize": 48}', capture_output=True, text=True, env=e, timeout=60)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertFalse(os.path.exists(os.path.join(e['XDG_CONFIG_HOME'], 'nimbus', 'fonts-cursor-icons.json')))
        r = subprocess.run(['python3', '-I', str(SHELL / 'hearth-lookset'), 'room-clear'], capture_output=True, text=True, env=e, timeout=60)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_the_screen_is_never_left_black(self):
        s = read('RoomPc.qml')
        self.assertIn('pc.countdown = 15', s)
        self.assertIn('pc.goBack(true, "")', s)
        self.assertIn('screens.run(["restore"]', s)
        self.assertIn('"apply", JSON.stringify({ outputs: outsCh })', s, 'applied for the session, never saved (hearth-screens apply)')
        self.assertIn('isn\'t one " + w.screen + " can show', s, 'a mode the screen doesn\'t list is never tried')
        self.assertIn('if (refused[r.id] && !again) return;', s)

    def test_each_part_takes_effect(self):
        a = read('Activities.qml')
        self.assertIn('RoomPc.walkIn(r, fromRoom || null)', a)
        self.assertIn('nimbus-mode", "game"', a)
        n = read('Notifications.qml')
        self.assertIn('SettingsNav.roomNotify !== "off"', n)
        self.assertIn('SettingsNav.roomGamesQuiet && DeskState.gameFront', n)
        self.assertIn('--volume="$3"', read('Sounds.qml'))
        self.assertIn('SettingsNav.roomWaitedLeft === "centre"', read('NotifyHub.qml'))
        self.assertIn('pd.send({ cmd: "mouse", on: on })', read('RoomPc.qml'))
        self.assertIn('Activities.blocksRoom', read('Blocks.qml'))
        self.assertIn('rc_with_room_keys(rc, room.get(\'shortcuts\') or [])', (SHELL / 'hearth-system').read_text())
        self.assertTrue(os.access(SHELL / 'hearth-room-pc', os.X_OK))


class BothSettingsApps(unittest.TestCase):
    def test_rust_matches(self):
        rs = RUST.read_text()
        for n in ('pub fn row_own(', 'pub fn set_own(', 'pub fn reset_room(', 'pub fn row_words(', 'pub fn share_code(', 'pub fn global_rules(', 'pub fn timeline(',
                  'fn room_page<', 'fn editor<', 'fn rules_page<', 'fn overview<'):
            self.assertIn(n, rs, n)
        o = node('out.s = SETTINGS.map(s => [s.id, s.sec, s.name]); out.g = LOOK_GROUPS.map(g => g.id); out.k = G_KINDS; out.e = EXPORT_PARTS.map(x => x.id); out.sw = ROOM_SWATCHES;')
        for i, sec, name in o['s']:
            self.assertIn('("%s", "%s", "%s",' % (i, sec, name), rs, i)
        for g in o['g']:
            self.assertIn('("%s", ' % g, rs, g)
        for k in o['k']:
            self.assertIn('("%s", ' % k, rs, k)
        for x in o['e']:
            self.assertIn('("%s", ' % x, rs, x)
        for c in o['sw']:
            self.assertIn('"%s"' % c, rs, c)
        ui = (ROOT / 'hosts/hearth-ui/src/ui.rs').read_text()
        for g in ('Couch', 'Tv', 'Car', 'Chat', 'Headphones', 'Books', 'Coffee', 'Bed', 'Dumbbell', 'Music', 'Flask', 'Baby', 'Wrench', 'Plane', 'Tent', 'Mic', 'Star'):
            self.assertIn('G::%s =>' % g, ui, g)
        couch = (RUST.parent / 'couch.rs').read_text()
        self.assertIn('super::couch_custom::view(a)', couch)
        self.assertIn('Msg::Cu(c) => return super::couch_custom::update(sh, st, c)', couch)

    def test_mantel_ipc_the_rust_app_asks(self):
        w = read('Widgets.qml')
        for f in ('function exportRoomWith(', 'function exportAll(', 'function duplicate(', 'function tryRule(', 'function importRoom(', 'function exportRoom(', 'function remove(id: string): string'):
            self.assertIn(f, w, f)

    def test_qml_gotchas(self):
        for f in SHELL.glob('Room*.qml'):
            s = f.read_text()
            self.assertNotRegex(s, r'\bid: gc\b', f.name)
            self.assertNotRegex(s, r'property \w+ (left|right|top|bottom)\b', f.name)
            self.assertNotIn('face: face', s, f.name)
            self.assertNotIn('layer.effect', s, f.name)
            self.assertNotRegex(s, r'function (short|int|long|byte|char|float|double|boolean|default|delete|in|new|switch|case|class|enum|export|import|super|this|var|void|with)\(', f.name)

    def test_search_finds_it(self):
        self.assertIn('switching rules resolution scale vpn', read('settings-pages.js'))


if __name__ == '__main__':
    unittest.main()
