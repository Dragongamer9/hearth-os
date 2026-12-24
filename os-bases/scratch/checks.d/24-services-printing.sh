# Printing and names on the home network, inside the started system, with a pretend printer on a network of its own.
bad=0
ok() { echo "ok: $*"; }
no() { echo "WRONG: $*"; bad=1; }
has() { case "$1" in *"$2"*) return 0 ;; esac; return 1; }
wait_for() { local n="$1"; shift; while [ "$n" -gt 0 ]; do "$@" >/dev/null 2>&1 && return 0; sleep 1; n=$((n - 1)); done; return 1; }
pid_of() { local d; for d in /proc/[0-9]*; do [ "$(cat "$d/comm" 2>/dev/null)" = "$1" ] && { echo "${d#/proc/}"; return 0; }; done; return 1; }
T=/tmp/24-services-printing; mkdir -p $T
. /usr/lib/hearth-test/street.sh
case "$(cat /proc/cmdline)" in *hearth.test.services=*) echo "left to 21-services-kept"; exit 0 ;; esac

# --- which names servers are asked (what Settings and Task Manager show)
d="$(resolvectl dns 2>&1)"; n="$(cat /etc/resolv.conf)"; n="${n#*nameserver }"; n="${n%%[!0-9a-f:.]*}"
[ -n "$n" ] && has "$d" "$n" && ok "resolvectl dns: $(echo "$d" | tr '\n' ' ')" || no "resolvectl dns said: $d (resolv.conf: $n)"

# --- printing: nothing of it runs until somebody asks
[ -S /run/cups/cups.sock ] && ! pid_of cupsd >/dev/null && ok "CUPS isn't running, and its socket waits" || no "at rest: $(ls -la /run/cups 2>&1 | tail -2), cupsd: $(pid_of cupsd)"
lpstat -r 2>&1 | { read -r l; has "$l" "is running"; } && pid_of cupsd >/dev/null && ok "asked, it starts" || no "lpstat -r: $(lpstat -r 2>&1) · $(tail -5 /run/log/printing.log 2>&1)"
s="$(ss -Hlntu 2>&1)"; has "$s" ":631 " && no "CUPS listens on the network" || ok "and still nothing listens to the network"
s="$(cat "/proc/$(pid_of cupsd)/status" 2>&1)"; c="${s##*CapBnd:	}"; c="${c%%[!0-9a-f]*}"; has "$s" "NoNewPrivs:	1" && [ "$c" != 000001ffffffffff ] && ok "cupsd has only the rights $c" || no "cupsd has every right ($c)"

