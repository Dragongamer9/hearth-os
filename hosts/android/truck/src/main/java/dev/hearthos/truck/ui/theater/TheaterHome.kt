package dev.hearthos.truck.ui.theater

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.hearthos.theater.Item
import dev.hearthos.truck.TruckApp
import dev.hearthos.truck.data.SHELVES
import dev.hearthos.truck.data.TheaterSite
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.Page
import dev.hearthos.truck.ui.boards.Lab
import kotlinx.coroutines.delay

/** Opens a title's page. */
fun openTitle(go: (Page) -> Unit, site: String, item: Item) { TheaterNav.title.value = TheaterNav.Open(site, item); go(Page.TheaterTitle) }

/** Plays a title (or a site's own page) in the viewer, and puts it at the front of Continue. */
fun watch(app: TruckApp, go: (Page) -> Unit, site: String, item: Item, keep: Boolean = true) {
    val now = System.currentTimeMillis()
    app.theater.change { (if (keep) opened(site, item, now) else this).siteOpened(site, now) }
    TheaterNav.viewing.value = TheaterNav.Open(site, item)
    TheaterNav.fullScreen.value = false
    go(Page.TheaterViewer)
}

/** A site's own page as an item (Open the site). */
fun siteItem(s: TheaterSite) = Item(s.name, s.url)

/**
 * Board 1 · Theater home (docs/mockups/hearth-truck-theater): shelves, Search across your sites, Continue, Favorites,
 * each site's own rows, Your sites and Add a site. Touch first: tap a card for its page, hold it for its options.
 */
