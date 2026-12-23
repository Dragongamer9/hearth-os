# GnuPG's projects: they find each other with gpgrt-config, which looks in $SYSROOT when it's set.
export SYSROOT="$sys"
# shellcheck disable=SC1091
. "$here/recipes/build.d/ap-autotools.sh"
unset SYSROOT
