package dev.hearthos.truck.ui.boards

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.TruckData
import dev.hearthos.truck.ui.LocalStyle
import dev.hearthos.truck.ui.NormalUnits
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.bar.BarCtl
import dev.hearthos.truck.ui.bar.LocalPreview
import dev.hearthos.truck.ui.pages.GaugesPage

/** The main screen in the chosen layout (Settings › Style › Layout). */
@Composable
fun MainBoard(app: TruckApp, go: (Page) -> Unit, ctl: BarCtl) {
    val style = LocalStyle.current
    val r by TruckData.readings.collectAsState()
    when (style.layout) {
        dev.hearthos.truck.data.Layout.Hearth -> HearthBoard(app, go)
        dev.hearthos.truck.data.Layout.Drive -> DriveBoard(app, go)
        dev.hearthos.truck.data.Layout.MapFirst -> MapFirstBoard(app, go)
        dev.hearthos.truck.data.Layout.Cockpit -> CockpitBoard(app, go)
        dev.hearthos.truck.data.Layout.Night -> NightBoard(app, go)
        dev.hearthos.truck.data.Layout.Cards -> CardsBoard(app, go)
        dev.hearthos.truck.data.Layout.Orbit -> OrbitBoard(app, go)
        dev.hearthos.truck.data.Layout.Rail -> RailBoard(app, go, ctl)
        dev.hearthos.truck.data.Layout.Lanes -> LanesBoard(app, go)
        dev.hearthos.truck.data.Layout.Outrun -> OutrunBoard(app, go)
        dev.hearthos.truck.data.Layout.Rugged -> RuggedBoard(app, go)
        // the six more (docs/mockups/hearth-truck-more-layouts)
        dev.hearthos.truck.data.Layout.TowHaul -> TowHaulBoard(app, go)
        dev.hearthos.truck.data.Layout.Calm -> CalmBoard(app, go, ctl)
        dev.hearthos.truck.data.Layout.CoPilot -> CoPilotBoard(app, go, ctl)
        dev.hearthos.truck.data.Layout.Tiles -> TilesBoard(app, go, ctl)
        dev.hearthos.truck.data.Layout.Glass -> GlassBoard(app, go, ctl)
        dev.hearthos.truck.data.Layout.Trail -> TrailBoard(app, go)
        else -> Column(Modifier.fillMaxSize()) {
            TopStrip(r, { go(Page.Quick) })
            Box(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 16.dp)) {
                if (!LocalPreview.current) NormalUnits { GaugesPage(app, go) }
            }
        }
    }
}
