import MapLibre
import SharedTypes
import SwiftUI

enum MapStyle {
    /// The same basemaps the observ.ing website uses.
    static func url(dark: Bool) -> URL {
        let name = dark ? "dark-matter" : "voyager"
        return URL(string: "https://basemaps.cartocdn.com/gl/\(name)-gl-style/style.json")!
    }

    /// Let the map keep more of the tiles it has shown, so places already
    /// looked at still draw offline.
    static func enlargeTileCache() {
        MLNOfflineStorage.shared.setMaximumAmbientCacheSize(256 << 20) { _ in }
    }
}

final class OccurrenceAnnotation: MLNPointAnnotation {
    var occurrence: OccurrenceView?
}

/// A map of occurrences. Reports the area on screen, and the occurrence
/// whose callout was tapped.
struct OccurrenceMap: UIViewRepresentable {
    let occurrences: [OccurrenceView]
    @Binding var visibleArea: Bbox?
    @Binding var selected: OccurrenceView?
    @Environment(\.colorScheme) private var colorScheme

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeUIView(context: Context) -> MLNMapView {
        MapStyle.enlargeTileCache()
        let map = MLNMapView(frame: .zero, styleURL: MapStyle.url(dark: colorScheme == .dark))
        map.delegate = context.coordinator
        map.showsUserLocation = true
        map.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        return map
    }

    func updateUIView(_ map: MLNMapView, context: Context) {
        context.coordinator.parent = self
        let style = MapStyle.url(dark: colorScheme == .dark)
        if map.styleURL != style { map.styleURL = style }
        guard context.coordinator.shown != occurrences else { return }
        context.coordinator.shown = occurrences
        map.removeAnnotations(map.annotations?.filter { $0 is OccurrenceAnnotation } ?? [])
        let annotations = occurrences.compactMap { occurrence -> OccurrenceAnnotation? in
            guard let latitude = occurrence.latitude, let longitude = occurrence.longitude
            else { return nil }
            let annotation = OccurrenceAnnotation()
            annotation.coordinate = CLLocationCoordinate2D(
                latitude: latitude, longitude: longitude
            )
            annotation.title = occurrence.title
            annotation.subtitle = occurrence.observer
            annotation.occurrence = occurrence
            return annotation
        }
        map.addAnnotations(annotations)
        // Frame the results the first time there are some.
        if !context.coordinator.framed, !annotations.isEmpty {
            context.coordinator.framed = true
            map.showAnnotations(annotations, animated: false)
        }
    }

    final class Coordinator: NSObject, MLNMapViewDelegate {
        var parent: OccurrenceMap
        var shown: [OccurrenceView] = []
        var framed = false

        init(_ parent: OccurrenceMap) { self.parent = parent }

        func mapView(_ mapView: MLNMapView, regionDidChangeAnimated animated: Bool) {
            let bounds = mapView.visibleCoordinateBounds
            parent.visibleArea = Bbox(
                minLat: bounds.sw.latitude,
                minLng: bounds.sw.longitude,
                maxLat: bounds.ne.latitude,
                maxLng: bounds.ne.longitude
            )
        }

        func mapView(_ mapView: MLNMapView, annotationCanShowCallout annotation: MLNAnnotation)
            -> Bool { annotation is OccurrenceAnnotation }

        func mapView(_ mapView: MLNMapView, rightCalloutAccessoryViewFor annotation: MLNAnnotation)
            -> UIView? { UIButton(type: .detailDisclosure) }

        func mapView(
            _ mapView: MLNMapView, annotation: MLNAnnotation,
            calloutAccessoryControlTapped control: UIControl
        ) {
            parent.selected = (annotation as? OccurrenceAnnotation)?.occurrence
        }

        func mapView(_ mapView: MLNMapView, tapOnCalloutFor annotation: MLNAnnotation) {
            parent.selected = (annotation as? OccurrenceAnnotation)?.occurrence
        }
    }
}

