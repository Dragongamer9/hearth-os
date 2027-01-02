# Runs keys.exe in a terminal of its own, types for it, and looks at what it says and how it leaves the terminal.
import fcntl, os, pty, re, select, struct, sys, termios, time
pid, fd = pty.fork()
if pid == 0: os.execv(sys.argv[1], sys.argv[1:])
fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 90, 0, 0))
was, said, at = termios.tcgetattr(fd), b"", 0
def until(what, secs=15):
    global said, at
    end = time.time() + secs
    while time.time() < end:
        # (a terminal answers when it's asked where its cursor is)
        if b"\x1b[6n" in said: said = said.replace(b"\x1b[6n", b"", 1); os.write(fd, b"\x1b[7;5R")
        i = said.find(what, at)
        if i >= 0: at = i + len(what); return True
        if select.select([fd], [], [], .1)[0]:
            try: b = os.read(fd, 4096)
            except OSError: break
            if not b: break
            said += b
    print("never said", what); return False
ok = until(b"size 90 30") and until(b"at 4 6") and until(b"line?")
ok = ok and (os.write(fd, b"typed\n"), until(b"got typed"))[1] and until(b"key?")
ok = ok and (os.write(fd, b"q"), until(b"key 113"))[1] and (os.write(fd, b"\x1b[A"), until(b"key 224 72"))[1] and until(b"records?")
ok = ok and (os.write(fd, b"A"), until(b"record 41 65 10"))[1] and (os.write(fd, b"\x1b[1;5C"), until(b"record 27 0 108"))[1] and (os.write(fd, "é".encode()), until(b"233 0"))[1]
ok = ok and until(b"line?") and (time.sleep(.3), os.write(fd, "é!\n".encode()), until(b"wide 4 233"))[2] and until("réd".encode()) and until(b"end 4")
now = termios.tcgetattr(fd)
_, st = os.waitpid(pid, 0) if ok else (os.kill(pid, 9), (0, 9 << 8))[1]
if now[3] != was[3] : time.sleep(.2); now = termios.tcgetattr(fd)
ok = ok and os.waitstatus_to_exitcode(st) == 7 and now[3] == was[3] and now[0] == was[0]
print("ALL RIGHT" if ok else "WRONG: " + repr(said[-900:]) + f" ended {st}, terminal {was[:4]} {now[:4]}")
sys.exit(0 if ok else 1)
