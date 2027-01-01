import SharedTypes
import SwiftUI

extension GridSize {
    /// The sizes a pinch steps through, smallest first. Automatic isn't one.
    static let steps: [GridSize] = [.small, .medium, .large, .extraLarge]
    static let choices: [GridSize] = [.automatic] + steps

    /// The size Automatic stands for at this width: Medium on a phone, Large
    /// from 600 points (iPad, phones in landscape). Small and Extra Large are
    /// only ever chosen.
    func resolved(width: CGFloat) -> GridSize {
        switch self {
        case .automatic: width >= 600 ? .large : .medium
        default: self
        }
    }

    var label: String {
        switch self {
        case .automatic: "Automatic"
        case .small: "Small"
        case .medium: "Medium"
        case .large: "Large"
        case .extraLarge: "Extra Large"
        }
    }

    /// The narrowest a card may be; the grid fits as many columns as it can.
    /// These give 4, 3 and 2 across on iPhones.
    fileprivate var minWidth: CGFloat {
        switch self {
        case .small: 72
        case .large, .extraLarge: 150
        default: 96
        }
    }

    fileprivate var gap: CGFloat {
        switch self {
        case .small: 4
        case .large, .extraLarge: 16
        default: 8
        }
    }

    fileprivate func step(_ by: Int) -> GridSize? {
        guard let index = Self.steps.firstIndex(of: self) else { return nil }
        let next = index + by
        return Self.steps.indices.contains(next) ? Self.steps[next] : nil
    }
}

/// How far a pinch has to scale the grid before letting go changes the size.
private let grow: CGFloat = 1.25
private let shrink: CGFloat = 0.8

/// Where each card is on screen, in global coordinates, kept outside SwiftUI's
/// state so scrolling doesn't redraw the grid.
private final class CardFrames {
    var frames: [String: CGRect] = [:]
    /// The frames when the current pinch started, before any scaling.
    var atPinchStart: [String: CGRect] = [:]
    /// How far the grid is scrolled.
    var offset: CGFloat = 0
    /// How far the grid's content is inset under the top toolbar.
    var insetTop: CGFloat = 0

    /// How far the grid is scrolled from the top of its content, as
    /// ScrollPosition counts it, rather than from under the toolbar.
    var scrolled: CGFloat { offset + insetTop }

    /// The card that was at `point` when the pinch started.
    func card(at point: CGPoint) -> String? {
        atPinchStart.first { $0.value.contains(point) }?.key
    }
}

/// Where the cards were on screen when a pinch changed the grid's size. While
/// `settling` is false each card is drawn there, in the new layout; turning it
/// on inside an animation moves every card to its new place. Each pinch's
/// morph has its own id, so a quick second pinch isn't settled or cleared by
/// the first one's steps.
private struct Morph {
    let id = UUID()
    let from: [String: CGRect]
    var settling = false
}

/// Explore as a grid of photo cards. Pinching steps the card size up or down
/// one size and saves it as the Grid Size setting; the card under the fingers
/// stays in view.
struct ExploreGrid<Notices: View>: View {
    @Environment(Core.self) private var core
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// Opens an occurrence. The grid's cards are buttons rather than
    /// navigation links, so a tap that ends a pinch can be ignored.
    let onOpen: (OccurrenceView) -> Void
    /// Where the grid was left, shared with the list.
    let scroll: ExploreScroll
    @ViewBuilder let notices: Notices

    @State private var viewport = CGSize.zero
    /// Where the grid is on screen, as drawn: during a pinch, scaled.
    @State private var origin = CGPoint.zero
    /// Where the grid was when the pinch started, before any scaling: a
    /// pinch's location and scaling are in the grid's own space, and this
    /// turns them into the global space the card frames are in.
    @State private var pinchOrigin = CGPoint.zero
    /// How far the current pinch has gone: 1 is no change.
    @State private var zoom: CGFloat = 1
    /// What's drawn: the grid scaled about its top leading corner, then
    /// moved. A pinch scales around the fingers.
    @State private var scale: CGFloat = 1
    @State private var shift = CGSize.zero
    @State private var pinchStart: CGPoint?
    /// True while fingers are pinching. SwiftUI resets it when a gesture is
    /// cancelled, when `onEnded` never runs.
    @GestureState private var pinching = false
    @State private var position = ScrollPosition(idType: String.self)
    @State private var frames = CardFrames()
    @State private var morph: Morph?
    /// The grid fades in from this after a size change with Reduce Motion on.
    @State private var fade: Double = 1
    /// Taps on cards do nothing until then. A pinch runs alongside the
    /// cards' own taps, so a finger lifting at the end of one would
    /// otherwise open whatever card it was on.
    @State private var ignoreTapsUntil = Date.distantPast

