# pad.py PROGRAM...   makes a controller that isn't there (uinput), runs the program, and presses what it asks for as it says how far it is. Needs root or the right to /dev/uinput.
import fcntl, os, struct, subprocess, sys, threading, time
U = ord("U"); W = lambda n, size: 1 << 30 | size << 16 | U << 8 | n
u = None; felt = []
def make():
    global u
    u = os.open("/dev/uinput", os.O_RDWR | os.O_NONBLOCK)
    for e in (1, 3, 0x15): fcntl.ioctl(u, W(100, 4), e)
    for k in (0x130, 0x131, 0x133, 0x134, 0x136, 0x137, 0x13a, 0x13b, 0x13c, 0x13d, 0x13e): fcntl.ioctl(u, W(101, 4), k)
    fcntl.ioctl(u, W(107, 4), 0x50)
    for c, lo, hi in ((0, -32768, 32767), (1, -32768, 32767), (2, 0, 255), (3, -32768, 32767), (4, -32768, 32767), (5, 0, 255), (16, -1, 1), (17, -1, 1)):
        fcntl.ioctl(u, W(103, 4), c); fcntl.ioctl(u, W(4, 28), struct.pack("Hxx6i", c, 0, lo, hi, 0, 0, 0))
    fcntl.ioctl(u, W(3, 92), struct.pack("4H80sI", 3, 0x045E, 0x028E, 0x110, b"Microsoft X-Box 360 pad", 16)); fcntl.ioctl(u, U << 8 | 1)
    threading.Thread(target=feel, args=(u,), daemon=True).start()
def feel(u):
    sizes = {}
    while True:
        try: d = os.read(u, 24)
        except BlockingIOError: time.sleep(0.002); continue
        except OSError: return
        kind, code, value = struct.unpack("16xHHi", d)
        if kind == 0x101 and code == 1:
            b = bytearray(104); struct.pack_into("I", b, 0, value); fcntl.ioctl(u, 3 << 30 | 104 << 16 | U << 8 | 200, b)
            e = struct.unpack_from("HhHHHHH2xHH", b, 8); sizes[e[1]] = (e[7], e[8]); struct.pack_into("i", b, 4, 0); fcntl.ioctl(u, W(201, 104), b)
        elif kind == 0x101 and code == 2:
            b = bytearray(12); struct.pack_into("I", b, 0, value); fcntl.ioctl(u, 3 << 30 | 12 << 16 | U << 8 | 202, b); struct.pack_into("i", b, 4, 0); fcntl.ioctl(u, W(203, 12), b)
        elif kind == 0x15 and code < 0x60: felt.append(sizes.get(code) if value else (0, 0)); print("felt", felt[-1], flush=True)
def do(*all): os.write(u, b"".join(struct.pack("16xHHi", *e) for e in all) + struct.pack("16xHHi", 0, 0, 0))
p = subprocess.Popen(sys.argv[1:], stdout=subprocess.PIPE, text=True, errors="replace"); wrong = 0
def after(want):
    t = time.time()
    while time.time() - t < 3:
        if felt and felt[-1] == want: return
        time.sleep(0.01)
    global wrong; wrong = 1; print("WRONG: it felt", felt, "not", want)
for l in p.stdout:
    print(l, end="", flush=True); l = l.strip()
    if l == "ready": time.sleep(0.3); make(); time.sleep(0.5); [os.chmod("/dev/input/" + n, 0o666) for n in os.listdir("/dev/input") if n.startswith("event")]
    elif l == "one": do((1, 0x130, 1), (3, 17, -1))
    elif l == "two": do((1, 0x130, 0), (3, 17, 0), (1, 0x134, 1), (1, 0x136, 1), (3, 0, 32767), (3, 1, -32768), (3, 3, -32768), (3, 2, 255), (3, 5, 128))
    elif l == "shake": after((0x8000, 0x4000)); do((1, 0x134, 0), (1, 0x136, 0), (1, 0x13b, 1))
    elif l == "still": after((0, 0)); do((1, 0x13b, 0), (1, 0x13a, 1))
    elif l == "leave": fcntl.ioctl(u, U << 8 | 2); os.close(u)
sys.exit(p.wait() or wrong)
