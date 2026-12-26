# A pretend hearthos.fun (and others) for the tests of updates: https with a certificate made here, on this machine's port 443, which a
# virtual PC reaches as 10.0.2.2. Sourced after vm.sh.   web_up FOLDER NAME...   ($w/ca.pem, $w/web.log; the server is badnet.py)
web_up() {
  local web="$1" n names=""; shift; for n in "$@"; do names+="${names:+,}DNS:$n"; done
  openssl req -x509 -newkey rsa:2048 -nodes -keyout "$w/ca.key" -out "$w/ca.pem" -days 3 -subj '/CN=Test CA' -addext 'basicConstraints=critical,CA:TRUE' 2>/dev/null
  openssl req -newkey rsa:2048 -nodes -keyout "$w/web.key" -out "$w/web.csr" -subj "/CN=$1" 2>/dev/null
  openssl x509 -req -in "$w/web.csr" -CA "$w/ca.pem" -CAkey "$w/ca.key" -CAcreateserial -days 3 -out "$w/web.pem" -extfile <(echo "subjectAltName=$names") 2>/dev/null
  rm -f "$w/web.log"; : > "$w/web.log"
  # (port 443 is only root's; the server isn't: a small door in front of it)
  python3 "$here/install/test/badnet.py" "$web" "$w/web.pem" "$w/web.key" 8443 "$w/web.log" > "$w/web.out" 2>&1 & server=$!
  sudo sysctl -qw net.ipv4.ip_unprivileged_port_start=443
python3 - <<'P' &
import socket, threading
def go(a, b):
    try:
        while d := a.recv(1 << 16): b.sendall(d)
    except OSError: pass
    for s in (a, b):
        try: s.shutdown(socket.SHUT_RDWR)
        except OSError: pass
l = socket.create_server(('127.0.0.1', 443))
while True:
    c, _ = l.accept(); s = socket.create_connection(('127.0.0.1', 8443))
    threading.Thread(target=go, args=(c, s), daemon=True).start(); threading.Thread(target=go, args=(s, c), daemon=True).start()
P
  door=$!; trap 'kill $server $door 2>/dev/null' EXIT; sleep 2; grep -q ready "$w/web.out" || fail "the pretend server: $(cat "$w/web.out")"
}
