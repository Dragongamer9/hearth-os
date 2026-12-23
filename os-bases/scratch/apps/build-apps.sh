# Builds Hearth's apps (apps.list) into $sys/.apps. Sourced by parts.d/50-apps.sh, and by itself in scratch-apps-ui.yml, with
# $sys, $out, $here and cbuild (build.sh).
ap_repo="$(cd "$here/../.." && pwd)"
ap_strip="$out/toolchain/bin/x86_64-hearth-linux-gnu-strip"
ap_warn() { echo "::warning title=Apps::$*"; }
ap_kept="$sys/.apps"; mkdir -p "$ap_kept"
# What they're made from: hosts/hearth-*, and the files elsewhere that those put inside themselves (include_str! and the like),
# so a change to Mantel's QML or Firebox doesn't build every app again.
ap_sources() {
  git -C "$ap_repo" ls-tree HEAD hosts/ | grep -P '\thosts/hearth'
  (cd "$ap_repo" && git grep -hE 'include(_str|_bytes)?!' HEAD -- 'hosts/hearth*/*.rs' | grep -oE '(linux/desktop|os/system_files|branding)/[A-Za-z0-9_/.-]+' | sort -u | sed 's#^linux/#hosts/linux/#' | xargs -r git ls-tree HEAD --)
}
ap_key="$( { ap_sources 2>/dev/null || echo "$RANDOM"; } | sha1sum | cut -c1-16)"
ap_all="$(git -C "$ap_repo" rev-parse HEAD:hosts 2>/dev/null | cut -c1-16)"   # (the way they were marked before: everything in hosts/)
# zstd's static library is made for programs that aren't position independent; a crate that brings its own zstd would pick
# it up instead of its own (hearth-link didn't link). Nothing uses it.
rm -f "$sys/usr/lib/libzstd.a"
ap_web=no; [ -f "$sys/usr/lib/pkgconfig/webkit2gtk-4.1.pc" ] && ap_web=yes
ap_say() { { grep -A14 -E '^error' "$1" || tail -20 "$1"; } | head -40 | awk 'BEGIN{ORS="%0A"} {print}' | sed "s/^/::warning title=$2 didn't build::/"; echo; }
ap_have() { [ -f "$ap_kept/$1" ] || return 1; case "$(cat "$ap_kept/$1.from" 2>/dev/null)" in "$ap_key") ;; "$ap_all") echo "$ap_key" > "$ap_kept/$1.from" ;; *) return 1 ;; esac; }
ap_keep() { [ -x "$out/target-c/$CT/release/$1" ] && cp "$out/target-c/$CT/release/$1" "$ap_kept/$1" && { "$ap_strip" "$ap_kept/$1" 2>/dev/null || true; echo "$ap_key" > "$ap_kept/$1.from"; }; }
ap_list() { grep -vE '^\s*(#|$)' "$here/apps/apps.list"; }
# The shared workspace in one go; when that fails, each on its own, so one that doesn't build leaves only itself out.
ap_ui=(); while read -r b _ p k _; do [ "$k" = ui ] && ! ap_have "$b" && ap_ui+=("$b:$p"); done < <(ap_list)
if [ ${#ap_ui[@]} -gt 0 ]; then
  ap_p=(); for x in $(printf '%s\n' "${ap_ui[@]#*:}" | sort -u); do ap_p+=(-p "$x"); done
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
    cbuild "$ap_repo/hosts/$dir/Cargo.toml" > "$out/apps-$dir.log" 2>&1 || ap_say "$out/apps-$dir.log" "$dir"
    echo "$ap_key" > "$out/.apps-$dir"
  fi
  ap_keep "$b" || true
done < <(ap_list)
[ $ap_web = yes ] || ap_warn "WebKitGTK isn't built yet: Hearth's web-view apps (Terminal, Text, Photos, Player and the rest) are left out"
