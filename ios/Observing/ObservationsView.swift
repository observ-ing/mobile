import CoreLocation
import PhotosUI
import SharedTypes
import SwiftUI

/// Observations on this device that haven't uploaded yet, shown as a sheet
/// over Explore. Closes itself once the last one is gone.
struct QueueView: View {
    @Environment(Core.self) private var core
    @Environment(\.dismiss) private var dismiss

    /// Ones that upload on their own.
    private var willUpload: [DraftView] {
        core.view.drafts.filter { $0.status == .queued || $0.status == .uploading }
    }

    /// Ones that wait for the user to upload them.
    private var saved: [DraftView] {
        core.view.drafts.filter { $0.status != .queued && $0.status != .uploading }
    }

    var body: some View {
        NavigationStack {
            List {
                if !willUpload.isEmpty {
                    Section {
                        rows(willUpload)
                        // Uploads start on their own; this retries when none is under way.
                        if core.view.online && core.view.signedIn
                            && !willUpload.contains(where: { $0.status == .uploading }) {
                            Button("Try Uploading Now", systemImage: "arrow.clockwise") {
                                core.update(.syncNow)
                            }
                        }
                    } header: {
                        Text("Will Upload")
                    } footer: {
                        Text(uploadHint)
                    }
                }
                if !saved.isEmpty {
                    Section {
                        rows(saved)
                        if saved.contains(where: { $0.status == .editing && $0.canSubmit }) {
                            Button("Upload All", systemImage: "arrow.up.circle") {
                                core.update(.submitSaved)
                            }
                        }
                    } header: {
                        Text("Saved")
                    } footer: {
                        Text("These stay on this device until you upload them.")
                    }
                }
            }
            .navigationTitle("Upload Queue")
            .navigationBarTitleDisplayMode(.inline)
            .refreshable { core.update(.syncNow) }
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
            .navigationDestination(for: DraftRoute.self) { DraftEditor(id: $0.id) }
            .onChange(of: core.view.drafts.isEmpty) { _, empty in
                if empty { dismiss() }
            }
        }
    }

    private func rows(_ drafts: [DraftView]) -> some View {
        ForEach(drafts, id: \.id) { draft in
            NavigationLink(value: DraftRoute(id: draft.id)) {
                DraftRow(draft: draft)
            }
            // Swiping to delete would read as deleting, not as keeping it.
            .deleteDisabled(draft.deleting)
        }
        .onDelete { offsets in
            for index in offsets {
                core.update(.deleteDraft(id: drafts[index].id))
            }
        }
    }

    private var uploadHint: String {
        if !core.view.online { return "These will upload when you're back online." }
        if !core.view.signedIn { return "These will upload after you sign in." }
        return "Uploading \(willUpload.count)."
    }
}

/// A new observation's editor, shown as a sheet over Explore. The editor's
/// Save closes it.
struct DraftSheet: View {
    let id: String

    var body: some View {
        NavigationStack {
            DraftEditor(id: id, unsaved: true)
        }
    }
}

extension PhotoStore {
    /// Copy picked photos into the store, keeping the picker's order.
    func importItems(_ items: [PhotosPickerItem]) async -> [NewPhoto] {
        var photos: [NewPhoto] = []
        for item in items {
            if let data = try? await item.loadTransferable(type: Data.self),
               let photo = save(data) {
                photos.append(photo)
            }
        }
        return photos
    }
}

struct DraftRow: View {
    @Environment(Core.self) private var core
    let draft: DraftView

    var body: some View {
        HStack(spacing: 12) {
            Thumbnail(url: draft.photos.first.map(core.photos.url)
                ?? draft.retainedImages.first.flatMap { URL(string: $0.url) })
            VStack(alignment: .leading, spacing: 2) {
                Text(draft.taxon?.commonName ?? draft.taxon?.scientificName ?? "Unknown")
                    .font(.headline)
                if let date = Dates.display(draft.eventDate) {
                    Text(date).font(.caption).foregroundStyle(.secondary)
                }
                statusLabel.font(.caption)
            }
        }
    }

