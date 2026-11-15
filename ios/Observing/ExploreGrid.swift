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

/// Explore as a grid of photo cards. Pinching steps the card size up or down
/// one size and saves it as the Grid Size setting; the card under the fingers
/// stays in view.
struct ExploreGrid<Notices: View>: View {
    @Environment(Core.self) private var core
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @ViewBuilder let notices: Notices

    @State private var viewport = CGSize.zero
    @State private var scale: CGFloat = 1
    @State private var origin = UnitPoint.center
    @State private var pinchStart: CGPoint?
    @State private var anchor: String?
    @State private var frames = CardFrames()

    private var size: GridSize { core.view.gridSize.resolved(width: viewport.width) }

    /// The size letting go now would land on, if any.
    private var target: GridSize? {
        if scale >= grow { return size.step(1) }
        if scale <= shrink { return size.step(-1) }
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
            VStack(alignment: .leading, spacing: 8) {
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
                        NavigationLink(value: occurrence) {
                            OccurrenceCard(occurrence: occurrence, size: size)
                        }
                        .buttonStyle(.plain)
                        .onGeometryChange(for: CGRect.self) {
                            $0.frame(in: .named("grid"))
                        } action: { [frames] frame in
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
                        .onAppear { core.update(.loadMoreExplore) }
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
        // Scales what's on screen around the fingers, rather than the whole
        // scroll content, so card frames and the pinch's location stay in
        // the same unscaled space.
        .scaleEffect(reduceMotion ? 1 : scale, anchor: origin)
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
                    if viewport.width > 0, viewport.height > 0 {
                        origin = UnitPoint(
                            x: value.startLocation.x / viewport.width,
                            y: value.startLocation.y / viewport.height
                        )
                    }
                }
                // Past the smallest or largest size the grid only gives a
                // little, so it reads as an end stop.
                let low: CGFloat = size.step(-1) == nil ? 0.95 : 0.6
                let high: CGFloat = size.step(1) == nil ? 1.05 : 1.8
                scale = min(max(value.magnification, low), high)
            }
            .onEnded { _ in
                let chosen = target
                let start = pinchStart
                pinchStart = nil
                guard let chosen else {
                    withAnimation(.spring(duration: 0.3)) { scale = 1 }
                    return
                }
                let card = start.flatMap(frames.card(at:))
                scale = 1
                // Reduce Motion skips the live scaling, so the new size
                // cross-fades in instead.
                withAnimation(reduceMotion ? .easeInOut(duration: 0.2) : nil) {
                    core.update(.setGridSize(chosen))
                }
                if let card {
                    Task { @MainActor in anchor = card }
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

    @ViewBuilder private var content: some View {
        switch size {
        case .small:
            CardPhoto(url: occurrence.thumbUrl, iconSize: 22)
                .clipShape(.rect(cornerRadius: 8))
        case .large, .extraLarge:
            VStack(alignment: .leading, spacing: 0) {
                // A full-width square would fill most of a phone screen, so a
                // single column shows its photos 4:3.
                CardPhoto(url: occurrence.thumbUrl, iconSize: 40,
                          ratio: size == .extraLarge ? 4 / 3 : 1)
                    .overlay(alignment: .topTrailing) { PhotoCount(count: photos).padding(8) }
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
            .background(Color(.secondarySystemGroupedBackground))
            .clipShape(.rect(cornerRadius: 12))
        default:
            VStack(alignment: .leading, spacing: 6) {
                CardPhoto(url: occurrence.thumbUrl, iconSize: 30)
                    .overlay(alignment: .topTrailing) { PhotoCount(count: photos).padding(6) }
                    .clipShape(.rect(cornerRadius: 12))
                CardTitle(occurrence: occurrence).font(.footnote.weight(.semibold))
            }
        }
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
                AsyncImage(url: url.flatMap(URL.init)) { phase in
                    if let image = phase.image {
                        image.resizable().scaledToFill()
                    } else {
                        Image(systemName: "leaf")
                            .font(.system(size: iconSize))
                            .foregroundStyle(.tertiary)
                    }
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
                    AsyncImage(url: URL(string: avatar)) { image in
                        image.resizable().scaledToFill()
                    } placeholder: {
                        Color.clear
                    }
                }
            }
            .frame(width: 20, height: 20)
            .clipShape(.circle)
            .accessibilityHidden(true)
    }
}
