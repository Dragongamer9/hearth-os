"""Liquid Glass inside the Rust apps, ported from rust-glass (the owner, Dec 18, 2026): rust-glass's credit and licence
stay with the adapted code, every glass path is gated on hearth_ui::glass::active() (so Glass off, the CPU renderer and
a refused shader keep today's look), and CI compares those cases with today's pictures."""
import os
import re
import unittest

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..', '..'))
UI = os.path.join(ROOT, 'hosts', 'hearth-ui')


def read(*p):
    with open(os.path.join(*p), encoding='utf-8') as f:
        return f.read()


class RustGlassPort(unittest.TestCase):
    def test_credit_and_licence_kept(self):
        notice = read(UI, 'src', 'glass', 'THIRD-PARTY.md')
        self.assertIn('https://github.com/MasterKPG/rust-glass', notice)
        self.assertIn('Copyright (c) 2026 Mohammad Amara', notice)
        self.assertIn('Permission is hereby granted, free of charge', notice)
        for f in ('glass.wgsl', 'engine.rs', 'widgets.rs', 'mod.rs'):
            self.assertIn('rust-glass', read(UI, 'src', 'glass', f), f)
        self.assertIn('rust-glass', read(UI, 'src', 'motion.rs'))

    def test_not_a_dependency(self):
        # the technique is adapted; the crate (its own window and toolkit) isn't pulled in
        for cargo in [os.path.join(UI, 'Cargo.toml')] + [os.path.join(UI, 'apps', a, 'Cargo.toml') for a in os.listdir(os.path.join(UI, 'apps'))]:
            if os.path.exists(cargo):
                self.assertNotIn('rust-glass', read(cargo), cargo)

    def test_every_glass_path_is_gated(self):
        # each place that draws the new glass asks glass::active() first, and keeps today's code otherwise
        places = {
            ('src', 'ui.rs'): 'crate::glass::active()',
            ('src', 'glass', 'widgets.rs'): 'super::active()',
            ('apps', 'settings', 'src', 'cats', 'pers', 'kit.rs'): 'hearth_ui::glass::active()',
            ('apps', 'settings', 'src', 'cats', 'pers', 'looks.rs'): 'hearth_ui::glass::active()',
            ('apps', 'store', 'src', 'look.rs'): 'hearth_ui::glass::active()',
            ('apps', 'files', 'src', 'view.rs'): 'hearth_ui::glass::active()',
            ('apps', 'resmon', 'src', 'view.rs'): 'hearth_ui::glass::active()',
        }
        for p, gate in places.items():
            self.assertIn(gate, read(UI, *p), '/'.join(p))
        mod = read(UI, 'src', 'glass', 'mod.rs')
        decide = mod.split('pub fn decide', 1)[1].split('\n}\n', 1)[0]
        for cond in ('!l.on', 'l.solid', '!wgpu', 'broken'):
            self.assertIn(cond, decide)

    def test_ci_compares_the_fallbacks_with_today(self):
        sh = read(ROOT, '.github', 'scripts', 'hearth-apps-rust-shots.d', 'rust-glass.sh')
        for pair in ('rg-check-off', 'rg-check-cpu', 'rg-check-reduce', 'rg-check-battery'):
            self.assertIn('"%s"' % pair, sh)
        self.assertRegex(sh, r'run gpu-rg-[a-z-]+ \S+ [1-9]')  # measured at rest (the wgpu limit)
        for app in ('settings', 'store', 'files', 'resmon'):
            self.assertIn('rg-%s-' % app, sh)

    def test_uniform_rows_match(self):
        wgsl = read(UI, 'src', 'glass', 'glass.wgsl')
        eng = read(UI, 'src', 'glass', 'engine.rs')
        head = wgsl.split('struct U {', 1)[1].split('shapes:', 1)[0]
        self.assertEqual(len(re.findall(r':\s*vec4f', head)), 17)
        self.assertIn('ROWS: usize = 17 + MAX_SHAPES * 3 + MAX_BACKS * 3', eng)


if __name__ == '__main__':
    unittest.main()
