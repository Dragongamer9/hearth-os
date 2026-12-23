# KDE's Breeze pointer and icons: pictures, copied as they are.
i="$sys/usr/share/icons"; mkdir -p "$i"
if [ "$name" = breeze-cursors ]; then
  rm -rf "$i/breeze_cursors" "$i/default"; mkdir -p "$i/breeze_cursors" "$i/default"
  cp -a cursors/Breeze/Breeze/cursors cursors/Breeze/Breeze/index.theme "$i/breeze_cursors/"
  printf '[Icon Theme]\nInherits=breeze_cursors\n' > "$i/default/index.theme"
else
  rm -rf "$i/breeze" "$i/breeze-dark"; mkdir -p "$i/breeze"
  for d in icons/*/; do cp -a "$d" "$i/breeze/"; done
  cat icons/index.theme.in commonthemeinfo.theme.in > "$i/breeze/index.theme"
  # The dark one: the light one's pictures (they take the text's color), with its own where it has them.
  mkdir -p "$i/breeze-dark"; for d in icons-dark/*/; do [ -d "$d" ] && cp -a "$d" "$i/breeze-dark/"; done
  { sed 's/^Inherits=.*//' icons-dark/index.theme.in; cat commonthemeinfo.theme.in; } | sed 's/^\[Icon Theme\]$/[Icon Theme]\nInherits=breeze,hicolor/' > "$i/breeze-dark/index.theme"
  find "$i/breeze" "$i/breeze-dark" -name CMakeLists.txt -delete
fi
