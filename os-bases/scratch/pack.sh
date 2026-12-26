# How the system is packed (squashfs) for a PC's drive, the USB stick and the Store, in one place. Sourced; use "${squash[@]}".
# zstd, not xz: from a drive the browser's window took more than 25 seconds with xz (Dec 26, 2026), because a program that's read here and
# there unpacks a whole block each time, and xz is many times slower at it. It takes about 7 % more room.
# The level and the block size: measured by install/pack-measure.sh (small reads, a whole program, the size).
# Every kernel Hearth has had since Dec 23, 2026 reads both (kernel.config; kernel-config.sh stops the build without them), so a PC with an
# xz system updates to this and goes back (tests.d/77-updates-whole.sh).
squash=(-comp zstd -Xcompression-level 19 -b 128K)
