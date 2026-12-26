# (what's fetched has no configure yet)
autoreconf -fi > autogen.log 2>&1 || { echo "error: ppp's autoreconf failed:"; tail -20 autogen.log; exit 1; }
