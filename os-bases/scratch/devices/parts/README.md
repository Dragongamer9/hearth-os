# What's in the PCs Hearth from scratch must run on

One file a PC, one part a line: `modalias | what it is | where that's known from`. `../coverage.py` holds each against the
drivers this kernel has (tests.d/61-parts-covered.sh) and says which has none. A line starting with `?` is a part the PC may
have instead of another (which one isn't known): it's said when it has no driver, and doesn't fail the test.

"log" means seen in a log the owner sent (the private hearth-logs), "model" means known for the model or its chipset, not seen.
Hearth from scratch writes a PC's real list itself at every start: /run/log/parts.txt, every part's modalias.