    // A Label in a list sets its icon in a wide column, so some statuses
    // use an HStack to keep the icon next to the text.
    @ViewBuilder private var statusLabel: some View {
        switch draft.status {
        case .queued where draft.deleting:
            HStack(spacing: 4) {
                Image(systemName: "trash")
                Text("Waiting to delete")
            }
            .foregroundStyle(.secondary)
        case .uploading where draft.deleting:
            HStack(spacing: 4) {
                ProgressView().controlSize(.mini)
                Text("Deleting")
            }
            .foregroundStyle(.tint)
        case .editing:
            HStack(spacing: 4) {
                Image(systemName: "pencil")
                Text(draft.isEdit ? "Changes not uploaded" : "Not uploaded")
            }
            .foregroundStyle(.secondary)
        case .queued:
            Label("Waiting to upload", systemImage: "clock").foregroundStyle(.secondary)
        case .uploading:
            HStack(spacing: 4) {
                ProgressView().controlSize(.mini)
                Text("Uploading")
            }
            .foregroundStyle(.tint)
        case let .failed(reason):
            Label(reason, systemImage: "exclamationmark.triangle").foregroundStyle(.red)
        }
    }
}

struct DraftEditor: View {
    @Environment(Core.self) private var core
    @Environment(\.dismiss) private var dismiss
    let id: String
    /// Started in this editor, a new observation or an edit of one, so kept
    /// only by Save or Upload. Leaving any other way asks to delete it or
    /// discard its changes, as those buttons do, unless there is nothing to
    /// lose.
    var unsaved = false
    @State private var remarks = ""
    @State private var loaded = false
    @State private var showCamera = false
    @State private var showPicker = false
    @State private var picked: [PhotosPickerItem] = []
    @State private var confirmDelete = false
    @State private var confirmDeleteOccurrence = false

    private var draft: DraftView? { core.view.drafts.first { $0.id == id } }

    var body: some View {
        if let draft, draft.deleting {
            DeletionView(draft: draft)
                .onAppear { loaded = true }
        } else if let draft {
            form(draft)
        } else {
            // Uploaded or deleted while this screen was open.
            ContentUnavailableView("Uploaded", systemImage: "checkmark.circle")
                .onAppear { if loaded { dismiss() } }
        }
    }

