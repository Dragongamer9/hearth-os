"""Mantel's utility windows opt into the same Firebox glass as Files."""
from pathlib import Path
import re
import unittest

SHELL = Path(__file__).resolve().parents[1] / "desktop" / "shell"
WINDOWS = (
    "TaskManager", "ResourceMonitor", "Reliability", "Restore",
    "Capture", "FileProperties", "DebInstaller", "WinTools",
)


class GlassAppWindowsTests(unittest.TestCase):
    def test_window_tint_and_firebox_blur_follow_shared_glass_settings(self):
        for name in WINDOWS:
            with self.subTest(window=name):
                source = (SHELL / f"{name}.qml").read_text(encoding="utf-8")
                # Either a See-through tint, or (as Files) a clear window over Frame's glass body
                tint = re.search(r'color:\s*Theme\.seeThrough\s*\?[^\n]*Theme\.seeAlpha', source)
                body = (re.search(r'color:\s*Theme\.clearTiles\s*\?\s*"transparent"\s*:\s*Theme\.bg', source)
                        and re.search(r'item\.body\s*=\s*true', source))
                self.assertTrue(tint or body, f"{name}: no glass background")
                self.assertRegex(
                    source,
                    r'active:\s*DeskState\.firebox\s*;?\s*source:\s*"FireboxBlur\.qml"',
                )
                self.assertRegex(source, r'item\.window\s*=\s*\w+')
                self.assertRegex(source, r'item\.glass\s*=\s*\w+')
                self.assertRegex(source, r'item\.on\s*=\s*Qt\.binding\(\(\)\s*=>\s*Theme\.seeThrough\)')


if __name__ == "__main__":
    unittest.main()
