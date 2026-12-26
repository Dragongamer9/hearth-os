# hearth_rust.py's twin for the helpers that are shell scripts: `. hearth_rust.sh; hearth_rust FOLDER NAME "$@"` becomes
# the Rust one when it's there and healthy, else comes back (docs/RUST-MOVE.md).
hearth_rust() {
  hr_dir=$1; hr_name=$2; shift 2
  hr_skip=${HEARTH_HELPERS_SKIP:-}; unset HEARTH_HELPERS_SKIP
  if [ "$hr_skip" = "$hr_name" ] || [ "${HEARTH_HELPERS:-}" = python ]; then return 0; fi
  hr_bin=${HEARTH_HELPERS_BIN:-$hr_dir/hearth-helpers}
  [ -f "$hr_bin" ] && [ -x "$hr_bin" ] || return 0
  hr_s=$(stat -L -c '%s %.9Y' "$hr_bin" 2>/dev/null) || return 0
  hr_s=${hr_s%.*}${hr_s##*.}
  hr_notes=${XDG_RUNTIME_DIR:+$XDG_RUNTIME_DIR/hearth/helpers-rust}
  [ "$(id -u)" = 0 ] && hr_notes=/run/hearth-helpers-rust
  hr_failed=""; hr_stamp=""; hr_names=""
  if [ -n "$hr_notes" ]; then
    [ -r "$hr_notes/$hr_name.failed" ] && hr_failed=$(cat "$hr_notes/$hr_name.failed")
    [ "$hr_failed" = "$hr_s" ] && return 0
    [ -r "$hr_notes/checked" ] && { read -r hr_stamp; read -r hr_names; } < "$hr_notes/checked"
  fi
  if [ "$hr_stamp" != "$hr_s" ]; then
    hr_names=$(timeout 3 "$hr_bin" --check 2>/dev/null </dev/null) || return 0
    case $hr_names in 'hearth-helpers ok '*) hr_names=${hr_names#hearth-helpers ok } ;; *) hr_names="" ;; esac
    if [ -n "$hr_notes" ] && mkdir -p "$hr_notes" 2>/dev/null; then   # asked once for each copy
      printf '%s\n%s' "$hr_s" "$hr_names" 2>/dev/null > "$hr_notes/checked.$$" && mv -f "$hr_notes/checked.$$" "$hr_notes/checked" 2>/dev/null
    fi
  fi
  case " $hr_names " in *" $hr_name "*) ;; *) return 0 ;; esac
  hr_sep=$(printf '\037')
  # Under its own name: hearth-helpers reads it from its first argument too.
  HEARTH_PY_FALLBACK="/bin/sh$hr_sep$hr_dir/$hr_name" exec "$hr_bin" "$hr_dir/$hr_name" "$@"
}