if lane_up > $T/lane; then
  [ "$(getent hosts street-printer.local | { read -r a _; echo "$a"; })" = 10.78.0.2 ] && ok "street-printer.local is found by every program (the firewall on)" || no "street-printer.local: $(getent hosts street-printer.local 2>&1) · $(cat $T/announce.log)"
  # Names a network of its own answers for, the way Hearth Link asks for them (.hearth), and every other name as before.
  ip netns exec lane dnsmasq --no-daemon --conf-file=/dev/null --no-resolv --no-hosts --user=root --port=5354 --listen-address=10.78.0.2 --bind-interfaces --address=/desk.hearth/10.77.0.44 >$T/names.log 2>&1 & names=$!
  sleep 1; resolvectl dns lane0 10.78.0.2:5354 && resolvectl domain lane0 '~hearth' && resolvectl default-route lane0 no
  [ "$(getent ahostsv4 desk.hearth | { read -r a _; echo "$a"; })" = 10.77.0.44 ] && ! getent hosts other.hearth >/dev/null && getent hosts github.com >/dev/null && has "$(resolvectl dns)" 10.78.0.2:5354 && ok "Hearth Link's names are asked where Hearth Link says" || no ".hearth names: $(getent ahostsv4 desk.hearth 2>&1) · $(resolvectl dns 2>&1 | tr '\n' ' ') · $(getent hosts github.com) · $(tail -3 $T/names.log)"
  resolvectl revert lane0; getent hosts desk.hearth >/dev/null && no ".hearth names are still asked after it's off" || ok "and not once it's off"; kill $names
  b="$(date +%s)"; getent hosts nobody-here.local >/dev/null && no "a name nobody has was found" || ok "a .local name nobody has isn't, after $(( $(date +%s) - b )) s"
  lpinfo -l -v --timeout 8 > $T/found 2>&1; has "$(cat $T/found)" "Den Printer 2.0" && has "$(cat $T/found)" "ipp://street-printer.local:8631/ipp/print" && ok "the printer on the network is found" || no "lpinfo -v: $(tr '\n' ' ' < $T/found | cut -c1-500) · $(hearth-find 2>&1 | head -3)"
  lpadmin -p Den -E -v ipp://street-printer.local:8631/ipp/print -m everywhere -o printer-is-shared=false > $T/add 2>&1 && has "$(lpstat -p Den 2>&1)" idle && ok "it's added without a driver" || no "lpadmin: $(cat $T/add) · $(lpstat -p 2>&1 | head -3) · $(tail -4 /var/log/cups/error_log 2>&1)"
  printf 'Printed by Hearth\n' > $T/page.txt
  papers() { local f n=0; for f in "$T"/spool/*; do [ -f "$f" ] && [ -s "$f" ] && n=$((n + 1)); done; echo $n; }
  one() { [ "$(papers)" -ge "$1" ]; }
  lp -d Den $T/page.txt > $T/lp 2>&1; wait_for 45 one 1 && ok "a page of text is printed ($(ls $T/spool | head -2 | tr '\n' ' '))" || no "printing text: $(cat $T/lp) · $(lpstat -o 2>&1) · $(lpstat -l -p Den 2>&1 | head -3) · $(tail -6 /var/log/cups/error_log 2>&1) · $(tail -3 $T/printer.log)"
  # A PDF, which is what programs print.
  cupsfilter -p /etc/cups/ppd/Den.ppd -m application/pdf $T/page.txt > $T/page.pdf 2>$T/f; has "$(head -c 5 $T/page.pdf | tr -d '\0')" "%PDF" && ok "text becomes a PDF" || no "cupsfilter: $(tail -3 $T/f)"
  lp -d Den -n 1 -o media=na_letter_8.5x11in $T/page.pdf > $T/lp 2>&1; wait_for 45 one 2 && ok "a PDF is printed, US Letter" || no "printing a PDF: $(cat $T/lp) · $(lpstat -l -p Den 2>&1 | head -3) · $(tail -6 /var/log/cups/error_log 2>&1)"
  empty() { ! has "$(lpstat -o 2>&1)" "Den-"; }; wait_for 30 empty
  has "$(lpstat -o 2>&1)" "Den-" && no "still in the queue: $(lpstat -o)" || ok "the queue is empty again"
  kill "$(cat $T/printer.pid)"; lp -d Den $T/page.txt >/dev/null 2>&1; sleep 3; has "$(lpstat -o 2>&1)" "Den-" && ok "a printer that's off: the page waits in the queue" || no "a printer that's off: $(lpstat -o 2>&1)"
  cancel -a Den; lpadmin -x Den && ! has "$(lpstat -p 2>&1)" "printer Den" && ok "it can be removed" || no "removing: $(lpstat -p 2>&1)"
  lane_down
else no "the pretend printer: $(cat $T/lane)"; fi
gone() { ! pid_of cupsd; }
wait_for 160 gone && [ -S /run/cups/cups.sock ] && ok "CUPS ended by itself when nobody needed it" || no "CUPS still runs: $(ls /var/spool/cups | tr '\n' ' ') $(ss -Hxp | while read -r l; do case "$l" in *cups*) echo "$l" ;; esac; done | head -5)"
[ $bad = 0 ] && echo "all right"
exit $bad