    private var size: GridSize { core.view.gridSize.resolved(width: viewport.width) }

    /// The size letting go now would land on, if any.
    private var target: GridSize? {
        if zoom >= grow { return size.step(1) }
        if zoom <= shrink { return size.step(-1) }
        return nil
    }

    private var columns: [GridItem] {
        if size == .extraLarge {
            return [GridItem(.flexible())]
        }
        return [GridItem(.adaptive(minimum: size.minWidth), spacing: size.gap)]
    }

    var body: some View {
        ScrollView {
            // The lazy grid is the scroll view's own content, so scrolling to a
            // card's id finds it. The notices and the spinner are its header
            // and footer; the footer is only made, and only asks for the next
            // page, once it scrolls into view.
            LazyVGrid(
                columns: columns,
                // Medium cards have a name under the photo, which needs room
                // between rows.
                spacing: size == .medium ? 16 : size.gap
            ) {
                Section {
                    ForEach(core.view.explore, id: \.uri) { occurrence in
                        Button {
                            if Date.now >= ignoreTapsUntil { onOpen(occurrence) }
                        } label: {
                            OccurrenceCard(occurrence: occurrence, size: size)
                        }
                        .buttonStyle(.plain)
                        .visualEffect { [morph] content, proxy in
                            // Drawn where it was before the size changed, then
                            // eased to where it is now. A card that wasn't on
                            // screen then fades in instead.
                            let frame = proxy.frame(in: .global)
                            let from = morph.flatMap {
                                $0.settling ? nil : $0.from[occurrence.uri]
                            }
                            let start = from.map { $0.width / max(frame.width, 1) } ?? 1
                            let arriving = morph.map { !$0.settling } == true && from == nil
                            return content
                                .scaleEffect(start, anchor: .topLeading)
                                .offset(
                                    x: from.map { $0.minX - frame.minX } ?? 0,
                                    y: from.map { $0.minY - frame.minY } ?? 0
                                )
                                .opacity(arriving ? 0 : 1)
                        }
                        .onGeometryChange(for: CGRect.self) {
                            $0.frame(in: .global)
                        } action: { frame in
                            frames.frames[occurrence.uri] = frame
                        }
                        .onDisappear { [frames] in frames.frames[occurrence.uri] = nil }
                    }
                } header: {
                    notices
                        .font(.footnote)
                        .frame(maxWidth: .infinity, alignment: .leading)
                } footer: {
                    if core.view.canLoadMore {
                        ProgressView()
                            .frame(maxWidth: .infinity)
                            .padding()
                            // Asks again whenever a page arrives while it's
                            // still in view, as at Small, where a page can fit
                            // on one screen. The core ignores the ask while a
                            // page loads.
                            .task(id: core.view.explore.count) {
                                core.update(.loadMoreExplore)
                            }
                    }
                }
            }
            .scrollTargetLayout()
            // A single column stops widening at 600 points, so an iPad doesn't
            // get one card the width of the screen.
            .frame(maxWidth: size == .extraLarge ? 600 : .infinity)
            .frame(maxWidth: .infinity)
            .padding(.horizontal, 16)
            .opacity(fade)
        }
        .scrollPosition($position, anchor: .center)
        .onScrollGeometryChange(for: CGFloat.self) { $0.contentOffset.y } action: { _, offset in
            frames.offset = offset
        }
        .onScrollGeometryChange(for: CGFloat.self) { $0.contentInsets.top } action: { _, inset in
            frames.insetTop = inset
        }
        .onScrollPhaseChange { old, new in
            guard ScrollPhase.userScrollEnded(from: old, to: new) else { return }
            // The grid's frame starts below the top toolbar, though its
            // content scrolls under it.
            scroll.top = ExploreScroll.top(
                of: core.view.explore.map(\.uri),
                frames: frames.frames,
                visibleTop: origin.y
            )
            scroll.gridTop = scroll.top
            scroll.gridOffset = frames.scrolled
        }
        .task { await lineUp() }
        .background(size == .large || size == .extraLarge
            ? Color(.systemGroupedBackground)
            : Color(.systemBackground))
        .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: {
            viewport = $0.size
            origin = $0.origin
        }
        .simultaneousGesture(pinch)
        // Transforms what's on screen rather than the whole scroll content,
        // so card frames and the pinch's location stay in the same unscaled
        // space.
        .scaleEffect(scale, anchor: .topLeading)
        .offset(shift)
        .overlay(alignment: .top) {
            if let target {
                Label(target.label, systemImage: "square.grid.2x2")
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(.white)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 6)
                    .background(.black.opacity(0.7), in: .capsule)
                    .padding(.top, 8)
                    .allowsHitTesting(false)
            }
        }
        .sensoryFeedback(.selection, trigger: target) { _, new in new != nil }
        .onChange(of: pinching) { _, active in
            guard !active else { return }
            // A cancelled pinch (a call, the app going to the background)
            // never reaches onEnded, which would leave taps ignored and the
            // grid scaled. Checked a turn later, after onEnded has had its go.
            Task { @MainActor in
                guard pinchStart != nil else { return }
                pinchStart = nil
                zoom = 1
                ignoreTapsUntil = .now.addingTimeInterval(0.5)
                withAnimation(.spring(duration: 0.3)) {
                    scale = 1
                    shift = .zero
                }
            }
        }
        .refreshable { core.update(.refreshExplore) }
    }

    private var pinch: some Gesture {
        MagnifyGesture()
            .updating($pinching) { _, active, _ in active = true }
            .onChanged { value in
                if pinchStart == nil {
                    pinchStart = value.startLocation
                    pinchOrigin = origin
                    frames.atPinchStart = frames.frames
                    ignoreTapsUntil = .distantFuture
                }
                // Past the smallest or largest size the grid only gives a
                // little, so it reads as an end stop.
                let low: CGFloat = size.step(-1) == nil ? 0.95 : 0.6
                let high: CGFloat = size.step(1) == nil ? 1.05 : 1.8
                zoom = min(max(value.magnification, low), high)
                guard !reduceMotion else { return }
                // Scaling about the top leading corner, then moving back by
                // the fingers' share, is scaling around the fingers.
                scale = zoom
                shift = CGSize(
                    width: value.startLocation.x * (1 - zoom),
                    height: value.startLocation.y * (1 - zoom)
                )
            }
            .onEnded { _ in
                let chosen = target
                let start = pinchStart
                pinchStart = nil
                zoom = 1
                // Fingers rarely lift together; give the last one a moment.
                ignoreTapsUntil = .now.addingTimeInterval(0.5)
                guard let chosen else {
                    withAnimation(.spring(duration: 0.3)) {
                        scale = 1
                        shift = .zero
                    }
                    return
                }
                let card = start.flatMap {
                    frames.card(at: CGPoint(x: $0.x + pinchOrigin.x, y: $0.y + pinchOrigin.y))
                }
                var instant = Transaction()
                instant.disablesAnimations = true
                // Reduce Motion skips the live scaling and the moving cards:
                // the new size fades in instead. Its layout still changes at
                // once; an animated change of the lazy grid's layout loses
                // the scroll position.
                guard !reduceMotion else {
                    withTransaction(instant) {
                        fade = 0
                        core.update(.setGridSize(chosen))
                    }
                    Task { @MainActor in
                        if let card { await reveal(card, anchor: .center) }
                        withAnimation(.easeInOut(duration: 0.2)) { fade = 1 }
                    }
                    return
                }
                // Every card on screen, where the pinch left it: its frame at
                // the start, scaled and moved the way the pinch drew it.
                let from = frames.atPinchStart.mapValues {
                    CGRect(
                        x: ($0.minX - pinchOrigin.x) * scale + shift.width + pinchOrigin.x,
                        y: ($0.minY - pinchOrigin.y) * scale + shift.height + pinchOrigin.y,
                        width: $0.width * scale,
                        height: $0.height * scale
                    )
                }
                // Change size at once, drawing each card where it was.
                let next = Morph(from: from)
                withTransaction(instant) {
                    morph = next
                    scale = 1
                    shift = .zero
                    core.update(.setGridSize(chosen))
                }
                Task { @MainActor in
                    // Bring the card that was under the fingers to the
                    // middle. The cards stay drawn where they were, whatever
                    // the scroll.
                    if let card { await reveal(card, anchor: .center) }
                    guard morph?.id == next.id else { return }
                    // Then move every card to its new place.
                    withAnimation(.spring(duration: 0.45, bounce: 0.1)) {
                        morph?.settling = true
                    } completion: {
                        if morph?.id == next.id { morph = nil }
                    }
                }
            }
    }

    /// Back to where the grid was left, or, if the list has been scrolled
    /// since, to the occurrence at the top of the list. See ExploreScroll.
    private func lineUp() async {
        guard let top = scroll.top else { return }
        if scroll.gridTop == top, let offset = scroll.gridOffset {
            try? await Task.sleep(for: .milliseconds(16))
            var instant = Transaction()
            instant.disablesAnimations = true
            withTransaction(instant) { position.scrollTo(y: offset) }
            return
        }
        await reveal(top, anchor: .top)
        scroll.gridTop = top
        scroll.gridOffset = frames.scrolled
    }

    /// Scrolls `card` to `anchor` on screen, as once a new size has laid
    /// out. The lazy grid places a card it hasn't made yet by estimate, so
    /// this scrolls again, a frame apart, until a scroll no longer moves the
    /// grid: the card is in place, or the list can't go any further.
    private func reveal(_ card: String, anchor: UnitPoint) async {
        var instant = Transaction()
        instant.disablesAnimations = true
        var last: CGFloat?
        for _ in 0..<6 {
            try? await Task.sleep(for: .milliseconds(16))
            withTransaction(instant) { position.scrollTo(id: card, anchor: anchor) }
            try? await Task.sleep(for: .milliseconds(16))
            if let last, abs(frames.offset - last) < 0.5 { return }
            last = frames.offset
        }
    }
}

