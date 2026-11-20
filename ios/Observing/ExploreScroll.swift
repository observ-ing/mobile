import SwiftUI

/// Where Explore's grid and list are scrolled to, kept while switching
/// between them, which makes each anew. Switching keeps the same
/// observations in view: the view switched to scrolls to the occurrence at
/// the top of the one last scrolled. The grid goes back to exactly where it
/// was if nothing has been scrolled since; the list, whose offset can't be
/// set, puts that occurrence at the top.
///
/// Changes come only from the user scrolling, so lining a view up doesn't
/// move what the other is lined up with.
@MainActor
final class ExploreScroll {
    /// The occurrence at the top of the view last scrolled, once one has been.
    var top: String?
    /// The `top` the grid was left at, and how far it was scrolled then.
    var gridTop: String?
    var gridOffset: CGFloat?

    /// The first of `order` whose middle is below `visibleTop`, by `frames`
    /// in the same coordinate space: the one at the top of the screen,
    /// counting one mostly under the toolbar as above it.
    static func top(of order: [String], frames: [String: CGRect], visibleTop: CGFloat) -> String? {
        order.first { frames[$0].map { $0.midY > visibleTop } == true }
    }
}

extension ScrollPhase {
    /// A scroll by the user has just ended, rather than one made in code.
    static func userScrollEnded(from old: ScrollPhase, to new: ScrollPhase) -> Bool {
        new == .idle && (old == .interacting || old == .decelerating)
    }
}

/// Where the list's rows are, outside SwiftUI state, since they're only read
/// when a scroll ends.
@MainActor
final class RowFrames {
    var frames: [String: CGRect] = [:]
    /// Where the list is on screen.
    var originY: CGFloat = 0
}
