#!/usr/bin/env bash
# Puts three.js (the 3D truck's library) into the app's assets. Not kept in git: fetched by CI.
set -euo pipefail
V="${THREE:-0.169.0}"
cd "$(dirname "$0")/.."
work=$(mktemp -d)
(cd "$work" && npm pack --silent "three@$V" >/dev/null && tar xzf "three-$V.tgz")
dest=src/main/assets/truck/three
mkdir -p "$dest/addons/environments" "$dest/addons/geometries" "$dest/addons/loaders" "$dest/addons/utils"
cp "$work/package/build/three.module.js" "$dest/"
cp "$work/package/examples/jsm/environments/RoomEnvironment.js" "$dest/addons/environments/"
cp "$work/package/examples/jsm/geometries/RoundedBoxGeometry.js" "$dest/addons/geometries/"
# the owner's truck model (truck.glb) is read with three's glTF loader
cp "$work/package/examples/jsm/loaders/GLTFLoader.js" "$dest/addons/loaders/"
cp "$work/package/examples/jsm/utils/BufferGeometryUtils.js" "$dest/addons/utils/"
# three.module.js imports three.core.js in newer versions; copy it when it's there.
[ -f "$work/package/build/three.core.js" ] && cp "$work/package/build/three.core.js" "$dest/"
echo "three $V in $dest"
