# Hearth's terminal speaks C:\ (1.11): the common Windows commands, and C:\, D:\ … paths, in any interactive bash
# (Hearth Terminal included). Linux commands and paths keep working as always; nothing here changes a file by itself
# (del, rd /s and move ask first, like cp -i / rm -i). Turn it off for yourself with HEARTH_WINDOWS_COMMANDS=0 in
# ~/.bashrc (before this is read) or with `unset -f dir copy del` and so on. Sourced from /etc/bash.bashrc.
[ -n "${PS1:-}" ] || return 0 2>/dev/null
[ "${HEARTH_WINDOWS_COMMANDS:-1}" = 0 ] && return 0 2>/dev/null
# Settings › System › Drives & folders › Terminal speaks C:\ (files.json "terminalWindows": false turns it off).
grep -qs '"terminalWindows": *false' "${XDG_CONFIG_HOME:-$HOME/.config}/nimbus/files.json" && return 0 2>/dev/null

__hearth_letters=/usr/share/nimbus/desktop/shell/hearth_drive_letters.py
# A Windows path (C:\Users\me, d:/Games, C:) as the real one; anything else as it is.
__hearth_win() {
  local p=$1
  case "$p" in
    [A-Za-z]:|[A-Za-z]:[\\/]*) ;;
    *) printf '%s' "$p"; return 0 ;;
  esac
  # Hearth from scratch: hearth-win, in Rust, knows C:\, the drive letters and %APPDATA% itself.
  if command -v hearth-win >/dev/null 2>&1; then
    hearth-win real "$p" || true
    return 0
  fi
  local L=${p:0:1}; L=${L^^}
  if [ "$L" = C ]; then
    python3 "$__hearth_letters" c-path "$p" 2>/dev/null | python3 -c 'import json,sys
r=json.load(sys.stdin); p=r.get("path") or ""
print(p if p.startswith("/") else "", end="")' || true
    return 0
  fi
  local root rest
  root=$(python3 "$__hearth_letters" show 2>/dev/null | python3 -c 'import json,sys
d=json.load(sys.stdin).get("letters") or {}
L=sys.argv[1]
items = d.values() if isinstance(d, dict) else d
for v in items:
    if isinstance(v, dict) and str(v.get("letter","")).upper().rstrip(":") == L:
        print(v.get("mount") or v.get("path") or "", end=""); break' "$L")
  [ -n "$root" ] || { printf '%s' "$p"; return 0; }
  rest=${p:2}; rest=${rest//\\//}
  printf '%s%s' "$root" "$rest"
}
__hearth_args() {  # every argument that looks like a Windows path, made real; one per line (NUL-free names only)
  local a; for a in "$@"; do __hearth_win "$a"; printf '\n'; done
}
__hearth_run() {  # __hearth_run CMD ARGS…: the Windows paths among ARGS made real
  local cmd=$1; shift
  local -a out=(); local a r
  # (a name with \ that isn't from a letter: here\there)
  for a in "$@"; do
    case "$a" in *\\*) case "$a" in [A-Za-z]:*) ;; *) [ -e "$a" ] || a=${a//\\//} ;; esac ;; esac
    r=$(__hearth_win "$a")
    if [ -z "$r" ]; then echo "The system cannot find the path specified: $a" >&2; return 1; fi
    out+=("$r")
  done
  "$cmd" "${out[@]}"
}

