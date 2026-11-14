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

/// A small, fixed map with one pin.
struct PointMap: UIViewRepresentable {
    let latitude: Double
    let longitude: Double
    @Environment(\.colorScheme) private var colorScheme

    func makeUIView(context: Context) -> MLNMapView {
        let map = MLNMapView(frame: .zero, styleURL: MapStyle.url(dark: colorScheme == .dark))
        map.isUserInteractionEnabled = false
        let pin = MLNPointAnnotation()
        pin.coordinate = CLLocationCoordinate2D(latitude: latitude, longitude: longitude)
        map.addAnnotation(pin)
        map.setCenter(pin.coordinate, zoomLevel: 12, animated: false)
        return map
    }

    func updateUIView(_ map: MLNMapView, context: Context) {}
}

/// Pick a location by moving the map under a fixed pin.
struct LocationPicker: View {
    @Environment(\.dismiss) private var dismiss
    let initial: CLLocationCoordinate2D?
    let onPick: (CLLocationCoordinate2D) -> Void
    @State private var center: CLLocationCoordinate2D?

    var body: some View {
        CenterMap(initial: initial, center: $center)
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
                        if let center { onPick(center) }
                        dismiss()
                    }
                    .disabled(center == nil)
                }
            }
    }
}

private struct CenterMap: UIViewRepresentable {
    let initial: CLLocationCoordinate2D?
    @Binding var center: CLLocationCoordinate2D?
    @Environment(\.colorScheme) private var colorScheme

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeUIView(context: Context) -> MLNMapView {
        let map = MLNMapView(frame: .zero, styleURL: MapStyle.url(dark: colorScheme == .dark))
        map.delegate = context.coordinator
        map.showsUserLocation = true
        if let initial {
            map.setCenter(initial, zoomLevel: 14, animated: false)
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

        func mapView(
            _ mapView: MLNMapView, regionDidChangeWith reason: MLNCameraChangeReason,
            animated: Bool
        ) {
            if !reason.isDisjoint(with: Self.gestures) { moved = true }
            // With no starting point and no device location, the map shows
            // the whole world, and its center is no answer until the user
            // has moved it.
            guard moved || parent.initial != nil || mapView.userLocation?.location != nil
            else { return }
            parent.center = mapView.centerCoordinate
        }
    }
}
