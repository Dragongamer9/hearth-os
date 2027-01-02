# Builds Hearth's apps (apps.list) into $sys/.apps. Sourced by parts.d/50-apps.sh, and by itself in scratch-apps-ui.yml, with
# $sys, $out, $here and cbuild (build.sh).
ap_repo="$(cd "$here/../.." && pwd)"
ap_strip="$out/toolchain/bin/x86_64-hearth-linux-gnu-strip"
ap_warn() { echo "::warning title=Apps::$*"; }
ap_kept="$sys/.apps"; mkdir -p "$ap_kept"
# What they're made from: hosts/hearth-*, and the files elsewhere that those put inside themselves (include_str! and the like),
# so a change to Mantel's QML or Firebox doesn't build every app again.
ap_sources() { local at="${1:-HEAD}"
  git -C "$ap_repo" ls-tree "$at" hosts/ | grep -P '\thosts/hearth'
  (cd "$ap_repo" && git grep -hE 'include(_str|_bytes)?!' "$at" -- 'hosts/hearth*/*.rs' | grep -oE '(linux/desktop|os/system_files|branding)/[A-Za-z0-9_/.-]+' | sort -u | sed 's#^linux/#hosts/linux/#' | xargs -r git ls-tree "$at" --)
}
# (and the words brand.py put in them, which no commit has)
ap_key="$( { ap_sources 2>/dev/null || echo "$RANDOM"; git -C "$ap_repo" diff HEAD -- hosts os/system_files branding; } | sha1sum | cut -c1-16)"
# zstd's static library is made for programs that aren't position independent; a crate that brings its own zstd would pick
# it up instead of its own (hearth-link didn't link). Nothing uses it.
rm -f "$sys/usr/lib/libzstd.a"
ap_web=no; [ -f "$sys/usr/lib/pkgconfig/webkit2gtk-4.1.pc" ] && ap_web=yes
ap_say() { { grep -A14 -E '^error' "$1" || tail -20 "$1"; } | head -40 | awk 'BEGIN{ORS="%0A"} {print}' | sed "s/^/::warning title=$2 didn't build::/"; echo; }
# Each app by its own word (app-keys.py), so a change to one app builds that one, not all of them (over an hour).
python3 "$here/apps/app-keys.py" > "$out/app-keys" 2>"$out/app-keys.log" || { ap_warn "app-keys.py: $(tail -1 "$out/app-keys.log")"; : > "$out/app-keys"; }
ap_word() { local k; k="$(awk -v b="$1" '$1==b{print $2}' "$out/app-keys")"; echo "${k:-$ap_key}"; }
# Those kept from the run that had one word for all of them are right as long as their own word is what it was then.
ap_before=d09278edfe6935c6e559acceeb455adadbcf8360; ap_old=""
if git -C "$ap_repo" fetch -q --depth=1 origin $ap_before 2>/dev/null && python3 "$here/apps/app-keys.py" $ap_before > "$out/app-keys-old" 2>/dev/null; then ap_old="$(ap_sources $ap_before | sha1sum | cut -c1-16)"; fi
ap_have() {
  [ -f "$ap_kept/$1" ] || return 1
  local from now; from="$(cat "$ap_kept/$1.from" 2>/dev/null)"; now="$(ap_word "$1")"
  [ "$from" = "$now" ] && return 0
  [ -n "$ap_old" ] && [ "$from" = "$ap_old" ] && [ "$(awk -v b="$1" '$1==b{print $2}' "$out/app-keys-old")" = "$now" ] && echo "$now" > "$ap_kept/$1.from"
}
ap_keep() { [ -x "$out/target-c/$CT/release/$1" ] && cp "$out/target-c/$CT/release/$1" "$ap_kept/$1" && { "$ap_strip" "$ap_kept/$1" 2>/dev/null || true; ap_word "$1" > "$ap_kept/$1.from"; }; }
ap_list() { grep -vE '^\s*(#|$)' "$here/apps/apps.list"; }
# The shared workspace in one go; when that fails, each on its own, so one that doesn't build leaves only itself out.
ap_ui=(); while read -r b _ p k _; do [ "$k" = ui ] && ! ap_have "$b" && ap_ui+=("$b:$p"); done < <(ap_list)
if [ ${#ap_ui[@]} -gt 0 ]; then
  ap_p=(); for x in $(printf '%s\n' "${ap_ui[@]#*:}" | sort -u); do ap_p+=(-p "$x"); done
  for x in "${ap_ui[@]}"; do rm -f "$out/target-c/$CT/release/${x%%:*}"; done     # (what's there after is what was built now: one that didn't build is missing, not old)
  cbuild "$ap_repo/hosts/hearth-ui/Cargo.toml" "${ap_p[@]}" > "$out/apps-ui.log" 2>&1 || {
    ap_say "$out/apps-ui.log" "Hearth's Rust apps together"
    for x in $(printf '%s\n' "${ap_ui[@]#*:}" | sort -u); do cbuild "$ap_repo/hosts/hearth-ui/Cargo.toml" -p "$x" > "$out/apps-$x.log" 2>&1 || ap_say "$out/apps-$x.log" "$x"; done; }
  for x in "${ap_ui[@]}"; do ap_keep "${x%%:*}" || true; done
fi
# The ones in folders of their own. A web view needs WebKitGTK, so those wait for it.
while read -r b dir p k _; do
  case "$k" in rust) ;; web) [ $ap_web = yes ] || continue ;; *) continue ;; esac
  ap_have "$b" && continue
  if [ "$(cat "$out/.apps-$dir" 2>/dev/null)" != "$ap_key" ]; then
    # (its own target folder isn't needed: the same one keeps what the apps share)
    while read -r x xd _; do [ "$xd" != "$dir" ] || ap_have "$x" || rm -f "$out/target-c/$CT/release/$x"; done < <(ap_list)
    cbuild "$ap_repo/hosts/$dir/Cargo.toml" > "$out/apps-$dir.log" 2>&1 || ap_say "$out/apps-$dir.log" "$dir"
    echo "$ap_key" > "$out/.apps-$dir"
  fi
  ap_keep "$b" || true
done < <(ap_list)
[ $ap_web = yes ] || ap_warn "WebKitGTK isn't built yet: Hearth's web-view apps (Terminal, Text, Photos, Player and the rest) are left out"
