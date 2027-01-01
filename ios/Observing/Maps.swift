import MapLibre
import SharedTypes
import SwiftUI

enum MapStyle {
    /// The same basemaps the observ.ing website uses.
    static func url(dark: Bool) -> URL {
        let name = dark ? "dark-matter" : "voyager"
        return URL(string: "https://basemaps.cartocdn.com/gl/\(name)-gl-style/style.json")!
    }

    /// Esri's World Imagery, shipped with the app from the top-level maps
    /// folder.
    static let satellite = Bundle.main.url(forResource: "satellite", withExtension: "json")!

    /// Let the map keep more of the tiles it has shown, so places already
    /// looked at still draw offline.
    static func enlargeTileCache() {
        MLNOfflineStorage.shared.setMaximumAmbientCacheSize(256 << 20) { _ in }
    }
}

/// A position the device was found at. Each is distinct, even at the same
/// place, so finding it again moves a map back there.
struct Located: Equatable {
    let fix: Fix
    let id = UUID()

    var coordinate: CLLocationCoordinate2D {
        CLLocationCoordinate2D(latitude: fix.latitude, longitude: fix.longitude)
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
    /// The device's position, which the map moves to when it changes.
    let located: Located?
    @Environment(\.colorScheme) private var colorScheme

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeUIView(context: Context) -> MLNMapView {
        MapStyle.enlargeTileCache()
        let map = MLNMapView(frame: .zero, styleURL: MapStyle.url(dark: colorScheme == .dark))
        map.delegate = context.coordinator
        map.showsAttributionButton = false
        map.showsUserLocation = true
        map.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        return map
    }

    func updateUIView(_ map: MLNMapView, context: Context) {
        context.coordinator.parent = self
        let style = MapStyle.url(dark: colorScheme == .dark)
        if map.styleURL != style { map.styleURL = style }
        if located != context.coordinator.shownFix {
            context.coordinator.shownFix = located
            if let located {
                map.setCenter(
                    located.coordinate, zoomLevel: max(map.zoomLevel, 13), animated: true
                )
            }
        }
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
        var shownFix: Located?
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

extension MLNStyle {
    /// Outline `circle` in white dots, which stand out from imagery where the
    /// circle alone doesn't. It belongs to the style, so each one loaded needs
    /// its own.
    func addOutline(of circle: AccuracyCircle) {
        let source = MLNShapeSource(identifier: "accuracy-outline", shape: circle)
        addSource(source)
        let outline = MLNLineStyleLayer(identifier: "accuracy-outline", source: source)
        outline.lineColor = NSExpression(forConstantValue: UIColor.white)
        outline.lineWidth = NSExpression(forConstantValue: 3)
        // Dashes of no length with round ends are dots.
        outline.lineCap = NSExpression(forConstantValue: "round")
        outline.lineDashPattern = NSExpression(forConstantValue: [0, 2])
        // The layer MapLibre draws pins in.
        if let pins = layer(withIdentifier: "org.maplibre.annotations.points") {
            insertLayer(outline, below: pins)
        } else {
            addLayer(outline)
        }
    }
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

/// A button for a map that finds the device's position, asking for
/// permission first if need be, and hands it to `onLocated`.
struct LocateButton: View {
    @Environment(Core.self) private var core
    let onLocated: (Fix) -> Void
    @State private var locating = false

    var body: some View {
        Button {
            guard !locating else { return }
            locating = true
            Task {
                if let fix = await core.locate() { onLocated(fix) }
                locating = false
            }
        } label: {
            Group {
                if locating {
                    ProgressView()
                } else {
                    Image(systemName: "location")
                }
            }
            .frame(width: 24, height: 24)
        }
        .accessibilityLabel("Go to current location")
        .floatingAction()
    }
}

/// A map with one pin, and how accurate its location is: by default a small
/// one that stays as it is, else one that can be moved.
struct PointMap: UIViewRepresentable {
    let latitude: Double
    let longitude: Double
    let accuracyMeters: Int32?
    var interactive = false
    /// How far in to show the pin, or less if need be to show all of its
    /// accuracy.
    var zoomLevel: Double = 12
    var satellite = false
    @Environment(\.colorScheme) private var colorScheme

    private var styleURL: URL {
        satellite ? MapStyle.satellite : MapStyle.url(dark: colorScheme == .dark)
    }

    func makeCoordinator() -> Coordinator {
        Coordinator(
            pin: CLLocationCoordinate2D(latitude: latitude, longitude: longitude),
            zoomLevel: zoomLevel
        )
    }

    func makeUIView(context: Context) -> MLNMapView {
        let map = MLNMapView(frame: .zero, styleURL: styleURL)
        map.delegate = context.coordinator
        map.isUserInteractionEnabled = interactive
        map.showsAttributionButton = false
        let pin = MLNPointAnnotation()
        pin.coordinate = context.coordinator.pin
        context.coordinator.circle = accuracyMeters.map {
            AccuracyCircle.around(pin.coordinate, meters: $0)
        }
        if let circle = context.coordinator.circle { map.addAnnotation(circle) }
        map.addAnnotation(pin)
        map.setCenter(pin.coordinate, zoomLevel: zoomLevel, animated: false)
        return map
    }

    // A new style keeps the pin and circle, which are annotations.
    func updateUIView(_ map: MLNMapView, context: Context) {
        if map.styleURL != styleURL { map.styleURL = styleURL }
    }

    final class Coordinator: NSObject, MLNMapViewDelegate {
        let pin: CLLocationCoordinate2D
        let zoomLevel: Double
        var circle: AccuracyCircle?
        private var framed = false

        init(pin: CLLocationCoordinate2D, zoomLevel: Double) {
            self.pin = pin
            self.zoomLevel = zoomLevel
        }

        // Framing the circle needs the map's size, which it has only once
        // laid out.
        func mapViewDidFinishLoadingMap(_ mapView: MLNMapView) {
            guard !framed else { return }
            framed = true
            mapView.frame(pin, showing: circle, zoomLevel: zoomLevel)
        }

        func mapView(_ mapView: MLNMapView, didFinishLoading style: MLNStyle) {
            guard mapView.styleURL == MapStyle.satellite, let circle else { return }
            style.addOutline(of: circle)
        }

        // A map the user has moved before it finished loading stays where
        // they moved it.
        func mapView(
            _ mapView: MLNMapView,
            regionWillChangeWith reason: MLNCameraChangeReason,
            animated: Bool
        ) {
            if !reason.subtracting(.programmatic).isEmpty { framed = true }
        }

        func mapView(_ mapView: MLNMapView, fillColorForPolygonAnnotation annotation: MLNPolygon)
            -> UIColor { AccuracyStyle.color }

        func mapView(_ mapView: MLNMapView, strokeColorForShapeAnnotation annotation: MLNShape)
            -> UIColor { AccuracyStyle.color }

        func mapView(_ mapView: MLNMapView, alphaForShapeAnnotation annotation: MLNShape)
            -> CGFloat { annotation is MLNPolygon ? AccuracyStyle.alpha : 1 }
    }
}

/// Who a map's tiles come from, for the lower right corner of every map, which
/// hides MapLibre's own button for it. CARTO wants its credit on the map
/// itself, not behind a button, and that one breaks credits up wherever a link
/// starts or ends.
struct MapCredit: View {
    var satellite = false

    /// As https://carto.com/attribution asks.
    private static let basemap: LocalizedStringKey = """
        © [OpenStreetMap](https://www.openstreetmap.org/copyright) contributors, \
        © [CARTO](https://carto.com/attribution/)
        """
    /// The source is the World Imagery service's copyrightText.
    private static let imagery: LocalizedStringKey = """
        Powered by [Esri](https://www.esri.com). Source: Esri, Vantor, Earthstar Geographics, \
        and the GIS User Community
        """

    var body: some View {
        Text(satellite ? Self.imagery : Self.basemap)
            .font(.caption2)
            .padding(.horizontal, 6)
            .padding(.vertical, 3)
            .background(.regularMaterial, in: .rect(cornerRadius: 6))
            // Clear of the map's logo in the other corner.
            .padding(.leading, 112)
            .padding([.trailing, .bottom], 8)
    }
}

/// Where an occurrence was, with how accurate that is, on a map that fills
/// the screen and shows the basemap or satellite imagery.
struct LocationMap: View {
    @Environment(\.dismiss) private var dismiss
    let latitude: Double
    let longitude: Double
    let accuracyMeters: Int32?
    @State private var satellite = false

    var body: some View {
        NavigationStack {
            PointMap(
                latitude: latitude, longitude: longitude, accuracyMeters: accuracyMeters,
                interactive: true, zoomLevel: 15, satellite: satellite
            )
            .ignoresSafeArea(edges: .bottom)
            .overlay(alignment: .bottom) {
                VStack(spacing: 8) {
                    Picker("Map Style", selection: $satellite) {
                        Text("Map").tag(false)
                        Text("Satellite").tag(true)
                    }
                    .pickerStyle(.segmented)
                    .fixedSize()
                    .background(.regularMaterial, in: .capsule)
                    ZStack(alignment: .bottomTrailing) {
                        // Room for the longer credit under either, so that
                        // switching doesn't move the picker.
                        MapCredit(satellite: true).hidden()
                        MapCredit(satellite: satellite)
                    }
                    .frame(maxWidth: .infinity, alignment: .trailing)
                }
            }
            .navigationTitle("Location")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Close", systemImage: "xmark") { dismiss() }
                }
            }
        }
    }
}

/// Pick a location by moving the map under a fixed pin.
struct LocationPicker: View {
    @Environment(\.dismiss) private var dismiss
    let initial: CLLocationCoordinate2D?
    /// How accurate `initial` is, which no longer applies once the user
    /// moves the map.
    let accuracyMeters: Int32?
    /// The location picked and how accurate it is, if known.
    let onPick: (CLLocationCoordinate2D, Int32?) -> Void
    @State private var center: CLLocationCoordinate2D?
    @State private var moved = false
    /// The device's position, found with the locate button, which stands
    /// with its accuracy until the user moves the map.
    @State private var located: Fix?

    var body: some View {
        CenterMap(
            initial: initial, accuracyMeters: accuracyMeters,
            center: $center, moved: $moved, located: $located
        )
            .ignoresSafeArea(edges: .bottom)
            .overlay {
                Image(systemName: "mappin")
                    .font(.largeTitle)
                    .foregroundStyle(.red)
                    .offset(y: -18)
                    .allowsHitTesting(false)
            }
            .overlay(alignment: .bottomTrailing) {
                VStack(alignment: .trailing, spacing: 8) {
                    LocateButton { located = $0 }.padding(.trailing)
                    MapCredit()
                }
            }
            .navigationTitle("Location")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") {
                        if let located {
                            onPick(
                                CLLocationCoordinate2D(
                                    latitude: located.latitude, longitude: located.longitude
                                ),
                                located.accuracyMeters
                            )
                        } else if let center, moved {
                            // Unmoved, the location and its accuracy stand.
                            onPick(center, nil)
                        }
                        dismiss()
                    }
                    .disabled(center == nil && located == nil)
                }
            }
    }
}