@Composable
fun TheaterHome(app: TruckApp, go: (Page) -> Unit) {
    val l = LocalLook.current
    val d = rememberDrive(app)
    val data by app.theater.data.collectAsState()
    val catalogs by app.theater.catalogs.collectAsState()
    val reading by TheaterReads.reading.collectAsState()
    val failed by TheaterReads.failed.collectAsState()
    val shelf by TheaterNav.shelf.collectAsState()
    val problem by app.theater.problem.collectAsState()
    var adding by remember { mutableStateOf(false) }
    var options by remember { mutableStateOf<TheaterSite?>(null) }
    var cardMenu by remember { mutableStateOf<Pair<String, Item>?>(null) }
    var searching by remember { mutableStateOf("") }
    var seeAll by remember { mutableStateOf<Pair<String, String>?>(null) }
    LaunchedEffect(Unit) { TheaterReads.refreshStale(app) }

    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = 30.dp), verticalArrangement = Arrangement.spacedBy(26.dp)) {
            TheaterTop(app, d) { go(Page.Quick) }
            Row(Modifier.fillMaxWidth().padding(horizontal = 40.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(18.dp)) {
                Text("Theater", color = l.text, fontSize = 64.sp, fontWeight = FontWeight.Light, modifier = Modifier.weight(1f))
                Shield(app)
                ActButton("＋ Add a site", height = 76.dp, size = 24.sp) { adding = true }
            }
            // Search: your sites' lists at once, then each site's own search when typing stops
            OutlinedTextField(searching, { searching = it.take(60) }, singleLine = true, shape = RoundedCornerShape(42.dp),
                placeholder = { Text("Search all your sites", fontSize = 27.sp, color = l.soft) },
                leadingIcon = { Icon("search", l.soft, 36.dp) },
                trailingIcon = if (searching.isNotEmpty()) ({ Text("✕", color = l.soft, fontSize = 28.sp, modifier = Modifier.clickable { searching = "" }.padding(16.dp)) }) else null,
                textStyle = TextStyle(fontSize = 27.sp, color = l.text), modifier = Modifier.fillMaxWidth().padding(horizontal = 40.dp))
            problem?.let { p -> Lab(p, 22.sp, l.warn, Modifier.padding(horizontal = 40.dp)) }
            if (searching.isNotBlank()) { SearchResults(app, go, searching) { s, i -> cardMenu = s to i }; return@Column }
            Row(Modifier.fillMaxWidth().padding(horizontal = 40.dp), horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                (listOf("All") + SHELVES + "Favorites").forEach { s -> ShelfChip(if (s == "Favorites") "★ Favorites" else s, shelf == s) { TheaterNav.shelf.value = s } }
            }
            if (data.sites.isEmpty()) {
                // no dead ends: the first site, one tap away
                Column(Modifier.padding(horizontal = 40.dp).fillMaxWidth().clip(RoundedCornerShape(30.dp)).background(l.fx?.glass ?: l.panel).border(1.dp, l.fx?.edge ?: l.line, RoundedCornerShape(30.dp)).padding(40.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
                    Text("Add your first site", color = l.text, fontSize = 36.sp)
                    Lab("Type a video site's link (like the one you watch on your phone). Theater reads its shows and movies into rows here, and plays them on the site with the ad and pop-up blocker on.", 24.sp)
                    ActButton("＋ Add a site", prime = true, modifier = Modifier.width(360.dp)) { adding = true }
                }
            }
            val shown = data.sites.filter { (shelf == "All" || it.shelf == shelf) && shelf != "Favorites" }
            val favs = data.favorites()
            if (shelf == "All") {
                val cont = data.continueList()
                if (cont.isNotEmpty()) {
                    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
                        RowHead("Continue", "what you opened, newest first")
                        CardRow(cont) { t ->
                            val site = data.site(t.site)
                            val left = if (t.dur > 0 && t.pos > 0) "${maxOf(1L, Math.round((t.dur - t.pos) / 60))} min left" else "opened ${whenWords(t.opened)}"
                            TitleCard(app, t.item, listOfNotNull(left, site?.name).joinToString(" · "), 340.dp, 191.dp, progress = t.progress, nameSize = 28.sp, hold = { cardMenu = t.site to t.item }) { openTitle(go, t.site, t.item) }
                        }
                    }
                }
            }
            if ((shelf == "All" || shelf == "Favorites") && favs.isNotEmpty()) {
                Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
                    RowHead("★ Favorites", "${favs.size}")
                    CardRow(favs) { t -> TitleCard(app, t.item, data.site(t.site)?.name ?: "", 170.dp, 255.dp, fav = true, hold = { cardMenu = t.site to t.item }) { openTitle(go, t.site, t.item) } }
                }
            }
            if (shelf == "Favorites" && favs.isEmpty()) Lab("No favorites yet. Hold a card, or open its page, and tap Favorite.", 24.sp, modifier = Modifier.padding(horizontal = 40.dp))
            // each site's own rows
            shown.filter { !it.hidden }.forEach { site ->
                val c = catalogs[site.id]
                if (site.id in reading && (c == null || c.rows.isEmpty())) ReadingRow(site.name)
                c?.rows?.forEach { r ->
                    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
                        RowHead(r.name, if (r.name.startsWith("From ")) "" else "from ${site.name}", more = if (r.items.size > 6) ({ seeAll = site.id to r.name }) else null)
                        CardRow(r.items) { i -> TitleCard(app, i, i.line(), 170.dp, 160.dp, fav = data.kept(site.id, i.url)?.fav == true, nameSize = 22.sp, hold = { cardMenu = site.id to i }) { openTitle(go, site.id, i) } }
                    }
                }
                failed[site.id]?.let { why ->
                    Row(Modifier.padding(horizontal = 40.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                        Lab(why, 22.sp, l.warn, Modifier.weight(1f))
                        ActButton("Try again", height = 64.dp, size = 22.sp) { TheaterReads.refresh(app, site.id) }
                        ActButton("Open the site", height = 64.dp, size = 22.sp) { watch(app, go, site.id, siteItem(site), keep = false) }
                    }
                }
            }
            if (shelf != "Favorites" && data.sites.isNotEmpty()) {
                Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
                    RowHead("Your sites", "${shown.size} on this screen")
                    CardRow(shown + listOf<TheaterSite?>(null)) { s ->
                        if (s == null) AddTile { adding = true }
                        else SiteTile(s, listOfNotNull(s.shelf, catalogs[s.id]?.let { "${it.count} titles" }, if (s.hidden) "rows hidden" else null).joinToString(" · "), hold = { options = s }) { watch(app, go, s.id, siteItem(s), keep = false) }
                    }
                }
            }
        }
        if (adding) AddSiteSheet(app) { adding = false }
        options?.let { s -> SiteOptionsSheet(app, go, s) { options = null } }
        cardMenu?.let { (site, item) -> CardMenu(app, go, site, item) { cardMenu = null } }
        seeAll?.let { (site, row) -> SeeAllSheet(app, go, site, row) { seeAll = null } }
    }
}

