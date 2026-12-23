# Only the library (gamescope in a window on the desktop asks for it): its window-frame plugins would need Pango and GTK.
sed -i "s/^subdir('src\/plugins')/# &/; s/^  subdir('plugins')/  # &/" meson.build src/meson.build
