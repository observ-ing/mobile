import CoreLocation
import Foundation
import ImageIO
import SharedTypes
import UIKit
import UniformTypeIdentifiers

/// Photos waiting to be uploaded, kept as JPEG files in Application Support
/// so they survive until the occurrence reaches the server.
final class PhotoStore: Sendable {
    private let directory: URL
    /// Longest edge of a stored photo, in pixels.
    private let maxPixelSize = 3000

    init() {
        directory = URL.applicationSupportDirectory.appending(path: "photos")
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    }

    func url(_ path: String) -> URL { directory.appending(path: path) }

    /// Save image data as a JPEG and report the location and capture time
    /// found in its metadata.
    func save(_ data: Data) -> NewPhoto? {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil) else { return nil }
        let properties =
            CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any] ?? [:]
        guard let image = Self.shrunk(source, maxPixelSize: maxPixelSize) else { return nil }
        let path = UUID().uuidString + ".jpg"
        guard let destination = CGImageDestinationCreateWithURL(
            url(path) as CFURL, UTType.jpeg.identifier as CFString, 1, nil
        ) else { return nil }
        let quality = [kCGImageDestinationLossyCompressionQuality: 0.85] as CFDictionary
        CGImageDestinationAddImage(destination, image, quality)
        guard CGImageDestinationFinalize(destination) else { return nil }
        let coordinate = Self.coordinate(properties)
        return NewPhoto(
            path: path,
            latitude: coordinate?.latitude,
            longitude: coordinate?.longitude,
            accuracyMeters: coordinate == nil ? nil : Self.accuracy(properties),
            takenAt: Self.takenAt(properties)
        )
    }

    /// The GPS's estimate of its horizontal error, when the camera kept it.
    private static func accuracy(_ properties: [CFString: Any]) -> Int32? {
        guard let gps = properties[kCGImagePropertyGPSDictionary] as? [CFString: Any],
              let error = gps[kCGImagePropertyGPSHPositioningError] as? Double, error >= 0
        else { return nil }
        return Int32(error.rounded())
    }

    private static func coordinate(_ properties: [CFString: Any]) -> CLLocationCoordinate2D? {
        guard let gps = properties[kCGImagePropertyGPSDictionary] as? [CFString: Any],
              var latitude = gps[kCGImagePropertyGPSLatitude] as? Double,
              var longitude = gps[kCGImagePropertyGPSLongitude] as? Double
        else { return nil }
        if gps[kCGImagePropertyGPSLatitudeRef] as? String == "S" { latitude = -latitude }
        if gps[kCGImagePropertyGPSLongitudeRef] as? String == "W" { longitude = -longitude }
        return CLLocationCoordinate2D(latitude: latitude, longitude: longitude)
    }

    private static func takenAt(_ properties: [CFString: Any]) -> String? {
        guard let exif = properties[kCGImagePropertyExifDictionary] as? [CFString: Any],
              let original = exif[kCGImagePropertyExifDateTimeOriginal] as? String
        else { return nil }
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        // EXIF times are local to where the photo was taken. Use the recorded
        // offset when there is one, else assume the device's time zone.
        if let offset = exif[kCGImagePropertyExifOffsetTimeOriginal] as? String,
           let zone = Dates.zone(offset: offset) {
            formatter.dateFormat = "yyyy:MM:dd HH:mm:ssxxx"
            return formatter.date(from: original + offset).map { Dates.iso($0, in: zone) }
        }
        formatter.dateFormat = "yyyy:MM:dd HH:mm:ss"
        return formatter.date(from: original).map { Dates.iso($0) }
    }

    func perform(_ operation: FileOperation) async -> FileResult {
        switch operation {
        case let .delete(photoPaths):
            for path in photoPaths {
                try? FileManager.default.removeItem(at: url(path))
            }
            return .deleted
        case let .submit(method, url, token, json, photoPaths):
            return await submit(
                method: method, url: url, token: token, json: json, photoPaths: photoPaths
            )
        case let .submitPhoto(url, token, json, photoUrl, maxPixels):
            return await submitPhoto(
                url: url, token: token, json: json, photoURL: photoUrl, maxPixels: Int(maxPixels)
            )
        }
    }

    private func submit(
        method: String, url: String, token: String, json: String, photoPaths: [String]
    ) async -> FileResult {
        guard let endpoint = URL(string: url),
              var body = try? JSONSerialization.jsonObject(with: Data(json.utf8))
              as? [String: Any]
        else { return .unsendable(message: "Invalid request") }
        if !photoPaths.isEmpty {
            var images: [[String: String]] = []
            for path in photoPaths {
                guard let data = try? Data(contentsOf: self.url(path)) else {
                    return .unsendable(message: "A photo is missing from this device.")
                }
                images.append(["data": data.base64EncodedString(), "mimeType": "image/jpeg"])
            }
            body["images"] = images
        }
        return await send(body, method: method, to: endpoint, token: token, timeout: 180)
    }

    private func submitPhoto(
        url: String, token: String, json: String, photoURL: String, maxPixels: Int
    ) async -> FileResult {
        guard let endpoint = URL(string: url), let photoURL = URL(string: photoURL),
              var body = try? JSONSerialization.jsonObject(with: Data(json.utf8))
              as? [String: Any]
        else { return .unsendable(message: "Invalid request") }
        let photo: Data
        do {
            // Reads a photo on the device too.
            photo = try await URLSession.shared.data(from: photoURL).0
        } catch {
            return photoURL.isFileURL
                ? .unsendable(message: "The photo is missing from this device.")
                : .failed(message: error.localizedDescription)
        }
        guard let image = Self.jpeg(photo, maxPixelSize: maxPixels) else {
            return .unsendable(message: "The photo couldn't be read.")
        }
        body["image"] = image.base64EncodedString()
        return await send(body, method: "POST", to: endpoint, token: token, timeout: 60)
    }

    private static func jpeg(_ data: Data, maxPixelSize: Int) -> Data? {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil),
              let image = shrunk(source, maxPixelSize: maxPixelSize)
        else { return nil }
        return UIImage(cgImage: image).jpegData(compressionQuality: 0.85)
    }

    /// The image, upright, no more than `maxPixelSize` on a side.
    private static func shrunk(_ source: CGImageSource, maxPixelSize: Int) -> CGImage? {
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: maxPixelSize,
        ]
        return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
    }

    private func send(
        _ body: [String: Any], method: String, to endpoint: URL, token: String,
        timeout: TimeInterval
    ) async -> FileResult {
        var request = URLRequest(url: endpoint)
        request.httpMethod = method
        request.timeoutInterval = timeout
        request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try? JSONSerialization.data(withJSONObject: body)
        do {
            let (data, response) = try await URLSession.shared.data(for: request)
            let status = (response as? HTTPURLResponse)?.statusCode ?? 0
            return .response(
                status: UInt16(status), body: String(decoding: data, as: UTF8.self)
            )
        } catch {
            return .failed(message: error.localizedDescription)
        }
    }
}