/** Search: what your sites list, at once ("In your sites"), then each site's own search ("Results from <site>"). */
@Composable
private fun SearchResults(app: TruckApp, go: (Page) -> Unit, words: String, hold: (String, Item) -> Unit) {
    val l = LocalLook.current
    val catalogs by app.theater.catalogs.collectAsState()
    val data by app.theater.data.collectAsState()
    val local = remember(words, catalogs) { dev.hearthos.theater.CatalogRules.searchLocal(catalogs, words) }
    val remote = remember(words) { mutableStateListOf<Triple<TheaterSite, List<Item>?, String?>>() }
    var asking by remember(words) { mutableStateOf(false) }
    LaunchedEffect(words) {
        delay(1200)   // when typing stops
        asking = true
        TheaterReads.search(app, words) { s, items, why -> remote += Triple(s, items, why) }
    }
    androidx.compose.runtime.DisposableEffect(Unit) { onDispose { TheaterReads.stopSearch() } }
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        RowHead("In your sites", if (local.isEmpty()) "nothing with that name yet" else "${local.size}")
        if (local.isNotEmpty()) CardRow(local) { (s, i) -> TitleCard(app, i, data.site(s)?.name ?: "", 170.dp, 255.dp, hold = { hold(s, i) }) { openTitle(go, s, i) } }
        remote.forEach { (s, items, why) ->
            Spacer(Modifier.height(12.dp))
            RowHead("Results from ${s.name}", why ?: if (items.isNullOrEmpty()) "nothing found" else "${items.size}")
            if (!items.isNullOrEmpty()) CardRow(items) { i -> TitleCard(app, i, i.line(), 170.dp, 255.dp, hold = { hold(s.id, i) }) { openTitle(go, s.id, i) } }
        }
        val searchable = data.sites.count { catalogs[it.id]?.search?.isNotEmpty() == true }
        if (asking && remote.size < searchable) Lab("Asking your sites' own search…", 22.sp, modifier = Modifier.padding(horizontal = 40.dp))
        if (searchable == 0 && data.sites.isNotEmpty()) Lab("None of your sites has a search page Theater found, so only their lists are searched.", 22.sp, modifier = Modifier.padding(horizontal = 40.dp))
    }
}

/** Add a site: its link (typed with the screen's keyboard) and its shelf. */
@Composable
fun AddSiteSheet(app: TruckApp, edit: TheaterSite? = null, close: () -> Unit) {
    val l = LocalLook.current
    var link by remember { mutableStateOf(edit?.url ?: "") }
    var name by remember { mutableStateOf(edit?.name ?: "") }
    var shelf by remember { mutableStateOf(edit?.shelf ?: "Other") }
    var why by remember { mutableStateOf<String?>(null) }
    Sheet(close, top = 240.dp) {
        Text(if (edit == null) "Add a site" else "Edit ${edit.name}", color = l.text, fontSize = 40.sp, fontWeight = FontWeight.Medium)
        Lab("Its link, like kumo.watch or https://kumo.watch", 23.sp)
        OutlinedTextField(link, { link = it.take(300); why = null }, singleLine = true, placeholder = { Text("https://", fontSize = 26.sp) },
            textStyle = TextStyle(fontSize = 26.sp, color = l.text), modifier = Modifier.fillMaxWidth(),
            keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(keyboardType = androidx.compose.ui.text.input.KeyboardType.Uri))
        if (edit != null) OutlinedTextField(name, { name = it.take(60) }, singleLine = true, label = { Text("Name", fontSize = 20.sp) }, textStyle = TextStyle(fontSize = 26.sp, color = l.text), modifier = Modifier.fillMaxWidth())
        Lab("Shelf", 23.sp)
        Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) { SHELVES.forEach { s -> ShelfChip(s, shelf == s) { shelf = s } } }
        why?.let { Lab(it, 22.sp, l.warn) }
        Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
            ActButton("Cancel", Modifier.weight(1f), onClick = close)
            ActButton(if (edit == null) "Add" else "Save", Modifier.weight(1f), prime = true, enabled = link.isNotBlank()) {
                try {
                    var id = edit?.id
                    val ok = if (edit == null) app.theater.change { val (d, s) = addSite(link, shelf, System.currentTimeMillis()); id = s.id; d }
                        else app.theater.change { editSite(edit.id, name, link, shelf) }
                    if (!ok) why = app.theater.problem.value ?: "Couldn't be saved on this screen."
                    else { if (edit == null || edit.url != app.theater.data.value.site(edit.id)?.url) id?.let { TheaterReads.refresh(app, it) }; close() }
                } catch (e: IllegalArgumentException) { why = e.message }
            }
        }
    }
}

