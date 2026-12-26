# Send logs (devices/sendlogs, Rust, on hearth-core): the same program name the Debian edition has, so every Send logs button
# finds it. Sourced by build.sh.
cargo build --release --manifest-path "$here/devices/sendlogs/Cargo.toml" --target x86_64-unknown-linux-musl --target-dir "$out/target"
rm -f "$root/bin/hearth-send-logs"; install -m755 "$out/target/x86_64-unknown-linux-musl/release/hearth-send-logs" "$root/bin/hearth-send-logs"
# From the USB stick its logs go onto the stick too, for another PC.
cp "$here/devices/stick-logs.service" "$root/etc/hearth/services/"
