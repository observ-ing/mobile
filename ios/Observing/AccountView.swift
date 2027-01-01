import SharedTypes
import SwiftUI
import WebKit

/// Shown as a sheet from the account button on Explore.
struct AccountView: View {
    @Environment(Core.self) private var core
    @Environment(\.dismiss) private var dismiss
    @State private var handle = ""
    @State private var authorizeURL: IdentifiedURL?
    @State private var error: String?
    @State private var starting = false

    /// Where bugs and ideas for the app are reported.
    private static let newIssueURL = URL(string: "https://github.com/observ-ing/mobile/issues/new")!

    /// Explore's grid size. Pinching the grid changes the same setting.
    private var gridSize: Binding<GridSize> {
        Binding(
            get: { core.view.gridSize },
            set: { core.update(.setGridSize($0)) }
        )
    }

    var body: some View {
        NavigationStack {
            Form {
                if core.view.signedIn {
                    Section {
                        if let user = core.view.user {
                            ProfileRow(user: user)
                        } else {
                            Text("Signed in").foregroundStyle(.secondary)
                        }
                        if !core.view.drafts.isEmpty { UploadsRow(view: core.view) }
                    }
                    Section {
                        Button("Sign Out", role: .destructive) {
                            Task { await SignInWebView.forgetSession() }
                            core.signOut()
                        }
                    } footer: {
                        Text("Observations on this device that haven't uploaded are kept.")
                    }
                } else {
                    Section {
                        TextField("alice.bsky.social", text: $handle)
                            .textContentType(.username)
                            .keyboardType(.URL)
                            .autocorrectionDisabled()
                            .textInputAutocapitalization(.never)
                            .onSubmit(signIn)
                        Button("Sign In", action: signIn)
                            .disabled(handle.isEmpty || starting || !core.view.online)
                    } header: {
                        Text("Atmosphere Handle")
                    } footer: {
                        Text(error ?? (core.view.online
                            ? "You'll approve the sign-in with your account provider."
                            : "Signing in needs a connection. You can still record observations."))
                            .foregroundStyle(error == nil ? Color.secondary : Color.red)
                    }
                    if !core.view.drafts.isEmpty {
                        Section { UploadsRow(view: core.view) }
                    }
                }
                Section {
                    Picker("Grid Size", selection: gridSize) {
                        ForEach(GridSize.choices, id: \.self) { Text($0.label).tag($0) }
                    }
                    .pickerStyle(.menu)
                } header: {
                    Text("Display")
                } footer: {
                    Text("Automatic picks Medium on narrow screens and Large on wide ones, "
                        + "like iPad or iPhone in landscape. You can also pinch the grid.")
                }
                Section {
                    Link(destination: Self.newIssueURL) {
                        Label("Report a Bug or Idea", systemImage: "ladybug")
                    }
                } footer: {
                    Text("Opens a new issue on GitHub.")
                }
            }
            .navigationTitle("Account")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
            .sheet(item: $authorizeURL) { item in
                NavigationStack {
                    SignInWebView(url: item.url, home: core.baseURL) { token in
                        authorizeURL = nil
                        core.signedIn(token: token)
                    }
                    .ignoresSafeArea(edges: .bottom)
                    .navigationTitle("Sign In")
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button("Cancel") { authorizeURL = nil }
                        }
                    }
                }
            }
        }
    }

    /// Ask observ.ing where to send the user to approve the sign-in.
    private func signIn() {
        let name = handle.trimmingCharacters(in: .whitespaces)
            .trimmingCharacters(in: CharacterSet(charactersIn: "@"))
        guard !name.isEmpty else { return }
        starting = true
        error = nil
        Task {
            defer { starting = false }
            var components = URLComponents(
                url: core.baseURL.appending(path: "oauth/login"), resolvingAgainstBaseURL: false
            )!
            components.queryItems = [URLQueryItem(name: "handle", value: name)]
            do {
                let (data, response) = try await URLSession.shared.data(from: components.url!)
                let body = try JSONSerialization.jsonObject(with: data) as? [String: Any]
                if (response as? HTTPURLResponse)?.statusCode == 200,
                   let string = body?["url"] as? String, let url = URL(string: string) {
                    // A cookie left from an earlier session would be taken
                    // for the new one as soon as the web view is back on
                    // observ.ing, before the callback replaces it.
                    await SignInWebView.forgetSession()
                    authorizeURL = IdentifiedURL(url: url)
                } else {
                    error = body?["error"] as? String ?? "Couldn't start the sign-in."
                }
            } catch {
                self.error = error.localizedDescription
            }
        }
    }
}

