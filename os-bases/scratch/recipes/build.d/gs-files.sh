# Things that are only files to put in place (headers, lists), or have a small makefile of their own. By name.
case "$name" in
  libcap)
    make -s -C libcap CC="$out/bin/hearth-gcc" AR="$T-ar" RANLIB="$T-ranlib" OBJCOPY="$T-objcopy" BUILD_CC=gcc GOLANG=no prefix=/usr lib=lib SHARED=yes all
    make -s -C libcap CC="$out/bin/hearth-gcc" AR="$T-ar" RANLIB="$T-ranlib" OBJCOPY="$T-objcopy" BUILD_CC=gcc GOLANG=no prefix=/usr lib=lib SHARED=yes DESTDIR="$sys" install
    rm -f "$sys/usr/lib/libcap.a" "$sys/usr/lib/libpsx.a"; test -e "$sys/usr/lib/libcap.so.2" ;;
  hwdata)
    mkdir -p "$sys/usr/share/hwdata" "$sys/usr/share/pkgconfig"; cp pnp.ids pci.ids usb.ids "$sys/usr/share/hwdata/"
    printf 'prefix=/usr\ndatadir=${prefix}/share\npkgdatadir=${datadir}/hwdata\n\nName: hwdata\nDescription: Hardware identification data\nVersion: %s\n' "$version" > "$sys/usr/share/pkgconfig/hwdata.pc" ;;
  luajit)
    make -s -j"$jobs" PREFIX=/usr CC="$out/bin/hearth-gcc" HOST_CC=gcc STATIC_CC="$out/bin/hearth-gcc" DYNAMIC_CC="$out/bin/hearth-gcc -fPIC" TARGET_LD="$out/bin/hearth-gcc" TARGET_AR="$T-ar rcus" TARGET_STRIP="$T-strip"
    make -s install PREFIX=/usr MULTILIB=lib DESTDIR="$sys"; test -e "$sys/usr/lib/libluajit-5.1.so.2" ;;
  glm)
    mkdir -p "$sys/usr/include" "$sys/usr/share/pkgconfig"; rm -rf "$sys/usr/include/glm"; cp -a glm "$sys/usr/include/"
    printf 'prefix=/usr\nincludedir=${prefix}/include\n\nName: glm\nDescription: OpenGL Mathematics\nVersion: %s\nCflags: -I${includedir}\n' "$version" > "$sys/usr/share/pkgconfig/glm.pc" ;;
  stb)
    mkdir -p "$sys/usr/include/stb" "$sys/usr/share/pkgconfig"; cp ./*.h "$sys/usr/include/stb/"
    printf 'prefix=/usr\nincludedir=${prefix}/include/stb\n\nName: stb\nDescription: Single file C libraries\nVersion: %s\nCflags: -I${includedir}\n' "$version" > "$sys/usr/share/pkgconfig/stb.pc" ;;
  *) echo "error: gs-files doesn't know $name"; exit 1 ;;
esac