/// One occurrence in the grid, with more detail the bigger the size.
private struct OccurrenceCard: View {
    let occurrence: OccurrenceView
    let size: GridSize

    private var date: String? { Dates.short(occurrence.eventDate) }
    private var photos: Int { occurrence.imageUrls.count }

    private var summary: String {
        let count = switch photos {
        case 0: "no photos"
        case 1: "1 photo"
        default: "\(photos) photos"
        }
        return [occurrence.title, date, "by \(occurrence.observer)", count]
            .compactMap { $0 }
            .joined(separator: ", ")
    }

    var body: some View {
        content
            .contentShape(.rect)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(summary)
    }

    /// Large and Extra Large cards sit on a raised background with the
    /// details under the photo.
    private var isCard: Bool { size == .large || size == .extraLarge }

    /// One structure for every size, so the photo stays the same view as the
    /// size changes and animates to its new frame, while the details around
    /// it fade in or out.
    private var content: some View {
        VStack(alignment: .leading, spacing: size == .medium ? 6 : 0) {
            // A full-width square would fill most of a phone screen, so a
            // single column shows its photos 4:3.
            CardPhoto(url: occurrence.thumbUrl, iconSize: iconSize,
                      ratio: size == .extraLarge ? 4 / 3 : 1)
                .overlay(alignment: .topTrailing) {
                    if size != .small {
                        PhotoCount(count: photos).padding(isCard ? 8 : 6)
                    }
                }
                .clipShape(.rect(cornerRadius: photoRadius))
            if size == .medium {
                CardTitle(occurrence: occurrence).font(.footnote.weight(.semibold))
            }
            if isCard {
                details
            }
        }
        .background(isCard ? Color(.secondarySystemGroupedBackground) : .clear)
        .clipShape(.rect(cornerRadius: isCard ? 12 : 0))
    }

