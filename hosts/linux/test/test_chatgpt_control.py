"""Hearth › AI › ChatGPT, "Let ChatGPT control this PC", in both Settings apps (the owner, Dec 20, 2026: "get Hearth OS
setup to were GPT can Control and do everything you can do as well"; red flags 9, 15, 17, 18, 24)."""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
QML = (ROOT / 'hosts/linux/desktop/shell/SetChatGPT.qml').read_text(encoding='utf-8')
RUST = (ROOT / 'hosts/hearth-ui/apps/settings/src/cats/apps/chatgpt.rs').read_text(encoding='utf-8')
APPS = (ROOT / 'hosts/hearth-ui/apps/settings/src/cats/apps.rs').read_text(encoding='utf-8')
PAGES = (ROOT / 'hosts/linux/desktop/shell/settings-pages.js').read_text(encoding='utf-8')
LIST = (ROOT / 'hosts/hearth-ui/apps/settings/src/pages_list.rs').read_text(encoding='utf-8')
HELPER = ROOT / 'hosts/hearth-ui/apps/helper/src'
CTL = (HELPER / 'chatgpt_control.rs').read_text(encoding='utf-8')
MAIN = (HELPER / 'main.rs').read_text(encoding='utf-8')
DOC = (ROOT / 'docs/HELPER.md').read_text(encoding='utf-8')


class Page(unittest.TestCase):
    def test_its_own_page_in_hearths_ai_section_in_both_apps(self):
        self.assertIn('id: "chatgpt", file: "SetChatGPT.qml", cat: "ai"', PAGES)
        self.assertIn('Page { id: "chatgpt", cat: "ai"', LIST)
        self.assertIn('("chatgpt", chatgpt, Chatgpt, chatgpt)', APPS)
        self.assertRegex(LIST, r'HEARTH_CATS: &\[&str\] = &\[[^\]]*"ai"')

    def test_both_apps_ask_the_helper_and_say_the_same_words(self):
        for text in (QML, RUST):
            self.assertIn('hearth-part path hearth-helper', text)      # the Store's copy first (red flag 13)
            self.assertIn('"hearth-store-app", "--app", "part-hearth-helper"', text)   # a Store app (red flag 15)
            for cmd in ('status', 'test'):
                self.assertRegex(text, r'chatgpt-control\W+%s' % cmd)
        for words in ('Let ChatGPT control this PC', 'What ChatGPT gets', "Hearth Helper's tools", 'Changing this PC',
                      'Admin commands', "Internet for Codex's own commands", "Claude's other connectors", 'Test it',
                      'Remove it from ChatGPT', 'Check again', 'Get ChatGPT first', "older than this page",
                      "Hearth Helper isn't on this PC", 'signing in is yours to do', 'Add it in ChatGPT',
                      'Takes out only what Hearth added'):
            self.assertIn(words, QML, words)
            self.assertIn(words, RUST, words)

    def test_no_dead_controls(self):
        # red flag 17: Test and Remove only work while it's on, and say why otherwise
        self.assertIn('Turn the switch on first', QML)
        self.assertIn('Turn the switch on first', RUST)
        self.assertIn('enabled: page.on && !page.busy', QML)
        self.assertIn('(on && idle).then_some(M::Test)', RUST)


class Helper(unittest.TestCase):
    def test_the_helper_has_the_command_the_pages_call(self):
        for w in ('"chatgpt-control"', 'chatgpt_control::on()', 'chatgpt_control::off()', 'chatgpt_control::test()',
                  'chatgpt_control::status()'):
            self.assertIn(w, MAIN)

    def test_it_never_gives_codex_more_than_claude_code_has(self):
        # Codex keeps its sandbox (admin work still goes through admin_command, which asks), and keys are never copied
        self.assertNotIn('sandbox_mode', re.sub(r'//.*', '', CTL).replace('danger-full-access"))', ''))
        self.assertIn('"danger-full-access"', CTL)   # only in the test that it's never written
        self.assertIn('network_access = true', CTL)
        self.assertIn('fn secret_name', CTL)
        for k in ('TOKEN', 'KEY', 'SECRET', 'PASSWORD', 'AUTH'):
            self.assertIn('"%s"' % k, CTL)

    def test_settings_are_only_merged_and_turn_off_takes_back_only_hearths_part(self):
        # red flag 9: the helper-chatgpt.json record, atomic saves through settings_file, the meaning checked
        self.assertIn('helper-chatgpt.json', CTL)
        self.assertIn('sf::update_text', CTL)
        self.assertIn('saving would have changed more of ChatGPT\'s settings than Hearth\'s part', CTL)
        self.assertIn('fn turning_it_on_and_off_gives_chatgpt_what_claude_has_and_takes_back_only_hearths_part', CTL)

    def test_documented_in_plain_words(self):
        self.assertIn('Let ChatGPT control this PC', DOC)
        self.assertIn('chatgpt-control', DOC)


if __name__ == '__main__':
    unittest.main()
