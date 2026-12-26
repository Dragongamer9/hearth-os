# NSS: only its libraries (nothing in Hearth uses its programs). Its own makefiles, with Hearth's compiler; it signs its crypto library
# with a program it builds, which runs here (st-nspr.sh says why).
cd nss
# (NSPR and SQLite in a folder of their own: the program that signs looks for libraries there, and must not find Hearth's C library)
own="$PWD/own"; mkdir -p "$own"; cp -a "$sys"/usr/lib/lib{nspr4,plc4,plds4}.so "$sys"/usr/lib/libsqlite3.so* "$own/"
opt=(BUILD_OPT=1 USE_64=1 NSPR_INCLUDE_DIR="$sys/usr/include/nspr" NSPR_LIB_DIR="$own" USE_SYSTEM_ZLIB=1 ZLIB_LIBS=-lz NSS_ENABLE_WERROR=0
  NSS_USE_SYSTEM_SQLITE=1 NSS_DISABLE_GTESTS=1 CC="$out/bin/hearth-gcc" CCC="$out/bin/hearth-g++" XCFLAGS="-I$sys/usr/include")
# (not side by side: its folders depend on each other in ways its makefiles don't say)
make "${opt[@]}" > make.log 2>&1 || { echo "error: $name didn't build:"; { grep -B2 -A8 -E ' error|Error [0-9]' make.log | head -50; tail -15 make.log; }; exit 1; }
d="$(ls -d ../dist/Linux*OPT.OBJ | head -1)/lib"
for l in nss3 nssutil3 smime3 ssl3 softokn3 freebl3 freeblpriv3 nssckbi nssdbm3; do [ -e "$d/lib$l.so" ] && install -m755 "$(realpath "$d/lib$l.so")" "$sys/usr/lib/lib$l.so"; [ -e "$d/lib$l.chk" ] && install -m644 "$(realpath "$d/lib$l.chk")" "$sys/usr/lib/lib$l.chk"; done
for l in nss3 nssutil3 smime3 ssl3 softokn3 freeblpriv3 nssckbi; do test -e "$sys/usr/lib/lib$l.so" || { echo "error: $name: no lib$l.so"; exit 1; }; done
