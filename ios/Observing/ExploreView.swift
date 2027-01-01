import PhotosUI
import SharedTypes
import SwiftUI

/// The app's root screen. The top toolbar opens the upload queue, filters and
/// account; the bottom toolbar switches views, picks whose observations to
/// show and adds an observation.
struct ExploreView: View {
    @Environment(Core.self) private var core
    @Environment(\.scenePhase) private var scenePhase
    @State private var showFilters = false
    @State private var showQueue = false
    @State private var showAccount = false
    @State private var showCamera = false
    @State private var showPicker = false
    @State private var picked: [PhotosPickerItem] = []
    @State private var newDraft: DraftRoute?
    /// A draft made from a camera photo, opened once the camera has closed.
    @State private var captured: String?
    @State private var visibleArea: Bbox?
    @State private var selected: OccurrenceView?
    @State private var located: Located?
    /// Where the grid and the list were left, so switching between them
    /// keeps the same occurrences in view.
    @State private var scroll = ExploreScroll()
    @State private var rows = RowFrames()

    /// "Yours" has its own menu, so it doesn't count here.
    private var hasFilters: Bool {
        let filters = core.view.filters
        return filters.taxon != nil || filters.startDate != nil || filters.endDate != nil
    }

    private var mode: Binding<ExploreMode> {
        Binding(
            get: { core.view.exploreMode },
            set: { core.update(.setExploreMode($0)) }
        )
    }

    private var mine: Binding<Bool> {
        Binding(
            get: { core.view.filters.mine },
            set: { on in
                var filters = core.view.filters
                filters.mine = on
                core.update(.setFilters(filters))
            }
        )
    }

    var body: some View {
        NavigationStack {
            Group {
                switch core.view.exploreMode {
                case .list: list
                case .map: map
                case .grid: grid
                }
            }
            .softScrollEdges()
            .navigationTitle("Explore")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { toolbar }
            .sheet(isPresented: $showFilters) { FiltersView() }
            .sheet(isPresented: $showQueue) { QueueView() }
            .sheet(isPresented: $showAccount) { AccountView() }
            .sheet(item: $newDraft) { DraftSheet(id: $0.id) }
            .fullScreenCover(isPresented: $showCamera, onDismiss: {
                // The editor's sheet can't present while the camera's cover
                // is still up, so it opens here instead.
                if let id = captured {
                    captured = nil
                    open(id)
                }
            }) {
                CameraPicker { data in
                    guard let photo = core.photos.save(data) else { return }
                    captured = core.newDraft(photos: [photo], useDeviceLocation: true)
                }
                .ignoresSafeArea()
            }
            .photosPicker(
                isPresented: $showPicker, selection: $picked, maxSelectionCount: 10,
                matching: .images
            )
            .onChange(of: picked) {
                guard !picked.isEmpty else { return }
                let items = picked
                picked = []
                Task {
                    let photos = await core.photos.importItems(items)
                    guard !photos.isEmpty else { return }
                    open(core.newDraft(photos: photos, useDeviceLocation: false))
                }
            }
            .navigationDestination(for: OccurrenceView.self) { OccurrencePager(opened: $0) }
            .navigationDestination(item: $selected) { OccurrencePager(opened: $0) }
            .navigationDestination(for: DraftRoute.self) { DraftEditor(id: $0.id) }
            // The user's own occurrences, which editing starts from and
            // which refresh older copies in explore.
            .task(id: core.view.user?.did) { core.update(.loadMine) }
            // Photos shared from another app, which wait until the app is
            // in front.
            .onOpenURL { _ in openShared() }
            .onChange(of: scenePhase, initial: true) {
                if scenePhase == .active { openShared() }
            }
        }
    }