# What was typed, for C:\Users\me without quotes: the shell takes every \ away before a command sees it, and splits a name with a space in
# it, but the line is still in its history. __said: the words as typed, when they're the same ones apart from the \; __rest: all after the
# command. Only for one plain command on a line (nothing with quotes, $, *, |, ; or & in it: those do what they always do).
__hearth_said() {  # __hearth_said COMMAND ARGS…
  __said=("${@:2}"); __rest=
  case $- in *i*) ;; *) return 0 ;; esac
  local cmd=$1 line; shift
  line=$(HISTTIMEFORMAT='' builtin history 1 2>/dev/null)
  [[ $line =~ ^\ *[0-9]+\*?\ +(.*)$ ]] || return 0
  line=${BASH_REMATCH[1]}
  [[ $line == "$cmd "* && $line == *\\* && $line != *[\"\'\$\`\;\&\|\<\>\*\?\(\)\{\}\~#]* ]] || return 0
  local rest=${line#"$cmd"} given="$*"
  while [[ $rest == ' '* ]]; do rest=${rest# }; done
  while [[ $rest == *' ' ]]; do rest=${rest% }; done
  # (the same words, or the history's last line is another one)
  local a=${rest//\\/}; a=${a// /}; given=${given//\\/}; given=${given// /}
  [ "$a" = "$given" ] || return 0
  __rest=$rest
  local -a w; IFS=' ' read -r -a w <<< "$rest"
  [ ${#w[@]} = $# ] && __said=("${w[@]}")
  return 0
}

cd() {
  local -a __said; local __rest
  __hearth_said cd "$@"
  case "$__rest" in
    [A-Za-z]:|[A-Za-z]:\\*) set -- "$__rest" ;;
    *\\*) [ -d "${__rest//\\//}" ] && set -- "$__rest" ;;
  esac
  if [ $# -eq 1 ]; then
    case "$1" in
      [A-Za-z]:|[A-Za-z]:[\\/]*) local r; r=$(__hearth_win "$1"); [ -n "$r" ] || { echo "The system cannot find the path specified." >&2; return 1; }; builtin cd -- "$r"; return ;;
      \\) builtin cd /; return ;;
      *\\*) builtin cd -- "${1//\\//}"; return ;;
    esac
  fi
  builtin cd "$@"
}
eval 'cd..() { cd ..; }' 2>/dev/null    # Windows lets you leave out the space
for __l in C D E F G H I J K L M N O P Q R S T U V W X Y Z; do   # D: on its own goes there
  eval "$__l:() { cd '$__l:\\'; }; ${__l,}:() { cd '$__l:\\'; }" 2>/dev/null
done; unset __l
# 4,211
__hearth_commas() { local n=$1 o=; while [ ${#n} -gt 3 ]; do o=",${n: -3}$o"; n=${n:0:${#n}-3}; done; printf '%s%s' "$n" "$o"; }
# One folder the way Windows lists it: when it changed, <DIR> or the size, the name (folders first, in blue).
__hearth_list() {  # __hearth_list HIDDEN FILE…
  local hidden=$1 f name kind size when blue= plain=; shift
  [ -t 1 ] && { blue=$'\e[94m'; plain=$'\e[0m'; }
  local -a dirs=() files=()
  for f in "$@"; do
    name=${f##*/}
    case "$name" in .|..) continue ;; esac
    [ -e "$f" ] || [ -L "$f" ] || continue
    IFS='|' read -r kind size when < <(stat -L -c '%F|%s|%Y' -- "$f" 2>/dev/null || stat -c '%F|%s|%Y' -- "$f" 2>/dev/null)
    printf -v when '%(%m/%d/%Y  %I:%M %p)T' "${when:-0}"
    if [ "$kind" = directory ]; then dirs+=(" $when  <DIR>   $blue$name$plain"); else printf -v size '%8s' "$(__hearth_commas "${size:-0}")"; files+=(" $when $size  $name"); fi
  done
  [ $((${#dirs[@]} + ${#files[@]})) -gt 0 ] && printf '%s\n' "${dirs[@]}" ${files[@]+"${files[@]}"} | { while IFS= read -r f; do [ -n "$f" ] && printf '%s\n' "$f"; done; }
  return 0
}
dir() {
  local -a __said; local __rest
  __hearth_said dir "$@"
  # (one name with spaces in it)
  case "$__rest" in */[a-zA-Z]|*/[a-zA-Z]\ *) set -- "${__said[@]}" ;; ?*) set -- "$__rest" ;; *) set -- "${__said[@]}" ;; esac
  local -a flags=() paths=(); local a hidden=
  for a in "$@"; do
    case "${a,,}" in
      /a|/ah) hidden=1 ;;
      /s) flags=(-lhR --group-directories-first) ;;
      /w) flags=(-C --group-directories-first) ;;
      /b) flags=(-1) ;;
      /o*|/p|/q) ;;
      *) paths+=("$a") ;;
    esac
  done
  if [ ${#flags[@]} -gt 0 ]; then [ -z "$hidden" ] || flags+=(-A); __hearth_run ls "${flags[@]}" "${paths[@]}"; return; fi
  [ ${#paths[@]} -gt 0 ] || paths=(.)
  local r status=0; local -a loose=() all
  for a in "${paths[@]}"; do
    case "$a" in *\\*) case "$a" in [A-Za-z]:*) ;; *) a=${a//\\//} ;; esac ;; esac
    r=$(__hearth_win "$a")
    if [ -d "$r" ]; then
      [ ${#paths[@]} = 1 ] || printf '\n %s\n\n' "$a"
      if [ -n "$hidden" ]; then all=("${r%/}"/.* "${r%/}"/*); else all=("${r%/}"/*); fi
      __hearth_list "$hidden" "${all[@]}"
    elif [ -n "$r" ] && { [ -e "$r" ] || [ -L "$r" ]; }; then loose+=("$r")
    else echo "File Not Found: $a" >&2; status=1; fi
  done
  [ ${#loose[@]} = 0 ] || __hearth_list "$hidden" "${loose[@]}"
  return $status
}
copy()   {
  local -a __said a=(); local __rest x how=-i
  __hearth_said copy "$@"
  for x in "${__said[@]}"; do case "${x,,}" in /y) how=-f ;; /-y|/v|/b) ;; *) a+=("$x") ;; esac; done
  # (one name alone is copied here, as on Windows)
  [ ${#a[@]} = 1 ] && a+=(.)
  __hearth_run cp "$how" "${a[@]}" || return
  local n=$((${#a[@]} - 1))
  if [ $n = 1 ]; then echo "        1 file copied."; else echo "        $n files copied."; fi
}
xcopy()  { local -a a=(); for x in "$@"; do case "${x,,}" in /s|/e|/i|/y|/h|/q) ;; *) a+=("$x");; esac; done; __hearth_run cp -ri "${a[@]}"; }
robocopy() { __hearth_run rsync -a --info=progress2 "${1%\\}/" "$2"; }
move() { local -a __said; local __rest; __hearth_said move "$@"; __hearth_run mv -i "${__said[@]}"; }
ren() { local -a __said; local __rest; __hearth_said ren "$@"; __hearth_run mv -i "${__said[@]}"; }
rename() { local -a __said; local __rest; __hearth_said rename "$@"; __hearth_run mv -i "${__said[@]}"; }
del()    { local -a __said; local __rest; __hearth_said del "$@"; local -a a=(); for x in "${__said[@]}"; do case "${x,,}" in /f|/q|/s|/p) ;; *) a+=("$x");; esac; done; __hearth_run rm -i "${a[@]}"; }
erase()  { del "$@"; }
md()     { local -a __said; local __rest; __hearth_said md "$@"; __hearth_run mkdir -p "${__said[@]}"; }
rd()     { local s=0; local -a a=(); for x in "$@"; do case "${x,,}" in /s) s=1;; /q) ;; *) a+=("$x");; esac; done
           if [ $s = 1 ]; then __hearth_run rm -rI "${a[@]}"; else __hearth_run rmdir "${a[@]}"; fi; }
type()   { local -a __said; local __rest; __hearth_said type "$@"; set -- "${__said[@]}"; if [ $# -ge 1 ] && [ -e "$(__hearth_win "$1")" ]; then __hearth_run cat "$@"; else builtin type "$@"; fi; }
cls()    { clear; }
where()  { command -v -a "$@" 2>/dev/null || which -a "$@"; }
tasklist() { ps -eo pid,comm,%cpu,rss --sort=-rss | head -n 40; }
taskkill() { local -a p=(); local f=0; while [ $# -gt 0 ]; do case "${1,,}" in /pid) shift; p+=("$1");; /im) shift; pkill -x "$1";; /f) f=1;; esac; shift; done
             [ ${#p[@]} -gt 0 ] && kill $([ $f = 1 ] && echo -9) "${p[@]}"; }
ipconfig() { ip -brief address; }
ver()    { . /etc/os-release 2>/dev/null; echo "${PRETTY_NAME:-Hearth OS}"; }
start()  { [ $# -gt 0 ] && __hearth_run xdg-open "$@" >/dev/null 2>&1 & }
explorer() { __hearth_run xdg-open "${1:-.}" >/dev/null 2>&1 & }
notepad()  { command -v hearth-text >/dev/null && __hearth_run hearth-text "$@" >/dev/null 2>&1 & }

# Where you are, for the prompt: C:\Users\me, D:\Red Road.
__hearth_at() { if command -v hearth-win >/dev/null 2>&1; then hearth-win show "$PWD"; else printf '%s' "$PWD"; fi; }
