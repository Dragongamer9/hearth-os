package dev.hearthos.truck.ui.theater

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.theater.CatalogRules
import dev.hearthos.theater.KIND_WORDS
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.boards.Lab
import dev.hearthos.truck.ui.boards.StripPill

/**
 * Board 2 · A title's page: the poster, its name, kind, episodes or year and the site's own words, all read from the
 * site; Watch on <site>, Favorite, Open the site, Site options, Take out of Continue; the same title on your other
 * sites; more from its row.
 */
@Composable
fun TheaterTitlePage(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val open by TheaterNav.title.collectAsState()
    val o = open
    if (o == null) { LaunchedEffect(Unit) { go(Page.Theater) }; return }
    val d = rememberDrive(app)
    val data by app.theater.data.collectAsState()
    val catalogs by app.theater.catalogs.collectAsState()
    val site = data.site(o.site)
    val kept = data.kept(o.site, o.item.url)
    val item = o.item
    var opts by remember { mutableStateOf(false) }
    val row = catalogs[o.site]?.rows?.firstOrNull { r -> r.items.any { it.url == item.url } }
    val inRows = catalogs[o.site]?.rows?.filter { r -> r.items.any { it.url == item.url } }?.map { it.name }.orEmpty()
    val also = remember(catalogs, item.title) { CatalogRules.sameName(catalogs, o.site, item.title) }
    Box(Modifier.fillMaxSize()) {
        Box(Modifier.fillMaxWidth().height(900.dp).background(Brush.verticalGradient(listOf(artColors(item.title)[0].copy(alpha = 0.45f), artColors(item.title)[1].copy(alpha = 0.3f), Color.Transparent))))
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = 30.dp), verticalArrangement = Arrangement.spacedBy(26.dp)) {
            TheaterTop(app, d) { go(Page.Quick) }
            Row(Modifier.padding(horizontal = 40.dp)) { StripPill(onClick = { go(Page.Theater) }) { Icon("back", l.soft, 30.dp); Text("Theater", color = l.text, fontSize = 24.sp) } }
            Row(Modifier.fillMaxWidth().padding(horizontal = 60.dp), horizontalArrangement = Arrangement.spacedBy(40.dp)) {
                Poster(app, item, 340.dp, 510.dp, nameSize = 40.sp)
                Column(Modifier.weight(1f).padding(top = 10.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
                    val kind = listOfNotNull(site?.shelf, KIND_WORDS[item.kind]?.lowercase()).joinToString(" · ")
                    if (kind.isNotEmpty()) Text(kind.uppercase(), color = l.accent, fontSize = 22.sp, letterSpacing = 2.sp)
                    Text(item.title, color = l.text, fontSize = 62.sp, fontWeight = FontWeight.Light, lineHeight = 66.sp)
                    Text(listOfNotNull(item.line().ifEmpty { null }, site?.let { "on ${it.name}" }).joinToString(" · "), color = l.soft, fontSize = 25.sp)
                    if (item.desc.isNotEmpty()) Text(item.desc, color = l.soft, fontSize = 24.sp, lineHeight = 36.sp, maxLines = 6)
                    val when_ = kept?.opened?.takeIf { it > 0 }?.let { "You opened it last ${whenWords(it)}" }
                    val where = if (inRows.isNotEmpty()) "in " + inRows.take(2).joinToString(" and ") else null
                    listOfNotNull(when_, where).joinToString(" · ").takeIf { it.isNotEmpty() }?.let { Lab(it, 22.sp) }
                }
            }
            Row(Modifier.fillMaxWidth().padding(horizontal = 60.dp), horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                val resume = kept?.takeIf { it.dur > 0 && it.pos > 30 && it.progress < 0.97 }
                ActButton(if (resume != null) "Resume on ${site?.name ?: "the site"}" else "Watch on ${site?.name ?: "the site"}", Modifier.weight(2f), prime = true, icon = "play") { watch(app, go, o.site, item) }
                ActButton(if (kept?.fav == true) "Favorite ✓" else "Favorite", Modifier.weight(1f), icon = "star", iconColor = Color(0xFFFFD36B)) {
                    app.theater.change { favorite(o.site, item, kept?.fav != true, System.currentTimeMillis()) }
                }
            }
            Row(Modifier.fillMaxWidth().padding(horizontal = 60.dp), horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                ActButton("Open the site", Modifier.weight(1f), enabled = site != null, size = 24.sp) { site?.let { watch(app, go, it.id, siteItem(it), keep = false) } }
                ActButton("Site options", Modifier.weight(1f), enabled = site != null, size = 24.sp) { opts = true }
                if (kept?.inContinue == true) ActButton("Take out of Continue", Modifier.weight(1f), size = 24.sp) { app.theater.change { outOfContinue(o.site, item.url) } }
                else Spacer(Modifier.weight(1f))
            }
            if (also.isNotEmpty()) Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
                RowHead("Also on your other sites", "the same name, found in their lists")
                CardRow(also) { (s, i) -> TitleCard(app, i, listOfNotNull(data.site(s)?.name, i.line().ifEmpty { null }).joinToString(" · "), 340.dp, 191.dp, nameSize = 28.sp) { openTitle(go, s, i) } }
            }
            val more = row?.items?.filter { it.url != item.url }.orEmpty()
            if (row != null && more.isNotEmpty()) Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
                RowHead("More from ${row.name.removePrefix("From ")}", site?.name ?: "")
                CardRow(more) { i -> TitleCard(app, i, i.line(), 170.dp, 210.dp, nameSize = 22.sp) { openTitle(go, o.site, i) } }
            }
            Spacer(Modifier.width(1.dp))
        }
        if (opts && site != null) SiteOptionsSheet(app, go, site) { opts = false }
    }
}
