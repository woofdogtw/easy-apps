// A thumb to drag through a long list, like the fast scroll of the Android views: it shows while
// the list scrolls, and while it is dragged, it tells which group the list is at.
package tw.idv.woofdog.easyhealthrecord.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LocalContentColor
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import kotlinx.coroutines.delay

private val THUMB_HEIGHT = 48.dp
private val THUMB_WIDTH = 6.dp
/** Wider than the thumb, for a finger. */
private val TOUCH_WIDTH = 32.dp
/** Shorter lists scroll well enough by hand. */
private const val MIN_PAGES = 4
private const val HIDE_DELAY = 1500L

/** `label` shows the group of a row of the list while the thumb is dragged. */
@Composable
fun FastScroll(
    state: LazyListState,
    label: @Composable (row: Int) -> Unit,
    modifier: Modifier = Modifier,
    list: @Composable () -> Unit,
) {
    BoxWithConstraints(modifier) {
        list()
        Thumb(state, constraints.maxHeight.toFloat(), label)
    }
}

/** Where the parts are, for the gestures; not state, because nothing is drawn from them. */
private class Places {
    var track: LayoutCoordinates? = null
    var thumb: LayoutCoordinates? = null
}

@Composable
private fun BoxScope.Thumb(state: LazyListState, track: Float, label: @Composable (Int) -> Unit) {
    var dragging by remember { mutableStateOf(false) }
    var shown by remember { mutableStateOf(false) }
    val scrolling = state.isScrollInProgress
    LaunchedEffect(scrolling, dragging) {
        if (scrolling || dragging) {
            shown = true
        } else {
            delay(HIDE_DELAY)
            shown = false
        }
    }
    val alpha by animateFloatAsState(if (shown) 1f else 0f, label = "fast scroll")
    val info = state.layoutInfo
    val visible = info.visibleItemsInfo
    val total = info.totalItemsCount
    // Hidden, it takes no touches from the list.
    if (visible.isEmpty() || total < visible.size * MIN_PAGES || alpha == 0f) return

    val thumb = with(LocalDensity.current) { THUMB_HEIGHT.toPx() }
    val room = (track - thumb).coerceAtLeast(1f)
    val last = (total - visible.size).coerceAtLeast(1)
    // From the scroll position, not the first visible item, which may be a pinned header.
    val index = state.firstVisibleItemIndex
    val size = visible.firstOrNull { it.index == index }?.size ?: 1
    val fraction =
        if (!state.canScrollForward) 1f
        else (index + state.firstVisibleItemScrollOffset.toFloat() / size.coerceAtLeast(1)) / last
    val top = fraction.coerceIn(0f, 1f) * room
    val places = remember { Places() }
    // Read by the gesture, which must not restart while the finger is down.
    val lastRow by rememberUpdatedState(last)
    val roomNow by rememberUpdatedState(room)

    Box(Modifier.matchParentSize().onGloballyPositioned { places.track = it })
    if (dragging) {
        Box(
            Modifier.align(Alignment.TopEnd)
                .offset { IntOffset(0, top.roundToInt()) }
                .padding(end = TOUCH_WIDTH + 8.dp)
                .height(THUMB_HEIGHT)
                .clip(RoundedCornerShape(8.dp))
                .background(palette.primary)
                .padding(horizontal = 16.dp),
            contentAlignment = Alignment.Center,
        ) {
            CompositionLocalProvider(LocalContentColor provides palette.primaryForeground) {
                label(state.firstVisibleItemIndex)
            }
        }
    }
    Box(
        Modifier.align(Alignment.TopEnd)
            .offset { IntOffset(0, top.roundToInt()) }
            .size(TOUCH_WIDTH, THUMB_HEIGHT)
            .alpha(alpha)
            .onGloballyPositioned { places.thumb = it }
            .pointerInput(state) {
                awaitEachGesture {
                    val down = awaitFirstDown()
                    down.consume()
                    // Measured in the track, because the thumb moves under the finger.
                    fun inTrack(at: Offset): Float? {
                        val track = places.track ?: return null
                        val thumb = places.thumb ?: return null
                        return track.localPositionOf(thumb, at).y
                    }
                    val grab = down.position.y
                    dragging = true
                    try {
                        while (true) {
                            val event = awaitPointerEvent()
                            val change = event.changes.firstOrNull { it.id == down.id } ?: break
                            if (!change.pressed) break
                            change.consume()
                            val y = inTrack(change.position) ?: continue
                            val to = ((y - grab) / roomNow).coerceIn(0f, 1f)
                            state.requestScrollToItem((to * lastRow).roundToInt())
                        }
                    } finally {
                        dragging = false
                    }
                }
            },
    ) {
        Box(
            Modifier.align(Alignment.CenterEnd)
                .padding(end = 4.dp)
                .size(THUMB_WIDTH, THUMB_HEIGHT)
                .clip(RoundedCornerShape(THUMB_WIDTH / 2))
                .background(if (dragging) palette.primary else palette.mutedForeground),
        )
    }
}
