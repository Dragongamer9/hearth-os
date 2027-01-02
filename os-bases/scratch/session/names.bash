# Tab offers our commands by their new names only. The old ones still run when they're typed, and Tab after one (hearth-lo) puts the new name there.
# Everything else is as bash does it: paths, $NAME and ~somebody are left to it. Yours in ~/.bashrc comes after this. Sourced from /etc/bash.bashrc.
case $- in *i*) ;; *) return 0 2>/dev/null ;; esac
__brackhorn_names() {
  local w=$2 c
  COMPREPLY=()
  case $w in
    */*|'~'*|'$'*|*[\*\?\[\`\"\'\\]*) compopt -o bashdefault -o default 2>/dev/null; return ;;
    hearth-*|nimbus-*) w=brackhorn-${w#*-} ;;
  esac
  while IFS= read -r c; do
    case $c in hearth|hearth-*|hearthfetch|nimbus|nimbus-*|__hearth*|__brackhorn*) ;; *) COMPREPLY+=("$c") ;; esac
  done < <(compgen -c -- "$w" | sort -u)
  # (none of that name: a folder here, as bash does. Never what was left out)
  [ ${#COMPREPLY[@]} -gt 0 ] || { compopt -o filenames 2>/dev/null; mapfile -t COMPREPLY < <(compgen -d -- "$2"); }
}
complete -I -F __brackhorn_names
complete -E -F __brackhorn_names
