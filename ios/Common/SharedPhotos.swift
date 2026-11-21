import Foundation

/// Photos shared into the app from another app's share sheet. The share
/// extension can't run the core, so it leaves each share's photos in a
/// folder of the app group's container, and the app makes each folder a new
/// observation.
enum SharedPhotos {
    static let appGroup = "group.ing.observ.app"
    /// Opens the app to pick up what was shared.
    static let openURL = URL(string: "observing://shared")!

    /// Where shares wait, or nil without the app group.
    static var inbox: URL? {
        FileManager.default
            .containerURL(forSecurityApplicationGroupIdentifier: appGroup)?
            .appending(path: "Shared", directoryHint: .isDirectory)
    }

    /// Make a new share's folder. It is hidden, by its leading dot, until
    /// `deliver` shows it, so the app never takes a share half written.
    static func newShare() -> URL? {
        guard let inbox else { return nil }
        let folder = inbox.appending(path: ".\(UUID().uuidString)", directoryHint: .isDirectory)
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            return folder
        } catch {
            return nil
        }
    }

    /// Hand a share made by `newShare` to the app, named so shares sort in
    /// the order they were made.
    static func deliver(_ share: URL) {
        let name = String(format: "%.6f-", Date().timeIntervalSince1970)
            + share.lastPathComponent.dropFirst()
        try? FileManager.default.moveItem(
            at: share, to: share.deletingLastPathComponent().appending(path: name)
        )
    }

    /// Take the shares waiting, oldest first: each one's photo files, in the
    /// order they were shared. They are gone from the inbox once taken.
    static func take() -> [[Data]] {
        guard let inbox,
              let shares = try? FileManager.default.contentsOfDirectory(
                  at: inbox, includingPropertiesForKeys: nil
              )
        else { return [] }
        return shares
            .filter { !$0.lastPathComponent.hasPrefix(".") }
            .sorted { $0.lastPathComponent < $1.lastPathComponent }
            .map { share in
                let files = (try? FileManager.default.contentsOfDirectory(
                    at: share, includingPropertiesForKeys: nil
                )) ?? []
                let photos = files
                    .sorted { $0.lastPathComponent < $1.lastPathComponent }
                    .compactMap { try? Data(contentsOf: $0) }
                try? FileManager.default.removeItem(at: share)
                return photos
            }
    }
}
