"""Hearth's old Game Mode is hidden, and its settings live in Mantel's Settings or in apps of their own
(docs/SETTINGS-MOVE.md): the new pages are listed, every call they make is one Hearth's core answers for Settings
(hearth-core settings_cli.rs), every page they open in the Hearth app's window is one it opens (bridge.rs start_page and
ui/index.html openStartPage), and nothing people see offers the old Game Mode."""
import sys
sys.dont_write_bytecode = True
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts' / 'linux' / 'desktop' / 'shell'
CORE = ROOT / 'hosts' / 'hearth-core' / 'src'
NEW = {'remote': 'SetRemote.qml', 'games': 'SetGames.qml', 'storage': 'SetStorage.qml', 'steam': 'SetSteam.qml'}


def rust_list(text, name):
    """The names in a Rust `const NAME: &[...] = &[ ... ];` (the first string of each tuple, or each string)."""
    m = re.search(r'const %s:[^=]*=\s*&\[(.*?)\];' % name, text, re.S)
    assert m, name
    body = m.group(1)
    tuples = re.findall(r'\(\s*"([^"]+)"', body)
    return set(tuples) if tuples else set(re.findall(r'"([^"]+)"', body))


def qml_strings(text):
    """The string literals in QML outside // comments."""
    out = []
    for line in text.splitlines():
        code = re.sub(r'(^|\s)//.*$', '', line)
        out += re.findall(r'"((?:[^"\\]|\\.)*)"', code)
    return out


class Pages(unittest.TestCase):
    def test_settings_lists_the_moved_pages(self):
        s = (SHELL / 'settings-pages.js').read_text()   # Hearth Settings' page registry (the redesign)
        for page, f in NEW.items():
            self.assertRegex(s, r'\{ id: "%s", file: "%s", cat: "(system|gaming|gamemode|memory|remote|couch|time)", label: "[^"]+", icon: "[a-z-]+"' % (page, re.escape(f)))
            self.assertTrue((SHELL / f).exists(), f)

    def test_every_call_is_one_settings_may_make(self):
        allowed = rust_list((CORE / 'settings_cli.rs').read_text(), 'CALLS')
        used = set()
        for f in list(NEW.values()) + ['SetAbout.qml']:
            used |= set(re.findall(r'core\.call\("([\w.]+)"', (SHELL / f).read_text()))
        self.assertTrue(used)
        self.assertEqual(used - allowed, set())
        # Long jobs stay in the Hearth app: never asked of a one-shot call.
        self.assertFalse({'diskspace.move', 'diskspace.scan', 'game.install', 'game.uninstall'} & allowed)

    def test_every_page_opened_in_the_app_is_one_it_opens(self):
        pages = rust_list((CORE / 'bridge.rs').read_text(), 'PAGES')
        ui = (ROOT / 'ui' / 'index.html').read_text()
        opened = set()
        for f in SHELL.glob('*.qml'):
            t = f.read_text()
            # (SettingsNav.openPage opens one of Mantel's own Settings pages, not a page of the Hearth app)
            opened |= set(re.findall(r'(?<!SettingsNav\.)openPage\("(\w+)"', t))
            opened |= set(re.findall(r'"--windowed", "--page", "(\w+)"', t))
        self.assertTrue({'sources', 'diskspace', 'library', 'storage', 'system'} <= opened, opened)
        self.assertEqual(opened - pages, set())
        m = re.search(r'function openStartPage\(p\)\{(.*?)\n\}', ui, re.S)
        self.assertTrue(m)
        for p in opened - {'hhd', 'shop', 'settings'}:
            self.assertIn("'%s'" % p, m.group(1), p)

    def test_calls_go_through_hearths_core(self):
        hc = (SHELL / 'HearthCall.qml').read_text()
        self.assertIn('["nimbus", "--settings-call", j.method, j.args]', hc)
        main = (ROOT / 'hosts' / 'hearth-rs' / 'src' / 'main.rs').read_text()
        self.assertIn('if has("--settings-call") { std::process::exit(hearth_core::settings_cli::run(&args)); }', main)
        # Before the app-update handoff and the renderer pick: answered by this program, without a window.
        self.assertLess(main.index('--settings-call'), main.index('appchannel::handoff(&args)'))

    def test_store_sign_ins_and_apps(self):
        g = (SHELL / 'SetGames.qml').read_text()
        # Xbox signs in through hearth-signin; GOG, Epic and Battle.net in Hearth Games (1.7, docs/HEARTH-GAMES.md).
        self.assertIn('page.signIn("xbox"', g)
        for store in ('epic', 'gog', 'battlenet'):
            self.assertIn('["hearth-gamestore", "--store", "%s"]' % store, g)
        self.assertIn('"open", store]', g)
        for app in ('hearth-mods', 'hearth-saves', 'hearth-controller-lab', 'hearth-gamestore'):
            self.assertIn('["%s"]' % app, g)
        # Theater opens through its start (the Store's copy, else the built-in one: test_theater_store_part.py)
        self.assertIn('page.app(page.theaterStart, "Theater")', g)

    def test_going_back_a_version_is_in_updates(self):
        u = (SHELL / 'SetUpdates.qml').read_text()
        self.assertIn('page.start("rollback")', u)
        self.assertIn('"Go back to " + page.ver(', u)
        self.assertIn('rollbackQueued', u)


