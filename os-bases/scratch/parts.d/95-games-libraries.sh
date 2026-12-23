# The list of every library, 64-bit and 32-bit (ld.so.cache), after every part has put its own in: Steam's box asks it
# which graphics drivers to bring along. Made by this machine's ldconfig, the same glibc as Hearth's.
printf '/usr/lib\n/usr/lib32\n' > "$root/etc/ld.so.conf"
/sbin/ldconfig -r "$root" -C /etc/ld.so.cache -f /etc/ld.so.conf 2>"$out/ldconfig.log" || { echo "error: ldconfig: $(tail -3 "$out/ldconfig.log")"; exit 1; }
n64="$(/sbin/ldconfig -r "$root" -C /etc/ld.so.cache -p | grep -c 'x86-64' || true)"; n32="$(/sbin/ldconfig -r "$root" -C /etc/ld.so.cache -p | grep -vc 'x86-64' || true)"
echo "::notice title=Libraries::$n64 for 64-bit programs, $n32 for 32-bit"
