# strongSwan (IPsec), as pr-tidy builds, without a program nobody here uses (it can't find its own library).
. "$here/recipes/build.d/pr-tidy.sh"
rm -f "$sys/usr/libexec/ipsec/xfrmi"
