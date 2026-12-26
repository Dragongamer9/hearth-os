"""A maker's own app that only comes as a .deb (Google Chrome, Dorion), unpacked into your home folder: with dpkg-deb where the system
has it (Hearth OS on Debian, as always), else with bsdtar (Hearth from scratch, which isn't made from Debian). Its scripts are never run."""
import shutil

BSDTAR = ('set -e; mkdir -p "$2"; n=$(bsdtar -tf "$1" | grep "^data\\.tar" | head -n 1); [ -n "$n" ] || { echo "not a Debian package" >&2; exit 1; }; '
          'bsdtar -xOf "$1" "$n" > "$2.data"; bsdtar -xf "$2.data" -C "$2" || { rm -f "$2.data"; exit 1; }; rm -f "$2.data"')


def can(which=shutil.which):
    return bool(which('dpkg-deb') or which('bsdtar'))


def unpack_cmd(deb, dest, which=shutil.which):
    """The command that puts the package's files into dest."""
    if which('dpkg-deb'):
        return ['dpkg-deb', '-x', deb, dest]
    return ['sh', '-c', BSDTAR, 'sh', deb, dest]
