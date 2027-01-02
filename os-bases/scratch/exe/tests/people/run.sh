#!/bin/bash
# Bigger programs people really use, as their makers publish them: git, Python, Node, ffmpeg, programs made with Go, and .NET's own runtime.
# run.sh RUNNER OUT: each does real work and what it says is checked. What each still asks for, and everything said, goes to OUT. (a site that doesn't answer stops
# nothing.) It's made for a machine that begins empty, as GitHub's do, so it never takes anything away: a folder it needs empty has a name nobody used before.
r=$1; out=$2; here=$(cd "$(dirname "$0")" && pwd); had=/tmp/had2; w=$(mktemp -d /tmp/people.XXXXXX); mkdir -p $had "$out"; cd "$w" || exit 2; good=""; bad=""
export BRACKHORN_SPACE=$w/space
: > "$out/needs.txt"; : > "$out/wrong.txt"
get() { [ -s "$had/$1" ] && return 0; curl -fsSL --retry 2 -m 200 -o "$had/$1.part" "$2" && mv "$had/$1.part" "$had/$1" || { echo "- $1 couldn't be had: $2" >> "$out/needs.txt"; return 1; }; }
needs() { n=$1; shift; for f in "$@"; do $r --can "$f" > can.txt 2>&1 || echo "- $n, $(basename "$f"): $(awk '{if ($1 != d) {printf "%s%s: ", (d ? " | " : ""), $1; d = $1} printf "%s ", $2}' can.txt)"; done >> "$out/needs.txt"; }
# try NAME WHAT-IT-SAYS COMMAND…
try() { t=$1; want=$2; shift 2; in=${IN:-/dev/null}; timeout -k 5 ${T:-60} "$@" > o.txt 2>&1 < "$in"; c=$?; if [ $c = ${OK:-0} ] && tr -d '\r\0' < o.txt | grep -qE -- "$want"; then good="$good $t,"; return 0; fi
  bad="$bad $t"; { echo "== $t ended with $c, not ${OK:-0} with '$want'"; tail -c 1500 o.txt | tr -d '\0'; echo; } >> "$out/wrong.txt"; cp o.txt "$out/$t.txt"
  BRACKHORN_EXE_LOG=1 BRACKHORN_EXE_TRACE=1 timeout -k 5 20 "$@" 2>&1 < "$in" | tail -n 400 | cut -c1-300 | tr -d '\0' > "$out/$t.trace.txt"
  if [ $c = 124 ] || [ $c = 137 ]; then timeout -k 1 90 "$@" > /dev/null 2>&1 < "$in" & sleep 12; p=$(pgrep -n -f "$r"); [ -z "$p" ] || { sudo timeout 60 gdb -batch -nx -p $p -ex 'set width 250' -ex 'thread apply all bt 25' 2>&1 | grep -v '^\[New\|^warning\|debuginfod' > "$out/$t.where.txt"; kill -9 $p; }; fi 2>/dev/null
  return 1; }

# ---- Go
for a in amd64 386; do (cd "$here/go" && GOOS=windows GOARCH=$a go build -o "$w/go-$a.exe" .) > o.txt 2>&1 || { cat o.txt; cp o.txt "$out/go-build.txt"; cat o.txt >> "$out/wrong.txt"; bad="$bad go-build"; continue; }
  needs go go-$a.exe; try go-$a-quick '^quick' $r go-$a.exe quick; T=120 try go-$a 'ALL RIGHT' $r go-$a.exe; OK=2 try go-$a-panics 'as it should' $r go-$a.exe panics; n=0; for i in $(seq 1 20); do timeout 20 $r go-$a.exe quick > /dev/null 2>&1 || n=$((n+1)); done; [ $n = 0 ] || { bad="$bad go-$a-again"; echo "== go-$a quick went wrong $n of 20 times" >> "$out/wrong.txt"; }; done
