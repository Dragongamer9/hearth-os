# Hearth's GCC forgets where the stack guard is inside functions built for one processor feature (target("rdrnd")), so this one
# doesn't link with it. It's the only such function with a buffer in Qt's core (it tests the processor's random numbers once): built
# without the guard; everything else in Qt has it.
f=src/corelib/global/qsimd.cpp
sed -i 's/^static bool checkRdrndWorks() noexcept;$/__attribute__((no_stack_protector)) static bool checkRdrndWorks() noexcept;/' "$f"
grep -q 'no_stack_protector' "$f" || { echo "error: qtbase's qsimd.cpp isn't as expected (recipes/patches/qtbase.sh)"; exit 1; }
