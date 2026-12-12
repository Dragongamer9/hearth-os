package dev.hearthos.truck.ui.bar

import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.QApp
import dev.hearthos.truck.data.QRoute
import dev.hearthos.truck.data.QuickSwitch
import dev.hearthos.truck.data.opensFullOnly
import dev.hearthos.truck.data.quickRoute

/**
 * What a pick on the quick switch does (data/QuickSwitch.kt says where it goes): the Drive screen's top card changes,
 * or the app comes up full screen with our bar over it. Every pick is remembered for Swap's flip back.
 */
object QuickGo {
    /** Shizuku is running (Stereo and Maps can sit inside the card); CI's pictures can say so (debug builds). */
    fun shizuku(): Boolean = QuickSwitch.demoShizuku ?: dev.hearthos.truck.bridge.ShizukuWatch.ready

    /** The ones that only open full screen right now (the "opens full screen" mark), in Hearth Truck. */
    fun marks(shizuku: Boolean): Set<QApp> = QApp.entries.filter { opensFullOnly(it, shizuku) }.toSet()

    /** One of the three full screen (our bar stays over it); says why when it can't. */
    fun full(app: TruckApp, a: QApp) {
        when (a) {
            QApp.Stereo -> openStockNow(app)
            QApp.Maps -> dev.hearthos.truck.ui.boards.openMapsApp(app, app)
            QApp.Music -> dev.hearthos.truck.ui.boards.openPlayerApp(app)
        }
        QuickSwitch.front.value = a
        app.quick.shown(a)
    }

    /**
     * A pick in Hearth Truck: into the Drive card (going to the main screen first from another page), or full screen
     * when it can't sit in the card (no Shizuku) or the layout has no card. `hasCard`: the Drive layout.
     */
    fun inApp(app: TruckApp, a: QApp, hasCard: Boolean, onMain: Boolean, goMain: () -> Unit) {
        when (quickRoute(a, inHearthTruck = true, hasCard = hasCard, shizuku = shizuku())) {
            QRoute.Card -> {
                if (!onMain) goMain()
                QuickSwitch.askCard(a)
                app.quick.shown(a)
            }
            QRoute.FullScreen -> {
                // the card turns to it too, so coming back shows the same one
                if (hasCard) QuickSwitch.askCard(a)
                full(app, a)
            }
        }
    }

    /** A pick over another app: always full screen. */
    fun overApps(app: TruckApp, a: QApp) {
        if (quickRoute(a, inHearthTruck = false, hasCard = false, shizuku = shizuku()) == QRoute.FullScreen) full(app, a)
    }
}