/// One-shot access to the device's position.
@MainActor
final class LocationProvider: NSObject, CLLocationManagerDelegate {
    private let manager = CLLocationManager()
    private var waiting: [CheckedContinuation<LocationResult, Never>] = []

    override init() {
        super.init()
        manager.delegate = self
        manager.desiredAccuracy = kCLLocationAccuracyBest
    }

    func current() async -> LocationResult {
        switch manager.authorizationStatus {
        case .denied, .restricted:
            return .unavailable
        default:
            break
        }
        return await withCheckedContinuation { continuation in
            waiting.append(continuation)
            if manager.authorizationStatus == .notDetermined {
                manager.requestWhenInUseAuthorization()
            } else if waiting.count == 1 {
                manager.requestLocation()
            }
        }
    }

    private func finish(_ result: LocationResult) {
        let continuations = waiting
        waiting = []
        continuations.forEach { $0.resume(returning: result) }
    }

    nonisolated func locationManagerDidChangeAuthorization(_ manager: CLLocationManager) {
        Task { @MainActor in
            guard !waiting.isEmpty else { return }
            switch manager.authorizationStatus {
            case .authorizedWhenInUse, .authorizedAlways:
                manager.requestLocation()
            case .denied, .restricted:
                finish(.unavailable)
            default:
                break
            }
        }
    }

    nonisolated func locationManager(
        _ manager: CLLocationManager, didUpdateLocations locations: [CLLocation]
    ) {
        guard let location = locations.last else { return }
        let fix = Fix(
            latitude: location.coordinate.latitude,
            longitude: location.coordinate.longitude,
            accuracyMeters: location.horizontalAccuracy >= 0
                ? Int32(location.horizontalAccuracy.rounded()) : nil
        )
        Task { @MainActor in finish(.fix(fix)) }
    }

    nonisolated func locationManager(_ manager: CLLocationManager, didFailWithError error: Error) {
        Task { @MainActor in finish(.unavailable) }
    }
}