if get gh.zip https://github.com/cli/cli/releases/download/v2.63.2/gh_2.63.2_windows_amd64.zip && unzip -qoj $had/gh.zip '*gh.exe'; then needs gh gh.exe; try gh-version '^gh version 2' $r gh.exe --version; OK=4 try gh-not-signed-in 'gh auth login' env -u GH_TOKEN -u GITHUB_TOKEN $r gh.exe repo list; fi

# ---- Python
if get python.zip https://www.python.org/ftp/python/3.12.8/python-3.12.8-embed-amd64.zip && mkdir -p py && unzip -qo $had/python.zip -d py; then p="$r py/python.exe"; needs python py/python.exe py/*.pyd
  try py-version '^Python 3.12' $p --version; try py-sum '^42$' $p -c 'print(6*7)'; try py-json 'é.: \[1, 2' $p -c 'import json; print(json.dumps({"é":[1,2.5,None]}, ensure_ascii=False))'
  try py-files '^same$' $p -c 'import os,tempfile,shutil
d=tempfile.mkdtemp(); p=os.path.join(d,"a é.txt"); open(p,"w",encoding="utf-8").write("one\ntwo\n"); assert open(p,encoding="utf-8").read()=="one\ntwo\n"; os.rename(p,p+"x"); assert os.listdir(d)==["a é.txtx"]; s=os.stat(p+"x"); assert s.st_size==10,s; shutil.rmtree(d); assert not os.path.exists(d); print("same")'
  try py-math '^1.4142135623730951 3.141592653589793 1e-05$' $p -c 'import math; print(math.sqrt(2), math.pi, 1e-5)'; try py-sqlite '^\[\(1, .é.\)\]$' $p -c 'import sqlite3; c=sqlite3.connect(":memory:"); c.execute("create table t(a,b)"); c.execute("insert into t values(1,?)",("é",)); print(c.execute("select * from t").fetchall())'
  try py-threads '^40000 True' $p -c 'import threading,time
n=0; l=threading.Lock()
def f():
    global n
    for i in range(10000):
        with l: n+=1
t=[threading.Thread(target=f) for i in range(4)]; [x.start() for x in t]; [x.join() for x in t]; e=threading.Event(); b=time.perf_counter(); e.wait(0.05); print(n, 0.04<time.perf_counter()-b<1)'
  try py-programs '^7 .child' $p -c 'import subprocess,sys; r=subprocess.run([sys.executable,"-c","import sys; print(\"child\",sys.stdin.read()); sys.exit(7)"],input="a b",capture_output=True,text=True); print(r.returncode, repr(r.stdout))'
  try py-shell '^.hello' $p -c 'import subprocess; print(repr(subprocess.check_output("echo hello", shell=True, text=True)))'; try py-sums '^4bf5122f.* 3610a686$' $p -c 'import hashlib,zlib; print(hashlib.sha256(b"\1").hexdigest(), format(zlib.crc32(b"hello"),"x"))'
  try py-sockets '^ping$' $p -c 'import socket,threading
s=socket.create_server(("127.0.0.1",0)); threading.Thread(target=lambda: s.accept()[0].sendall(b"ping")).start(); print(socket.create_connection(s.getsockname(),5).recv(9).decode())'
  try py-asyncio '^pong ' $p -c 'import asyncio,sys
async def h(r,w): w.write(b"pong "+await r.readline()); await w.drain(); w.close()
async def m():
    s=await asyncio.start_server(h,"127.0.0.1",0); r,w=await asyncio.open_connection(*s.sockets[0].getsockname()); w.write(b"x\n"); print((await r.read()).decode().strip()); p=await asyncio.create_subprocess_exec(sys.executable,"-c","print(5)",stdout=asyncio.subprocess.PIPE); print((await p.communicate())[0])
