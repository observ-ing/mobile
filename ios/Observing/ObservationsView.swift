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
            DraftEditor(id: id, isNew: true)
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
    /// A new observation just started, shown as a sheet, which is cancelled
    /// rather than left by a back button.
    var isNew = false
    @State private var remarks = ""
    @State private var loaded = false
    @State private var showCamera = false
    @State private var showPicker = false
    @State private var picked: [PhotosPickerItem] = []
    @State private var viewingPhotos = false
    /// The photo being dragged to a new place in the strip, how far it is
    /// from its place there, and how far its moves have shifted that place.
    @State private var draggedPhoto: String?
    /// The uploaded photo a long press asked to move, from the press until
    /// what says it can't be is closed, and whether letting go has shown it.
    @State private var stayingPhoto: String?
    @State private var explainingStay = false
    @State private var dragOffset: CGFloat = 0
    @State private var dragShift: CGFloat = 0
    /// How many times a photo has been picked up, so a drop settling after a
    /// new pick-up leaves that one be.
    @State private var lifts = 0
    /// The photo open full screen, by its place among all the draft's photos.
    @State private var photo = 0
    @State private var confirmDiscard = false
    @State private var confirmDelete = false
    @State private var confirmReset = false
    @State private var confirmDeleteOccurrence = false
    /// Set once Upload was tapped without a location, to point at it.
    @State private var locationWanted = false
    @FocusState private var writingNotes: Bool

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
        ScrollViewReader { scroller in
            // Save and Upload stay at the bottom, within reach of a thumb, and
            // ride above the keyboard, so typing a note and saving needs no
            // reach to the top or closing the keyboard. The fields scroll
            // above them rather than under them, so the buttons never cover
            // the note being typed or the last row.
            VStack(spacing: 0) {
                fields(draft)
                    // The form scrolls only the cursor's line into view, which
                    // can leave the notes field half under the buttons. Once
                    // the keyboard is up, show all of it, with its label too
                    // where there's room.
                    .onChange(of: writingNotes) {
                        guard writingNotes else { return }
                        Task {
                            try? await Task.sleep(for: .milliseconds(350))
                            withAnimation {
                                scroller.scrollTo(Self.notesRow, anchor: .bottom)
                            }
                        }
                    }
                actions(draft, scroller: scroller)
            }
            .background(Color(.systemGroupedBackground))
        }
        .navigationTitle(draft.isEdit ? "Edit Observation" : "New Observation")
        .navigationBarTitleDisplayMode(.inline)
        // Only Save and Upload keep what was changed here, so leaving any
        // other way discards it, and swiping the sheet away, or back, would
        // leave without asking.
        .interactiveDismissDisabled()
        .navigationBarBackButtonHidden()
        .toolbar {
            // A new observation is a sheet, so it's cancelled; anything else
            // is pushed, so it has a back button.
            ToolbarItem(placement: isNew ? .cancellationAction : .topBarLeading) {
                if isNew {
                    Button("Cancel", systemImage: "xmark") { leave(draft) }
                } else {
                    Button("Back", systemImage: "chevron.backward") { leave(draft) }
                }
            }
            // Up here, away from Save and Upload, where it's harder to tap by
            // accident. A new observation's Cancel already deletes it, so it
            // has none.
            if !isNew {
                ToolbarItem(placement: .topBarTrailing) {
                    Button(draft.isEdit ? "Delete" : "Delete Draft", systemImage: "trash") {
                        if draft.isEdit {
                            confirmDeleteOccurrence = true
                        } else {
                            confirmDelete = true
                        }
                    }
                    .disabled(draft.status == .uploading)
                }
            }
        }
        // Alerts rather than confirmation dialogs, which iOS 26 shows as a
        // popover pointing at the view they're attached to.
        .alert(
            discardDeletes(draft) ? "Delete this draft and its photos?" : "Discard your changes?",
            isPresented: $confirmDiscard
        ) {
            Button("Cancel", role: .cancel) {}
            Button(
                discardDeletes(draft) ? "Delete Draft" : "Discard Changes", role: .destructive
            ) {
                discard()
            }
        } message: {
            if draft.saved {
                Text("Changes made since you last saved are discarded.")
            }
        }
        .alert("Delete this draft and its photos?", isPresented: $confirmDelete) {
            Button("Cancel", role: .cancel) {}
            Button("Delete Draft", role: .destructive) {
                core.update(.deleteDraft(id: id))
                dismiss()
            }
        }
        .alert("Reset to the uploaded version?", isPresented: $confirmReset) {
            Button("Cancel", role: .cancel) {}
            Button("Reset", role: .destructive) {
                core.update(.deleteDraft(id: id))
                dismiss()
            }
        } message: {
            Text("Every change to this observation that hasn't been uploaded is discarded, "
                + "including changes you saved.")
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
        // Out here rather than on the photos, so it's outside the form, which
        // is disabled while uploading, and a queued draft can start
        // uploading while a photo is open.
        .fullScreenCover(isPresented: $viewingPhotos) {
            PhotoViewer(urls: photoURLs(draft), page: $photo)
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

    /// Save, Upload, and Reset where it applies, floating at the bottom
    /// trailing corner. Save is the usual way out, so it's the prominent one.
    private func actions(_ draft: DraftView, scroller: ScrollViewProxy) -> some View {
        // Three labeled buttons don't always fit across a phone, so Reset,
        // then Upload, give up their titles first, keeping them for
        // VoiceOver. Save always keeps its title.
        ViewThatFits(in: .horizontal) {
            actionRow(draft, scroller: scroller, iconOnly: [])
            actionRow(draft, scroller: scroller, iconOnly: [.reset])
            actionRow(draft, scroller: scroller, iconOnly: [.reset, .upload])
        }
        .lineLimit(1)
        .disabled(draft.status == .uploading)
        // Space above, so the fields don't run flush into the buttons.
        .padding(.top, 12)
        .padding(.horizontal, 16)
        .padding(.bottom, 8)
        .frame(maxWidth: .infinity, alignment: .trailing)
    }

    private enum Action { case reset, upload }

    private func actionRow(
        _ draft: DraftView, scroller: ScrollViewProxy, iconOnly: Set<Action>
    ) -> some View {
        HStack(spacing: 8) {
            // Leaving already discards what changed here. Reset goes
            // further, back to the observation as uploaded.
            if draft.isEdit {
                Button { confirmReset = true } label: {
                    Label("Reset", systemImage: "arrow.uturn.backward")
                        .labelStyle(titled: !iconOnly.contains(.reset))
                }
                .floatingAction()
                .disabled(!draft.hasChanges)
            }
            // Upload stays available without a location, so tapping it can
            // say what's missing rather than leaving the button to look
            // broken.
            Button {
                if draft.canSubmit {
                    core.update(.submitDraft(id: id))
                    dismiss()
                } else {
                    locationWanted = true
                    withAnimation { scroller.scrollTo(Self.locationRow, anchor: .center) }
                }
            } label: {
                Label("Upload", systemImage: "arrow.up")
                    .labelStyle(titled: !iconOnly.contains(.upload))
            }
            .floatingAction()
            // Every change is already kept on the device; saving marks what
            // leaving without saving goes back to.
            Button {
                core.update(.saveDraft(id: id))
                dismiss()
            } label: {
                Label("Save", systemImage: "checkmark").labelStyle(.titleAndIcon)
            }
            .floatingAction(prominent: true)
        }
        .fixedSize()
    }

    private static let locationRow = "location"
    private static let notesRow = "notes"

    /// The photos kept from the server, then those added here, as the strip
    /// shows them.
    private func photoURLs(_ draft: DraftView) -> [String] {
        draft.retainedImages.map(\.url) + draft.photos.map { core.photos.url($0).absoluteString }
    }

    private func movePhoto(_ path: String, to: Int) {
        withAnimation { core.update(.movePhoto(id: id, path: path, to: UInt32(to))) }
    }

    /// A photo in the strip, opening full screen when tapped, with its
    /// remove button, and for VoiceOver, the moves there's room for.
    private func removablePhoto(
        url: String, index: Int, of count: Int,
        moveLeft: (() -> Void)? = nil, moveRight: (() -> Void)? = nil,
        onRemove: @escaping () -> Void
    ) -> some View {
        // A tap rather than a Button, whose action would also run at the
        // end of a long press that drags the photo.
        Thumbnail(url: URL(string: url), size: Self.photoSize)
            .contentShape(.rect)
            .onTapGesture {
                // Not when a long press, to lift it or say it can't be, ends.
                guard draggedPhoto == nil, stayingPhoto == nil else { return }
                viewPhoto(index)
            }
            // One element of its own, as a Button would be.
            .accessibilityElement()
            .accessibilityLabel("Photo \(index + 1) of \(count)")
            .accessibilityAddTraits(.isButton)
            .accessibilityAction { viewPhoto(index) }
            // On the photo rather than around it, which would give them to
            // the remove button too.
            .accessibilityActions {
                if let moveLeft { Button("Move Left", action: moveLeft) }
                if let moveRight { Button("Move Right", action: moveRight) }
            }
            .overlay(alignment: .topTrailing) {
                Button("Remove Photo", systemImage: "xmark") {
                    // Not when a long press that lifted the photo, or asked
                    // to, ends on it, which a button's action would run for
                    // too.
                    guard draggedPhoto == nil, stayingPhoto == nil else { return }
                    onRemove()
                }
                .labelStyle(.iconOnly)
                .font(.caption.bold())
                .foregroundStyle(.white)
                .padding(5)
                .background(.black.opacity(0.6), in: .circle)
                // A full-size target, nudged toward the corner so a tap on
                // the photo's middle opens it instead.
                .frame(width: 44, height: 44)
                .contentShape(.rect)
                .offset(x: 8, y: -8)
                .buttonStyle(.plain)
            }
    }

    /// Open the photo at `index` full screen.
    private func viewPhoto(_ index: Int) {
        photo = index
        viewingPhotos = true
    }

    private static let photoSize: CGFloat = 88
    private static let photoSpacing: CGFloat = 8

    /// Picked up by a long press, the photo at `path` lifts, to follow the
    /// finger along the strip.
    private func liftPhoto(_ path: String) {
        draggedPhoto = path
        dragShift = 0
        dragOffset = 0
        lifts += 1
        UIImpactFeedbackGenerator(style: .medium).impactOccurred()
    }

    /// The lifted photo at `path` follows the finger along the strip; the
    /// others slide aside to show where it lands. `translation` is how far
    /// the finger has gone since the press.
    private func dragPhoto(_ path: String, by translation: CGFloat) {
        // Not once another finger has picked up another photo.
        guard draggedPhoto == path else { return }
        dragOffset = translation - dragShift
        // Once over the middle of the next photo, move there. The draft as it
        // is now, since each move changes it mid-drag.
        let photos = draft?.photos ?? []
        let step = Self.photoSize + Self.photoSpacing
        guard let from = photos.firstIndex(of: path) else { return }
        let to = dragOffset > step / 2 && from < photos.count - 1 ? from + 1
            : dragOffset < -step / 2 && from > 0 ? from - 1
            : from
        guard to != from else { return }
        movePhoto(path, to: to)
        // Where it went, which is nowhere if the draft started uploading.
        guard let moved = draft?.photos.firstIndex(of: path), moved != from else { return }
        dragShift += CGFloat(moved - from) * step
        dragOffset = translation - dragShift
    }

    /// Let go: the photo eases into the place it was moved to.
    private func dropPhoto(_ path: String) {
        guard draggedPhoto == path else { return }
        let lift = lifts
        withAnimation(.spring(duration: 0.25)) {
            dragOffset = 0
        } completion: {
            // Unless a photo was picked up again while it settled.
            if lifts == lift { draggedPhoto = nil }
        }
    }

    private func fields(_ draft: DraftView) -> some View {
        Form {
            Section {
                ScrollView(.horizontal) {
                    HStack(spacing: Self.photoSpacing) {
                        let urls = photoURLs(draft)
                        ForEach(
                            Array(draft.retainedImages.enumerated()), id: \.element.cid
                        ) { index, image in
                            removablePhoto(url: urls[index], index: index, of: urls.count) {
                                core.update(.removeRetainedImage(id: id, cid: image.cid))
                            }
                            // A long press, which picks up a photo added here
                            // to move it, says why this one stays put: an edit
                            // can't change the order of the server's photos.
                            .gesture(LongPressDrag(
                                onStart: {
                                    // From the press, as a lift is, so the tap
                                    // and remove button that letting go also
                                    // reaches leave it be.
                                    stayingPhoto = image.cid
                                    UIImpactFeedbackGenerator(style: .light).impactOccurred()
                                },
                                onDrag: { _ in },
                                // On letting go, which would otherwise close it
                                // again as a touch outside it.
                                onEnd: { explainingStay = true }
                            ))
                            .popover(isPresented: Binding(
                                get: { explainingStay && stayingPhoto == image.cid },
                                set: {
                                    if !$0 {
                                        stayingPhoto = nil
                                        explainingStay = false
                                    }
                                }
                            )) {
                                Text("Photos already uploaded can't be moved yet.")
                                    .font(.footnote)
                                    .frame(maxWidth: 240)
                                    .fixedSize(horizontal: false, vertical: true)
                                    .padding()
                                    .presentationCompactAdaptation(.popover)
                            }
                        }
                        // The server keeps the photos it has first, so only
                        // these move, and only among themselves.
                        ForEach(Array(draft.photos.enumerated()), id: \.element) { offset, path in
                            let index = draft.retainedImages.count + offset
                            let dragged = draggedPhoto == path
                            removablePhoto(
                                url: urls[index], index: index, of: urls.count,
                                moveLeft: offset > 0
                                    ? { movePhoto(path, to: offset - 1) } : nil,
                                moveRight: offset < draft.photos.count - 1
                                    ? { movePhoto(path, to: offset + 1) } : nil
                            ) {
                                core.update(.removePhoto(id: id, path: path))
                            }
                            .scaleEffect(dragged ? 1.08 : 1)
                            .shadow(radius: dragged ? 8 : 0)
                            .offset(x: dragged ? dragOffset : 0)
                            .zIndex(dragged ? 1 : 0)
                            .animation(.easeOut(duration: 0.15), value: dragged)
                            .gesture(LongPressDrag(
                                onStart: { liftPhoto(path) },
                                onDrag: { dragPhoto(path, by: $0) },
                                onEnd: { dropPhoto(path) }
                            ))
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
                                .frame(width: Self.photoSize, height: Self.photoSize)
                                .background(Color(.secondarySystemFill), in: .rect(cornerRadius: 8))
                        }
                    }
                    // Room for the remove buttons, which reach past the photos.
                    .padding(.vertical, 8)
                }
                .scrollIndicators(.hidden)
                .scrollDisabled(draggedPhoto != nil)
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
                    LocationPicker(
                        initial: coordinate(draft), accuracyMeters: draft.uncertaintyMeters
                    ) { picked, accuracy in
                        core.update(.setLocation(
                            id: id, latitude: picked.latitude, longitude: picked.longitude,
                            uncertaintyMeters: accuracy
                        ))
                    }
                } label: {
                    LabeledContent("Location") {
                        if let latitude = draft.latitude, let longitude = draft.longitude {
                            VStack(alignment: .trailing) {
                                Text(String(format: "%.5f, %.5f", latitude, longitude))
                                if let accuracy = draft.uncertaintyMeters {
                                    Text(Accuracy.display(accuracy))
                                }
                            }
                            .monospacedDigit()
                        } else {
                            Text("None")
                        }
                    }
                }
                .id(Self.locationRow)
                Button {
                    core.update(.useDeviceLocation(id: id))
                } label: {
                    HStack {
                        Label("Use Current Location", systemImage: "location")
                        if draft.locating {
                            Spacer()
                            ProgressView()
                        }
                    }
                }
                .disabled(draft.locating)
            } footer: {
                if !draft.canSubmit {
                    Text("An observation needs a location before it can be uploaded.")
                        .foregroundStyle(
                            locationWanted ? AnyShapeStyle(.red) : AnyShapeStyle(.secondary)
                        )
                }
            }
            Section("Notes") {
                TextField("What did you notice?", text: $remarks, axis: .vertical)
                    .lineLimit(3...)
                    .focused($writingNotes)
                    .id(Self.notesRow)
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
        }
        .disabled(draft.status == .uploading)
    }

    /// Discard the changes made here, back to the last save, or the whole
    /// draft if it was never saved, asking first unless there is nothing to
    /// lose.
    private func leave(_ draft: DraftView) {
        if draft.hasUnsavedChanges {
            confirmDiscard = true
        } else {
            discard()
        }
    }

    private func discard() {
        core.update(.discardChanges(id: id))
        dismiss()
    }

    /// A new observation never saved goes entirely.
    private func discardDeletes(_ draft: DraftView) -> Bool {
        !draft.isEdit && !draft.saved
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

private extension View {
    /// A label with its title, or only its icon, the title kept for
    /// VoiceOver.
    @ViewBuilder func labelStyle(titled: Bool) -> some View {
        if titled {
            labelStyle(.titleAndIcon)
        } else {
            labelStyle(.iconOnly)
        }
    }
}

extension View {
    /// A button that floats over the editor's fields or a map: Liquid Glass on iOS 26,
    /// and a bordered button with a shadow before it, where buttons aren't
    /// glass. `prominent` marks the main action.
    @ViewBuilder func floatingAction(prominent: Bool = false) -> some View {
        if #available(iOS 26, *) {
            if prominent {
                buttonStyle(.glassProminent).controlSize(.large)
            } else {
                buttonStyle(.glass).controlSize(.large)
            }
        } else {
            Group {
                if prominent {
                    buttonStyle(.borderedProminent)
                } else {
                    buttonStyle(.bordered).background(.regularMaterial, in: .capsule)
                }
            }
            .buttonBorderShape(.capsule)
            .controlSize(.large)
            .shadow(color: .black.opacity(0.15), radius: 6, y: 2)
        }
    }
}

/// A long press that then follows the finger, reporting when it's
/// recognized, how far it has gone sideways, and when it lifts. UIKit's,
/// since SwiftUI's long press stops a scroll view around it from scrolling.
private struct LongPressDrag: UIGestureRecognizerRepresentable {
    let onStart: () -> Void
    let onDrag: (CGFloat) -> Void
    let onEnd: () -> Void

    final class Coordinator {
        var start: CGFloat = 0
    }

    func makeCoordinator(converter: CoordinateSpaceConverter) -> Coordinator { Coordinator() }

    func makeUIGestureRecognizer(context: Context) -> UILongPressGestureRecognizer {
        let recognizer = UILongPressGestureRecognizer()
        recognizer.minimumPressDuration = 0.4
        return recognizer
    }

    func handleUIGestureRecognizerAction(
        _ recognizer: UILongPressGestureRecognizer, context: Context
    ) {
        // In the window's space, since the photo moves with the drag.
        let x = recognizer.location(in: nil).x
        switch recognizer.state {
        case .began:
            context.coordinator.start = x
            onStart()
        case .changed:
            onDrag(x - context.coordinator.start)
        case .ended, .cancelled, .failed:
            onEnd()
        default:
            break
        }
    }
}
