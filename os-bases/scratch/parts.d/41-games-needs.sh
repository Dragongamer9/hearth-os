# What Proton, Steam's scripts and gamescope call, put in only where no other part has yet (Python: the qt part; Xwayland:
# the session's part). On a branch with those parts this does nothing.
for b in python3.13 grep egrep fgrep sed gawk tar gzip gunzip zcat find xargs xz unxz zstd Xwayland xkbcomp; do
  if [ ! -e "$root/bin/$b" ] && [ -e "$sys/usr/bin/$b" ]; then cp -a "$sys/usr/bin/$b" "$root/bin/$b"; "$out/toolchain/bin/x86_64-hearth-linux-gnu-strip" "$root/bin/$b" 2>/dev/null || true; fi
done
for b in ps pgrep pkill free; do if [ ! -e "$root/bin/$b" ] && [ -e "$sys/usr/bin/$b" ]; then cp -a "$sys/usr/bin/$b" "$root/bin/$b"; fi; done
[ -e "$root/bin/awk" ] || { [ ! -e "$root/bin/gawk" ] || ln -s gawk "$root/bin/awk"; }
if [ -e "$root/bin/python3.13" ] && [ ! -e "$root/bin/python3" ]; then
  ln -s python3.13 "$root/bin/python3"; rm -rf "$root/usr/lib/python3.13"; cp -a "$sys/usr/lib/python3.13" "$root/usr/lib/"
  rm -rf "$root"/usr/lib/python3.13/{test,idlelib,tkinter,turtledemo,config-3.13*}
fi
# getopt: Steam's runtime reads its options with it
if [ ! -e "$root/bin/getopt" ] && [ -e "$sys/usr/bin/getopt" ]; then cp -a "$sys/usr/bin/getopt" "$root/bin/"; fi
# setsid: Steam's "Switch to Desktop" closes Steam and then gamescope from a process of its own (nimbus-mode); without it
# nothing happened, and Game Mode stayed.
if [ ! -e "$root/bin/setsid" ]; then cp -a "$sys/usr/bin/setsid" "$root/bin/"; fi
# nm-online: right after the PC starts, Game Mode waits a moment for Wi-Fi before Steam (nimbus-session); without it Steam came up offline.
if [ ! -e "$root/bin/nm-online" ]; then cp -a "$sys/usr/bin/nm-online" "$root/bin/"; fi
# a certificate list for Proton's and Steam's own downloads where the services part hasn't put one in
if [ ! -e "$root/etc/ssl/certs/ca-certificates.crt" ]; then mkdir -p "$root/etc/ssl/certs"; cp /etc/ssl/certs/ca-certificates.crt "$root/etc/ssl/certs/"; fi