    private func form(_ draft: DraftView) -> some View {
        Form {
            Section {
                ScrollView(.horizontal) {
                    HStack {
                        ForEach(draft.retainedImages, id: \.cid) { image in
                            Thumbnail(url: URL(string: image.url), size: 88)
                                .contextMenu {
                                    Button("Remove", systemImage: "trash", role: .destructive) {
                                        core.update(.removeRetainedImage(id: id, cid: image.cid))
                                    }
                                }
                        }
                        ForEach(draft.photos, id: \.self) { path in
                            Thumbnail(url: core.photos.url(path), size: 88)
                                .contextMenu {
                                    Button("Remove", systemImage: "trash", role: .destructive) {
                                        core.update(.removePhoto(id: id, path: path))
                                    }
                                }
                        }
                        Menu {
                            if UIImagePickerController.isSourceTypeAvailable(.camera) {
                                Button("Take Photo", systemImage: "camera") { showCamera = true }
                            }
                            Button("Choose Photos", systemImage: "photo.on.rectangle") {
                                showPicker = true
                            }
                        } label: {
                            Image(systemName: "plus")
                                .frame(width: 88, height: 88)
                                .background(Color(.secondarySystemFill), in: .rect(cornerRadius: 8))
                        }
                    }
                }
                .scrollIndicators(.hidden)
            }
            Section {
                NavigationLink {
                    TaxonSearch(draftID: id)
                } label: {
                    LabeledContent("Species") {
                        Text(draft.taxon?.commonName ?? draft.taxon?.scientificName ?? "Unknown")
                    }
                }
                DatePicker("Observed", selection: Binding(
                    get: { Dates.parse(draft.eventDate) ?? Date() },
                    set: { core.update(.setEventDate(id: id, date: Dates.iso($0))) }
                ), in: ...Date())
            }
            Section {
                NavigationLink {
                    LocationPicker(initial: coordinate(draft)) { picked in
                        core.update(.setLocation(
                            id: id, latitude: picked.latitude, longitude: picked.longitude,
                            uncertaintyMeters: nil
                        ))
                    }
                } label: {
                    LabeledContent("Location") {
                        if let latitude = draft.latitude, let longitude = draft.longitude {
                            Text(String(format: "%.5f, %.5f", latitude, longitude))
                                .monospacedDigit()
                        } else {
                            Text("None")
                        }
                    }
                }
                Button("Use Current Location", systemImage: "location") {
                    core.update(.useDeviceLocation(id: id))
                }
            } footer: {
                if !draft.canSubmit {
                    Text("An observation needs a location before it can be uploaded.")
                }
            }
            Section("Notes") {
                TextField("What did you notice?", text: $remarks, axis: .vertical)
                    .lineLimit(3...)
                    .onChange(of: remarks) {
                        if remarks != draft.remarks {
                            core.update(.setRemarks(id: id, remarks: remarks))
                        }
                    }
            }
            if case let .failed(reason) = draft.status {
                Section {
                    Label(reason, systemImage: "exclamationmark.triangle").foregroundStyle(.red)
                }
            }
            // Side by side on the form's background rather than in a card,
            // and both below Save and Upload. Discarding an edit leaves the
            // observation as it was, so it's the safer choice and gets a
            // background; deleting is rarer and stays muted. Red is kept for
            // the confirmation, where the deleting actually happens.
            Section {
                HStack(spacing: 12) {
                    if draft.isEdit {
                        Button {
                            discard(draft)
                        } label: {
                            Label("Discard Changes", systemImage: "arrow.uturn.backward")
                                // Inside a button, .primary would be the tint's.
                                .foregroundStyle(Color.primary)
                                .frame(maxWidth: .infinity, minHeight: 36)
                        }
                        .buttonStyle(.bordered)
                        .tint(.gray)
                    }
                    Button {
                        if draft.isEdit { confirmDeleteOccurrence = true } else { confirmDelete = true }
                    } label: {
                        Label(draft.isEdit ? "Delete" : "Delete Draft", systemImage: "trash")
                            .foregroundStyle(Color.secondary)
                            .frame(minHeight: 36)
                            // A new draft's is the only button, so it fills the row.
                            .frame(maxWidth: draft.isEdit ? nil : .infinity)
                    }
                    .buttonStyle(.borderless)
                }
                .font(.subheadline.weight(.medium))
                .lineLimit(1)
                .listRowBackground(Color.clear)
                .listRowInsets(EdgeInsets())
            }
        }
        .disabled(draft.status == .uploading)
        .navigationTitle(draft.isEdit ? "Edit Observation" : "New Observation")
        .navigationBarTitleDisplayMode(.inline)
        // Swiping the sheet away, or back, would leave without asking.
        .interactiveDismissDisabled(unsaved)
        .navigationBarBackButtonHidden(unsaved)
        .toolbar {
            if unsaved {
                // A new observation is a sheet, so it's cancelled; an edit is
                // pushed, so it has a back button.
                ToolbarItem(placement: draft.isEdit ? .topBarLeading : .cancellationAction) {
                    if draft.isEdit {
                        Button("Back", systemImage: "chevron.backward") { discard(draft) }
                    } else {
                        Button("Cancel", systemImage: "xmark") { discard(draft) }
                    }
                }
            }
            ToolbarItem(placement: .topBarTrailing) {
                Button {
                    core.update(.submitDraft(id: id))
                    dismiss()
                } label: {
                    // The toolbar shows only the icon, with the title for VoiceOver.
                    Label("Upload", systemImage: "arrow.up")
                }
                .disabled(!draft.canSubmit || draft.status == .uploading)
            }
            // Every change is already kept on the device, so saving is just
            // leaving without queueing the draft for upload. It's the usual
            // way out, so it's the prominent one.
            ToolbarItem(placement: .confirmationAction) {
                Button { dismiss() } label: {
                    Label("Save", systemImage: "checkmark")
                }
                .buttonStyle(.borderedProminent)
                .disabled(draft.status == .uploading)
            }
        }
        // Alerts rather than confirmation dialogs, which iOS 26 shows as a
        // popover pointing at the view they're attached to.
        .alert(
            draft.isEdit ? "Discard your changes?" : "Delete this draft and its photos?",
            isPresented: $confirmDelete
        ) {
            Button("Cancel", role: .cancel) {}
            Button(draft.isEdit ? "Discard Changes" : "Delete Draft", role: .destructive) {
                core.update(.deleteDraft(id: id))
                dismiss()
            }
        }
        .alert(
            "Delete this observation from observ.ing?",
            isPresented: $confirmDeleteOccurrence
        ) {
            Button("Cancel", role: .cancel) {}
            Button("Delete Observation", role: .destructive) {
                core.update(.deleteOccurrence(id: id))
                dismiss()
            }
        } message: {
            Text("Changes made here are discarded. If you're offline, it's deleted once "
                + "you're back online.")
        }
        .fullScreenCover(isPresented: $showCamera) {
            CameraPicker { data in
                if let photo = core.photos.save(data) {
                    core.update(.addPhotos(id: id, photos: [photo]))
                }
            }
            .ignoresSafeArea()
        }
        .photosPicker(
            isPresented: $showPicker, selection: $picked, maxSelectionCount: 10, matching: .images
        )
        .onChange(of: picked) {
            guard !picked.isEmpty else { return }
            let items = picked
            picked = []
            Task {
                let photos = await core.photos.importItems(items)
                if !photos.isEmpty { core.update(.addPhotos(id: id, photos: photos)) }
            }
        }
        .onAppear {
            if !loaded {
                remarks = draft.remarks
                loaded = true
            }
        }
    }

