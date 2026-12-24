# Two of Hearth's own changes to GNOME Keyring; the files stay ones every GNOME Keyring can open.
# 1. A copied file is much slower to guess at: 400,000 to 500,000 rounds from your password to its key, not 1,000 to 4,096 (each file
#    says how many it used, so older ones open too and are written the new way at the next change).
f=pkcs11/secret-store/gkm-secret-binary.c
sed -i 's/hash_iterations = g_random_int_range (1000, 4096);/hash_iterations = g_random_int_range (400000, 500000);/' "$f"
[ "$(grep -c 'g_random_int_range (400000, 500000)' "$f")" = 1 ] || { echo "error: GNOME Keyring's $f changed: look at recipes/patches/gnome-keyring.sh"; exit 1; }
# 2. An account without a password doesn't get an unencrypted keyring by itself: the first app that saves something asks.
f=daemon/login/gkd-login.c
sed -i 's|^\t} else if (!login) {$|\t} else if (!login \&\& !master[0]) {\n\t\tg_message ("no password: the login keyring is made when an app first asks");\n\n&|' "$f"
[ "$(grep -c '!login && !master\[0\]' "$f")" = 1 ] || { echo "error: GNOME Keyring's $f changed: look at recipes/patches/gnome-keyring.sh"; exit 1; }
