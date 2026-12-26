# shellcheck disable=SC1091
. "$here/recipes/keep-license.sh"
# Its own checks say which source file they're in: that name, not this machine's folder before it.
sed -i '0,/^project(.*/s||&\nadd_compile_options(-ffile-prefix-map=${CMAKE_SOURCE_DIR}/=)|' CMakeLists.txt; grep -q ffile-prefix-map CMakeLists.txt || { echo "error: $name's CMakeLists.txt has no project line"; exit 1; }
