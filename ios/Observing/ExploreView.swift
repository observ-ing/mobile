import SharedTypes
import SwiftUI

struct ExploreView: View {
    private enum Mode: String, CaseIterable {
        case list = "List"
        case map = "Map"
    }

    @Environment(Core.self) private var core
    @State private var mode = Mode.list
    @State private var showFilters = false
    @State private var visibleArea: Bbox?
    @State private var selected: OccurrenceView?

    private var hasFilters: Bool {
        let filters = core.view.filters
        return filters.taxon != nil || filters.startDate != nil || filters.endDate != nil
    }

    var body: some View {
        NavigationStack {
            Group {
                switch mode {
                case .list: list
                case .map: map
                }
            }
            .navigationTitle("Explore")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .principal) {
                    Picker("View", selection: $mode) {
                        ForEach(Mode.allCases, id: \.self) { Text($0.rawValue) }
                    }
                    .pickerStyle(.segmented)
                    .frame(maxWidth: 200)
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Filters", systemImage: hasFilters
                        ? "line.3.horizontal.decrease.circle.fill"
                        : "line.3.horizontal.decrease.circle") {
                            showFilters = true
                        }
                }
            }
            .sheet(isPresented: $showFilters) { FiltersView() }
            .navigationDestination(for: OccurrenceView.self) { OccurrenceDetail(occurrence: $0) }
            .navigationDestination(item: $selected) { OccurrenceDetail(occurrence: $0) }
            .navigationDestination(for: DraftRoute.self) { DraftEditor(id: $0.id) }
        }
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

    private var list: some View {
        List {
            status
            if core.view.area != nil {
                Button("Showing a map area. Show everywhere") {
                    core.update(.searchArea(nil))
                }
                .font(.footnote)
            }
            ForEach(core.view.explore, id: \.uri) { occurrence in
                NavigationLink(value: occurrence) {
                    OccurrenceRow(occurrence: occurrence)
                }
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
        .overlay {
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
    }

    private var map: some View {
        OccurrenceMap(
            occurrences: core.view.explore,
            visibleArea: $visibleArea,
            selected: $selected
        )
        .ignoresSafeArea(edges: .bottom)
        .overlay(alignment: .top) {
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

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("Scientific name", text: $taxon)
                        .autocorrectionDisabled()
                        .textInputAutocapitalization(.never)
                        .onChange(of: taxon) { core.update(.searchTaxa(query: taxon)) }
                    // Different taxa can share a scientific name, so the
                    // whole record is the key.
                    ForEach(core.view.taxonResults, id: \.self) { result in
                        if result.scientificName != taxon {
                            Button {
                                taxon = result.scientificName
                            } label: {
                                TaxonLabel(taxon: result)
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
                        core.update(.setFilters(Filters(taxon: nil, startDate: nil, endDate: nil)))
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
                            endDate: useEnd ? Dates.day(end) : nil
                        )))
                        dismiss()
                    }
                }
            }
            .onAppear {
                let filters = core.view.filters
                taxon = filters.taxon ?? ""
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

    var body: some View {
        VStack(alignment: .leading) {
            Text(taxon.commonName ?? taxon.scientificName)
            Text(taxon.commonName == nil ? taxon.rank : "\(taxon.scientificName) · \(taxon.rank)")
                .font(.caption)
                .foregroundStyle(.secondary)
        }
    }
}

struct OccurrenceDetail: View {
    @Environment(Core.self) private var core
    let occurrence: OccurrenceView
    @State private var editing: DraftRoute?

    var body: some View {
        List {
            if !occurrence.imageUrls.isEmpty {
                TabView {
                    ForEach(occurrence.imageUrls, id: \.self) { url in
                        AsyncImage(url: URL(string: url)) { image in
                            image.resizable().scaledToFit()
                        } placeholder: {
                            ProgressView()
                        }
                    }
                }
                .tabViewStyle(.page)
                .frame(height: 320)
                .listRowInsets(EdgeInsets())
            }
            Section {
                VStack(alignment: .leading, spacing: 4) {
                    Text(occurrence.title).font(.title2).bold()
                    if let name = occurrence.scientificName, name != occurrence.title {
                        Text(name).italic().foregroundStyle(.secondary)
                    }
                }
                LabeledContent("Observer", value: occurrence.observer)
                if let date = Dates.display(occurrence.eventDate) {
                    LabeledContent("Observed", value: date)
                }
            }
            if let remarks = occurrence.remarks, !remarks.isEmpty {
                Section("Notes") { Text(remarks) }
            }
            if let latitude = occurrence.latitude, let longitude = occurrence.longitude {
                Section("Location") {
                    PointMap(latitude: latitude, longitude: longitude)
                        .frame(height: 200)
                        .listRowInsets(EdgeInsets())
                    Text(String(format: "%.5f, %.5f", latitude, longitude))
                        .font(.footnote.monospacedDigit())
                        .foregroundStyle(.secondary)
                }
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if occurrence.isMine {
                Button("Edit") {
                    let id = UUID().uuidString
                    core.update(.editOccurrence(id: id, uri: occurrence.uri))
                    editing = DraftRoute(id: id)
                }
            }
        }
        .navigationDestination(item: $editing) { DraftEditor(id: $0.id) }
    }
}
