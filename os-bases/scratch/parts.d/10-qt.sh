# The qt part (../README.md): Qt, Quickshell, Python, the small programs, fonts, icons, pointer, and Mantel itself, as
# os-bases/peppermint/build.sh puts them in. The libraries (/usr/lib/*.so*) are copied by build.sh.
repo="$here/../.."
strip="$out/toolchain/bin/x86_64-hearth-linux-gnu-strip"
[ -e "$root/usr/bin" ] || ln -sfn ../bin "$root/usr/bin"
mkdir -p "$root/usr/lib" "$root/usr/share" "$root/etc"

# --- Qt's plug-ins and QML modules (its tools, headers and CMake files stay behind), and qt.conf's place: /usr/lib/qt6
rm -rf "$root/usr/lib/qt6"; mkdir -p "$root/usr/lib/qt6"
cp -a "$sys/usr/lib/qt6/plugins" "$sys/usr/lib/qt6/qml" "$root/usr/lib/qt6/"
rm -rf "$root/usr/lib/qt6/plugins/qmltooling" "$root/usr/lib/qt6/plugins/qmllint" "$root/usr/lib/qt6/plugins/qmlls" "$root/usr/lib/qt6/qml/QtTest"
find "$root/usr/lib/qt6/qml" -name '*.qmltypes' -delete
# --- libraries only a compiler or a C++ developer would use
rm -f "$root"/usr/lib/libQt6*Test* "$root"/usr/lib/libQt6QmlCompiler* "$root"/usr/lib/libicutest* "$root"/usr/lib/libicutu*
# (libicutu is for ICU's own tools)

# --- programs
for b in quickshell gdbus gio gsettings glib-compile-schemas gdk-pixbuf-query-loaders rsvg-convert xmllint fc-cache fc-list fc-match fc-query fc-scan dbus-send \
  bzip2 bunzip2 bzcat xz unxz xzcat lzma unlzma zstd unzstd zstdcat grep egrep fgrep sed gawk tar gzip gunzip zcat find xargs diff cmp less which jq lspci \
  wl-copy wl-paste wtype grim slurp wlr-randr wlsunset wlopm brightnessctl playerctl playerctld qrencode xdg-user-dir xdg-user-dirs-update \
  xdg-open xdg-mime xdg-settings xdg-email xdg-icon-resource xdg-desktop-menu xdg-desktop-icon xdg-screensaver foot footclient tic infocmp clear tput reset tset; do
  [ -e "$sys/usr/bin/$b" ] || { echo "::warning title=The qt part::$b wasn't built"; continue; }
  rm -f "$root/bin/$b"; cp -a "$sys/usr/bin/$b" "$root/bin/$b"
done
ln -sf quickshell "$root/bin/qs"; ln -sf gawk "$root/bin/awk"
# procps' own (ps, free, pgrep...) in place of uutils' names it doesn't have
for b in ps free pgrep pkill pmap pwdx tload uptime vmstat w sysctl; do for d in bin sbin; do [ -f "$sys/usr/$d/$b" ] && rm -f "$root/bin/$b" && cp -a "$sys/usr/$d/$b" "$root/bin/$b"; done; done   # (rm first: some are links to coreutils)
[ -f "$sys/usr/share/pci.ids" ] && cp "$sys/usr/share/pci.ids" "$root/usr/share/"
mkdir -p "$root/etc/xdg" && cp -a "$sys"/etc/xdg/user-dirs.* "$root/etc/xdg/" 2>/dev/null || true
[ -d "$sys/etc/xdg/foot" ] && cp -a "$sys/etc/xdg/foot" "$root/etc/xdg/"
# The terminals Hearth's own and foot say they are.
for t in x/xterm x/xterm-256color l/linux v/vt100 d/dumb s/screen s/screen-256color t/tmux t/tmux-256color f/foot; do
  [ -e "$sys/usr/share/terminfo/$t" ] && mkdir -p "$root/usr/share/terminfo/${t%/*}" && cp -aL "$sys/usr/share/terminfo/$t" "$root/usr/share/terminfo/$t"
done

# Accents typed with two keys (´ then e), and what each language's keyboard composes: libX11's tables, which Qt and xkbcommon read.
[ -d "$sys/usr/share/X11/locale" ] && mkdir -p "$root/usr/share/X11" && cp -a "$sys/usr/share/X11/locale" "$root/usr/share/X11/"

