"""Hearth Pilot's game brain: NVIDIA's NitroGen (huggingface.co/nvidia/NitroGen, its code github.com/MineDojo/NitroGen),
which the person downloads to this PC in Settings › Game brain and which runs here, on the graphics card. Built into
hearth-pilot (nitro.rs) and run with the brain's own Python (~/.local/share/hearth/pilot/brain/env).

It looks at one picture of the game, 256 x 256, and plans the next 16 controller moves: both sticks (-1 to 1, down and
right positive) and 21 buttons (on or off, named in "names"), one move for each 1/60 s, as NitroGen's own play.py
plays them. Hearth Pilot talks to it over a socket only this user can open (in $XDG_RUNTIME_DIR): a JSON line, then the
picture's bytes; a JSON line back. Nothing listens on the network and nothing is unpickled from the socket.

  nitro.py ready --ckpt F             the parts are here and the vision encoder's small config is fetched
  nitro.py serve --ckpt F --sock S    loads the model, prints {"ready": ...}, then answers on the socket
  nitro.py check --ckpt F [--device cpu] [--n 3]   loads it and plans moves from a test picture; prints the timings
"""
import argparse
import json
import os
import socket
import sys
import time

FRAME = 256
PICTURE_BYTES = FRAME * FRAME * 3
# play.py: each planned move is one step of the game at 60 frames a second
MOVES_A_SECOND = 60


def say(obj):
    # the real stdout: anything a library prints goes to stderr (main), so Hearth Pilot only ever reads our lines
    sys.__stdout__.write(json.dumps(obj) + "\n")
    sys.__stdout__.flush()


def plain_why(e):
    """An error in words a person can act on."""
    t = str(e)
    low = t.lower()
    if "cuda" in low and ("not available" in low or "no cuda" in low or "driver" in low or "found no nvidia" in low):
        return "PyTorch can't use the graphics card: NVIDIA's driver isn't running, or this card isn't one it knows."
    if "out of memory" in low:
        return "The graphics card ran out of memory: close other games or AI apps, then try again."
    if isinstance(e, ModuleNotFoundError):
        return "A part of the game brain is missing (%s). Get it again in Settings › Game brain." % getattr(e, "name", t)
    if isinstance(e, FileNotFoundError):
        return "A file of the game brain is missing (%s). Get it again in Settings › Game brain." % t
    return t[-300:] or e.__class__.__name__


def pick_device(asked):
    import torch
    if asked and asked != "auto":
        return asked
    if torch.cuda.is_available():
        return "cuda"
    raise RuntimeError("no cuda: not available")


def card_name(device):
    import torch
    if device.startswith("cuda"):
        return torch.cuda.get_device_name(0)
    return "the processor (no graphics card)"


def vision_from_config(ng, transformers):
    """The checkpoint holds the vision encoder's weights too, so it's built from its small config instead of being
    downloaded a second time (falls back to NitroGen's own way if the config can't be read)."""
    real = ng.SiglipVisionModel

    class FromConfig:
        @staticmethod
        def from_pretrained(name, **kw):
            try:
                return real(transformers.SiglipVisionConfig.from_pretrained(name))
            except Exception:
                return real.from_pretrained(name, **kw)

    ng.SiglipVisionModel = FromConfig


def game_list(state):
    """The game list the model was built with, by its size (None = no game named, as NitroGen's own list starts)."""
    w = state.get("game_embedding.weight") if hasattr(state, "get") else None
    if w is None:
        return None
    n = int(w.shape[0])
    return {None: 0, **{"game-%d" % i: i for i in range(1, n)}}


def read_config(ckpt):
    import torch
    from nitrogen.cfg import CkptConfig
    ck = torch.load(ckpt, map_location="cpu", weights_only=False, mmap=True)
    return ck, CkptConfig.model_validate(ck["ckpt_config"])


