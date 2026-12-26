#!/bin/sh
# Gives apps in Hearth Desktop Mode the Hearth look. Run by labwc's autostart.
# Qt/KDE apps (Dolphin, Konsole, System Settings): qt6ct/qt5ct with the Hearth palette and the Breeze style.
#   QT_QPA_PLATFORMTHEME=qt6ct is set only in Desktop Mode (labwc/environment), so Plasma keeps its own look.
#   Your own qt6ct settings are kept: the files are only written while they still carry Hearth's mark.
#   Their Open / Save dialogs go through the desktop portal (standard_dialogs=xdgdesktopportal), which is Hearth Files.
# GTK apps (Bazaar, Firefox, GNOME apps): dark style, Hearth's colours (~/.config/gtk-4.0 and gtk-3.0/gtk.css,
#   also only while they carry Hearth's mark), and Flatpak apps allowed to read them.
# Also run at the start of the Hearth session (both modes), so Bazaar looks right from Game Mode too.
SHARE="${NIMBUS_SHARE:-/usr/local/share/nimbus}"
CONF="${XDG_CONFIG_HOME:-$HOME/.config}"
MARK="# Written by Hearth Desktop Mode; delete this line to keep your own settings."

# The look chosen in Settings › Appearance (Hearth or Steam-style, dark or light, the accent): hearth-theme writes
# the Qt, GTK, KDE and labwc colours for it to ~/.config/nimbus/theme (and reloads labwc's window decorations).
# Without python3 or if it fails, Hearth's own files below are used as before.
HEARTH_THEME_DIR=""; HEARTH_SCHEME=dark; HEARTH_GNOME_ACCENT=orange
# "Apps follow Hearth" (Settings › Personalization › Window frames & app colours, desktop.json "appsFollow"; on unless you
# turn it off): off, Qt and GTK apps keep their own colours. Hearth's files below are still written (with its mark), only
# without Hearth's palette, so turning it back on puts Hearth's colours back.
HEARTH_APPS_FOLLOW=1
if command -v python3 >/dev/null 2>&1 && [ -f "$SHARE/desktop/theme/hearth-theme" ]; then
  eval "$(python3 "$SHARE/desktop/theme/hearth-theme" 2>/dev/null | grep -E "^HEARTH_[A-Z_]+='[^']*'\$")"
fi
QT_COLORS="$SHARE/desktop/theme/hearth-qt.conf"
[ -n "$HEARTH_THEME_DIR" ] && [ -f "$HEARTH_THEME_DIR/hearth-qt.conf" ] && QT_COLORS="$HEARTH_THEME_DIR/hearth-qt.conf"
QT_PALETTE="color_scheme_path=$QT_COLORS
custom_palette=true"
[ "$HEARTH_APPS_FOLLOW" = 0 ] && QT_PALETTE="custom_palette=false"

for v in qt6ct qt5ct; do
  f="$CONF/$v/$v.conf"
  if [ ! -e "$f" ] || head -n 1 "$f" | grep -qF "$MARK"; then
    mkdir -p "$CONF/$v"
    cat >"$f" <<CONF
$MARK
[Appearance]
$QT_PALETTE
icon_theme=$( [ "$HEARTH_SCHEME" = light ] && echo breeze || echo breeze-dark )
standard_dialogs=xdgdesktopportal
style=Breeze

[Interface]
activate_item_on_single_click=1
dialog_buttons_have_icons=1
menus_have_icons=true
show_shortcuts_in_context_menus=true
CONF
  fi
done