class Hidden(unittest.TestCase):
    def test_the_hearth_app_is_not_in_the_menus(self):
        b = (ROOT / 'os-bases' / 'peppermint' / 'build.sh').read_text()
        m = re.search(r'cat > /usr/share/applications/nimbus\.desktop <<DESKTOP\n(.*?)\nDESKTOP', b, re.S)
        self.assertTrue(m)
        self.assertIn('NoDisplay=true', m.group(1).splitlines())
        launcher = (SHELL / 'Launcher.qml').read_text()
        self.assertIn('Quickshell.env("HEARTH_LEGACY_GAME_MODE") === "1"', launcher)
        self.assertIn('(root.legacyGame || !/^nimbus(\\.desktop)?$/.test(a.id || ""))', launcher)

    def test_mantel_never_offers_the_old_game_mode(self):
        # Hearth Game Mode is back in 1.10 as a choice (docs/HEARTH-GAME-MODE.md): only the Game Mode choice and its
        # notices name it. Settings pages still never send you into the old Game Mode's own pages for a setting.
        choice = {'GameModeChoice.qml', 'SteamFallback.qml', 'SetGaming.qml', 'SetPower.qml', 'SetStartup.qml',
                  'SetCategory.qml'}   # Hearth › Game Mode: the one Game Mode page (Dec 9, 2026) has the chooser
        bad = re.compile(r"Hearth'?s? (own )?Game Mode|Game Mode's (Friends|Settings|Library)|Picked in Game Mode|in Game Mode \(Settings")
        old_pages = re.compile(r"Game Mode's (Friends|Settings|Library)|Picked in Game Mode|in Game Mode \(Settings")
        for f in sorted(SHELL.glob('*.qml')):
            for s in qml_strings(f.read_text()):
                self.assertIsNone((old_pages if f.name in choice else bad).search(s), '%s: "%s"' % (f.name, s))
        self.assertIn('sourceComponent: Component { GameModeChoice {} }', (SHELL / 'SetCategory.qml').read_text())
        self.assertNotIn('GameModeChoice', (SHELL / 'SetGaming.qml').read_text(), 'one Game Mode page: the chooser left Gaming')

    def test_the_docs_say_it_is_archived(self):
        d = (ROOT / 'tools' / 'build-docs.py').read_text()
        for gone in ("Hearth's Game Mode is still here", "Setting multi-seat up stays in Hearth's Game Mode"):
            self.assertNotIn(gone, d)
        doc = (ROOT / 'docs' / 'SETTINGS-MOVE.md').read_text()
        for page in ('Remote play', 'Games & stores', 'Storage', 'Steam Game Mode', 'Interim', 'Obsolete', 'HEARTH_LEGACY_GAME_MODE'):
            self.assertIn(page, doc)


if __name__ == '__main__':
    unittest.main()
