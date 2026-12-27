#!/usr/bin/env bash
# A work's VPN servers, for a test, in a container of Debian: OpenConnect (ocserv), IPsec (strongSwan: IKEv2 with a name and password, and with a
# shared key), L2TP over IPsec (the same strongSwan, and xl2tpd), PPTP. Everybody is sam, "correct horse" (without the space for PPP).
#   server.sh ADDRESS DIR      DIR gets ca.pem and "ready"
set -uo pipefail
me="$1" d="$2"; export DEBIAN_FRONTEND=noninteractive
apt-get update -qq >/dev/null
apt-get install -y -qq --no-install-recommends ocserv strongswan-swanctl charon-systemd strongswan-pki libstrongswan-standard-plugins libstrongswan-extra-plugins \
  libcharon-extra-plugins libcharon-extauth-plugins xl2tpd ppp iproute2 iptables procps openssl ca-certificates busybox > /tmp/apt.txt 2>&1 || { tail -5 /tmp/apt.txt; exit 1; }
apt-get install -y -qq pptpd > /tmp/apt2.txt 2>&1 || echo "no pptpd: $(tail -1 /tmp/apt2.txt)"
cd "$d"
openssl req -x509 -newkey rsa:2048 -nodes -days 30 -keyout /tmp/ca.key -out ca.pem -subj '/CN=The work CA' -addext basicConstraints=critical,CA:TRUE 2>/dev/null
openssl req -newkey rsa:2048 -nodes -keyout /tmp/s.key -out /tmp/s.csr -subj "/CN=vpn.work.test" 2>/dev/null
printf 'subjectAltName=DNS:vpn.work.test,IP:%s\nextendedKeyUsage=serverAuth\n' "$me" > /tmp/ext
openssl x509 -req -in /tmp/s.csr -CA ca.pem -CAkey /tmp/ca.key -CAcreateserial -days 30 -extfile /tmp/ext -out /tmp/s.pem 2>/dev/null
# what's only to be seen through a VPN: one page
ip link add work type dummy; ip addr add 10.66.0.1/32 dev work; ip link set work up
mkdir -p /srv/www; echo "only for the work" > /srv/www/index.html; busybox httpd -p 10.66.0.1:80 -h /srv/www
# OpenConnect
printf 'correct horse\ncorrect horse\n' | ocpasswd -c /etc/ocserv/passwd sam
cat > /etc/ocserv/ocserv.conf <<C
auth = "plain[passwd=/etc/ocserv/passwd]"
tcp-port = 443
udp-port = 443
run-as-user = nobody
run-as-group = daemon
socket-file = /run/ocserv-socket
server-cert = /tmp/s.pem
server-key = /tmp/s.key
isolate-workers = false
max-clients = 16
max-same-clients = 4
device = vpns
ipv4-network = 10.71.0.0
ipv4-netmask = 255.255.255.0
route = 10.66.0.1/255.255.255.255
cisco-client-compat = true
dtls-legacy = true
C
ocserv -f -d 2 -c /etc/ocserv/ocserv.conf > "$d/ocserv.log" 2>&1 &
# IPsec
cp ca.pem /etc/swanctl/x509ca/; cp /tmp/s.pem /etc/swanctl/x509/; cp /tmp/s.key /etc/swanctl/private/
cat > /etc/swanctl/swanctl.conf <<C
connections {
  eap { version = 2
    local_addrs = $me
    pools = people
    local { auth = pubkey
      certs = s.pem
      id = $me }
    remote { auth = eap-mschapv2
      eap_id = %any }
    children { all { local_ts = 10.66.0.1/32 } } }
  psk { version = 2
    local_addrs = $me
    pools = people
    local { auth = psk
      id = $me }
    remote { auth = psk }
    children { all { local_ts = 10.66.0.1/32 } } }
  l2tp { version = 1
    local_addrs = $me
    local { auth = psk
      id = $me }
    remote { auth = psk }
    children { l2tp { mode = transport
      local_ts = dynamic[udp/1701]
      remote_ts = dynamic[udp] } } }
}
pools { people { addrs = 10.72.0.0/24 } }
secrets {
  eap-sam { id = sam
    secret = "correct horse" }
  ike-all { secret = "a key that is shared by everybody" }
}
C
/usr/sbin/charon-systemd > "$d/charon.log" 2>&1 &
sleep 3; swanctl --load-all > "$d/swanctl.log" 2>&1; tail -3 "$d/swanctl.log"
# L2TP: only what came through IPsec gets there (as at a work)
iptables -A INPUT -p udp --dport 1701 -m policy --dir in --pol none -j DROP
cat > /etc/xl2tpd/xl2tpd.conf <<C
[global]
port = 1701
[lns default]
ip range = 10.73.0.10-10.73.0.50
local ip = 10.73.0.1
require chap = yes
refuse pap = yes
require authentication = yes
name = work
pppoptfile = /etc/ppp/options.work
length bit = yes
C
printf 'require-mschap-v2\nrefuse-pap\nmtu 1400\nmru 1400\nnoccp\nauth\nnodefaultroute\ndebug\nlogfile %s/ppp-l2tp.log\n' "$d" > /etc/ppp/options.work
printf 'sam * correcthorse *\n' > /etc/ppp/chap-secrets; chmod 600 /etc/ppp/chap-secrets
mkdir -p /run/xl2tpd; xl2tpd -D > "$d/xl2tpd.log" 2>&1 &
# PPTP
if command -v pptpd >/dev/null; then
  printf 'option /etc/ppp/options.pptp\nlocalip 10.74.0.1\nremoteip 10.74.0.10-50\n' > /etc/pptpd.conf
  printf 'name work\nrefuse-pap\nrefuse-chap\nrefuse-mschap\nrequire-mschap-v2\nrequire-mppe-128\nnodefaultroute\nlock\nnobsdcomp\ndebug\nlogfile %s/ppp-pptp.log\n' "$d" > /etc/ppp/options.pptp
  pptpd -f > "$d/pptpd.log" 2>&1 &
fi
# SSTP (a server in Python; its pppd is Debian's)
if apt-get install -y -qq python3-venv > /tmp/apt3.txt 2>&1 && python3 -m venv /opt/v && /opt/v/bin/pip -q install sstp-server > /tmp/pip.txt 2>&1; then
  printf 'name work\nrefuse-pap\nrefuse-chap\nrefuse-mschap\nrequire-mschap-v2\nnodefaultroute\nnoccp\nnobsdcomp\ndebug\nlogfile %s/ppp-sstp.log\n' "$d" > /etc/ppp/options.sstpd
  /opt/v/bin/sstpd -l "$me" -p 4443 -c /tmp/s.pem -k /tmp/s.key --local 10.75.0.1 --remote 10.75.0.0/24 --pppd-config /etc/ppp/options.sstpd > "$d/sstpd.log" 2>&1 &
else echo "no sstp server: $(tail -1 /tmp/pip.txt)"; fi
sleep 2; ss -lntup 2>/dev/null | awk 'NR>1{print $1,$5,$7}' | cut -c1-90; touch "$d/ready"; wait
