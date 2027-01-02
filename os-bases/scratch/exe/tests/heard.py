# heard.py FILE HERTZ SECONDS [AMOUNT]   looks at what was recorded (48000 a second, 16 bit, two sides): the right tone, whole, as long ("+1": at least) and as loud as it should be.
import array, math, sys
f, hertz, least, seconds = sys.argv[1], float(sys.argv[2]), sys.argv[3][0] == "+", float(sys.argv[3]); loud = float(sys.argv[4]) if len(sys.argv) > 4 else 0.25
a = array.array("h"); d = open(f, "rb").read(); a.frombytes(d[:len(d) // 4 * 4]); left, right = [x / 32768 for x in a[0::2]], [x / 32768 for x in a[1::2]]
bad = []; on = [i for i, x in enumerate(left) if abs(x) > loud / 20]
if not on: print("nothing was heard (%.2f s of it)" % (len(left) / 48000)); sys.exit(1)
x = left[on[0]:on[-1] + 1]; long = len(x) / 48000
if (long < seconds if least else abs(long - seconds) > 0.02): bad.append("it lasted %.3f s" % long)
m = x[960:-960]
ups = [i + m[i] / (m[i] - m[i + 1]) for i in range(len(m) - 1) if m[i] < 0 <= m[i + 1]]
pitch = (len(ups) - 1) / (ups[-1] - ups[0]) * 48000 if len(ups) > 2 else 0
if abs(pitch - hertz) > hertz * 0.002: bad.append("its pitch was %.2f" % pitch)
rms = math.sqrt(sum(v * v for v in m) / max(len(m), 1)) * math.sqrt(2)
if abs(rms - loud) > loud * 0.04: bad.append("it was %.3f loud" % rms)
# In a clean tone each sample follows from the two before it: where that's not so, something was cut, doubled or left out.
k = 2 * math.cos(2 * math.pi * hertz / 48000); off = [i for i in range(1, len(m) - 1) if abs(m[i + 1] - k * m[i] + m[i - 1]) > loud * 0.03]
spots = [i for j, i in enumerate(off) if j == 0 or i - off[j - 1] > 48]
if spots: bad.append("%d cracks, at %s" % (len(spots), " ".join("%.3f" % ((i + 960) / 48000) for i in spots[:12])))
if max(abs(p - q) for p, q in zip(left, right)) > 0.01: bad.append("the two sides aren't the same")
print("%s: %.3f s, %.2f Hz, %.3f loud, %d cracks" % (f, long, pitch, rms, len(spots)) + (" WRONG: " + "; ".join(bad) if bad else "")); sys.exit(bool(bad))
