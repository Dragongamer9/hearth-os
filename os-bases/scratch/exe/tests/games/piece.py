"""One file out of a big .zip on the net, without getting all of it.
piece.py ADDRESS                  what's in it
piece.py ADDRESS NAME TO SHA256   NAME is written to TO, when it's the one it should be (- : only to be looked at, so any)"""
import hashlib, io, os, sys, urllib.request, zipfile


class Far(io.RawIOBase):
    def __init__(self, url):
        r = urllib.request.urlopen(urllib.request.Request(url, headers={"Range": "bytes=0-0"}), timeout=60)
        self.url, self.size, self.at, self.had = r.geturl(), int(r.headers["Content-Range"].split("/")[1]), 0, (0, b"")

    def seekable(self):
        return True

    def readable(self):
        return True

    def tell(self):
        return self.at

    def seek(self, to, how=0):
        self.at = to + (0, self.at, self.size)[how]
        return self.at

    def read(self, n=-1):
        n = self.size - self.at if n < 0 else min(n, self.size - self.at)
        b, d = self.had
        if n and not (b <= self.at and self.at + n <= b + len(d)):
            # (a few MB at a time, so it isn't asked for every little piece)
            end = min(self.size, self.at + max(n, 4 << 20)) - 1
            d = urllib.request.urlopen(urllib.request.Request(self.url, headers={"Range": f"bytes={self.at}-{end}"}), timeout=120).read()
            self.had = b, d = self.at, d
        self.at += n
        return d[self.at - n - b:self.at - b]


z = zipfile.ZipFile(Far(sys.argv[1]))
if len(sys.argv) < 3:
    for i in z.infolist():
        print(i.file_size, i.compress_size, i.filename)
    sys.exit()
name, to, want = sys.argv[2:5]
h = hashlib.sha256()
with z.open(name) as f, open(to + ".part", "wb") as o:
    while d := f.read(1 << 20):
        h.update(d)
        o.write(d)
if want not in ("-", h.hexdigest()):
    os.remove(to + ".part")
    sys.exit(f"{name} is another one: {h.hexdigest()}")
os.replace(to + ".part", to)
