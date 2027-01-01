import SharedTypes
import SwiftUI

/// What people have identified an occurrence as, and what the user can add:
/// agree with its name, suggest another, or withdraw what they said.
struct IdentificationsSection: View {
    @Environment(Core.self) private var core
    let occurrence: OccurrenceView
    @State private var suggesting = false
    @State private var signingIn = false
    @State private var confirmWithdraw = false

    private var shown: IdentificationsView? {
        core.view.identifications.first { $0.uri == occurrence.uri }
    }

    var body: some View {
        Section("Identifications") {
            if let shown {
                if let error = shown.error {
                    Label(error, systemImage: "exclamationmark.triangle")
                        .foregroundStyle(.secondary)
                    Button("Try Again", systemImage: "arrow.clockwise", action: load)
                } else if shown.loading {
                    ProgressView("Loading identifications")
                } else if shown.identifications.isEmpty {
                    Text("No identifications yet. Be the first to suggest an ID!")
                        .foregroundStyle(.secondary)
                }
                ForEach(shown.identifications, id: \.uri) { identification in
                    IdentificationRow(
                        identification: identification, acting: shown.acting
                    ) {
                        core.update(.confirmIdentification(uri: occurrence.uri))
                    }
                }
                actions(shown)
            }
        }
    }

    private func load() {
        core.update(.loadIdentifications(uri: occurrence.uri))
    }

    @ViewBuilder private func actions(_ shown: IdentificationsView) -> some View {
        if shown.canAgree {
            ActionRow("Agree with \(occurrence.title)", "checkmark", busy: shown.acting == .agree) {
                core.update(.agree(uri: occurrence.uri))
            }
            .disabled(shown.acting != nil)
        }
        let signedIn = core.view.signedIn
        ActionRow(
            signedIn ? "Suggest an ID" : "Sign In to Suggest an ID",
            signedIn ? "magnifyingglass" : "person.crop.circle",
            busy: shown.acting == .identify
        ) {
            if signedIn { suggesting = true } else { signingIn = true }
        }
        .disabled(shown.acting != nil)
        // On a row that is always here. On the section, these would be given
        // to each of its rows, and none would open.
        .sheet(isPresented: $suggesting) { SuggestIdentification(occurrence: occurrence) }
        .sheet(isPresented: $signingIn) { AccountView() }
        if shown.canWithdraw {
            ActionRow(
                "Withdraw Your ID", "arrow.uturn.backward", role: .destructive,
                busy: shown.acting == .withdraw
            ) {
                confirmWithdraw = true
            }
            .disabled(shown.acting != nil)
            .confirmationDialog(
                "Withdraw your identification?", isPresented: $confirmWithdraw,
                titleVisibility: .visible
            ) {
                Button("Withdraw", role: .destructive) {
                    core.update(.withdrawIdentification(uri: occurrence.uri))
                }
            } message: {
                Text("It's removed from this observation and from your account.")
            }
        }
        if let error = shown.actionError {
            Label(error, systemImage: "exclamationmark.triangle").foregroundStyle(.red)
        }
    }
}

/// A button that fills a list's row, with a spinner while it's being done.
private struct ActionRow: View {
    let title: String
    let systemImage: String
    let role: ButtonRole?
    let busy: Bool
    let action: () -> Void

    init(
        _ title: String, _ systemImage: String, role: ButtonRole? = nil, busy: Bool,
        action: @escaping () -> Void
    ) {
        self.title = title
        self.systemImage = systemImage
        self.role = role
        self.busy = busy
        self.action = action
    }

    var body: some View {
        Button(role: role, action: action) {
            HStack {
                Label {
                    Text(title)
                } icon: {
                    // The role colors only the title in a list.
                    Image(systemName: systemImage)
                        .foregroundStyle(role == .destructive ? AnyShapeStyle(.red) : .init(.tint))
                }
                if busy {
                    Spacer()
                    ProgressView()
                }
            }
        }
    }
}

private struct IdentificationRow: View {
    let identification: IdentificationView
    /// What the user is waiting on the server for, if anything.
    let acting: IdentificationAction?
    let onConfirm: () -> Void

    private var details: String {
        [
            identification.identifier,
            identification.rank,
            identification.date.map { Dates.display(String($0.prefix(10))) ?? "" } ?? "just now",
        ]
        .compactMap(\.self).filter { !$0.isEmpty }.joined(separator: " · ")
    }

    private var status: String? {
        let words = [
            identification.isObservers ? "Observer's ID" : nil,
            identification.isSuperseded ? "Superseded" : nil,
        ].compactMap(\.self)
        return words.isEmpty ? nil : words.joined(separator: " · ")
    }

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            Avatar(
                name: identification.identifier, url: identification.identifierAvatar,
                size: 32, font: .footnote
            )
            VStack(alignment: .leading, spacing: 2) {
                TaxonName(parts: identification.nameParts)
                    .strikethrough(identification.isSuperseded)
                    .foregroundStyle(identification.isSuperseded ? .secondary : .primary)
                Group {
                    Text(details)
                    if let status { Text(status) }
                }
                .font(.footnote)
                .foregroundStyle(.secondary)
                if let changed = identification.changed {
                    // Not a Label, whose icon a list sets in a column of its own.
                    HStack(alignment: .firstTextBaseline, spacing: 6) {
                        Image(systemName: "pencil.line").accessibilityHidden(true)
                        Text(changed)
                    }
                    .font(.footnote)
                    .padding(.top, 4)
                }
                if identification.canConfirm {
                    Button(action: onConfirm) {
                        HStack {
                            Text("Still Agree")
                            if acting == .confirm { ProgressView() }
                        }
                    }
                    .buttonStyle(.bordered)
                    .disabled(acting != nil)
                    .padding(.top, 4)
                }
            }
        }
        // One thing to VoiceOver, apart from the button.
        .accessibilityElement(children: identification.canConfirm ? .contain : .combine)
    }
}

