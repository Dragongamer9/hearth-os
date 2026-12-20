"""AGENTS.md is CLAUDE.md for ChatGPT, Codex and Grok, and can't drift from it (the owner, Dec 20, 2026: "get Hearth OS
setup to were GPT can Control and do everything you can do as well")."""
import importlib.util
import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location('agents_md', ROOT / 'tools/agents-md.py')
agents_md = importlib.util.module_from_spec(spec)
spec.loader.exec_module(agents_md)


class AgentsMd(unittest.TestCase):
    def test_agents_md_is_claude_md_word_for_word(self):
        claude = (ROOT / 'CLAUDE.md').read_text(encoding='utf-8')
        agents = (ROOT / 'AGENTS.md').read_text(encoding='utf-8')
        self.assertEqual(agents, agents_md.HEAD + claude,
                         'AGENTS.md differs from CLAUDE.md: run python3 tools/agents-md.py')
        self.assertEqual(agents_md.main(['--check']), 0)

    def test_the_owners_hard_rules_are_said_up_front_for_every_ai(self):
        head = agents_md.HEAD
        self.assertIn('Dragongamer9 <Dragongamer9@users.noreply.github.com>', head)
        self.assertIn('git -c user.name=Dragongamer9 -c user.email=Dragongamer9@users.noreply.github.com commit', head)
        for words in ('Co-authored-by', 'never pick a version number', 'never\nhandle secrets', 'it means you too'):
            self.assertIn(words, head)


if __name__ == '__main__':
    unittest.main()
