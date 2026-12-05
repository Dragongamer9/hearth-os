#!/usr/bin/env bash
# Moonlight's streaming core for the Laptop and Xbox pages: its connection and pairing code (com.limelight.nvstream,
# Java) and its native core (moonlight-common-c with ENet, Opus and OpenSSL, built with the NDK), from
# moonlight-android pinned to one commit. GPL-3.0, like Hearth OS. Not kept in git: fetched by CI into truck/moonlight.
set -euo pipefail
COMMIT="${MOONLIGHT_COMMIT:-b48494cb96bff23d8886c4775cc4f39a1075495d}"
cd "$(dirname "$0")/.."
work=$(mktemp -d)
git -C "$work" init -q src
git -C "$work/src" remote add origin https://github.com/moonlight-stream/moonlight-android
git -C "$work/src" fetch -q --depth 1 origin "$COMMIT"
git -C "$work/src" checkout -q FETCH_HEAD
git -C "$work/src" submodule update -q --init --depth 1 app/src/main/jni/moonlight-core/moonlight-common-c
(cd "$work/src/app/src/main/jni/moonlight-core/moonlight-common-c" && git submodule update -q --init --depth 1 --recursive) || true
s="$work/src/app/src/main"
rm -rf moonlight && mkdir -p moonlight/java/com/limelight/binding moonlight/jni
cp "$s/java/com/limelight/LimeLog.java" moonlight/java/com/limelight/
cp -r "$s/java/com/limelight/nvstream" moonlight/java/com/limelight/
# Finding PCs on the network (mDNS) needs JmDNS and isn't used: the Laptop page takes the laptop's address.
rm -rf moonlight/java/com/limelight/nvstream/mdns
cp -r "$s/java/com/limelight/binding/audio" "$s/java/com/limelight/binding/crypto" moonlight/java/com/limelight/binding/
# OkHttp 4 (Hearth for Android's compileSdk 35 can't take 5): 4 never races IPv4 against IPv6, which is what Moonlight
# turns off with fastFallback(false), so that one line goes.
sed -i '/\.fastFallback(false)/d' moonlight/java/com/limelight/nvstream/http/NvHTTP.java
grep -q fastFallback moonlight/java/com/limelight/nvstream/http/NvHTTP.java && { echo "::error title=Moonlight::couldn't take fastFallback out of NvHTTP"; exit 1; }
# NvHTTP reads Moonlight's own BuildConfig.DEBUG; this one says no.
cat > moonlight/java/com/limelight/BuildConfig.java <<'J'
package com.limelight;

/** Stands in for Moonlight's own BuildConfig (Hearth Truck builds its code into its own app). */
public final class BuildConfig {
    public static final boolean DEBUG = false;
}
J
cp -r "$s/jni/moonlight-core" moonlight/jni/
cat > moonlight/jni/Android.mk <<'M'
include $(call all-subdir-makefiles)
M
cat > moonlight/jni/Application.mk <<'M'
APP_PLATFORM := android-26
APP_SUPPORT_FLEXIBLE_PAGE_SIZES := true
M
cp "$work/src/LICENSE.txt" moonlight/LICENSE.txt 2>/dev/null || cp "$work/src/LICENSE" moonlight/LICENSE.txt
# Every file the build needs is there.
for f in moonlight/java/com/limelight/nvstream/NvConnection.java moonlight/java/com/limelight/nvstream/jni/MoonBridge.java \
         moonlight/java/com/limelight/binding/crypto/AndroidCryptoProvider.java moonlight/java/com/limelight/binding/audio/AndroidAudioRenderer.java \
         moonlight/jni/moonlight-core/moonlight-common-c/src/Connection.c moonlight/jni/moonlight-core/moonlight-common-c/enet/host.c \
         moonlight/jni/moonlight-core/moonlight-common-c/nanors/rs.c moonlight/jni/moonlight-core/opus/arm64-v8a/libopus.a \
         moonlight/jni/moonlight-core/openssl/arm64-v8a/libcrypto.a; do
  [ -s "$f" ] || { echo "::error title=Moonlight::$f is missing"; exit 1; }
done
echo "Moonlight $COMMIT in truck/moonlight"
