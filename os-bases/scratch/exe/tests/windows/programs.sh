#!/bin/bash
# programs.sh RUNNER FOLDER OUT   gets programs people use, as their makers publish them, and says what each still asks for that isn't here (OUT/programs-need.txt)
r=$1; d=$2; out=$3; mkdir -p $d; cd $d; : > "$out/programs-need.txt"
# name, the file it's run by, where it is
get() {
  n=$1; exe=$2; shift 2; [ -d $n ] || for u in "$@"; do
    curl -fsSL --retry 2 -m 120 -o got "$u" || continue
    mkdir -p $n; case "$u" in *.zip) unzip -qo got -d $n;; *.7z) 7z x -y -o$n got >/dev/null;; *) cp got "$n/$exe";; esac; break; done; rm -f got
  f=$(find $n -iname "$exe" 2>/dev/null | head -1); [ -n "$f" ] || { echo "$n couldn't be had"; ls $n 2>/dev/null | head; rm -rf $n; return; }
  # (its own .dlls ask for things too)
  for p in "$f" $(find "$(dirname "$f")" -maxdepth 1 -iname '*.dll' | head -12); do "$r" --can "$p" 2>&1 | grep -v '^everything' | sed "s#^#$n $(basename "$p") #"; done >> "$out/programs-need.txt"
}
G=https://github.com
get notepad++ 'notepad++.exe' $G/notepad-plus-plus/notepad-plus-plus/releases/download/v8.7.5/npp.8.7.5.portable.x64.zip   # GPL-3.0
get sumatrapdf 'SumatraPDF*.exe' https://www.sumatrapdfreader.org/dl/rel/3.5.2/SumatraPDF-3.5.2-64.zip                       # GPL-3.0
get winmerge WinMergeU.exe $G/WinMerge/winmerge/releases/download/v2.16.44/winmerge-2.16.44-x64-exe.zip                       # GPL-2.0
get notepad2 'Notepad2*.exe' $G/XhmikosR/notepad2-mod/releases/download/4.2.25.998/Notepad2-mod.4.2.25.998_x64.zip            # BSD-3-Clause
get jpegview JPEGView.exe $G/sylikc/jpegview/releases/download/v1.3.46/JPEGView64_1.3.46.7z                                   # GPL-2.0
get lazpaint 'lazpaint*.exe' $G/bgrabitmap/lazpaint/releases/download/v7.3/lazpaint7.3_win64_no_install.zip $G/bgrabitmap/lazpaint/releases/download/v7.3/lazpaint7.3_win64.zip $G/bgrabitmap/lazpaint/releases/download/v7.2.2/lazpaint7.2.2_win64_no_install.zip $G/bgrabitmap/lazpaint/releases/download/v7.2.2/lazpaint7.2.2_win64.zip https://downloads.sourceforge.net/project/lazpaint/bin/old/6.2/lazpaint6.2_win64.zip   # GPL-3.0
echo "what most of them ask for:"; awk '{print $3, $4, $1}' "$out/programs-need.txt" | sort -u | awk '{k=$1" "$2; n[k]++; w[k]=w[k]" "$3} END {for (k in n) print n[k], k, "·" w[k]}' | sort -rn | tee "$out/programs-most.txt" | head -60