/// How far from a location it may have been, drawn as a circle.
final class AccuracyCircle: MLNPolygon {
    /// Mean radius of the Earth, in meters.
    private static let earthRadius = 6_371_000.0

    /// A circle of `meters` about `center`, close enough for the distances
    /// a location's accuracy spans.
    static func around(_ center: CLLocationCoordinate2D, meters: Int32) -> AccuracyCircle {
        let latitude = Double(meters) / earthRadius * 180 / .pi
        let longitude = latitude / cos(center.latitude * .pi / 180)
        var points = (0...64).map { step in
            let angle = 2 * Double.pi * Double(step) / 64
            return CLLocationCoordinate2D(
                latitude: center.latitude + latitude * sin(angle),
                longitude: center.longitude + longitude * cos(angle)
            )
        }
        return AccuracyCircle(coordinates: &points, count: UInt(points.count))
    }
}

/// How accuracy circles look, for a map's delegate to return.
enum AccuracyStyle {
    static let color = UIColor.tintColor
    /// The fill's; the outline is opaque.
    static let alpha: CGFloat = 0.2
}

extension MLNMapView {
    /// Center on `center` at `zoomLevel`, or further out if needed to show
    /// all of `circle`.
    func frame(
        _ center: CLLocationCoordinate2D, showing circle: AccuracyCircle?, zoomLevel: Double
    ) {
        setCenter(center, zoomLevel: zoomLevel, animated: false)
        guard let circle, bounds.width > 0 else { return }
        let fitted = cameraThatFitsShape(circle, direction: 0, edgePadding: UIEdgeInsets(
            top: 24, left: 24, bottom: 24, right: 24
        ))
        if fitted.altitude > camera.altitude {
            setCamera(fitted, animated: false)
        }
    }
}

/// A small, fixed map with one pin, and how accurate its location is.
struct PointMap: UIViewRepresentable {
    let latitude: Double
    let longitude: Double
    let accuracyMeters: Int32?
    @Environment(\.colorScheme) private var colorScheme

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeUIView(context: Context) -> MLNMapView {
        let map = MLNMapView(frame: .zero, styleURL: MapStyle.url(dark: colorScheme == .dark))
        map.delegate = context.coordinator
        map.isUserInteractionEnabled = false
        let pin = MLNPointAnnotation()
        pin.coordinate = CLLocationCoordinate2D(latitude: latitude, longitude: longitude)
        context.coordinator.circle = accuracyMeters.map {
            AccuracyCircle.around(pin.coordinate, meters: $0)
        }
        if let circle = context.coordinator.circle { map.addAnnotation(circle) }
        map.addAnnotation(pin)
        map.setCenter(pin.coordinate, zoomLevel: 12, animated: false)
        return map
    }

    func updateUIView(_ map: MLNMapView, context: Context) {}

    final class Coordinator: NSObject, MLNMapViewDelegate {
        var circle: AccuracyCircle?
        private var framed = false

        // Framing the circle needs the map's size, which it has only once
        // laid out.
        func mapViewDidFinishLoadingMap(_ mapView: MLNMapView) {
            guard !framed else { return }
            framed = true
            mapView.frame(mapView.centerCoordinate, showing: circle, zoomLevel: 12)
        }

        func mapView(_ mapView: MLNMapView, fillColorForPolygonAnnotation annotation: MLNPolygon)
            -> UIColor { AccuracyStyle.color }

        func mapView(_ mapView: MLNMapView, strokeColorForShapeAnnotation annotation: MLNShape)
            -> UIColor { AccuracyStyle.color }

        func mapView(_ mapView: MLNMapView, alphaForShapeAnnotation annotation: MLNShape)
            -> CGFloat { annotation is MLNPolygon ? AccuracyStyle.alpha : 1 }
    }
}

