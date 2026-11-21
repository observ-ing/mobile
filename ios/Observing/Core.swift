import Foundation
import Network
import Observation
import Shared
import SharedTypes

/// Owns the shared Rust core: sends it events, carries out the effects it
/// asks for, and publishes its view model to SwiftUI.
@MainActor
@Observable
final class Core {
    private(set) var view: ViewModel

    let photos = PhotoStore()

    private let ffi = CoreFfi()
    private let storage = KeyValueStore()
    private let location = LocationProvider()
    private let monitor = NWPathMonitor()
    private var started = false

    init() {
        // swiftlint:disable:next force_try
        view = try! .bincodeDeserialize(input: [UInt8](ffi.view()))
    }

    /// Start the core once the first connectivity reading is in, then keep
    /// it told about connectivity changes.
    func start() {
        monitor.pathUpdateHandler = { [weak self] path in
            let online = path.status == .satisfied
            Task { @MainActor in
                guard let self else { return }
                if self.started {
                    self.update(.connectivityChanged(online: online))
                } else {
                    self.started = true
                    // A launch that names a server brings its own session,
                    // if any; the saved token is for the configured server.
                    let token = LaunchArguments.token
                        ?? (LaunchArguments.url == nil ? Keychain.token : nil)
                    self.update(.started(
                        token: token, online: online,
                        baseUrl: self.baseURL.absoluteString,
                        photosUrl: self.photos.url("").absoluteString
                    ))
                }
            }
        }
        monitor.start(queue: .global(qos: .utility))
    }

    func update(_ event: Event) {
        // swiftlint:disable:next force_try
        handle(ffi.update(data: Data(try! event.bincodeSerialize())))
    }

    private func handle(_ effects: Data) {
        // swiftlint:disable:next force_try
        let requests = try! Requests.bincodeDeserialize(input: [UInt8](effects)).value
        for request in requests {
            process(request)
        }
    }

    private func resolve(_ id: UInt32, _ output: [UInt8]) {
        handle(ffi.resolve(id: id, data: Data(output)))
    }

    private func process(_ request: Request) {
        let id = request.id
        switch request.effect {
        case .render:
            let wasSignedIn = view.signedIn
            // swiftlint:disable:next force_try
            view = try! .bincodeDeserialize(input: [UInt8](ffi.view()))
            // The core signs out by itself when the server rejects the
            // token, so a stored one would only be rejected again. A token
            // from the launch is the one rejected, not the stored one.
            if wasSignedIn && !view.signedIn && LaunchArguments.token == nil {
                Keychain.token = nil
            }
        case let .http(http):
            Task {
                let result = await HTTPClient.perform(http)
                // swiftlint:disable:next force_try
                resolve(id, try! result.bincodeSerialize())
            }
        case let .keyValue(operation):
            // swiftlint:disable:next force_try
            resolve(id, try! storage.perform(operation).bincodeSerialize())
        case .location:
            Task {
                let result = await location.current()
                // swiftlint:disable:next force_try
                resolve(id, try! result.bincodeSerialize())
            }
        case let .file(operation):
            Task {
                let result = await photos.perform(operation)
                // swiftlint:disable:next force_try
                resolve(id, try! result.bincodeSerialize())
            }
        case let .delay(operation):
            Task {
                try? await Task.sleep(for: .milliseconds(Int(operation.millis)))
                // swiftlint:disable:next force_try
                resolve(id, try! DelayResult.elapsed.bincodeSerialize())
            }
        }
    }

    // MARK: - Conveniences for views

    /// The observ.ing server, from the `OBSERVING_URL` build setting unless
    /// a debug launch named another.
    let baseURL: URL = {
        let configured = (LaunchArguments.url
            ?? Bundle.main.object(forInfoDictionaryKey: "ObservingURL") as? String)?
            .trimmingCharacters(in: CharacterSet(charactersIn: "/ "))
        return configured.flatMap { $0.isEmpty ? nil : URL(string: $0) }
            ?? URL(string: "https://observ.ing")!
    }()

    func signedIn(token: String) {
        Keychain.token = token
        update(.signedIn(token: token))
    }

    func signOut() {
        Keychain.token = nil
        update(.signedOut)
    }

    /// The device's position, for a map to move to, asking for permission
    /// if the user hasn't been asked yet. Nil if it can't be had.
    func locate() async -> Fix? {
        if case let .fix(fix) = await location.current() { return fix }
        return nil
    }

    /// Create a draft from photos already saved in the photo store and
    /// return its id.
    func newDraft(photos: [NewPhoto], useDeviceLocation: Bool) -> String {
        let id = UUID().uuidString
        update(.newDraft(
            id: id,
            now: Dates.iso(Date()),
            photos: photos,
            useDeviceLocation: useDeviceLocation
        ))
        return id
    }
}

enum HTTPClient {
    static func perform(_ request: HttpRequest) async -> HttpResult {
        guard let url = URL(string: request.url) else {
            return .err(.url("Invalid URL: \(request.url)"))
        }
        var urlRequest = URLRequest(url: url)
        urlRequest.httpMethod = request.method
        for header in request.headers {
            urlRequest.setValue(header.value, forHTTPHeaderField: header.name)
        }
        if !request.body.isEmpty {
            urlRequest.httpBody = Data(request.body)
        }
        do {
            let (data, response) = try await URLSession.shared.data(for: urlRequest)
            guard let http = response as? HTTPURLResponse else {
                return .err(.io("Not an HTTP response"))
            }
            let headers = http.allHeaderFields.compactMap { key, value -> HttpHeader? in
                guard let name = key as? String, let value = value as? String else { return nil }
                return HttpHeader(name: name, value: value)
            }
            return .ok(HttpResponse(
                status: UInt16(http.statusCode),
                headers: headers,
                body: [UInt8](data)
            ))
        } catch let error as URLError where error.code == .timedOut {
            return .err(.timeout)
        } catch {
            return .err(.io(error.localizedDescription))
        }
    }
}

