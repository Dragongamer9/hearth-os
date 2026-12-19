"""Hearth › Hearth Helper in both Settings apps (docs/mockups/hearth-helper board 1; red flags 15, 17, 18, 24)."""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
QML = (ROOT / 'hosts/linux/desktop/shell/SetHearthHelper.qml').read_text()
RUST = (ROOT / 'hosts/hearth-ui/apps/settings/src/cats/helper.rs').read_text()
PAGES = (ROOT / 'hosts/linux/desktop/shell/settings-pages.js').read_text()
LIST = (ROOT / 'hosts/hearth-ui/apps/settings/src/pages_list.rs').read_text()


class OwnSection(unittest.TestCase):
    def test_its_own_section_under_hearth_in_both(self):
        self.assertIn('{ id: "helper", icon: "help", label: "Hearth Helper", landing: "hearth-helper", group: "hearth" }', PAGES)
        self.assertIn('id: "hearth-helper", file: "SetHearthHelper.qml", cat: "helper"', PAGES)
        self.assertIn('("helper", "Hearth Helper", "hearth-helper")', LIST)
        self.assertRegex(LIST, r'HEARTH_CATS: &\[&str\] = &\[[^\]]*"helper"')

    def test_a_store_app_never_assumed_to_be_there(self):
        # red flag 15: people Get it; without it the page says so and opens the Store at it
        for text in (QML, RUST):
            self.assertIn("Hearth Helper isn't on this PC", text)
            self.assertIn('"hearth-store-app", "--app", "part-hearth-helper"', text)
            # the Store's copy is found first (red flag 13)
            self.assertIn('hearth-part path hearth-helper', text)

    def test_every_row_is_what_the_helper_says_now(self):
        # red flag 18: asked through the helper's own command; what it didn't say is never shown as off or empty
        for cmd in ('allow', 'admin-without-asking', 'setup-claude', 'changes'):
            self.assertIn(cmd, QML)
            self.assertIn('"%s"' % cmd, RUST)
        self.assertIn("The helper didn't say", QML)
        self.assertIn("The helper didn't say", RUST)
        self.assertIn("The list couldn't be read. Nothing in it was changed", QML)
        self.assertIn("The list couldn't be read. Nothing in it was changed", RUST)

    def test_the_two_apps_say_the_same_words(self):
        for words in ('Let the helper change this PC', 'Before it changes anything', "In the AI's chat", 'On this PC',
                      'How much of this PC it may use', 'Admin changes without the password', 'What the helper changed',
                      "Anything else running as you on this PC can do the same",
                      "Nothing pops up on this PC"):
            self.assertIn(words, QML, words)
            self.assertIn(words, RUST, words)

    def test_ais_that_cant_work_yet_are_shown_disabled_with_why(self):
        # red flag 17: never a dead control
        for name in ('Ithil, on a PC of yours', 'Another AI'):
            self.assertIn(name, QML)
            self.assertIn(name, RUST)
        self.assertEqual(len(re.findall(r'Not yet: ', QML)), 2)
        self.assertIn('setup-chatgpt', QML); self.assertIn('setup-grok', QML)   # they connect now (Dec 9, 2026)
        self.assertEqual(len(re.findall(r'Not yet: ', RUST)), 2)
        self.assertIn('setup-chatgpt', RUST); self.assertIn('setup-grok', RUST)
        self.assertIn('enabled: false', QML)
        self.assertIn('None::<Msg>', RUST)

    def test_chatgpt_and_grok_get_the_same_as_claude(self):
        # the owner, Dec 18, 2026: "ANYthing that you can do with the helper GPT can do it as well". Asking first
        # happens in whichever AI's chat, never "the Claude app" only, and an entry that works but names the wrong AI
        # (or lets the app give up on a tool too soon) is said plainly with a way to put it right (red flags 17, 18, 20)
        for text in (QML, RUST):
            self.assertNotIn('In the Claude app', text)
            self.assertNotIn('yes in the Claude app', text)
            self.assertIn('in Claude, ChatGPT or Grok', text)
            self.assertIn('every one of the helper', text)
            self.assertIn('.fix', text) if text is QML else self.assertIn('"fix"', text)
        self.assertIn('Put it right', RUST)
        self.assertIn('"Put " + aiRow.app.app + " right"', QML)
        self.assertIn('page.run(aiRow.fix !== "" ? [aiRow.modelData.cmd]', QML)

    def test_ask_is_saved_through_the_settings_helpers(self):
        # red flag 9: merged, atomic, a .bak; a file that can't be read is repaired, never saved over
        self.assertIn('SettingsWriter { id: writer; path: page.file; history: true }', QML)
        self.assertIn('writer.merge({ ask: x })', QML)
        self.assertIn('catch (e) { writer.repair(); }', QML)
        self.assertIn('sh.json_cmd(&file(), json!({ "ask": if pc { "pc" } else { "chat" } }))', RUST)


if __name__ == '__main__':
    unittest.main()
