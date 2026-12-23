# Only the library (gamescope in a window on the desktop asks for it): its window-frame plugins would need Pango and GTK.
find src/plugins -name meson.build -exec sh -c ': > "$1"' _ {} \;
