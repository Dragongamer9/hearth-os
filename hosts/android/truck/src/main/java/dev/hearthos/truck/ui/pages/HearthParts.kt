package dev.hearthos.truck.ui.pages

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupProperties
import dev.hearthos.truck.ui.Icon
import dev.hearthos.truck.ui.LocalLook
import dev.hearthos.truck.ui.bar.onBrush
import dev.hearthos.truck.ui.card
import dev.hearthos.truck.ui.family
import dev.hearthos.truck.ui.lit2
import dev.hearthos.truck.ui.rim
import dev.hearthos.truck.ui.shape

/** The pieces the search, quick settings and Settings pages share, as on the PC (docs/mockups/hearth-truck-match-hearth). */

/** A panel's inside card. */
@Composable
fun Modifier.hearthCard(on: Boolean = false): Modifier {
    val l = LocalLook.current
    val shape = l.shape(l.radius.dp)
    return clip(shape).background(if (on) l.onBrush() else SolidColor(l.card)).border(1.dp, if (on) l.accent else if (l.cut) l.line else l.fx?.edge ?: l.line, shape)
}

/** The search box: dark, with the look's second color round it. */
@Composable
fun HearthSearch(text: String, hint: String, height: Dp, size: TextUnit, focus: FocusRequester? = null, modifier: Modifier = Modifier, go: () -> Unit = {}, change: (String) -> Unit) {
    val l = LocalLook.current
    val shape = l.shape(l.radius.dp)
    Row(
        modifier.fillMaxWidth().height(height).clip(shape).background(if (l.cut) Color(0xFF07060D) else l.bg.copy(alpha = 0.55f)).border(1.5.dp, if (l.cut) l.lit2 else l.fx?.edge ?: l.line, shape).padding(horizontal = 28.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        Icon("h-search", l.text, (size.value * 1.25f).dp)
        Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
            if (text.isEmpty()) Text(hint, color = l.soft, fontSize = size, maxLines = 1, overflow = TextOverflow.Ellipsis)
            BasicTextField(
                text, { change(it.take(80)) }, singleLine = true, textStyle = TextStyle(color = l.text, fontSize = size, fontFamily = l.family()), cursorBrush = SolidColor(l.accent),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search), keyboardActions = KeyboardActions(onSearch = { go() }),
                modifier = Modifier.fillMaxWidth().then(if (focus != null) Modifier.focusRequester(focus) else Modifier),
            )
        }
        if (text.isNotEmpty()) Box(Modifier.size(height * 0.7f).clickable { change("") }.semantics { contentDescription = "Clear" }, contentAlignment = Alignment.Center) { Icon("h-x", l.soft, 30.dp) }
    }
}

/** A button ("All settings", "Show"). */
@Composable
fun HearthButton(text: String, icon: String? = null, after: String? = null, on: Boolean = false, enabled: Boolean = true, height: Dp = 62.dp, size: TextUnit = 24.sp, modifier: Modifier = Modifier, press: () -> Unit) {
    val l = LocalLook.current
    val shape = if (l.cut) l.shape(14.dp) else RoundedCornerShape(99.dp)
    val c = if (!enabled) l.muted else if (on) l.ink else l.text
    Row(
        modifier.height(height).clip(shape).background(if (on && enabled) l.onBrush() else SolidColor(if (l.cut) l.panel2 else l.panel2.copy(alpha = 0.55f))).border(1.dp, if (on && enabled) l.accent else l.fx?.tick ?: l.line, shape)
            .clickable(enabled = enabled, onClick = press).padding(horizontal = 24.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally),
    ) {
        if (icon != null) Icon(icon, c, 28.dp)
        Text(text, color = c, fontSize = size, fontWeight = FontWeight.SemiBold, maxLines = 1)
        if (after != null) Icon(after, c, 26.dp)
    }
}

/** A drop-down: what's picked, and the list of the others when it's tapped. */
@Composable
fun <T> HearthDrop(now: String, options: List<Pair<T, String>>, on: T?, pick: (T) -> Unit) {
    val l = LocalLook.current
    var open by remember { mutableStateOf(false) }
    Box {
        HearthButton(now, after = "h-down", height = 64.dp) { open = true }
        if (open) Popup(alignment = Alignment.TopEnd, offset = IntOffset(0, 0), onDismissRequest = { open = false }, properties = PopupProperties(focusable = true)) {
            val shape = l.shape(22.dp)
            Column(Modifier.widthIn(min = 360.dp, max = 560.dp).heightIn(max = 900.dp).clip(shape).background(l.panel).rim(l, shape).verticalScroll(rememberScrollState()).padding(10.dp)) {
                options.forEach { (v, w) ->
                    val lit = v == on
                    Box(
                        Modifier.fillMaxWidth().height(70.dp).clip(l.shape(14.dp)).background(if (lit) l.onBrush() else SolidColor(Color.Transparent)).clickable { open = false; pick(v) }.padding(horizontal = 22.dp),
                        contentAlignment = Alignment.CenterStart,
                    ) { Text(w, color = if (lit) l.ink else l.text, fontSize = 26.sp, fontWeight = if (lit) FontWeight.Bold else FontWeight.Medium, maxLines = 1) }
                }
            }
        }
    }
}

/** A slider as on the PC: a whole bar filled to the level, its icon on it. `level` null: it can't be read. */
@Composable
fun HearthSlide(icon: String, level: Float?, says: String, height: Dp = 84.dp, set: (Float) -> Unit) {
    val l = LocalLook.current
    // follows the finger while it moves; the real level again once it's let go
    var held by remember { mutableStateOf<Float?>(null) }
    LaunchedEffect(level) { held = null }
    BoxWithConstraints(Modifier.fillMaxWidth().height(height).hearthCard().semantics { contentDescription = says }) {
        val w = constraints.maxWidth.toFloat()
        val now = (held ?: level ?: 0f).coerceIn(0f, 1f)
        Box(Modifier.fillMaxHeight().fillMaxWidth(now).background(l.onBrush()))
        Box(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { val v = (it.x / w).coerceIn(0f, 1f); held = v; set(v) } }
            .pointerInput(Unit) { detectDragGestures { ch, _ -> val v = (ch.position.x / w).coerceIn(0f, 1f); held = v; set(v) } })
        Box(Modifier.align(Alignment.CenterStart).offset(x = height * 0.35f)) { Icon(icon, if (now > 0.09f) l.ink else l.text, 40.dp) }
    }
}

/** A setting's row on the new pages: icon, name, a line, and its control. */
@Composable
fun HearthRow(icon: String?, name: String, about: String, line: Boolean = true, spot: String? = null, control: @Composable () -> Unit = {}) {
    val l = LocalLook.current
    Column(if (spot != null) Modifier.spot(spot) else Modifier) {
        if (line) Box(Modifier.fillMaxWidth().height(1.dp).background(l.line))
        Row(Modifier.fillMaxWidth().heightIn(min = 104.dp).padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(22.dp)) {
            if (icon != null) Icon(icon, l.text, 38.dp)
            Column(Modifier.weight(1f)) {
                Text(name, color = l.text, fontSize = 28.sp, lineHeight = 33.sp, fontWeight = FontWeight.SemiBold)
                if (about.isNotBlank()) Text(about, color = l.soft, fontSize = 23.sp, lineHeight = 29.sp)
            }
            control()
        }
    }
}
