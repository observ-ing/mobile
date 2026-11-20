package ing.observ.app

import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.remember
import androidx.compose.runtime.snapshotFlow
import ing.observ.app.types.ExploreMode
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filter

/**
 * Where Explore's grid and list are scrolled to, kept while another view is
 * shown. Switching between them keeps the same observations in view: the
 * view switched to scrolls to the item at the top of the one last scrolled.
 * A view already lined up with that item stays put, so switching back and
 * forth without scrolling comes back to the same place.
 *
 * The grid and the list hold the same items in the same order, so an item's
 * index is the same in both.
 */
@Stable
class ExploreScroll(val grid: LazyGridState, val list: LazyListState) {
    /** The item at the top of the view last scrolled, once one has been. */
    private var top: Int? = null
    // The `top` each view was last lined up with.
    private var gridTop: Int? = null
    private var listTop: Int? = null

    /** Line up the view now shown, then follow its scrolling while it is. */
    suspend fun show(mode: ExploreMode) {
        when (mode) {
            ExploreMode.GRID -> {
                top?.takeIf { it != gridTop }?.let(grid::requestScrollToItem)
                gridTop = top
                follow(grid) { grid.firstVisibleItemIndex.also { gridTop = it } }
            }
            ExploreMode.LIST -> {
                top?.takeIf { it != listTop }?.let(list::requestScrollToItem)
                listTop = top
                follow(list) { list.firstVisibleItemIndex.also { listTop = it } }
            }
            ExploreMode.MAP -> {}
        }
    }

    /** Take `scrolled()` as the top each time a scroll of `state` ends. */
    private suspend fun follow(state: ScrollableState, scrolled: () -> Int) {
        snapshotFlow { state.isScrollInProgress }
            .drop(1)
            .filter { !it }
            .collect { top = scrolled() }
    }
}

@Composable
fun rememberExploreScroll(): ExploreScroll {
    val grid = rememberLazyGridState()
    val list = rememberLazyListState()
    return remember(grid, list) { ExploreScroll(grid, list) }
}