    /// Delete the draft or discard its changes, asking first unless there is
    /// nothing to lose.
    private func discard(_ draft: DraftView) {
        if draft.hasChanges {
            confirmDelete = true
        } else {
            core.update(.deleteDraft(id: id))
            dismiss()
        }
    }

    private func coordinate(_ draft: DraftView) -> CLLocationCoordinate2D? {
        guard let latitude = draft.latitude, let longitude = draft.longitude else { return nil }
        return CLLocationCoordinate2D(latitude: latitude, longitude: longitude)
    }
}

/// A deletion waiting in the queue: which observation it deletes, how it's
/// going, and a way to keep the observation after all.
struct DeletionView: View {
    @Environment(Core.self) private var core
    @Environment(\.dismiss) private var dismiss
    let draft: DraftView

    var body: some View {
        Form {
            Section {
                DraftRow(draft: draft)
            } footer: {
                if draft.status == .queued || draft.status == .uploading {
                    Text("This observation will be deleted from observ.ing.")
                }
            }
            Section {
                if case .failed = draft.status {
                    Button("Try Deleting Again", systemImage: "arrow.clockwise") {
                        core.update(.submitDraft(id: draft.id))
                    }
                }
                Button("Keep Observation") {
                    core.update(.deleteDraft(id: draft.id))
                    dismiss()
                }
            }
            .disabled(draft.status == .uploading)
        }
        .navigationTitle("Delete Observation")
        .navigationBarTitleDisplayMode(.inline)
    }
}

struct TaxonSearch: View {
    @Environment(Core.self) private var core
    @Environment(\.dismiss) private var dismiss
    let draftID: String
    @State private var query = ""
    @FocusState private var searching: Bool

    var body: some View {
        List {
            if !core.view.online {
                Label("Searching for species needs a connection. You can add it later.",
                      systemImage: "wifi.slash")
                    .foregroundStyle(.secondary)
            }
            // Different taxa can share a scientific name, so the whole
            // record is the key.
            ForEach(core.view.taxonResults, id: \.self) { taxon in
                Button {
                    core.update(.setTaxon(id: draftID, taxon: taxon))
                    dismiss()
                } label: {
                    TaxonLabel(taxon: taxon)
                }
                .tint(.primary)
            }
            Section {
                Button("Unknown", role: .destructive) {
                    core.update(.setTaxon(id: draftID, taxon: nil))
                    dismiss()
                }
            }
        }
        .navigationTitle("Species")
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
        .onDisappear { core.update(.searchTaxa(query: "")) }
    }
}

/// The system camera.
struct CameraPicker: UIViewControllerRepresentable {
    @Environment(\.dismiss) private var dismiss
    let onCapture: (Data) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeUIViewController(context: Context) -> UIImagePickerController {
        let picker = UIImagePickerController()
        picker.sourceType = .camera
        picker.delegate = context.coordinator
        return picker
    }

    func updateUIViewController(_ controller: UIImagePickerController, context: Context) {}

    final class Coordinator: NSObject, UIImagePickerControllerDelegate,
        UINavigationControllerDelegate {
        let parent: CameraPicker

        init(_ parent: CameraPicker) { self.parent = parent }

        func imagePickerController(
            _ picker: UIImagePickerController,
            didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]
        ) {
            if let image = info[.originalImage] as? UIImage,
               let data = image.jpegData(compressionQuality: 0.9) {
                parent.onCapture(data)
            }
            parent.dismiss()
        }

        func imagePickerControllerDidCancel(_ picker: UIImagePickerController) {
            parent.dismiss()
        }
    }
}
