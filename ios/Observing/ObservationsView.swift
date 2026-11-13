import CoreLocation
import PhotosUI
import SharedTypes
import SwiftUI

struct MyObservationsView: View {
    @Environment(Core.self) private var core
    @State private var path = NavigationPath()
    @State private var showCamera = false
    @State private var showPicker = false
    @State private var picked: [PhotosPickerItem] = []

    private var waiting: Int {
        core.view.drafts.filter { $0.status == .queued || $0.status == .uploading }.count
    }

    var body: some View {
        NavigationStack(path: $path) {
            List {
                if !core.view.drafts.isEmpty {
                    Section {
                        ForEach(core.view.drafts, id: \.id) { draft in
                            NavigationLink(value: DraftRoute(id: draft.id)) {
                                DraftRow(draft: draft)
                            }
                        }
                        .onDelete { offsets in
                            for index in offsets {
                                core.update(.deleteDraft(id: core.view.drafts[index].id))
                            }
                        }
                    } header: {
                        Text("On This Device")
                    } footer: {
                        if waiting > 0 {
                            Text(uploadHint)
                        }
                    }
                }
                Section("Uploaded") {
                    if !core.view.signedIn {
                        Text("Sign in on the Account tab to upload and see your observations.")
                            .foregroundStyle(.secondary)
                    } else if core.view.mine.isEmpty {
                        Text(core.view.online ? "Nothing uploaded yet." : "Offline.")
                            .foregroundStyle(.secondary)
                    }
                    ForEach(core.view.mine, id: \.uri) { occurrence in
                        NavigationLink(value: occurrence) {
                            OccurrenceRow(occurrence: occurrence)
                        }
                    }
                }
            }
            .navigationTitle("Observations")
            .refreshable {
                core.update(.syncNow)
                core.update(.loadMine)
            }
            .toolbar {
                Menu("Add", systemImage: "plus") {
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
            .fullScreenCover(isPresented: $showCamera) {
                CameraPicker { data in
                    guard let photo = core.photos.save(data) else { return }
                    open(core.newDraft(photos: [photo], useDeviceLocation: true))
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
            .navigationDestination(for: DraftRoute.self) { DraftEditor(id: $0.id) }
            .navigationDestination(for: OccurrenceView.self) { OccurrenceDetail(occurrence: $0) }
            .task(id: core.view.user?.did) { core.update(.loadMine) }
        }
    }

    private var uploadHint: String {
        if !core.view.online { return "\(waiting) will upload when you're back online." }
        if !core.view.signedIn { return "\(waiting) will upload after you sign in." }
        return "Uploading \(waiting)."
    }

    private func open(_ id: String) {
        path.append(DraftRoute(id: id))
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

    @ViewBuilder private var statusLabel: some View {
        switch draft.status {
        case .editing:
            Label(draft.isEdit ? "Unsaved changes" : "Draft", systemImage: "pencil")
                .foregroundStyle(.secondary)
        case .queued:
            Label("Waiting to upload", systemImage: "clock").foregroundStyle(.secondary)
        case .uploading:
            Label("Uploading", systemImage: "arrow.up.circle").foregroundStyle(.tint)
        case let .failed(reason):
            Label(reason, systemImage: "exclamationmark.triangle").foregroundStyle(.red)
        }
    }
}

struct DraftEditor: View {
    @Environment(Core.self) private var core
    @Environment(\.dismiss) private var dismiss
    let id: String
    @State private var remarks = ""
    @State private var loaded = false
    @State private var showCamera = false
    @State private var showPicker = false
    @State private var picked: [PhotosPickerItem] = []
    @State private var confirmDelete = false

    private var draft: DraftView? { core.view.drafts.first { $0.id == id } }

    var body: some View {
        if let draft {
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
            Section {
                Button(draft.isEdit ? "Discard Changes" : "Delete Draft", role: .destructive) {
                    confirmDelete = true
                }
            }
        }
        .disabled(draft.status == .uploading)
        .navigationTitle(draft.isEdit ? "Edit Observation" : "New Observation")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .confirmationAction) {
                Button(draft.isEdit ? "Save" : "Upload") {
                    core.update(.submitDraft(id: id))
                    dismiss()
                }
                .disabled(!draft.canSubmit || draft.status == .uploading)
            }
        }
        .confirmationDialog(
            draft.isEdit ? "Discard your changes?" : "Delete this draft and its photos?",
            isPresented: $confirmDelete, titleVisibility: .visible
        ) {
            Button(draft.isEdit ? "Discard Changes" : "Delete Draft", role: .destructive) {
                core.update(.deleteDraft(id: id))
                dismiss()
            }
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

    private func coordinate(_ draft: DraftView) -> CLLocationCoordinate2D? {
        guard let latitude = draft.latitude, let longitude = draft.longitude else { return nil }
        return CLLocationCoordinate2D(latitude: latitude, longitude: longitude)
    }
}

struct TaxonSearch: View {
    @Environment(Core.self) private var core
    @Environment(\.dismiss) private var dismiss
    let draftID: String
    @State private var query = ""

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
        .autocorrectionDisabled()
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