GTK_MARK="/* Written by Hearth; delete this line to keep your own settings."
# Your profile's accent colour (Hearth's library.json, the same one Mantel's Theme.qml uses) for GTK apps too: Bazaar
# (Hearth OS's app store) and GNOME apps get it in place of the ember default. Mantel runs this again when it changes;
# an open app picks it up when it's opened again.
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
ACCENT=$(python3 -c 'import json, re, sys
try:
    a = (json.load(open(sys.argv[1])).get("profile") or {}).get("accent") or ""
except Exception:
    a = ""
print(a if re.fullmatch(r"#[0-9a-fA-F]{6}", a) else "")' "$DATA/nimbus/library.json" 2>/dev/null)
for v in 4 3; do
  f="$CONF/gtk-$v.0/gtk.css"
  if [ ! -e "$f" ] || head -n 1 "$f" | grep -qF "$GTK_MARK"; then
    mkdir -p "$CONF/gtk-$v.0"
    if [ "$HEARTH_APPS_FOLLOW" = 0 ]; then
      printf '%s */\n/* Apps follow Hearth is off (Settings › Personalization): GTK apps keep their own colours. */\n' "$GTK_MARK" >"$f" 2>/dev/null
      continue
    fi
    if [ -n "$HEARTH_THEME_DIR" ] && [ -f "$HEARTH_THEME_DIR/gtk$v.css" ]; then
      cp "$HEARTH_THEME_DIR/gtk$v.css" "$f" 2>/dev/null; continue    # the look and accent are in it already
    fi
    cp "$SHARE/desktop/theme/gtk/gtk$v.css" "$f" 2>/dev/null
    if [ -n "$ACCENT" ]; then
      # Text on the accent: dark on light accents, white on dark ones (as Theme.qml's accentInk).
      INK=$(python3 -c 'import sys; h = sys.argv[1].lstrip("#"); r, g, b = (int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)); print("#2a1206" if r * 0.2126 + g * 0.7152 + b * 0.0722 > 0.45 else "#ffffff")' "$ACCENT" 2>/dev/null)
      sed -i -e "s/#ff8a3d/$ACCENT/g" -e "s/#ff9a52/$ACCENT/g" -e "s/#2a1206/${INK:-#2a1206}/g" "$f" 2>/dev/null
    fi
  fi
done
if command -v flatpak >/dev/null 2>&1; then
  # One-time: let Flatpak apps (Bazaar is one) see those files.
  stamp="$CONF/nimbus/.flatpak-gtk-theme"
  if [ ! -e "$stamp" ]; then
    # (GIO_MODULE_DIR: this only writes a file of its own; with GLib's extras it would start GVfs, which then stays)
    GIO_MODULE_DIR=/usr/share/empty flatpak override --user --filesystem=xdg-config/gtk-4.0:ro --filesystem=xdg-config/gtk-3.0:ro 2>/dev/null && { mkdir -p "$CONF/nimbus"; touch "$stamp"; }
  fi
fi

# (GTK's own is one name, "Adwaita", and settings.ini below says dark: it has no "Adwaita-dark" of its own, and falls back to light.)
GTK3_THEME=Adwaita; [ -d /usr/share/themes/adw-gtk3-dark ] && GTK3_THEME=adw-gtk3-dark
if [ "$HEARTH_SCHEME" = light ]; then GTK3_THEME=Adwaita; [ -d /usr/share/themes/adw-gtk3 ] && GTK3_THEME=adw-gtk3; fi
if command -v gsettings >/dev/null 2>&1; then
  gsettings set org.gnome.desktop.interface color-scheme "prefer-$HEARTH_SCHEME" 2>/dev/null
  if [ "$HEARTH_APPS_FOLLOW" = 0 ]; then
    gsettings reset org.gnome.desktop.interface accent-color 2>/dev/null
  else
    gsettings set org.gnome.desktop.interface accent-color "$HEARTH_GNOME_ACCENT" 2>/dev/null   # GNOME 47+ apps
  fi
  gsettings set org.gnome.desktop.interface cursor-theme breeze_cursors 2>/dev/null
  # GTK 3 apps: the libadwaita-like style when it's installed (Bazzite ships adw-gtk3), which reads gtk.css colours; else
  # GTK's own, dark or light with your look.
  gsettings set org.gnome.desktop.interface gtk-theme "$GTK3_THEME" 2>/dev/null
  # Minimize and maximize in the title bars GTK programs draw themselves (Hearth Browser had only a close button).
  gsettings set org.gnome.desktop.wm.preferences button-layout 'appmenu:minimize,maximize,close' 2>/dev/null
fi
# X11 GTK programs, and any without gsettings, read this file instead (only while it carries Hearth's mark).
f="$CONF/gtk-3.0/settings.ini"
if [ ! -e "$f" ] || head -n 1 "$f" | grep -qF "$MARK"; then
  mkdir -p "$CONF/gtk-3.0"
  printf '%s\n[Settings]\ngtk-theme-name=%s\ngtk-application-prefer-dark-theme=%s\ngtk-decoration-layout=menu:minimize,maximize,close\n' "$MARK" "$GTK3_THEME" "$( [ "$HEARTH_SCHEME" = light ] && echo 0 || echo 1 )" >"$f.new" 2>/dev/null \
    && mv -f "$f.new" "$f"
fi
# Your fonts, cursor and icon theme (Settings › Personalization › Fonts, cursor & icons): handed on again over what's
# above, so a look change never undoes them. Nothing happens when you chose none.
if command -v python3 >/dev/null 2>&1 && [ -f "$SHARE/desktop/shell/hearth-lookset" ]; then
  python3 "$SHARE/desktop/shell/hearth-lookset" apply >/dev/null 2>&1
fi
exit 0