/// Pick a location by moving the map under a fixed pin.
struct LocationPicker: View {
    @Environment(\.dismiss) private var dismiss
    let initial: CLLocationCoordinate2D?
    /// How accurate `initial` is, which no longer applies once the user
    /// moves the map.
    let accuracyMeters: Int32?
    let onPick: (CLLocationCoordinate2D) -> Void
    @State private var center: CLLocationCoordinate2D?
    @State private var moved = false

    var body: some View {
        CenterMap(initial: initial, accuracyMeters: accuracyMeters, center: $center, moved: $moved)
            .ignoresSafeArea(edges: .bottom)
            .overlay {
                Image(systemName: "mappin")
                    .font(.largeTitle)
                    .foregroundStyle(.red)
                    .offset(y: -18)
                    .allowsHitTesting(false)
            }
            .navigationTitle("Location")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") {
                        // Unmoved, the location and its accuracy stand.
                        if let center, moved { onPick(center) }
                        dismiss()
                    }
                    .disabled(center == nil)
                }
            }
    }
}

private struct CenterMap: UIViewRepresentable {
    let initial: CLLocationCoordinate2D?
    let accuracyMeters: Int32?
    @Binding var center: CLLocationCoordinate2D?
    @Binding var moved: Bool
    @Environment(\.colorScheme) private var colorScheme

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeUIView(context: Context) -> MLNMapView {
        let map = MLNMapView(frame: .zero, styleURL: MapStyle.url(dark: colorScheme == .dark))
        map.delegate = context.coordinator
        map.showsUserLocation = true
        if let initial {
            map.setCenter(initial, zoomLevel: 14, animated: false)
            if let accuracyMeters {
                let circle = AccuracyCircle.around(initial, meters: accuracyMeters)
                context.coordinator.circle = circle
                map.addAnnotation(circle)
            }
        } else {
            map.userTrackingMode = .follow
        }
        return map
    }

    func updateUIView(_ map: MLNMapView, context: Context) {}

    final class Coordinator: NSObject, MLNMapViewDelegate {
        let parent: CenterMap

        init(_ parent: CenterMap) { self.parent = parent }

        private static let gestures: MLNCameraChangeReason = [
            .gesturePan, .gesturePinch, .gestureRotate, .gestureZoomIn, .gestureZoomOut,
            .gestureOneFingerZoom, .gestureTilt,
        ]
        private var moved = false
        /// The starting location's accuracy, shown until the user moves the
        /// map.
        var circle: AccuracyCircle?
        private var framed = false

        // Framing the circle needs the map's size, which it has only once
        // laid out.
        func mapViewDidFinishLoadingMap(_ mapView: MLNMapView) {
            guard !framed, let initial = parent.initial else { return }
            framed = true
            mapView.frame(initial, showing: circle, zoomLevel: 14)
        }

        func mapView(_ mapView: MLNMapView, fillColorForPolygonAnnotation annotation: MLNPolygon)
            -> UIColor { AccuracyStyle.color }

        func mapView(_ mapView: MLNMapView, strokeColorForShapeAnnotation annotation: MLNShape)
            -> UIColor { AccuracyStyle.color }

        func mapView(_ mapView: MLNMapView, alphaForShapeAnnotation annotation: MLNShape)
            -> CGFloat { annotation is MLNPolygon ? AccuracyStyle.alpha : 1 }

        func mapView(
            _ mapView: MLNMapView, regionDidChangeWith reason: MLNCameraChangeReason,
            animated: Bool
        ) {
            if !reason.isDisjoint(with: Self.gestures), !moved {
                moved = true
                parent.moved = true
                if let circle { mapView.removeAnnotation(circle) }
                circle = nil
            }
            // With no starting point and no device location, the map shows
            // the whole world, and its center is no answer until the user
            // has moved it.
            guard moved || parent.initial != nil || mapView.userLocation?.location != nil
            else { return }
            parent.center = mapView.centerCoordinate
        }
    }
}