    private var iconSize: CGFloat {
        switch size {
        case .small: 22
        case .medium: 30
        default: 40
        }
    }

    /// The card's own corners round a Large photo's top; it has none itself.
    private var photoRadius: CGFloat {
        switch size {
        case .small: 8
        case .medium: 12
        default: 0
        }
    }

    private var details: some View {
        VStack(alignment: .leading, spacing: 2) {
            CardTitle(occurrence: occurrence).font(.headline)
            Text(subtitle)
                .font(.subheadline)
                .foregroundStyle(.secondary)
                .lineLimit(1)
            HStack(spacing: 6) {
                Avatar(
                    name: occurrence.observer,
                    url: occurrence.observerAvatar,
                    size: 20,
                    font: .caption2
                )
                // A single column has room for whose it is.
                let meta = size == .extraLarge
                    ? [occurrence.observer, date].compactMap { $0 }.joined(separator: " · ")
                    : date
                if let meta {
                    Text(meta)
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
            }
            .padding(.top, 6)
        }
        .padding(.horizontal, 12)
        .padding(.top, 10)
        .padding(.bottom, 12)
    }

    private var hasBothNames: Bool {
        occurrence.scientificName != nil && occurrence.title != occurrence.scientificName
    }

    /// The scientific name under a common one, the rank under a scientific one.
    private var subtitle: AttributedString {
        guard occurrence.scientificName != nil else { return "Needs ID" }
        if hasBothNames { return occurrence.scientificNameParts.styled }
        return AttributedString(occurrence.rank?.capitalized ?? "")
    }
}

/// The first photo, or a leaf on the placeholder color when there is none.
private struct CardPhoto: View {
    let url: String?
    let iconSize: CGFloat
    var ratio: CGFloat = 1