/** A site's options: Refresh now, Show or hide its rows, Edit, Remove from Theater. */
@Composable
fun SiteOptionsSheet(app: TruckApp, go: (Page) -> Unit, site: TheaterSite, close: () -> Unit) {
    val l = LocalLook.current
    var editing by remember { mutableStateOf(false) }
    var sure by remember { mutableStateOf(false) }
    val reading by TheaterReads.reading.collectAsState()
    val cat = app.theater.catalogs.collectAsState().value[site.id]
    if (editing) { AddSiteSheet(app, site) { editing = false; close() }; return }
    Sheet(close) {
        Text(site.name, color = l.text, fontSize = 40.sp, fontWeight = FontWeight.Medium)
        Lab(listOfNotNull(site.url, site.shelf, cat?.let { "read ${whenWords(it.updated)}" }).joinToString(" · "), 22.sp)
        ActButton("Open the site", Modifier.fillMaxWidth(), prime = true) { close(); watch(app, go, site.id, siteItem(site), keep = false) }
        ActButton(if (site.id in reading) "Reading the site…" else "Refresh now", Modifier.fillMaxWidth(), enabled = site.id !in reading) { TheaterReads.refresh(app, site.id) }
        ActButton(if (site.hidden) "Show its rows" else "Hide its rows", Modifier.fillMaxWidth()) { app.theater.change { showRows(site.id, site.hidden) }; close() }
        ActButton("Edit name, link or shelf", Modifier.fillMaxWidth()) { editing = true }
        if (!sure) ActButton("Remove from Theater", Modifier.fillMaxWidth(), iconColor = l.warn) { sure = true }
        else {
            Lab("Remove ${site.name}? Its list, and its titles in Continue and Favorites, go too.", 23.sp, l.warn)
            Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                ActButton("Keep it", Modifier.weight(1f)) { sure = false }
                ActButton("Remove", Modifier.weight(1f), prime = true) { app.theater.removeSite(site.id); close() }
            }
        }
    }
}

/** Hold a card: Watch, Favorite, the title's page, the site's options. */
@Composable
private fun CardMenu(app: TruckApp, go: (Page) -> Unit, site: String, item: Item, close: () -> Unit) {
    val l = LocalLook.current
    val data by app.theater.data.collectAsState()
    val kept = data.kept(site, item.url)
    var opts by remember { mutableStateOf(false) }
    val s = data.site(site)
    if (opts && s != null) { SiteOptionsSheet(app, go, s, close); return }
    Sheet(close, top = 420.dp) {
        Text(item.title, color = l.text, fontSize = 36.sp, fontWeight = FontWeight.Medium, maxLines = 2)
        Lab(listOfNotNull(item.line().ifEmpty { null }, s?.name).joinToString(" · "), 22.sp)
        ActButton("Watch on ${s?.name ?: "the site"}", Modifier.fillMaxWidth(), prime = true, icon = "play") { close(); watch(app, go, site, item) }
        ActButton(if (kept?.fav == true) "Take out of Favorites" else "Favorite", Modifier.fillMaxWidth(), icon = "star", iconColor = androidx.compose.ui.graphics.Color(0xFFFFD36B)) { app.theater.change { favorite(site, item, kept?.fav != true, System.currentTimeMillis()) }; close() }
        ActButton("Its page", Modifier.fillMaxWidth()) { close(); openTitle(go, site, item) }
        if (kept?.inContinue == true) ActButton("Take out of Continue", Modifier.fillMaxWidth()) { app.theater.change { outOfContinue(site, item.url) }; close() }
        if (s != null) ActButton("Site options", Modifier.fillMaxWidth()) { opts = true }
    }
}

/** See all: a whole row, as a grid. */
@Composable
private fun SeeAllSheet(app: TruckApp, go: (Page) -> Unit, site: String, row: String, close: () -> Unit) {
    val l = LocalLook.current
    val items = app.theater.catalogs.collectAsState().value[site]?.rows?.firstOrNull { it.name == row }?.items.orEmpty()
    Sheet(close, top = 120.dp) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(row, color = l.text, fontSize = 40.sp, modifier = Modifier.weight(1f))
            ActButton("Close", height = 64.dp, size = 22.sp, onClick = close)
        }
        Column(Modifier.height(1300.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(22.dp)) {
            items.chunked(5).forEach { r ->
                Row(horizontalArrangement = Arrangement.spacedBy(18.dp)) { r.forEach { i -> TitleCard(app, i, i.line(), 170.dp, 230.dp) { close(); openTitle(go, site, i) } } }
            }
        }
    }
}
