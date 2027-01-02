# The last part: every command of ours has its new name too (names.list): hearth-log is brackhorn-log as well. Nothing is renamed or moved, and nothing
# in the system starts anything by a new name yet: a system from before needs nothing of this. Sourced by build.sh with $root and $here; what it
# did is in /usr/share/brackhorn/names (old, new, how), which tests.d/36-names.sh reads.
nm_mark='# (a new name for a program that goes by its old one: names.list)'
nm_list() { awk -v k="$1" '$1==k {print $2}' "$here/names.list"; }
nm_theirs=" $(nm_list theirs | tr '\n' ' ')"; nm_still=" $(nm_list still | tr '\n' ' ')"
# What has to run under its old name: what the list says, the apps that stay open, a name that's only a link to another program, and a program that
# has such names (the clock is also the calendar, and both look at how they were called).
nm_run=" $(nm_list run | tr '\n' ' ') $(awk '!/^#/ && $5=="bin" {print $1}' "$here/apps/apps.list" | tr '\n' ' ') "
for f in "$root"/bin/* "$root"/sbin/*; do
  [ -L "$f" ] || continue; n="${f##*/}"; t="$(readlink "$f")"; t="${t##*/}"
  if [ "$t" != "$n" ]; then nm_run+="$t "; case "$n" in hearth-*|nimbus-*) nm_run+="$n " ;; esac; fi
done
mkdir -p "$root/usr/share/brackhorn"; : > "$root/usr/share/brackhorn/names"; nm_bad=""
for f in "$root"/bin/hearth-* "$root"/bin/nimbus-* "$root"/bin/hearthfetch "$root"/bin/nimbus; do
  [ -e "$f" ] || [ -L "$f" ] || continue
  n="${f##*/}"; w="$(awk -v n="$n" '$1=="name" && $2==n {print $3}' "$here/names.list")"; w="${w:-brackhorn-${n#*-}}"
  if [[ "$nm_theirs" == *" ${w#brackhorn-} "* ]]; then echo "$n - theirs" >> "$root/usr/share/brackhorn/names"; continue; fi
  to="$root/bin/$w"
  # (somebody else's program of that name, or two old ones that would share a new one: that has to be said in the list)
  if { [ -e "$to" ] || [ -L "$to" ]; } && ! { [ -L "$to" ] && [ "$(readlink "$to")" = "$n" ]; } && ! grep -qsF "$nm_mark" "$to"; then nm_bad+=" $w($n)"; continue; fi
  if [ -x "$root/usr/lib/brackhorn/$w" ]; then nm_bad+=" $w(the desktop's too)"; continue; fi
  if grep -q " $w " "$root/usr/share/brackhorn/names"; then nm_bad+=" $w($n, twice)"; continue; fi
  rm -f "$to"
  if [[ "$nm_run" == *" $n "* ]]; then
    printf '#!/bin/sh\n%s\nexec /bin/%s "$@"\n' "$nm_mark" "$n" > "$to"; chmod 755 "$to"; echo "$n $w run" >> "$root/usr/share/brackhorn/names"
  else ln -s "$n" "$to"; echo "$n $w link" >> "$root/usr/share/brackhorn/names"; fi
done
[ -z "$nm_bad" ] || { echo "error: new names that are taken already (names.list: give them another):$nm_bad"; exit 1; }
# The names Brackhorn Desktop has: typed in Terminal, they open its programs.
for w in $nm_theirs; do
  [[ "$nm_still" == *" $w "* ]] && continue
  if [ -x "$root/usr/lib/brackhorn/brackhorn-$w" ]; then ln -sfn "../usr/lib/brackhorn/brackhorn-$w" "$root/bin/brackhorn-$w"
  elif [ -d "$root/usr/lib/brackhorn" ]; then echo "error: names.list says brackhorn-$w is the desktop's, and it has none"; exit 1; fi
done
# Tab in Terminal offers only the new ones.
install -Dm644 "$here/session/names.bash" "$root/usr/share/brackhorn/names.bash"
grep -qs brackhorn/names.bash "$root/etc/bash.bashrc" || printf '%s\n' '# Tab offers our commands by their new names' '[ -r /usr/share/brackhorn/names.bash ] && . /usr/share/brackhorn/names.bash' >> "$root/etc/bash.bashrc"
echo "::notice title=New names::$(grep -c ' link$' "$root/usr/share/brackhorn/names") links, $(grep -c ' run$' "$root/usr/share/brackhorn/names") that run under their old name; the desktop's own: $(grep ' theirs$' "$root/usr/share/brackhorn/names" | cut -d' ' -f1 | tr '\n' ' ')"