/// A sheet to identify an occurrence from, by searching or from its photo.
private struct SuggestIdentification: View {
    @Environment(Core.self) private var core
    @Environment(\.dismiss) private var dismiss
    let occurrence: OccurrenceView

    var body: some View {
        NavigationStack {
            TaxonSearch(
                photo: occurrence.imageUrls.isEmpty ? nil : .occurrence(occurrence.uri)
            ) { taxon in
                core.update(.identify(uri: occurrence.uri, taxon: taxon))
            }
            .navigationTitle("Suggest an ID")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
            }
        }
    }
}

/// Finds a taxon by name, or by what Visual ID makes of a photo, and goes
/// back once one is picked.
struct TaxonSearch<Footer: View>: View {
    @Environment(Core.self) private var core
    @Environment(\.dismiss) private var dismiss
    /// Whose first photo Visual ID can look at, if there is one.
    let photo: VisualIdSubject?
    let onPick: (TaxonPick) -> Void
    @ViewBuilder let footer: Footer
    @State private var query = ""
    @FocusState private var searching: Bool

    init(
        photo: VisualIdSubject?, onPick: @escaping (TaxonPick) -> Void,
        @ViewBuilder footer: () -> Footer = { EmptyView() }
    ) {
        self.photo = photo
        self.onPick = onPick
        self.footer = footer()
    }

    var body: some View {
        List {
            if !core.view.online {
                Label("Finding species needs a connection. You can do it later.",
                      systemImage: "wifi.slash")
                    .foregroundStyle(.secondary)
            }
            // The core searches from two characters on.
            if query.trimmingCharacters(in: .whitespaces).count < 2 {
                if let photo, core.view.signedIn { visualID(photo) }
            } else {
                // Different taxa can share a scientific name, so the whole
                // record is the key.
                ForEach(core.view.taxonResults, id: \.self) { result in
                    pick(result.taxon) {
                        TaxonLabel(taxon: result.taxon, nameParts: result.nameParts)
                    }
                }
            }
            footer
        }
        .navigationBarTitleDisplayMode(.inline)
        .searchable(
            text: $query, placement: .navigationBarDrawer(displayMode: .always),
            prompt: "Name"
        )
        .searchFocused($searching)
        .autocorrectionDisabled()
        // Picking a species means typing its name, so start there.
        .onAppear { searching = true }
        .onChange(of: query) { core.update(.searchTaxa(query: query)) }
        .onDisappear {
            core.update(.searchTaxa(query: ""))
            core.update(.identifyPhoto(subject: nil))
        }
    }

    private func pick(_ taxon: TaxonPick, label: () -> some View) -> some View {
        Button {
            onPick(taxon)
            dismiss()
        } label: {
            label()
        }
        .tint(.primary)
    }

    private func suggestion(_ suggestion: TaxonSuggestion) -> some View {
        pick(suggestion.taxon) {
            TaxonLabel(
                taxon: suggestion.taxon, nameParts: suggestion.nameParts, score: suggestion.score
            )
        }
    }

    @ViewBuilder private func visualID(_ photo: VisualIdSubject) -> some View {
        if let answer = core.view.visualId {
            if answer.loading {
                Section { ProgressView("Looking at the photo…") }
            } else if let error = answer.error {
                Section {
                    Label(error, systemImage: "exclamationmark.triangle")
                        .foregroundStyle(.secondary)
                    Button("Try Again", systemImage: "arrow.clockwise") { look(at: photo) }
                }
            } else if answer.broader == nil && answer.suggestions.isEmpty {
                Section {
                    Text("No suggestions for this photo.").foregroundStyle(.secondary)
                }
            } else {
                if let broader = answer.broader {
                    Section { suggestion(broader) }
                }
                if !answer.suggestions.isEmpty {
                    Section {
                        ForEach(answer.suggestions, id: \.self) { suggestion($0) }
                    } header: {
                        if answer.broader != nil {
                            Text("If you can tell which species").textCase(nil)
                        }
                    } footer: {
                        Text("Suggestions from the observation's first photo.")
                    }
                }
            }
        } else {
            Section {
                Button("Visual ID", systemImage: "camera.viewfinder") { look(at: photo) }
                    .disabled(!core.view.online)
            } footer: {
                Text("Suggests what's in the observation's first photo.")
            }
        }
    }

    private func look(at photo: VisualIdSubject) {
        // Out of the way of the suggestions.
        searching = false
        core.update(.identifyPhoto(subject: photo))
    }
}
