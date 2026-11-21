import UIKit
import UniformTypeIdentifiers

/// Takes photos shared from another app and opens Observ.ing to start a new
/// observation with them. It shows nothing of its own.
final class ShareViewController: UIViewController {
    override func viewDidLoad() {
        super.viewDidLoad()
        Task { await share() }
    }

    private func share() async {
        let providers = (extensionContext?.inputItems as? [NSExtensionItem] ?? [])
            .flatMap { $0.attachments ?? [] }
            .filter { $0.hasItemConformingToTypeIdentifier(UTType.image.identifier) }
        if let folder = SharedPhotos.newShare() {
            var saved = 0
            for (index, provider) in providers.enumerated() {
                let file = folder.appending(path: String(format: "%03d", index))
                if await copy(provider, to: file) { saved += 1 }
            }
            if saved > 0 {
                SharedPhotos.deliver(folder)
                open(SharedPhotos.openURL)
            } else {
                try? FileManager.default.removeItem(at: folder)
            }
        }
        extensionContext?.completeRequest(returningItems: nil)
    }

    /// Copy the shared image, metadata and all, to `file`.
    private func copy(_ provider: NSItemProvider, to file: URL) async -> Bool {
        await withCheckedContinuation { continuation in
            _ = provider.loadFileRepresentation(for: .image, openInPlace: false) { url, _, _ in
                // The file goes when this returns, so copy it now.
                let copied = url.map { (try? FileManager.default.copyItem(at: $0, to: file)) != nil }
                continuation.resume(returning: copied ?? false)
            }
        }
    }

    /// A share extension has no API to open its app, so ask the
    /// application found up the responder chain, through the runtime since
    /// its `open` is unavailable to extensions. Should that fail, the app
    /// still finds the share the next time it opens.
    private func open(_ url: URL) {
        typealias Open = @convention(c) (
            NSObject, Selector, NSURL, NSDictionary, ((Bool) -> Void)?
        ) -> Void
        let selector = NSSelectorFromString("openURL:options:completionHandler:")
        var responder: UIResponder? = self
        while let current = responder {
            if current is UIApplication, current.responds(to: selector) {
                let open = unsafeBitCast(current.method(for: selector), to: Open.self)
                open(current, selector, url as NSURL, NSDictionary(), nil)
                return
            }
            responder = current.next
        }
    }
}
