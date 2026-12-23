# After every part: programs, libraries and what they read are readable by the person, not only by root (a Python module copied
# with its builder's private rights stopped Mantel's controller helper). Sourced by build.sh. /etc keeps its own rights.
n="$(find "$root/usr" "$root/bin/" \( -type f ! -perm -o=r ! -perm /6000 -o -type d ! -perm -o=rx \) ! -path "$root/usr/share/polkit-1/rules.d*" 2>/dev/null | tee "$out/unreadable.log" | wc -l)"
if [ "$n" -gt 0 ]; then
  tr '\n' '\0' < "$out/unreadable.log" | xargs -0 chmod go+rX
  echo "::notice title=Readable::$n files and folders only root could read are readable now, such as $(head -3 "$out/unreadable.log" | sed "s#$root##" | tr '\n' ' ')"
fi
