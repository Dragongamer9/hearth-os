---
description: Avoid pointer mutex re-entry when implementing Smithay grab callbacks
applyTo: 'src/shell/grabs.rs'
---

Smithay invokes `PointerGrab` callbacks, including `unset`, while holding the
pointer mutex. Calling methods on `Lumen.pointer` from these callbacks can
deadlock the entire desktop: for example, `data.pointer.current_location()` in
`MoveGrab::unset` freezes an edge snap on release. Use the supplied
`PointerInnerHandle` during events, or save the motion position in the grab for
`unset`, which has no inner handle argument.

Validate move-grab changes with `sh tools/test-snap.sh` after building. This
nested regression exercises actual motion and release; setting window modes
directly does not cover grab teardown. Its timeout uses a kill deadline because
a deadlocked compositor cannot process a graceful shutdown.
