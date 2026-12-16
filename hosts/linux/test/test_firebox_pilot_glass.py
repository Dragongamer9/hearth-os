"""Firebox puts Liquid Glass behind Hearth Pilot's own panels (boards Talk, See, Ask and Playing are glass), and never
behind its full-screen overlays: the orange frame and the green numbers cover the whole screen, and glass behind them
would blur everything. Found beside the boards on Dec 16, 2026: the panels had no glass, and text behind showed
through them without a blur. The names in Firebox's list must be the ones Pilot's bar gives its surfaces."""
import sys
sys.dont_write_bytecode = True
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
EFFECT = (ROOT / 'hosts/firebox/src/background-effect.c').read_text()
LAYERS = (ROOT / 'hosts/firebox/src/layers.c').read_text()
BAR = (ROOT / 'hosts/hearth-ui/apps/pilot/src/bar.rs').read_text()


class PilotGlass(unittest.TestCase):
    def glassed(self):
        return dict((n, int(r)) for n, r in re.findall(r'\{ "(hearth-pilot-[a-z]+)", (\d+) \}', EFFECT))

    def surfaces(self):
        return dict(re.findall(r'Kind::(\w+) => NewLayerShellSettings \{.*?namespace: Some\("([\w-]+)"', BAR, re.S))

    def test_only_the_panels_get_glass(self):
        names = self.surfaces()
        glassed = self.glassed()
        for kind in ('Panel', 'Gets', 'Ask'):
            self.assertIn(names[kind], glassed, '%s (%s) should have glass behind it' % (kind, names[kind]))
        for kind in ('Frame', 'Numbers', 'Bar'):
            self.assertNotIn(names[kind], glassed, '%s covers more than its panel, so it never gets glass' % kind)

    def test_every_glassed_name_is_a_real_pilot_surface(self):
        self.assertTrue(set(self.glassed()) <= set(self.surfaces().values()))

    def test_layer_commits_ask_for_it(self):
        self.assertIn('background_effect_auto_layer(layer_surface->surface, layer_surface->namespace);', LAYERS)

    def test_panels_are_solid_without_glass(self):
        body = re.search(r'fn panel_bg\(p: &Pal\) -> Color \{(.*?)\n\}', BAR, re.S).group(1)
        self.assertIn('None => tint', body)
        self.assertIn('mark_see_through_window()', BAR)


if __name__ == '__main__':
    unittest.main()