    @ToolbarContentBuilder private var toolbar: some ToolbarContent {
        // The mark in place of a title, as the design system asks for
        // navigation bars. The title stays set for the back button.
        ToolbarItem(placement: .principal) {
            Image("Mark")
                .resizable()
                .scaledToFit()
                .frame(height: 28)
                .accessibilityLabel("Observ.ing")
        }
        .withoutSharedBackground()
        if !core.view.drafts.isEmpty {
            ToolbarItem(placement: .topBarLeading) {
                Button {
                    showQueue = true
                } label: {
                    // An HStack rather than a Label: toolbars show a Label's
                    // icon only, and the count needs to be readable.
                    HStack(spacing: 4) {
                        Image(systemName: "arrow.up")
                        Text("\(core.view.drafts.count) to upload")
                    }
                }
                .accessibilityLabel("\(core.view.drafts.count) to upload")
            }
        }
        ToolbarItem(placement: .topBarTrailing) {
            Button("Filters", systemImage: hasFilters
                ? "line.3.horizontal.decrease.circle.fill"
                : "line.3.horizontal.decrease") {
                    showFilters = true
                }
        }
        // Account sits apart from Filters rather than sharing its glass.
        TopBarFixedSpacer()
        AccountToolbarItem(
            avatar: core.view.user?.avatar,
            signedIn: core.view.signedIn
        ) {
            showAccount = true
        }
        ToolbarItem(placement: .bottomBar) {
            Picker("View", selection: mode) {
                ForEach(ExploreMode.switcherOrder, id: \.self) {
                    Label($0.title, systemImage: $0.systemImage)
                }
            }
            .pickerStyle(.segmented)
            .fixedSize()
        }
        // The segmented control draws its own capsule; without this, iOS 26
        // puts a second glass capsule behind it.
        .withoutSharedBackground()
        if core.view.signedIn {
            ToolbarItem(placement: .bottomBar) { observerMenu }
        }
        BottomBarSpacer()
        ToolbarItem(placement: .bottomBar) {
            Menu("Add Observation", systemImage: "plus") {
                if UIImagePickerController.isSourceTypeAvailable(.camera) {
                    Button("Take Photo", systemImage: "camera") { showCamera = true }
                }
                Button("Choose Photos", systemImage: "photo.on.rectangle") {
                    showPicker = true
                }
                Button("No Photo", systemImage: "square.and.pencil") {
                    open(core.newDraft(photos: [], useDeviceLocation: true))
                }
            }
        }
    }

    /// Whose observations Explore shows, as a pop-up menu: the button names
    /// the current choice, and the menu checks it, so there's no selected
    /// state to invent.
    private var observerMenu: some View {
        Menu {
            Picker("Show", selection: mine) {
                Label("All Observations", systemImage: "person.2").tag(false)
                Label("Yours", systemImage: "person").tag(true)
            }
            .pickerStyle(.inline)
        } label: {
            // An HStack rather than a Label: toolbars show a Label's icon
            // only, and the choice needs to be readable.
            HStack(spacing: 4) {
                Text(core.view.filters.mine ? "Yours" : "All")
                Image(systemName: "chevron.up.chevron.down")
                    .imageScale(.small)
            }
            // Green while filtered, so it reads at a glance.
            .foregroundStyle(core.view.filters.mine ? Color.accentColor : Color.primary)
        }
        .accessibilityLabel("Show")
        .accessibilityValue(core.view.filters.mine ? "Yours" : "All Observations")
    }

    private func open(_ id: String) {
        newDraft = DraftRoute(id: id)
    }

    /// Make each share waiting from another app a new observation, as for
    /// photos chosen here, and open the last one, unless the editor is
    /// already open with another; the rest wait in the upload queue.
    private func openShared() {
        var last: String?
        for share in SharedPhotos.take() {
            let photos = share.compactMap(core.photos.save)
            if !photos.isEmpty {
                last = core.newDraft(photos: photos, useDeviceLocation: false)
            }
        }
        if let last, newDraft == nil { open(last) }
    }

    @ViewBuilder private var status: some View {
        if !core.view.online {
            Label(
                core.view.exploreFromCache
                    ? "Offline. Showing occurrences saved earlier."
                    : "Offline.",
                systemImage: "wifi.slash"
            )
            .font(.footnote)
            .foregroundStyle(.secondary)
        } else if let error = core.view.exploreError {
            Label(error, systemImage: "exclamationmark.triangle")
                .font(.footnote)
                .foregroundStyle(.secondary)
        }
    }

    /// Offline or error status, and the way back from a map area search.
    @ViewBuilder private var notices: some View {
        status
        if core.view.area != nil {
            Button("Showing a map area. Show everywhere") {
                core.update(.searchArea(nil))
            }
            .font(.footnote)
        }
    }

