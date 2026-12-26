# How the system is packed (squashfs) for a PC's drive, the USB stick and the Store, in one place. Sourced; use "${squash[@]}".
# zstd, not xz: from a drive the browser's window took more than 25 seconds with xz (Dec 26, 2026), because a program that's read here and
# there unpacks a whole block each time, and xz is many times slower at it. It takes about 7 % more room.
# The level and the block size: measured by install/pack-measure.sh (Dec 26, 2026, run 51957808933: 4,000 small reads 0.85 s, xz 5.3 s; the
# browser read once 0.9 s, xz 8.7 s; 1934 MB, xz 1842; level 19 takes three times as long to pack and saves 9 MB).
# Every kernel Hearth has had since Dec 23, 2026 reads both (kernel.config; kernel-config.sh stops the build without them), so a PC with an
# xz system updates to this and goes back (tests.d/77-updates-whole.sh).
squash=(-comp zstd -Xcompression-level 15 -b 128K)
