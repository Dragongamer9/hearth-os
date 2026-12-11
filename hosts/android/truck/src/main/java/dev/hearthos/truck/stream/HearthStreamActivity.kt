package dev.hearthos.truck.stream

import dev.hearthos.stream.HsLink
import dev.hearthos.stream.HsPlayerActivity
import dev.hearthos.truck.link.HearthLink

/**
 * Hearth Stream on the truck's screen (docs/HEARTH-STREAM.md, "The truck"): the player Hearth TV has
 * (hosts/android-shared/hearth-stream), with Hearth Truck's own Hearth Link. Opened from Laptop › Hearth Stream › Play,
 * or by PC Remote Play's My PCs › Your truck (HearthLink's inbox). Touch is the PC's mouse; a controller paired to the
 * head unit is the PC's controller; ⋯ opens the menu.
 */
class HearthStreamActivity : HsPlayerActivity() {
    override val deviceWord = "truck"
    override val hereWord = "This screen"
    override val defaultName = "Hearth Truck"
    override fun hsLink(): HsLink = HearthLink.hsLink(applicationContext)
}