asyncio.run(m())'
  try py-ssl 'OpenSSL 3' $p -c 'import ssl; print(ssl.OPENSSL_VERSION); ssl.create_default_context()'; try py-https '^200' $p -c 'import urllib.request; print(urllib.request.urlopen("https://www.python.org/", timeout=30).status)'
  try py-ctypes '^5 .C:' $p -c 'import ctypes; k=ctypes.WinDLL("kernel32"); b=ctypes.create_unicode_buffer(99); k.GetWindowsDirectoryW(b,99); print(k.lstrlenW("hello"), repr(b.value))'
  printf 'from concurrent.futures import ProcessPoolExecutor as P\nimport math\nif __name__=="__main__":\n    with P(2) as p: print([int(x) for x in p.map(math.pow,range(4),[2]*4)])\n' > many.py; try py-many '^\[0, 1, 4, 9\]' $p many.py
  OK=1 try py-wrong 'ZeroDivisionError' $p -c '1/0'; printf 'print("from in")\n' > in.py; IN=in.py try py-in '^from in' $p -; try py-system 'Windows-1' $p -c 'import platform,os,locale; print(platform.platform(), platform.machine(), os.cpu_count(), os.getlogin(), locale.getlocale())'; fi

# ---- git
if get git.zip https://github.com/git-for-windows/git/releases/download/v2.47.1.windows.1/MinGit-2.47.1-64-bit.zip && mkdir -p git && unzip -qo $had/git.zip -d git; then g="$r git/cmd/git.exe"; needs git git/cmd/git.exe git/mingw64/bin/git.exe git/mingw64/bin/git-remote-https.exe git/mingw64/libexec/git-core/git-remote-https.exe git/usr/bin/sh.exe; find git -name '*.exe' | head -80 > "$out/git-files.txt"
  mkdir repo; id="-c user.name=Me -c user.email=me@localhost -c init.defaultBranch=main"
  try git-version '^git version 2.47' $g --version; try git-init 'Initialized empty' $g $id -C repo init; seq 1 2000 > repo/many.txt; echo "é one" > "repo/a b.txt"; mkdir repo/in; echo x > repo/in/x; try git-status 'many.txt' $g -C repo status; try git-add '^' $g -C repo add -A; try git-commit '3 files changed' $g $id -C repo commit -m "first é"; git -C repo fsck > o.txt 2>&1 && good="$good git-same," || { bad="$bad git-same"; echo "== Linux' git says of it: $(cat o.txt)" >> "$out/wrong.txt"; }
  sed -i 's/^77$/changed/' repo/many.txt; try git-diff '^\+changed' $g -C repo --no-pager diff; try git-commit-2 '1 file changed' $g $id -C repo commit -am second; try git-log 'first é' $g -C repo --no-pager log --stat; try git-branch 'other' $g -C repo switch -c other; try git-clone 'done|Cloning' $g clone repo copy; diff -r repo/in copy/in && good="$good git-cloned," || bad="$bad git-cloned"; try git-gc '^' $g -C repo gc; try git-blame 'changed' $g -C repo --no-pager blame -L 77,77 many.txt; try git-grep 'many.txt' $g -C repo --no-pager grep -n changed; try git-stash 'Saved|No local' $g $id -C repo stash; OK=128 try git-none 'not a git repository' $g -C / status
  T=120 try git-https 'Cloning' $g clone --depth 1 https://github.com/octocat/Hello-World web; [ -s web/README ] && good="$good git-from-the-web," || bad="$bad git-from-the-web"; fi