    @ViewBuilder private var emptyState: some View {
        if core.view.explore.isEmpty {
            if core.view.exploreLoading {
                ProgressView()
            } else {
                ContentUnavailableView(
                    "No Occurrences",
                    systemImage: "leaf",
                    description: Text(hasFilters || core.view.area != nil
                        ? "Nothing matches these filters."
                        : "Pull to refresh when you're online.")
                )
            }
        }
    }

    private var grid: some View {
        ExploreGrid(onOpen: { selected = $0 }, scroll: scroll) { notices }
            .overlay { emptyState }
    }

    private var list: some View {
        ScrollViewReader { proxy in
            List {
                notices
                ForEach(core.view.explore, id: \.uri) { occurrence in
                    NavigationLink(value: occurrence) {
                        OccurrenceRow(occurrence: occurrence)
                    }
                    .onGeometryChange(for: CGRect.self) {
                        $0.frame(in: .global)
                    } action: { frame in
                        rows.frames[occurrence.uri] = frame
                    }
                    .onDisappear { [rows] in rows.frames[occurrence.uri] = nil }
                }
                if core.view.canLoadMore {
                    HStack {
                        Spacer()
                        ProgressView()
                        Spacer()
                    }
                    .onAppear { core.update(.loadMoreExplore) }
                }
            }
            .listStyle(.plain)
            .refreshable { core.update(.refreshExplore) }
            .overlay { emptyState }
            .onGeometryChange(for: CGFloat.self) { $0.frame(in: .global).minY } action: {
                rows.originY = $0
            }
            .onScrollPhaseChange { old, new in
                guard ScrollPhase.userScrollEnded(from: old, to: new) else { return }
                scroll.top = ExploreScroll.top(
                    of: core.view.explore.map(\.uri),
                    frames: rows.frames,
                    // The list's frame starts below the top toolbar, though
                    // its rows scroll under it.
                    visibleTop: rows.originY
                )
            }
            // The list's offset can't be set, so it lines up the occurrence
            // at the top, once it has laid out.
            .task {
                guard let top = scroll.top else { return }
                // Again a frame later, once rows placed by estimate have
                // been measured.
                for _ in 0..<2 {
                    try? await Task.sleep(for: .milliseconds(16))
                    proxy.scrollTo(top, anchor: .top)
                }
            }
        }
    }

    /// The map runs under both toolbars, like the list does; the search
    /// buttons stay inside the safe area, just below the top one.
    private var map: some View {
        ZStack(alignment: .top) {
            OccurrenceMap(
                occurrences: core.view.explore,
                visibleArea: $visibleArea,
                selected: $selected,
                located: located
            )
            .ignoresSafeArea()
            HStack {
                Button("Search This Area", systemImage: "arrow.clockwise") {
                    core.update(.searchArea(visibleArea))
                }
                .buttonStyle(.borderedProminent)
                .buttonBorderShape(.capsule)
                .disabled(visibleArea == nil || !core.view.online)
                if core.view.area != nil {
                    Button("Clear", systemImage: "xmark") {
                        core.update(.searchArea(nil))
                    }
                    .buttonStyle(.bordered)
                    .buttonBorderShape(.capsule)
                    .background(.regularMaterial, in: .capsule)
                }
                if core.view.exploreLoading {
                    ProgressView()
                }
            }
            .padding(.top, 8)
        }
        .overlay(alignment: .bottomTrailing) {
            VStack(alignment: .trailing, spacing: 8) {
                LocateButton { located = Located(fix: $0) }.padding(.trailing)
                MapCredit()
            }
        }
    }
}

/// The account button. With a profile picture, the picture is the whole
/// button, so the toolbar's glass doesn't ring it with padding.
private struct AccountToolbarItem: ToolbarContent {
    let avatar: String?
    let signedIn: Bool
    let action: () -> Void

    private var button: some View {
        Button(action: action) {
            AccountIcon(avatar: avatar, signedIn: signedIn)
        }
        .accessibilityLabel("Account")
    }

    var body: some ToolbarContent {
        if avatar.flatMap({ URL(string: $0) }) != nil {
            ToolbarItem(placement: .topBarTrailing) { button }
                .withoutSharedBackground()
        } else {
            ToolbarItem(placement: .topBarTrailing) { button }
        }
    }
}

/// The account button's label: the signed-in user's avatar once it loads,
/// and a person symbol until then or when they have none.
private struct AccountIcon: View {
    let avatar: String?
    let signedIn: Bool

