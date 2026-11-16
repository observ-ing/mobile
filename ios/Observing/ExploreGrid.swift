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

/// Where each card is on screen, kept outside SwiftUI's state so scrolling
/// doesn't redraw the grid. Only read when a pinch ends.
private final class CardFrames {
    var frames: [String: CGRect] = [:]

    func card(at point: CGPoint) -> String? {
        frames.first { $0.value.contains(point) }?.key
    }
}

/// Where the cards were on screen when a pinch changed the grid's size. While
/// `settling` is false each card is drawn there, in the new layout; turning it
/// on inside an animation moves every card to its new place.
private struct Morph {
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
    @ViewBuilder let notices: Notices

    @State private var viewport = CGSize.zero
    /// How far the current pinch has gone: 1 is no change.
    @State private var zoom: CGFloat = 1
    /// What's drawn: the grid scaled about its top leading corner, then
    /// moved. A pinch scales around the fingers.
    @State private var scale: CGFloat = 1
    @State private var shift = CGSize.zero
    @State private var pinchStart: CGPoint?
    @State private var anchor: String?
    @State private var frames = CardFrames()
    @State private var morph: Morph?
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
            // Lazy, so the spinner below the grid is only made, and only asks
            // for the next page, once it scrolls into view. A plain stack makes
            // it at once, and it never asked again.
            LazyVStack(alignment: .leading, spacing: 8) {
                notices
                    .font(.footnote)
                    .frame(maxWidth: .infinity, alignment: .leading)
                LazyVGrid(
                    columns: columns,
                    // Medium cards have a name under the photo, which needs
                    // room between rows.
                    spacing: size == .medium ? 16 : size.gap
                ) {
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
                            let frame = proxy.frame(in: .named("grid"))
                            let from = morph.flatMap { $0.settling ? nil : $0.from[occurrence.uri] }
                            let start = from.map { $0.width / max(frame.width, 1) } ?? 1
                            return content
                                .scaleEffect(start, anchor: .topLeading)
                                .offset(
                                    x: from.map { $0.minX - frame.minX } ?? 0,
                                    y: from.map { $0.minY - frame.minY } ?? 0
                                )
                                .opacity(morph != nil && morph?.settling == false && from == nil ? 0 : 1)
                        }
                        .onGeometryChange(for: CGRect.self) {
                            $0.frame(in: .named("grid"))
                        } action: { frame in
                            frames.frames[occurrence.uri] = frame
                        }
                        .onDisappear { [frames] in frames.frames[occurrence.uri] = nil }
                    }
                }
                .scrollTargetLayout()
                // A single column stops widening at 600 points, so an iPad
                // doesn't get one card the width of the screen.
                .frame(maxWidth: size == .extraLarge ? 600 : .infinity)
                .frame(maxWidth: .infinity)
                if core.view.canLoadMore {
                    ProgressView()
                        .frame(maxWidth: .infinity)
                        .padding()
                        // Asks again whenever a page arrives while it's still
                        // in view, as at Small, where a page can fit on one
                        // screen. The core ignores the ask while a page loads.
                        .task(id: core.view.explore.count) { core.update(.loadMoreExplore) }
                }
            }
            .padding(.horizontal, 16)
        }
        .scrollPosition(id: $anchor, anchor: .center)
        .coordinateSpace(.named("grid"))
        .background(size == .large || size == .extraLarge
            ? Color(.systemGroupedBackground)
            : Color(.systemBackground))
        .onGeometryChange(for: CGSize.self) { $0.size } action: { viewport = $0 }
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
        .refreshable { core.update(.refreshExplore) }
    }

    private var pinch: some Gesture {
        MagnifyGesture()
            .onChanged { value in
                if pinchStart == nil {
                    pinchStart = value.startLocation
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
                // Reduce Motion skips the live scaling, so the new size
                // cross-fades in instead.
                guard !reduceMotion else {
                    withAnimation(.easeInOut(duration: 0.2)) {
                        core.update(.setGridSize(chosen))
                    }
                    return
                }
                // Every card on screen, where the pinch left it.
                let from = frames.frames.mapValues {
                    CGRect(
                        x: $0.minX * scale + shift.width,
                        y: $0.minY * scale + shift.height,
                        width: $0.width * scale,
                        height: $0.height * scale
                    )
                }
                let card = start.flatMap(frames.card(at:))
                // Change size at once, drawing each card where it was.
                var instant = Transaction()
                instant.disablesAnimations = true
                withTransaction(instant) {
                    morph = Morph(from: from)
                    scale = 1
                    shift = .zero
                    core.update(.setGridSize(chosen))
                }
                Task { @MainActor in
                    // Once the new size has laid out, bring the card that was
                    // under the fingers to the middle. Scrolling sooner, the
                    // lazy grid places it by the old size's row heights. The
                    // cards stay drawn where they were, whatever the scroll.
                    if let card {
                        withTransaction(instant) { anchor = card }
                    }
                    // Then move every card to its new place.
                    Task { @MainActor in
                        withAnimation(.spring(duration: 0.45, bounce: 0.1)) {
                            morph?.settling = true
                        } completion: {
                            morph = nil
                        }
                    }
                }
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
                .italic(hasBothNames)
                .foregroundStyle(.secondary)
                .lineLimit(1)
            HStack(spacing: 6) {
                Avatar(occurrence: occurrence)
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
    private var subtitle: String {
        guard let scientific = occurrence.scientificName else { return "Needs ID" }
        if hasBothNames { return scientific }
        return occurrence.rank?.capitalized ?? ""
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
        Text(occurrence.title)
            .italic(occurrence.title == occurrence.scientificName)
            .foregroundStyle(occurrence.scientificName == nil ? .secondary : .primary)
            .lineLimit(1)
    }
}

/// The observer's avatar, with their initial underneath until it loads.
private struct Avatar: View {
    let occurrence: OccurrenceView

    var body: some View {
        Circle()
            .fill(Color.accentColor.opacity(0.2))
            .overlay {
                Text(occurrence.observer.prefix(1).uppercased())
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(.tint)
            }
            .overlay {
                if let avatar = occurrence.observerAvatar {
                    CachedImage(url: URL(string: avatar)) { Color.clear }
                }
            }
            .frame(width: 20, height: 20)
            .clipShape(.circle)
            .accessibilityHidden(true)
    }
}

/// Photos the grid has shown, decoded, so a card made for a new grid size
/// draws its photo at once instead of fetching it again behind a placeholder.
/// NSCache drops them under memory pressure.
private let gridImages = NSCache<NSURL, UIImage>()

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
            guard let url else { return }
            if let cached = gridImages.object(forKey: url as NSURL) {
                image = cached
                return
            }
            guard let (data, _) = try? await URLSession.shared.data(from: url) else { return }
            // Decode off the main thread, so scrolling doesn't stutter.
            let decoded = await Task.detached { UIImage(data: data)?.preparingForDisplay() }.value
            guard let decoded else { return }
            gridImages.setObject(decoded, forKey: url as NSURL)
            image = decoded
        }
    }
}