class Brain:
    def __init__(self, ckpt, device):
        import numpy
        import torch
        import transformers
        from transformers import AutoImageProcessor
        from nitrogen.flow_matching_transformer import nitrogen as ng
        from nitrogen.mm_tokenizers import NitrogenTokenizer
        from nitrogen.shared import BUTTON_ACTION_TOKENS

        self.np, self.torch, self.device = numpy, torch, device
        self.names = list(BUTTON_ACTION_TOKENS)
        vision_from_config(ng, transformers)
        ck, cfg = read_config(ckpt)
        mcfg, tcfg = cfg.model_cfg, cfg.tokenizer_cfg
        tcfg.training = False
        # NitroGen lists the games it learned from in files that aren't published; only their count matters here (it
        # plays "no game named", id 0, as upstream does when no game is picked), so the list is rebuilt from it.
        tcfg.game_mapping_cfg = None
        self.img_proc = AutoImageProcessor.from_pretrained(mcfg.vision_encoder_name)
        self.tok = NitrogenTokenizer(tcfg)
        self.tok.game_mapping = game_list(ck["model"])
        self.model = ng.NitroGen(config=mcfg, game_mapping=self.tok.game_mapping)
        self.model.load_state_dict(ck["model"])
        del ck
        self.model.eval()
        self.tok.eval()
        self.model.to(device)
        self.horizon = int(getattr(mcfg, "action_horizon", 16) or 16)
        # as NitroGen's own play keeps them: the last few looks, the newest last (one, for the published model)
        import collections
        self.n = max(1, int(getattr(cfg.modality_cfg, "frame_per_sample", 1) or 1))
        self.looks = collections.deque(maxlen=self.n)

    def plan(self, rgb):
        """16 moves from one 256 x 256 picture (RGB bytes, rows top to bottom)."""
        from PIL import Image
        t, np = self.torch, self.np
        started = time.perf_counter()
        img = Image.frombytes("RGB", (FRAME, FRAME), bytes(rgb))
        self.looks.append(self.img_proc([img], return_tensors="pt")["pixel_values"])
        seen = t.cat(list(self.looks), dim=0)
        frames = t.zeros((self.n, *seen.shape[1:]), dtype=seen.dtype, device=self.device)
        frames[-len(self.looks):] = seen.to(self.device)
        dropped = t.zeros((self.n,), dtype=t.bool, device=self.device)
        dropped[:self.n - len(self.looks)] = True
        data = self.tok.encode({"frames": frames, "dropped_frames": dropped, "game": None})
        for k, v in list(data.items()):
            if isinstance(v, t.Tensor):
                data[k] = v.unsqueeze(0).to(self.device)
            elif isinstance(v, np.ndarray):
                data[k] = t.tensor(v, device=self.device).unsqueeze(0)
            else:
                data[k] = [v]
        with t.inference_mode():
            if self.device.startswith("cuda"):
                with t.autocast(device_type="cuda", dtype=t.bfloat16):
                    acts = self.tok.decode(self.model.get_action(data, old_layout=False))
            else:
                acts = self.tok.decode(self.model.get_action(data, old_layout=False))
        jl = acts["j_left"].float().reshape(-1, 2).cpu().tolist()
        jr = acts["j_right"].float().reshape(-1, 2).cpu().tolist()
        bt = acts["buttons"].float().reshape(len(jl), -1).cpu().tolist()
        return {
            "ms": round((time.perf_counter() - started) * 1000.0, 1),
            "j_left": [[round(x, 4), round(y, 4)] for x, y in jl],
            "j_right": [[round(x, 4), round(y, 4)] for x, y in jr],
            "buttons": [[1 if b > 0.5 else 0 for b in row] for row in bt],
        }


