"""Desktop Mode's test (desktop-test.yml) failed from Dec 11 to Dec 17 on two things, fixed at the cause; these keep
them fixed (red flag 23):

1. "Typing loses the keyboard when something pops up over the controller app": labwc's shortcuts call
   hearth-mantel-ipc, which wasn't on the test's PATH, so Super+A did nothing and the toggle meant to close its Quick
   Access opened it instead. Quick Access (a layer with the keyboard) then stayed open for the rest of the run.
2. "The desktop shell reports problems while it runs": the shell's log had warnings at every start or page change:
   an import of fhcouch/ (only made on Fedora images) from FhpDeskBar.qml, FireholdCards.qml looked for though no
   image has it, hearth-labwc-im's known "not here" exit logged as a warning, Settings pages making their right-click
   catcher from a Qt.callLater after the page was gone ("Cannot create a component in an invalid context"), and
   SetHearthNet reading exit-status's "use" before Hearth Link had answered.
"""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
WF = ROOT / '.github/workflows/desktop-test.yml'


class ShellLogClean(unittest.TestCase):
    def test_every_relative_import_is_in_the_shell(self):
        # Quickshell scans every .qml in its folder at start and warns about an import it can't find
        for f in sorted(SHELL.glob('*.qml')):
            for imp in re.findall(r'^import\s+"([^"]+)"', f.read_text(), re.M):
                self.assertTrue((SHELL / imp).exists(), '%s imports "%s", which isn\'t in the shell folder' % (f.name, imp))

    def test_firehold_cards_looked_for_only_when_wanted(self):
        t = (SHELL / 'Firehold.qml').read_text()
        self.assertNotIn('source: "FireholdCards.qml"', t)
        self.assertIn('Qt.createComponent("FireholdCards.qml")', t)

    def test_desk_bar_lives_with_its_fhcouch_copy(self):
        self.assertFalse((SHELL / 'FhpDeskBar.qml').exists())
        self.assertTrue((ROOT / 'hosts/linux/desktop/labwc-fedora/FhpDeskBar.qml').exists())
        self.assertIn('FhpDeskBar.qml', (ROOT / 'hosts/linux/desktop/labwc-fedora/install-couch.sh').read_text())

    def test_input_method_not_here_is_not_a_warning(self):
        t = (SHELL / 'Keyboard.qml').read_text()
        line = next(l for l in t.splitlines() if 'onExited' in l and 'hearth-labwc-im' in l)
        self.assertIn('code === 2) console.info', line)

    def test_settings_pages_make_nothing_after_they_are_gone(self):
        t = (SHELL / 'AppBlocksFlow.qml').read_text()
        self.assertNotRegex(t, r'Qt\.callLater\([^;]*createObject', 'the right-click catcher is declared, not made later')
        self.assertNotIn('createObject(', t)

    def test_hearth_net_reads_use_safely(self):
        t = (SHELL / 'SetHearthNet.qml').read_text()
        self.assertNotIn('ex.use.', t)
        self.assertIn('readonly property var exUse: exKnown && ex.use ? ex.use : ({})', t)

    def test_only_qts_text_input_chatter_is_quiet(self):
        head = (SHELL / 'shell.qml').read_text().split('\n')[:4]
        self.assertIn('//@ pragma Env QT_LOGGING_RULES=qt.qpa.wayland.textinput.warning=false', head)


class DesktopTestRun(unittest.TestCase):
    def setUp(self):
        self.wf = WF.read_text()

    def test_shortcuts_reach_mantel(self):
        self.assertIn('ln -sf "$PWD/os/system_files/usr/bin/hearth-mantel-ipc" /tmp/fakebin/hearth-mantel-ipc', self.wf)
        self.assertTrue((ROOT / 'os/system_files/usr/bin/hearth-mantel-ipc').exists())

    def test_super_a_closes_only_what_it_opened(self):
        self.assertNotIn('super-a-quick.png" || true; n=$((n+1)); ipc quick toggle', self.wf)
        self.assertIn("Super+A didn't open Quick Access", self.wf)
        self.assertIn("Super+I didn't open Settings", self.wf)

    def test_typing_check_starts_with_nothing_open(self):
        self.assertIn('grep -q \'"menuOpen":false\' shots/pad-state-0.json', self.wf)

    def test_game_mode_choice_on_its_page(self):
        # the chooser is on Hearth › Game Mode since Dec 9 (oneGm: category "gamemode"); the test opened Gaming
        self.assertIn('gm() { ipc settings close; ipc settings page game-mode;', self.wf)
        self.assertIn('readonly property bool oneGm: category === "gamemode"', (SHELL / 'SetCategory.qml').read_text())

    def test_shell_report_lists_each_problem_once(self):
        self.assertIn("awk '!($0 in n)", self.wf)


if __name__ == '__main__':
    unittest.main()
