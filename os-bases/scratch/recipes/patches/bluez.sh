# BlueZ 5.86's bluetoothctl prints nothing when it's asked one thing ("bluetoothctl show", as Settings and Mantel do): it only
# prints once somebody can type, which in that case never comes. As before 5.86: silent until the question is asked, then it answers.
f=src/shared/shell.c
sed -i '/^void bt_shell_printf/,/^}/s/if (queue_isempty(data.inputs))/if (data.mode == MODE_NON_INTERACTIVE ? !question_asked : queue_isempty(data.inputs))/
s/^void bt_shell_printf(/static bool question_asked;\n\n&/
/^bool bt_shell_attach/,/^}/s/^\t\tif (shell_exec(data.argc, data.argv) < 0) {/\t\tquestion_asked = true;\n&/' "$f"
[ "$(grep -c 'question_asked' "$f")" = 3 ] || { echo "error: BlueZ's $f changed: look at recipes/patches/bluez.sh"; exit 1; }
