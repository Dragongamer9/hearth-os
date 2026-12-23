# python-evdev: three small C modules and its Python files (its own setup.py wants setuptools, which Hearth has no other use for).
sp="$sys/usr/lib/python3.13/site-packages"; h="$sys/usr/include"
"$out/host/python/bin/python3" src/evdev/genecodes_c.py --reproducible --ecodes "$h/linux/input.h" "$h/linux/input-event-codes.h" "$h/linux/uinput.h" > src/evdev/ecodes.c </dev/null
rm -rf "$sp/evdev"; mkdir -p "$sp/evdev"
for m in input uinput ecodes; do
  "$out/bin/hearth-gcc" -std=c99 -O2 -fPIC -shared -I"$h/python3.13" "src/evdev/$m.c" -o "$sp/evdev/_$m.cpython-313-x86_64-linux-gnu.so" </dev/null
done
cp src/evdev/*.py src/evdev/py.typed "$sp/evdev/"
PYTHONPATH="$sp" "$out/bin/hearth-python3" -B src/evdev/genecodes_py.py > ecodes.py </dev/null && cp ecodes.py "$sp/evdev/ecodes.py"
"$out/bin/hearth-python3" -B -c 'import evdev; print("evdev:", evdev.ecodes.KEY[30], len(evdev.ecodes.KEY), "keys")' </dev/null
# (its archive has its files for their owner only: everybody runs Hearth's helpers)
chmod -R a+rX "$sp/evdev"