    var body: some View {
        Color(.secondarySystemFill)
            .aspectRatio(ratio, contentMode: .fit)
            .overlay {
                CachedImage(url: url.flatMap(URL.init)) {
                    Image(systemName: "leaf")
                        .font(.system(size: iconSize))
                        .foregroundStyle(.tertiary)
                }
            }
            .clipped()
    }
}

/// How many photos there are, shown only when there's more than one.
private struct PhotoCount: View {
    let count: Int

    var body: some View {
        if count > 1 {
            HStack(spacing: 2) {
                Image(systemName: "square.on.square")
                Text("\(count)")
            }
            .font(.caption2.weight(.semibold))
            .foregroundStyle(.white)
            .padding(.horizontal, 6)
            .padding(.vertical, 3)
            .background(.black.opacity(0.7), in: .capsule)
        }
    }
}

/// The common name, else the scientific name in italics, else "Unidentified"
/// in the secondary color.
private struct CardTitle: View {
    let occurrence: OccurrenceView

    var body: some View {
        TaxonName(parts: occurrence.titleParts)
            .foregroundStyle(occurrence.scientificName == nil ? .secondary : .primary)
            .lineLimit(1)
    }
}

/// Someone's avatar, with their initial underneath until it loads.
struct Avatar: View {
    let name: String
    let url: String?
    let size: CGFloat
    let font: Font

    var body: some View {
        Circle()
            .fill(Color.accentColor.opacity(0.2))
            .overlay {
                Text(name.prefix(1).uppercased())
                    .font(font.weight(.semibold))
                    .foregroundStyle(.tint)
            }
            .overlay {
                if let url {
                    CachedImage(url: URL(string: url)) { Color.clear }
                }
            }
            .frame(width: size, height: size)
            .clipShape(.circle)
            .accessibilityHidden(true)
    }
}

/// Photos the grid has shown, decoded, so a card made for a new grid size
/// draws its photo at once instead of fetching it again behind a placeholder.
/// Capped at about ten pages of thumbnails; NSCache also drops them under
/// memory pressure.
private let gridImages: NSCache<NSURL, UIImage> = {
    let cache = NSCache<NSURL, UIImage>()
    cache.countLimit = 300
    return cache
}()

/// An image from a URL, like AsyncImage, but drawn straight from memory when
/// the grid has shown it before.
private struct CachedImage<Placeholder: View>: View {
    let url: URL?
    @ViewBuilder let placeholder: Placeholder
    @State private var image: UIImage?

    init(url: URL?, @ViewBuilder placeholder: () -> Placeholder) {
        self.url = url
        self.placeholder = placeholder()
        _image = State(initialValue: url.flatMap { gridImages.object(forKey: $0 as NSURL) })
    }

    var body: some View {
        Group {
            if let image {
                Image(uiImage: image).resizable().scaledToFill()
            } else {
                placeholder
            }
        }
        .task(id: url) {
            guard let url else {
                image = nil
                return
            }
            if let cached = gridImages.object(forKey: url as NSURL) {
                image = cached
                return
            }
            // A new URL that isn't in memory: don't keep showing the old one.
            image = nil
            guard let (data, _) = try? await URLSession.shared.data(from: url) else { return }
            // Decode off the main thread, so scrolling doesn't stutter.
            let decoded = await Task.detached { UIImage(data: data)?.preparingForDisplay() }.value
            guard let decoded else { return }
            gridImages.setObject(decoded, forKey: url as NSURL)
            image = decoded
        }
    }
}
