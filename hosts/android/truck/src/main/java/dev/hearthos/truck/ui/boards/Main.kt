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
        else -> Column(Modifier.fillMaxSize()) {
            TopStrip(r, { go(Page.Quick) })
            Box(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 16.dp)) {
                if (!LocalPreview.current) NormalUnits { GaugesPage(app, go) }
            }
        }
    }
}
