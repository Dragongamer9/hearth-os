"""Hearth Pilot's game brain (NVIDIA's NitroGen, hosts/hearth-ui/apps/pilot/src/nitro.py): the parts that run without
the model. The socket answers only plan, info and bye, never unpickles anything, and a broken plan says why in plain
words while the game keeps going. CI's pilot-brain job runs the real model (hearth-apps-rust.yml)."""
import sys
sys.dont_write_bytecode = True
import importlib.util
import json
import pathlib
import socket
import threading
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SRC = ROOT / 'hosts/hearth-ui/apps/pilot/src'
TEXT = (SRC / 'nitro.py').read_text()
spec = importlib.util.spec_from_file_location('pilot_nitro', SRC / 'nitro.py')
nitro = importlib.util.module_from_spec(spec)
spec.loader.exec_module(nitro)


class Weight:
    def __init__(self, n):
        self.shape = (n, 512)


class FakeBrain:
    def __init__(self, fail=None):
        self.fail = fail
        self.seen = None

    def plan(self, rgb):
        if self.fail:
            raise self.fail
        self.seen = len(rgb)
        return {"ms": 1.0, "j_left": [[0.5, -0.5]], "j_right": [[0, 0]], "buttons": [[0] * 21]}


class PilotBrain(unittest.TestCase):
    def talk(self, brain, *sends):
        a, b = socket.socketpair()
        info = {"ready": True, "names": ["SOUTH"]}
        t = threading.Thread(target=lambda: [nitro.answer(b, brain, info) for _ in sends])
        t.start()
        out = []
        f = a.makefile('rb')
        for line, extra in sends:
            a.sendall((json.dumps(line) + "\n").encode() + extra)
            out.append(json.loads(f.readline()))
        t.join(5)
        a.close()
        b.close()
        return out

    def test_a_plan_takes_one_picture_and_answers_moves(self):
        brain = FakeBrain()
        (plan,) = self.talk(brain, ({"op": "plan"}, nitro.test_picture()))
        self.assertEqual(brain.seen, 256 * 256 * 3)
        self.assertEqual(plan["j_left"], [[0.5, -0.5]])

    def test_info_and_bye_and_unknown(self):
        info, other, bye = self.talk(FakeBrain(), ({"op": "info"}, b""), ({"op": "pickle"}, b""), ({"op": "bye"}, b""))
        self.assertTrue(info["ready"])
        self.assertIn("unknown request", other["why"])
        self.assertTrue(bye["bye"])

    def test_a_broken_plan_says_why_in_plain_words(self):
        (plan,) = self.talk(FakeBrain(RuntimeError("CUDA out of memory. Tried to allocate")), ({"op": "plan"}, nitro.test_picture()))
        self.assertIn("ran out of memory", plan["why"])

    def test_plain_words(self):
        self.assertIn("graphics card", nitro.plain_why(RuntimeError("no cuda: not available")))
        e = ModuleNotFoundError("No module named 'diffusers'", name="diffusers")
        self.assertIn("Settings › Game brain", nitro.plain_why(e))
        self.assertIn("diffusers", nitro.plain_why(e))
        self.assertTrue(nitro.plain_why(ValueError("")))

    def test_game_list_from_the_model_size(self):
        games = nitro.game_list({"game_embedding.weight": Weight(4)})
        self.assertEqual(games[None], 0)
        self.assertEqual(sorted(games.values()), [0, 1, 2, 3])
        self.assertIsNone(nitro.game_list({}))

    def test_test_picture_is_one_frame(self):
        self.assertEqual(len(nitro.test_picture()), nitro.PICTURE_BYTES)

    def test_a_long_request_line_is_refused(self):
        a, b = socket.socketpair()
        a.sendall(b"x" * 5000)
        with self.assertRaises(ValueError):
            nitro.read_line(b)
        a.close()
        b.close()

    def test_the_commands(self):
        with self.assertRaises(SystemExit):
            nitro.main(["serve", "--ckpt", "x"])  # serve needs its socket

    def test_never_unpickles_from_the_socket_or_listens_on_the_network(self):
        self.assertNotIn("import pickle", TEXT)
        self.assertNotIn("AF_INET", TEXT)
        self.assertIn("os.umask(0o177)", TEXT)
        self.assertIn("os.chmod(args.sock, 0o600)", TEXT)

    def test_transformers_held_below_5(self):
        # transformers 5 dropped the vision encoder's vision_model that NitroGen uses (CI run 49879844537, Dec 16)
        src = (SRC / 'nitro.rs').read_text()
        self.assertIn('"transformers>=4.50,<4.58"', src)
        # every package held below the next version after the ones CI proved (Dec 16, run 49911748637)
        needs = src[src.index('const NEEDS'):src.index('const NEEDS_FREE')]
        for name in ('numpy', 'pyyaml', 'einops', 'transformers', 'pydantic', 'diffusers', 'polars', 'pillow'):
            self.assertRegex(needs, '"' + name + '>=[0-9.]+,<[0-9.]+"')

    def test_frames_kept_as_nitrogen_plays(self):
        # the model's own number of looks, the newest last and the missing ones marked dropped (inference_session.py)
        self.assertIn('frame_per_sample', TEXT)
        self.assertIn('dropped[:self.n - len(self.looks)] = True', TEXT)

    def test_built_into_the_app(self):
        self.assertIn('include_str!("nitro.py")', (SRC / 'nitro.rs').read_text())


if __name__ == '__main__':
    unittest.main()
