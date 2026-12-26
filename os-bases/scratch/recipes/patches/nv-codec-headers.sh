# Only headers; their license (MIT) is written at the top of each.
sed -n '1,/\*\//p' include/ffnvcodec/nvEncodeAPI.h > LICENSE
. "$here/recipes/keep-license.sh"