private struct CenterMap: UIViewRepresentable {
    let initial: CLLocationCoordinate2D?
    let accuracyMeters: Int32?
    @Binding var center: CLLocationCoordinate2D?
    @Binding var moved: Bool
    @Binding var located: Fix?
    @Environment(\.colorScheme) private var colorScheme

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeUIView(context: Context) -> MLNMapView {
        let map = MLNMapView(frame: .zero, styleURL: MapStyle.url(dark: colorScheme == .dark))
        map.delegate = context.coordinator
        map.showsAttributionButton = false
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

    func updateUIView(_ map: MLNMapView, context: Context) {
        let coordinator = context.coordinator
        coordinator.parent = self
        guard located != coordinator.shownFix else { return }
        coordinator.shownFix = located
        guard let located else { return }
        let position = CLLocationCoordinate2D(
            latitude: located.latitude, longitude: located.longitude
        )
        if let circle = coordinator.circle { map.removeAnnotation(circle) }
        coordinator.circle = located.accuracyMeters.map {
            AccuracyCircle.around(position, meters: $0)
        }
        if let circle = coordinator.circle { map.addAnnotation(circle) }
        map.frame(position, showing: coordinator.circle, zoomLevel: 16)
    }

    final class Coordinator: NSObject, MLNMapViewDelegate {
        var parent: CenterMap
        /// The located position the map was last moved to.
        var shownFix: Fix?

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
            if !reason.isDisjoint(with: Self.gestures), !moved || parent.located != nil {
                moved = true
                parent.moved = true
                parent.located = nil
                shownFix = nil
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