def test_picture():
    """A picture with shapes in it (no game needed): a sky, a floor and a box."""
    out = bytearray(PICTURE_BYTES)
    for y in range(FRAME):
        for x in range(FRAME):
            i = (y * FRAME + x) * 3
            if y > 200:
                out[i:i + 3] = b"\x55\x3a\x20"
            elif 120 < x < 150 and 150 < y <= 200:
                out[i:i + 3] = b"\xd0\x40\x30"
            else:
                out[i:i + 3] = bytes((40, 90 + y // 4, 200))
    return bytes(out)


def read_exact(conn, n):
    buf = bytearray()
    while len(buf) < n:
        part = conn.recv(min(1 << 20, n - len(buf)))
        if not part:
            raise ConnectionError("Hearth Pilot hung up")
        buf += part
    return bytes(buf)


def read_line(conn, limit=4096):
    buf = bytearray()
    while not buf.endswith(b"\n"):
        part = conn.recv(1)
        if not part:
            raise ConnectionError("Hearth Pilot hung up")
        buf += part
        if len(buf) > limit:
            raise ValueError("the request line is too long")
    return json.loads(buf.decode("utf-8"))


def answer(conn, brain, info):
    """One request: {"op": "plan"} and the picture, {"op": "info"}, or {"op": "bye"}. False ends the connection."""
    req = read_line(conn)
    op = req.get("op")
    if op == "plan":
        rgb = read_exact(conn, PICTURE_BYTES)
        try:
            out = brain.plan(rgb)
        except Exception as e:  # the game keeps going; Pilot says why
            out = {"why": plain_why(e)}
    elif op == "info":
        out = info
    elif op == "bye":
        conn.sendall(b'{"bye": true}\n')
        return False
    else:
        out = {"why": "unknown request %r" % op}
    conn.sendall((json.dumps(out) + "\n").encode("utf-8"))
    return True


def serve(args):
    t0 = time.perf_counter()
    try:
        device = pick_device(args.device)
        brain = Brain(args.ckpt, device)
        warm = brain.plan(test_picture())["ms"]  # the first plan on a card is slow; it's done before play starts
    except Exception as e:
        say({"ready": False, "why": plain_why(e)})
        return 1
    info = {"ready": True, "device": device, "card": card_name(device), "load_s": round(time.perf_counter() - t0, 1), "warm_ms": warm,
            "names": brain.names, "moves": brain.horizon, "hz": MOVES_A_SECOND}
    try:
        os.unlink(args.sock)
    except FileNotFoundError:
        pass
    old = os.umask(0o177)
    srv = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    srv.bind(args.sock)
    os.umask(old)
    os.chmod(args.sock, 0o600)
    srv.listen(1)
    say(info)
    try:
        while True:
            conn, _ = srv.accept()
            with conn:
                try:
                    while answer(conn, brain, info):
                        pass
                except (ConnectionError, ValueError, json.JSONDecodeError):
                    pass
            if args.once:
                return 0
    finally:
        srv.close()
        try:
            os.unlink(args.sock)
        except OSError:
            pass


def ready(args):
    """Imports every part and fetches the vision encoder's small config and picture settings (a few KB), so playing
    never needs the internet."""
    try:
        import transformers
        from transformers import AutoImageProcessor
        import diffusers  # noqa: F401
        from nitrogen.flow_matching_transformer import nitrogen  # noqa: F401
        from nitrogen.mm_tokenizers import NitrogenTokenizer  # noqa: F401
        _, cfg = read_config(args.ckpt)
        name = cfg.model_cfg.vision_encoder_name
        AutoImageProcessor.from_pretrained(name)
        transformers.SiglipVisionConfig.from_pretrained(name)
        say({"ok": True, "vision": name, "moves": cfg.model_cfg.action_horizon})
        return 0
    except Exception as e:
        say({"ok": False, "why": plain_why(e)})
        return 1


def check(args):
    t0 = time.perf_counter()
    try:
        device = pick_device(args.device)
        brain = Brain(args.ckpt, device)
        load_s = round(time.perf_counter() - t0, 1)
        pic = test_picture()
        plans = [brain.plan(pic) for _ in range(max(1, args.n))]
    except Exception as e:
        say({"ok": False, "why": plain_why(e)})
        return 1
    first = plans[0]
    say({"ok": True, "device": device, "card": card_name(device), "load_s": load_s, "ms": [p["ms"] for p in plans], "moves": len(first["buttons"]),
         "buttons_each": len(first["buttons"][0]) if first["buttons"] else 0, "names": brain.names, "first_move": {"j_left": first["j_left"][0], "j_right": first["j_right"][0], "buttons": first["buttons"][0]}})
    return 0


def main(argv=None):
    sys.stdout = sys.stderr
    ap = argparse.ArgumentParser(prog="nitro.py")
    ap.add_argument("what", choices=["ready", "serve", "check"])
    ap.add_argument("--ckpt", required=True)
    ap.add_argument("--sock")
    ap.add_argument("--device", default="auto")
    ap.add_argument("--n", type=int, default=3)
    ap.add_argument("--once", action="store_true")
    args = ap.parse_args(argv)
    if args.what == "serve" and not args.sock:
        ap.error("serve needs --sock")
    return {"ready": ready, "serve": serve, "check": check}[args.what](args)


if __name__ == "__main__":
    sys.exit(main())