# ---- Node
if get node.exe https://nodejs.org/dist/v22.12.0/win-x64/node.exe; then cp $had/node.exe .; n="$r node.exe"; needs node node.exe; try node-version '^v22' $n --version; try node-sum '^42$' $n -e 'console.log(6*7)'; try node-plain '^42$' $n --jitless -e 'console.log(6*7)'
  try node-work '^832040$' $n -e 'const f=n=>n<2?n:f(n-1)+f(n-2); console.log(f(30))'; try node-files '^two$' $n -e 'const fs=require("fs"),p=require("os").tmpdir()+"/é.txt"; fs.writeFileSync(p,"one"); fs.promises.writeFile(p,"two").then(()=>{console.log(fs.readFileSync(p,"utf8")); fs.unlinkSync(p)})'; try node-timer '^late' $n -e 'setTimeout(()=>console.log("late"),50)'
  try node-web '^200 hi$' $n -e 'const s=require("http").createServer((q,a)=>a.end("hi")).listen(0,"127.0.0.1",async()=>{const r=await fetch("http://127.0.0.1:"+s.address().port); console.log(r.status,await r.text()); process.exit()})'; try node-programs '^7 child' $n -e 'const r=require("child_process").spawnSync(process.execPath,["-e","console.log(\"child\"); process.exit(7)"]); console.log(r.status,r.stdout.toString())'; try node-sums '^4bf5122f' $n -e 'console.log(require("crypto").createHash("sha256").update(Buffer.from([1])).digest("hex"))'
  try node-workers '^25$' $n -e 'const {Worker}=require("worker_threads"); new Worker("require(\"worker_threads\").parentPort.postMessage(5*5)",{eval:true}).on("message",console.log)'; try node-https '^200' $n -e 'fetch("https://nodejs.org/").then(r=>{console.log(r.status); process.exit()})'; try node-wasm '^3$' $n -e 'const b=Uint8Array.from([0,97,115,109,1,0,0,0,1,7,1,96,2,127,127,1,127,3,2,1,0,7,7,1,3,97,100,100,0,0,10,9,1,7,0,32,0,32,1,106,11]); WebAssembly.instantiate(b).then(m=>console.log(m.instance.exports.add(1,2)))'; fi

# ---- ffmpeg
if get ffmpeg.zip https://github.com/GyanD/codexffmpeg/releases/download/7.1/ffmpeg-7.1-essentials_build.zip && unzip -qoj $had/ffmpeg.zip '*/ffmpeg.exe' '*/ffprobe.exe'; then f="$r ffmpeg.exe -hide_banner -y"; needs ffmpeg ffmpeg.exe ffprobe.exe; try ffmpeg-version '^ffmpeg version 7' $r ffmpeg.exe -version; T=180 try ffmpeg-makes 'video:.*audio:' $f -f lavfi -i testsrc=size=320x240:rate=25 -f lavfi -i sine=440 -t 3 -c:v libx264 -c:a aac t.mp4; try ffprobe 'h264' $r ffprobe.exe -hide_banner t.mp4; T=180 try ffmpeg-turns 'video:' $f -i t.mp4 -vf scale=160:-2 -c:v libvpx-vp9 -an t.webm; try ffmpeg-picture 'video:' $f -i t.mp4 -frames:v 1 t.png; file t.png | grep -q 'PNG image data, 320 x 240' && good="$good ffmpeg-real-picture," || bad="$bad ffmpeg-real-picture"; cp t.png "$out/" 2>/dev/null; fi

# ---- .NET: its runtime as Microsoft publishes it (MIT license), and a program of ours
if get dotnet.zip https://builds.dotnet.microsoft.com/dotnet/Runtime/8.0.11/dotnet-runtime-8.0.11-win-x64.zip && mkdir -p dn && unzip -qo $had/dotnet.zip -d dn; then s=dn/shared/Microsoft.NETCore.App/8.0.11; needs dotnet dn/dotnet.exe dn/host/fxr/*/hostfxr.dll $s/hostpolicy.dll $s/coreclr.dll $s/clrjit.dll $s/System.*.Native.dll $s/clrgc.dll
  (cp -r "$here/net" net && cd net && DOTNET_CLI_TELEMETRY_OPTOUT=1 dotnet build -v q -o "$w/hello") > o.txt 2>&1 || { bad="$bad dotnet-build"; { echo "== the .NET program couldn't be built"; tail -c 1500 o.txt; } >> "$out/wrong.txt"; }
  d="env -u DOTNET_ROOT $r dn/dotnet.exe"; try dotnet-runtimes 'Microsoft.NETCore.App 8' $d --list-runtimes; try dotnet-hello 'hello from .NET 8' $d hello/hello.dll hello; T=120 try dotnet 'ALL RIGHT' $d hello/hello.dll; fi

echo "GOOD:$good"; echo "BAD:$bad"; { echo "GOOD:$good"; echo "BAD:$bad"; } > "$out/sum.txt"; [ -z "$bad" ]