    var body: some View {
        if let avatar, let url = URL(string: avatar) {
            AsyncImage(url: url) { phase in
                if let image = phase.image {
                    image.resizable().scaledToFill()
                } else {
                    placeholder
                }
            }
            .frame(width: 44, height: 44)
            .clipShape(.circle)
        } else {
            placeholder
        }
    }

    private var placeholder: some View {
        Image(systemName: signedIn ? "person.crop.circle.fill" : "person.crop.circle")
    }
}

/// Pushes the items after it to the trailing end of the bottom toolbar.
private struct BottomBarSpacer: ToolbarContent {
    var body: some ToolbarContent {
        if #available(iOS 26, *) {
            ToolbarSpacer(.flexible, placement: .bottomBar)
        } else {
            ToolbarItem(placement: .bottomBar) { Spacer() }
        }
    }
}

/// Separates the trailing top-bar items on either side of it into their own
/// glass groups. iOS 18 doesn't group toolbar items, so it needs nothing.
private struct TopBarFixedSpacer: ToolbarContent {
    var body: some ToolbarContent {
        if #available(iOS 26, *) {
            ToolbarSpacer(.fixed, placement: .topBarTrailing)
        }
    }
}

private extension View {
    /// Lets content fade under the toolbars, so their glass buttons float
    /// over it instead of sitting in an edge-to-edge bar. iOS 18 keeps its
    /// bars: its toolbar buttons aren't glass and need the background.
    @ViewBuilder func softScrollEdges() -> some View {
        if #available(iOS 26, *) {
            scrollEdgeEffectStyle(.soft, for: .all)
                .toolbarBackgroundVisibility(.hidden, for: .navigationBar, .bottomBar)
        } else {
            self
        }
    }
}

private extension ToolbarContent {
    /// Drops the glass background iOS 26 shares between toolbar items, for
    /// controls that draw their own.
    @ToolbarContentBuilder func withoutSharedBackground() -> some ToolbarContent {
        if #available(iOS 26, *) {
            sharedBackgroundVisibility(.hidden)
        } else {
            self
        }
    }
}

struct FiltersView: View {
    @Environment(Core.self) private var core
    @Environment(\.dismiss) private var dismiss
    @State private var taxon = ""
    @State private var useStart = false
    @State private var start = Date()
    @State private var useEnd = false
    @State private var end = Date()
    @State private var mine = false

    var body: some View {
        NavigationStack {
            Form {
                if core.view.signedIn {
                    Section {
                        Picker("Observer", selection: $mine) {
                            Text("All").tag(false)
                            Text("Yours").tag(true)
                        }
                        .pickerStyle(.segmented)
                    } header: {
                        Text("Observer")
                    } footer: {
                        Text("Same as the All and Yours menu on Explore.")
                    }
                }
                Section {
                    TextField("Scientific name", text: $taxon)
                        .autocorrectionDisabled()
                        .textInputAutocapitalization(.never)
                        .onChange(of: taxon) { core.update(.searchTaxa(query: taxon)) }
                    // Different taxa can share a scientific name, so the
                    // whole record is the key.
                    ForEach(core.view.taxonResults, id: \.self) { result in
                        if result.taxon.scientificName != taxon {
                            Button {
                                taxon = result.taxon.scientificName
                            } label: {
                                TaxonLabel(taxon: result.taxon, nameParts: result.nameParts)
                            }
                            .tint(.primary)
                        }
                    }
                } header: {
                    Text("Taxon")
                } footer: {
                    Text("Matches names that start with this text.")
                }
                Section("Dates") {
                    Toggle("From", isOn: $useStart)
                    if useStart {
                        DatePicker("From", selection: $start, displayedComponents: .date)
                    }
                    Toggle("Until", isOn: $useEnd)
                    if useEnd {
                        DatePicker("Until", selection: $end, displayedComponents: .date)
                    }
                }
                Section {
                    Button("Clear Filters", role: .destructive) {
                        core.update(.setFilters(Filters(
                            taxon: nil, startDate: nil, endDate: nil, mine: false
                        )))
                        dismiss()
                    }
                }
            }
            .navigationTitle("Filters")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Apply") {
                        let name = taxon.trimmingCharacters(in: .whitespaces)
                        core.update(.setFilters(Filters(
                            taxon: name.isEmpty ? nil : name,
                            startDate: useStart ? Dates.day(start) : nil,
                            endDate: useEnd ? Dates.day(end) : nil,
                            mine: mine
                        )))
                        dismiss()
                    }
                }
            }
            .onAppear {
                let filters = core.view.filters
                taxon = filters.taxon ?? ""
                mine = filters.mine
                if let date = Dates.parse(filters.startDate) {
                    useStart = true
                    start = date
                }
                if let date = Dates.parse(filters.endDate) {
                    useEnd = true
                    end = date
                }
            }
        }
    }
}

