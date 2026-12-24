# A function made for one kind of processor (target("bmi2")) makes this GCC forget where glibc keeps the stack guard (toolchain.sh's
# stack_guard is in the settings file; the lasting cure is gcc_cv_libc_provides_ssp=yes when the compiler is built): the library then asks for a
# __stack_chk_guard that isn't there and can't be loaded. Only this function goes without the guard.
sed -i 's/^FLAC__SSE_TARGET("bmi2")$/FLAC__SSE_TARGET("bmi2") __attribute__((no_stack_protector))/' src/libFLAC/bitreader.c
grep -q 'no_stack_protector' src/libFLAC/bitreader.c || { echo "error: flac's bitreader.c has changed: look at patches/flac.sh again"; exit 1; }
