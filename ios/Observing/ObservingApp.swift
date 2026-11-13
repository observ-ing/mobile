import SharedTypes
import SwiftUI

@main
struct ObservingApp: SwiftUI.App {
    @State private var core = Core()

    init() {
        // Room for photos of occurrences seen while online, so they can be
        // shown again offline.
        URLCache.shared = URLCache(
            memoryCapacity: 32 << 20, diskCapacity: 512 << 20, directory: nil
        )
    }

    var body: some Scene {
        WindowGroup {
            RootView()
                .environment(core)
                .task { core.start() }
        }
    }
}

struct RootView: View {
    @Environment(Core.self) private var core

    var body: some View {
        TabView {
            Tab("Explore", systemImage: "map") {
                ExploreView()
            }
            Tab("Observations", systemImage: "binoculars") {
                MyObservationsView()
            }
            .badge(core.view.drafts.count)
            Tab("Account", systemImage: "person.crop.circle") {
                AccountView()
            }
        }
    }
}

/// Opens the editor for the draft with this id.
struct DraftRoute: Hashable {
    let id: String
}

struct OccurrenceRow: View {
    let occurrence: OccurrenceView

    var body: some View {
        HStack(spacing: 12) {
            Thumbnail(url: occurrence.thumbUrl.flatMap(URL.init))
            VStack(alignment: .leading, spacing: 2) {
                Text(occurrence.title).font(.headline)
                if let name = occurrence.scientificName, name != occurrence.title {
                    Text(name).font(.subheadline).italic().foregroundStyle(.secondary)
                }
                Text([occurrence.observer, Dates.display(occurrence.eventDate)]
                    .compactMap { $0 }.joined(separator: " · "))
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
        }
    }
}

struct Thumbnail: View {
    let url: URL?
    var size: CGFloat = 56

    var body: some View {
        AsyncImage(url: url) { phase in
            if let image = phase.image {
                image.resizable().scaledToFill()
            } else {
                ZStack {
                    Color(.secondarySystemFill)
                    Image(systemName: "leaf").foregroundStyle(.tertiary)
                }
            }
        }
        .frame(width: size, height: size)
        .clipShape(.rect(cornerRadius: 8))
    }
}