struct TaxonLabel: View {
    let taxon: TaxonPick
    let nameParts: [NamePart]
    /// How well it matches a photo, for a suggestion made from one.
    var score: String?

    var body: some View {
        HStack(spacing: 12) {
            // The square stays tinted while the photo loads or when there is
            // none, so the names in a list line up.
            AsyncImage(url: taxon.photoUrl.flatMap(URL.init(string:))) { image in
                image.resizable().scaledToFill()
            } placeholder: {
                Color(.secondarySystemFill)
            }
            .frame(width: 40, height: 40)
            .clipShape(RoundedRectangle(cornerRadius: 4))
            VStack(alignment: .leading) {
                if let common = taxon.commonName {
                    Text(common)
                    Text(nameParts.styled + AttributedString(" · \(taxon.rank)"))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                } else {
                    TaxonName(parts: nameParts)
                    Text(taxon.rank)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                if let score {
                    Text(score)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }
        }
    }
}

/// Explore's occurrences a swipe apart, like cards, starting at the one
/// opened. One that has left Explore shows on its own.
struct OccurrencePager: View {
    @Environment(Core.self) private var core
    @Environment(\.dismiss) private var dismiss
    let opened: OccurrenceView
    /// The one shown, which a swipe changes.
    @State private var shownURI: String?
    /// The one shown as it last was in the core, in case it leaves both lists.
    @State private var lastShown: OccurrenceView?
    @State private var editing: DraftRoute?

    init(opened: OccurrenceView) {
        self.opened = opened
        _shownURI = State(initialValue: opened.uri)
    }

    private var shown: OccurrenceView {
        let uri = shownURI ?? opened.uri
        return (core.view.explore + core.view.mine).first { $0.uri == uri }
            ?? lastShown ?? opened
    }

    private var pages: [OccurrenceView] {
        let explore = core.view.explore
        return explore.contains { $0.uri == shown.uri } ? explore : [shown]
    }

    var body: some View {
        ScrollView(.horizontal) {
            LazyHStack(spacing: 16) {
                ForEach(pages, id: \.uri) { occurrence in
                    OccurrenceDetail(occurrence: occurrence)
                        .containerRelativeFrame(.horizontal)
                }
            }
            .scrollTargetLayout()
        }
        .scrollTargetBehavior(.viewAligned(limitBehavior: .alwaysByOne))
        .scrollPosition(id: $shownURI)
        .scrollIndicators(.hidden)
        // The gap between cards in the lists' color, not a stripe of white.
        .background(Color(.systemGroupedBackground))
        .onChange(of: shownURI) {
            lastShown = shown
            // Load more before the swiping runs out, as the list does at its end.
            let explore = core.view.explore
            if core.view.canLoadMore,
               let index = explore.firstIndex(where: { $0.uri == shownURI }),
               index >= explore.count - 3 {
                core.update(.loadMoreExplore)
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if shown.isMine {
                Button("Edit") {
                    let id = UUID().uuidString
                    core.update(.editOccurrence(id: id, uri: shown.uri))
                    editing = DraftRoute(id: id)
                }
            }
        }
        .navigationDestination(item: $editing) { DraftEditor(id: $0.id) }
        // Deleted in the editor, so there's nothing left to show.
        .onChange(of: editing) {
            if editing == nil && core.view.deleted.contains(shown.uri) { dismiss() }
        }
    }
}

struct OccurrenceDetail: View {
    @Environment(Core.self) private var core
    let occurrence: OccurrenceView
    /// The photo shown, here and full screen.
    @State private var photo = 0
    @State private var viewingPhotos = false
    @State private var viewingMap = false
    /// The widths of the list and of a section header in it, the difference
    /// being the sections' margins.
    @State private var listWidth: CGFloat = 0
    @State private var headerWidth: CGFloat = 0

    /// The core's current copy, which changes when an edit is saved, else the
    /// one opened if it has since left both lists.
    private var shown: OccurrenceView {
        (core.view.explore + core.view.mine).first { $0.uri == occurrence.uri } ?? occurrence
    }

    var body: some View {
        List {
            Section {
                VStack(alignment: .leading, spacing: 4) {
                    TaxonName(parts: shown.titleParts).font(.title2).bold()
                    if let name = shown.scientificName, name != shown.title {
                        TaxonName(parts: shown.scientificNameParts).foregroundStyle(.secondary)
                    }
                }
                LabeledContent("Observer", value: shown.observer)
                if let date = Dates.display(shown.eventDate) {
                    LabeledContent("Observed", value: date)
                }
            } header: {
                // A header rather than a row of its own, since a row clips
                // to its section's inset, rounded shape.
                if !shown.imageUrls.isEmpty {
                    photos.padding(.bottom, 8)
                }
            }
            if shown.hasUnsentChanges {
                Section {
                    Label(
                        "Your changes haven't been uploaded yet, so only you can see them.",
                        systemImage: "icloud.and.arrow.up"
                    )
                }
            }
            if let remarks = shown.remarks, !remarks.isEmpty {
                Section("Notes") { Text(remarks) }
            }
            IdentificationsSection(occurrence: shown)
            if let latitude = shown.latitude, let longitude = shown.longitude {
                Section("Location") {
                    Button {
                        viewingMap = true
                    } label: {
                        // The button, not the map's own view, takes the tap.
                        PointMap(
                            latitude: latitude, longitude: longitude,
                            accuracyMeters: shown.uncertaintyMeters
                        )
                        .allowsHitTesting(false)
                        .frame(height: 200)
                        .contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                    // The map's own parts can't be used here, being fixed.
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel("Location map")
                    .accessibilityAddTraits(.isButton)
                    .accessibilityHint("Shows the map full screen.")
                    // Outside the button, so its links can be tapped.
                    .overlay(alignment: .bottomTrailing) { MapCredit() }
                    .listRowInsets(EdgeInsets())
                    Text(
                        String(format: "%.5f, %.5f", latitude, longitude)
                            + (shown.uncertaintyMeters.map { " " + Accuracy.display($0) } ?? "")
                    )
                    .font(.footnote.monospacedDigit())
                    .foregroundStyle(.secondary)
                }
            }
        }
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { listWidth = $0 }
        // Each time this comes back into view, as others may have added some.
        .onAppear { core.update(.loadIdentifications(uri: occurrence.uri)) }
        // An edit can remove the photo shown.
        .onChange(of: shown.imageUrls.count) { _, count in
            photo = min(photo, count - 1)
        }
        .fullScreenCover(isPresented: $viewingPhotos) {
            PhotoViewer(urls: shown.imageUrls, page: $photo)
        }
        .fullScreenCover(isPresented: $viewingMap) {
            if let latitude = shown.latitude, let longitude = shown.longitude {
                LocationMap(
                    latitude: latitude, longitude: longitude,
                    accuracyMeters: shown.uncertaintyMeters
                )
            }
        }
    }

    /// The photos a swipe apart, each opening full screen when tapped.
    private var photos: some View {
        TabView(selection: $photo) {
            ForEach(Array(shown.imageUrls.enumerated()), id: \.offset) { index, url in
                Button {
                    viewingPhotos = true
                } label: {
                    AsyncImage(url: URL(string: url)) { image in
                        image.resizable().scaledToFit()
                    } placeholder: {
                        ProgressView()
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Photo \(index + 1) of \(shown.imageUrls.count)")
                .tag(index)
            }
        }
        .tabViewStyle(.page)
        .frame(height: 320)
        // Out to the screen's edges, past the inset sections' margins.
        .padding(.horizontal, -max(0, listWidth - headerWidth) / 2)
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: {
            headerWidth = $0
        }
    }
}

private extension ExploreMode {
    /// The view switcher's options, in its order.
    static let switcherOrder: [ExploreMode] = [.grid, .list, .map]

    var title: String {
        switch self {
        case .grid: "Grid"
        case .list: "List"
        case .map: "Map"
        }
    }

    var systemImage: String {
        switch self {
        case .grid: "square.grid.2x2"
        case .list: "list.bullet"
        case .map: "map"
        }
    }
}
