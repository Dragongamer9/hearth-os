# Tab offers our commands by their new names only (/usr/share/brackhorn/names). The old ones still run when they're typed, and Tab after one
# (hearth-lo) puts the new name there. One that came later and has no new name, as an app's from the Store, is offered as it is. Everything else is
# as bash does it: paths, $NAME and ~somebody are left to it. Yours in ~/.bashrc comes after this. Sourced from /etc/bash.bashrc.
case $- in *i*) ;; *) return 0 2>/dev/null ;; esac
__brackhorn_names() {
  local w=$2 c old new how
  local -A is=()
  COMPREPLY=()
  case $w in */*|'~'*|'$'*|*[\*\?\[\`\"\'\\]*) compopt -o bashdefault -o default 2>/dev/null; return ;; esac
  while read -r old new how; do
    [ "$how" = theirs ] && new=brackhorn-${old#*-}
    is[$old]=$new
  done 2>/dev/null < "${__brackhorn_list:-/usr/share/brackhorn/names}"
  while IFS= read -r c; do
    case $c in __hearth*|__brackhorn*) continue ;; esac
    [ -n "${is[$c]-}" ] || { COMPREPLY+=("$c"); continue; }
    # (an old name: the new one, when the old one was being typed)
    case $w in hearth-*|nimbus-*|hearthf*) type -t -- "${is[$c]}" >/dev/null && COMPREPLY+=("${is[$c]}") ;; esac
  done < <(compgen -c -- "$w" | sort -u)
  # (none of that name: a folder here, as bash does)
  [ ${#COMPREPLY[@]} -gt 0 ] || { compopt -o filenames 2>/dev/null; mapfile -t COMPREPLY < <(compgen -d -- "$w"); }
}
complete -I -F __brackhorn_names
complete -E -F __brackhorn_names