/// Who's signed in.
private struct ProfileRow: View {
    let user: User

    /// The appview sends "" for an account with no display name.
    private var displayName: String? {
        user.displayName.flatMap {
            $0.trimmingCharacters(in: .whitespaces).isEmpty ? nil : $0
        }
    }

    var body: some View {
        HStack(spacing: 12) {
            Avatar(name: displayName ?? user.handle, url: user.avatar, size: 40, font: .headline)
            VStack(alignment: .leading) {
                Text(displayName ?? user.handle)
                if displayName != nil {
                    Text("@\(user.handle)").font(.subheadline).foregroundStyle(.secondary)
                }
            }
        }
        .accessibilityElement(children: .combine)
    }
}

/// How many observations haven't uploaded, and what they're waiting for.
private struct UploadsRow: View {
    let view: ViewModel

    private var status: String {
        if view.drafts.contains(where: { $0.status == .uploading }) { return "Uploading" }
        // Only ones the user hasn't uploaded, or that failed.
        if !view.drafts.contains(where: { $0.status == .queued }) {
            return "Kept on this device until you upload"
        }
        if !view.online { return "Waiting for a connection" }
        if !view.signedIn { return "Waiting for you to sign in" }
        return "Waiting to upload"
    }

    var body: some View {
        HStack(spacing: 12) {
            // As wide as the avatar, so the two rows' text lines up.
            Image(systemName: "icloud.and.arrow.up")
                .font(.title3)
                .foregroundStyle(.secondary)
                .frame(width: 40)
            VStack(alignment: .leading) {
                Text("\(view.drafts.count) not yet uploaded")
                Text(status).font(.subheadline).foregroundStyle(.secondary)
            }
        }
        .accessibilityElement(children: .combine)
    }
}

struct IdentifiedURL: Identifiable {
    let url: URL
    var id: URL { url }
}

/// Shows the account provider's approval page. observ.ing finishes the
/// sign-in by setting a `session` cookie and redirecting to its home page;
/// that cookie's value is the token this app sends as a Bearer header.
struct SignInWebView: UIViewRepresentable {
    static let cookieName = "session"

    let url: URL
    let home: URL
    let onToken: (String) -> Void

    static func forgetSession() async {
        let store = WKWebsiteDataStore.default().httpCookieStore
        for cookie in await store.allCookies() where cookie.name == cookieName {
            await store.deleteCookie(cookie)
        }
    }

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeUIView(context: Context) -> WKWebView {
        let view = WKWebView(frame: .zero)
        view.navigationDelegate = context.coordinator
        view.load(URLRequest(url: url))
        return view
    }

    func updateUIView(_ view: WKWebView, context: Context) {}

    final class Coordinator: NSObject, WKNavigationDelegate {
        let parent: SignInWebView
        private var done = false

        init(_ parent: SignInWebView) { self.parent = parent }

        func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
            check(webView)
        }

        func webView(
            _ webView: WKWebView,
            didReceiveServerRedirectForProvisionalNavigation navigation: WKNavigation!
        ) {
            check(webView)
        }

        /// Once the web view is back on observ.ing, the callback has run.
        private func check(_ webView: WKWebView) {
            guard !done, let host = webView.url?.host(), host == parent.home.host() else { return }
            webView.configuration.websiteDataStore.httpCookieStore.getAllCookies { cookies in
                let session = cookies.first {
                    $0.name == SignInWebView.cookieName && host.hasSuffix($0.domain.trimmingPrefix("."))
                }
                guard let session, !self.done else { return }
                self.done = true
                self.parent.onToken(session.value)
            }
        }
    }
}