/// The core's key-value store: one file per key in Application Support.
struct KeyValueStore {
    private let directory: URL

    init() {
        directory = URL.applicationSupportDirectory.appending(path: "store")
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    }

    private func file(_ key: String) -> URL { directory.appending(path: key) }

    private func read(_ key: String) -> Value {
        (try? Data(contentsOf: file(key))).map { .bytes([UInt8]($0)) } ?? .none
    }

    func perform(_ operation: KeyValueOperation) -> KeyValueResult {
        do {
            switch operation {
            case let .get(key):
                return .ok(response: .get(value: read(key)))
            case let .set(key, value):
                let previous = read(key)
                try Data(value).write(to: file(key), options: .atomic)
                return .ok(response: .set(previous: previous))
            case let .delete(key):
                let previous = read(key)
                try? FileManager.default.removeItem(at: file(key))
                return .ok(response: .delete(previous: previous))
            case let .exists(key):
                let present = FileManager.default.fileExists(atPath: file(key).path)
                return .ok(response: .exists(isPresent: present))
            case let .listKeys(prefix, _):
                let keys = try FileManager.default.contentsOfDirectory(atPath: directory.path)
                    .filter { $0.hasPrefix(prefix) }
                return .ok(response: .listKeys(keys: keys, nextCursor: 0))
            }
        } catch {
            return .err(error: .io(message: error.localizedDescription))
        }
    }
}

/// Debug builds only: a server and session token given as launch arguments,
/// `-observingUrl http://127.0.0.1:8787 -observingToken fake-token`, as the
/// end-to-end tests in e2e/ do. Neither is saved.
enum LaunchArguments {
    static var url: String? { value("observingUrl") }
    static var token: String? { value("observingToken") }

    private static func value(_ key: String) -> String? {
        #if DEBUG
        // Launch arguments of the form `-key value` land in UserDefaults'
        // argument domain. An empty one counts as none, as on Android.
        return UserDefaults.standard.string(forKey: key).flatMap { $0.isEmpty ? nil : $0 }
        #else
        return nil
        #endif
    }
}

/// The session token, kept in the keychain.
enum Keychain {
    private static let query: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: "ing.observ.app",
        kSecAttrAccount as String: "session",
    ]

    static var token: String? {
        get {
            var read = query
            read[kSecReturnData as String] = true
            var item: CFTypeRef?
            guard SecItemCopyMatching(read as CFDictionary, &item) == errSecSuccess,
                  let data = item as? Data
            else { return nil }
            return String(data: data, encoding: .utf8)
        }
        set {
            SecItemDelete(query as CFDictionary)
            guard let newValue else { return }
            var add = query
            add[kSecValueData as String] = Data(newValue.utf8)
            add[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlock
            SecItemAdd(add as CFDictionary, nil)
        }
    }
}

/// How far a location may be off, as shown beside it.
enum Accuracy {
    static func display(_ meters: Int32) -> String {
        meters < 1000 ? "±\(meters) m" : String(format: "±%.1f km", Double(meters) / 1000)
    }
}

enum Dates {
    private static let internet: ISO8601DateFormatter = {
        let formatter = ISO8601DateFormatter()
        formatter.formatOptions = [.withInternetDateTime]
        return formatter
    }()

    private static let fractional: ISO8601DateFormatter = {
        let formatter = ISO8601DateFormatter()
        formatter.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return formatter
    }()

    private static let day: DateFormatter = {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.dateFormat = "yyyy-MM-dd"
        return formatter
    }()

    /// ISO 8601 with the offset of `zone`, the device's own by default.
    /// The formatter would otherwise write UTC, which moves evening
    /// observations onto the next day.
    static func iso(_ date: Date, in zone: TimeZone = .current) -> String {
        let formatter = ISO8601DateFormatter()
        formatter.formatOptions = [.withInternetDateTime]
        formatter.timeZone = zone
        return formatter.string(from: date)
    }

    /// The time zone for an offset such as `-08:00`.
    static func zone(offset: String) -> TimeZone? {
        let parts = offset.dropFirst().split(separator: ":").compactMap { Int($0) }
        guard parts.count == 2, let sign = offset.first, "+-".contains(sign) else { return nil }
        let seconds = parts[0] * 3600 + parts[1] * 60
        return TimeZone(secondsFromGMT: sign == "-" ? -seconds : seconds)
    }

    static func day(_ date: Date) -> String { day.string(from: date) }

    /// Parse an event date, which is either a full timestamp or a bare day.
    static func parse(_ string: String?) -> Date? {
        guard let string else { return nil }
        return internet.date(from: string) ?? fractional.date(from: string)
            ?? day.date(from: String(string.prefix(10)))
    }

    static func display(_ string: String?) -> String? {
        guard let string, let date = parse(string) else { return nil }
        let hasTime = string.count > 10
        return date.formatted(date: .abbreviated, time: hasTime ? .shortened : .omitted)
    }

    /// A short date for grid cards: month and day, with the time when there
    /// is one, this year ("Nov 12, 10:14 AM"); month, day and year, without
    /// the time, for other years ("Sep 14, 2025").
    static func short(_ string: String?) -> String? {
        guard let string, let date = parse(string) else { return nil }
        let monthDay = Date.FormatStyle.dateTime.month(.abbreviated).day()
        if !Calendar.current.isDate(date, equalTo: .now, toGranularity: .year) {
            return date.formatted(monthDay.year())
        }
        return date.formatted(string.count > 10 ? monthDay.hour().minute() : monthDay)
    }
}