# --- Python: its library without tests, the parts for building and drawing windows, and compiled ahead (/usr can't be written later)
rm -rf "$root/usr/lib/python3.13"; cp -a "$sys/usr/lib/python3.13" "$root/usr/lib/"
(cd "$root/usr/lib/python3.13" && rm -rf test idlelib tkinter turtledemo turtle.py lib2to3 pydoc_data config-3.13* && find . -name __pycache__ -prune -exec rm -rf {} + && find . -name '*.a' -delete)
# What Hearth's own helpers tell the one log (../LOGS.md): loaded at each start, and gone at once from every other program.
mkdir -p "$root/usr/lib/python3.13/site-packages"; install -m644 "$here"/log/python/hearth_log.py "$here"/log/python/hearth_log.pth "$root/usr/lib/python3.13/site-packages/"
cp -a "$sys/usr/bin/python3.13" "$root/bin/"; ln -sf python3.13 "$root/bin/python3"; ln -sf python3.13 "$root/bin/python"
"$out/host/python/bin/python3" -m compileall -q -j"$jobs" --invalidation-mode unchecked-hash -s "$root" "$root/usr/lib/python3.13" >/dev/null || echo "::warning title=The qt part::some of Python's library didn't compile ahead"
chmod -R a+rX "$root/usr/lib/python3.13"
mkdir -p "$root/usr/lib/girepository-1.0" && cp -a "$sys"/usr/lib/girepository-1.0/*.typelib "$root/usr/lib/girepository-1.0/"
[ -d "$sys/usr/lib/gio" ] && mkdir -p "$root/usr/lib/gio" && cp -a "$sys/usr/lib/gio/." "$root/usr/lib/gio/"

# --- pictures for GTK programs: gdk-pixbuf's list of what it reads (SVG through librsvg)
if [ -d "$sys/usr/lib/gdk-pixbuf-2.0" ]; then
  cp -a "$sys/usr/lib/gdk-pixbuf-2.0" "$root/usr/lib/"; find "$root/usr/lib/gdk-pixbuf-2.0" -name '*.a' -delete -o -name '*.la' -delete
  cat > "$root/usr/lib/gdk-pixbuf-2.0/2.10.0/loaders.cache" <<'C'
"/usr/lib/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-svg.so"
"svg" 6 "gdk-pixbuf" "Scalable Vector Graphics" "LGPL"
"image/svg+xml" "image/svg" "image/svg-xml" "image/vnd.adobe.svg+xml" "text/xml-svg" "image/svg+xml-compressed" ""
"svg" "svgz" "svg.gz" ""
" <svg" "*    " 100
" <!DOCTYPE svg" "*             " 100

C
fi

# --- languages: C, and the ones Settings offers first (glibc's own descriptions, made by this machine's localedef, the same version)
mkdir -p "$root/usr/lib/locale"
for l in en_US en_GB es_ES es_MX fr_FR fr_CA de_DE it_IT pt_BR pt_PT nl_NL pl_PL sv_SE da_DK nb_NO fi_FI cs_CZ hu_HU ro_RO el_GR tr_TR ru_RU uk_UA ar_EG he_IL hi_IN th_TH vi_VN id_ID ja_JP ko_KR zh_CN zh_TW; do
  I18NPATH="$sys/usr/share/i18n" localedef --prefix="$root" -c -i "$l" -f UTF-8 "$l.UTF-8" >/dev/null 2>&1 || true
done
I18NPATH="$sys/usr/share/i18n" localedef --no-archive -c -i C -f UTF-8 "$root/usr/lib/locale/C.utf8" >/dev/null 2>&1 || true
[ -f "$root/usr/lib/locale/C.utf8/LC_CTYPE" ] || echo "::warning title=The qt part::no C.UTF-8 locale"

# --- fonts (qt/fonts.list, each checked), kept with the build machine's tools between runs
bash "$here/qt/fonts.sh" "$out/host/fonts" "$root/usr/share/fonts/hearth"
# Font names Mantel and apps ask for that go by another name here.
mkdir -p "$root/etc/fonts/conf.d"
cat > "$root/etc/fonts/conf.d/50-hearth.conf" <<'C'
<?xml version="1.0"?><!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <alias><family>sans-serif</family><prefer><family>Inter</family><family>Noto Sans</family><family>Noto Sans CJK SC</family><family>Noto Color Emoji</family></prefer></alias>
  <alias><family>serif</family><prefer><family>Noto Serif</family></prefer></alias>
  <alias><family>monospace</family><prefer><family>DejaVu Sans Mono</family><family>Noto Sans Mono</family></prefer></alias>
  <alias binding="same"><family>DejaVu Sans Condensed</family><prefer><family>Noto Sans</family></prefer></alias>
</fontconfig>
C
[ -f /usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf ] && mkdir -p "$root/usr/share/fonts/truetype/dejavu" && cp /usr/share/fonts/truetype/dejavu/DejaVuSans*.ttf "$root/usr/share/fonts/truetype/dejavu/"

# --- icons and the pointer: Breeze's, and Hearth's own set
mkdir -p "$root/usr/share/icons/hicolor/scalable/apps"
cp -a "$sys"/usr/share/icons/breeze "$sys"/usr/share/icons/breeze-dark "$sys"/usr/share/icons/breeze_cursors "$sys"/usr/share/icons/default "$root/usr/share/icons/"
[ -f "$sys/usr/share/icons/hicolor/index.theme" ] && cp "$sys/usr/share/icons/hicolor/index.theme" "$root/usr/share/icons/hicolor/"
cp "$repo"/branding/icons/apps/*.svg "$root/usr/share/icons/hicolor/scalable/apps/"
for d in "$repo"/branding/icons/png/*x*; do mkdir -p "$root/usr/share/icons/hicolor/$(basename "$d")/apps"; cp "$d"/*.png "$root/usr/share/icons/hicolor/$(basename "$d")/apps/"; done
rm -f "$root/usr/share/icons/hicolor/512x512/apps/hearth.png"

# --- Mantel (the QML desktop), its helpers, sounds and wallpapers. Left out: what's only for KDE, GNOME and COSMIC sessions.
d="$root/usr/share/nimbus/desktop"; rm -rf "$d"; mkdir -p "$d"
for p in "$repo"/hosts/linux/desktop/*; do
  case "$(basename "$p")" in cosmic|gnome|kwin|kwin-helpers|kwin-lock|plasma|plasma-hearth|firehold-plasma|labwc-fedora) continue ;; esac
  cp -a "$p" "$d/"
done
find "$d" -name __pycache__ -prune -exec rm -rf {} +
grep -rlE '^#!' "$d" | xargs -r chmod 755
mkdir -p "$root/usr/share/sounds" && ln -sfn /usr/share/nimbus/desktop/sounds/hearth "$root/usr/share/sounds/hearth"
mkdir -p "$root/usr/share/backgrounds/hearth" && cp "$repo"/os/branding/wallpapers/hearth-*.jpg "$root/usr/share/backgrounds/hearth/"
mkdir -p "$root/usr/share/color-schemes" && cp "$repo/hosts/linux/desktop/theme/Hearth.colors" "$root/usr/share/color-schemes/"
# The commands and root helpers Mantel calls (os/system_files), and the settings and pictures of theirs in /usr/share.
o="$repo/os/system_files/usr"
cp -a "$o"/bin/* "$root/bin/"
mkdir -p "$root/usr/libexec" && cp -a "$o/libexec/." "$root/usr/libexec/"
# (some are kept without the right to run in the repo, and pkexec refused them: sharing a folder said "Not allowed")
grep -rlIE '^#!' "$root/usr/libexec/nimbus" "$root/usr/libexec/hearth" 2>/dev/null | while read -r f; do head -c2 "$f" | grep -q '^#!' && chmod 755 "$f"; done || true
for s in hearth hearth-browser nimbus icons; do [ -d "$o/share/$s" ] && mkdir -p "$root/usr/share/$s" && cp -a "$o/share/$s/." "$root/usr/share/$s/"; done
for l in hearth-debbox hearth-ai-check; do ln -sfn "/usr/share/nimbus/desktop/shell/$l" "$root/bin/$l"; done
ln -sfn /usr/share/nimbus/desktop/shell/hearth_accounts.py "$root/bin/hearth-accounts"
# Hearth's Greeter uses Mantel's keyboard.
mkdir -p "$root/usr/share/hearth/greeter/osk"; cp "$d"/shell/OskBoard.qml "$d"/shell/OskKey.qml "$root/usr/share/hearth/greeter/"; cp "$d/shell/osk/hearth-osk.js" "$root/usr/share/hearth/greeter/osk/"
mkdir -p "$root/usr/share/hearth/qt" && cp "$here/qt/programs.list" "$here/qt/check.qml" "$here/qt/desk.py" "$root/usr/share/hearth/qt/"

# --- "which file?" for Mantel's pages, in Hearth Files' own window, by the name they call (qt/answers)
cargo test -q --manifest-path "$here/qt/answers/Cargo.toml" --target-dir "$out/target"
cargo build --release --manifest-path "$here/qt/answers/Cargo.toml" --target x86_64-unknown-linux-musl --target-dir "$out/target"
install -m755 "$out/target/x86_64-unknown-linux-musl/release/hearth-ask-file" "$root/bin/hearth-ask-file"
[ -e "$root/bin/kdialog" ] || ln -s hearth-ask-file "$root/bin/kdialog"

# --- strip everything new, and the font list made ahead, so the first program doesn't wait for it
find "$root/bin" "$root/usr/lib" -type f \( -name '*.so*' -o -perm -u+x \) ! -path '*/firmware/*' ! -path '*/modules/*' -print0 | xargs -0 -r -n 50 "$strip" --strip-unneeded 2>/dev/null || true
fc-cache --sysroot="$root" -s >/dev/null 2>&1 || true
echo "::notice title=The qt part::Qt $(du -sh "$root/usr/lib/qt6" | cut -f1) + $(du -ch "$root"/usr/lib/libQt6*.so.*.*.* | tail -1 | cut -f1), Quickshell $(du -h "$root/bin/quickshell" | cut -f1), Python $(du -sh "$root/usr/lib/python3.13" | cut -f1), fonts $(du -sh "$root/usr/share/fonts" | cut -f1), icons $(du -sh "$root/usr/share/icons" | cut -f1), languages $(du -sh "$root/usr/lib/locale" | cut -f1), Mantel $(du -sh "$d" | cut -f1); the system $(du -sh "$root" | cut -f1)"
