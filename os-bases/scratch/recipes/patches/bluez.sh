# BlueZ 5.86's bluetoothctl prints nothing when it's asked one thing ("bluetoothctl show", as Settings and Mantel do): it leaves
# before printing when nobody is typing. It only has to when somebody could be.
f=src/shared/shell.c
sed -i '/^void bt_shell_printf/,/^}/s/if (queue_isempty(data.inputs))/if (data.mode != MODE_NON_INTERACTIVE \&\& queue_isempty(data.inputs))/' "$f"
grep -q 'data.mode != MODE_NON_INTERACTIVE && queue_isempty(data.inputs)' "$f" || { echo "error: BlueZ's $f changed: look at recipes/patches/bluez.sh"; exit 1; }
