import SwiftUI
import UIKit

/// How far a photo is dragged, or how fast it's flung, to close the viewer.
private let dismissDistance: CGFloat = 120
private let dismissVelocity: CGFloat = 1000

/// An occurrence's photos full screen, a swipe apart, each zoomed by pinching
/// or double-tapping and panned once zoomed. Dragging an unzoomed photo up or
/// down closes it. `page` is the one shown.
struct PhotoViewer: View {
    let urls: [String]
    @Binding var page: Int
    @Environment(\.dismiss) private var dismiss
    /// How far the photo has been dragged toward closing.
    @State private var drag: CGFloat = 0
    @State private var height: CGFloat = 0

    /// The screen behind shows through as the photo is dragged away.
    private var opacity: Double {
        height > 0 ? 1 - min(abs(drag) / (height / 2), 1) : 1
    }

    var body: some View {
        TabView(selection: $page) {
            ForEach(Array(urls.enumerated()), id: \.offset) { index, url in
                ZoomablePhoto(
                    url: URL(string: url),
                    isShown: index == page,
                    onDismissDrag: { drag = $0 },
                    onDismissRelease: release
                )
                .ignoresSafeArea()
                .accessibilityLabel("Photo \(index + 1) of \(urls.count)")
                .tag(index)
            }
        }
        .tabViewStyle(.page(indexDisplayMode: .never))
        .offset(y: drag)
        .ignoresSafeArea()
        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height = $0 }
        .background(.black.opacity(opacity))
        .presentationBackground(.clear)
        .overlay(alignment: .top) {
            HStack {
                Button("Close", systemImage: "xmark") { dismiss() }
                    .labelStyle(.iconOnly)
                    .buttonStyle(.bordered)
                    .buttonBorderShape(.circle)
                    .tint(.white)
                Spacer()
                if urls.count > 1 {
                    Text("\(page + 1) of \(urls.count)")
                        .font(.subheadline.monospacedDigit())
                }
            }
            .padding([.horizontal, .top])
            .padding(.bottom, 24)
            // A scrim, so the controls stand out from a zoomed-in photo.
            .background {
                LinearGradient(
                    colors: [.black.opacity(0.6), .clear], startPoint: .top, endPoint: .bottom
                )
                .ignoresSafeArea()
            }
            .opacity(opacity)
        }
        .environment(\.colorScheme, .dark)
        .statusBarHidden()
    }

    /// Close if the photo went far or fast enough, else put it back.
    private func release(velocity: CGFloat) {
        guard abs(drag) > dismissDistance || abs(velocity) > dismissVelocity else {
            withAnimation(.spring) { drag = 0 }
            return
        }
        let direction: CGFloat = (drag != 0 ? drag : velocity) < 0 ? -1 : 1
        withAnimation(.easeIn(duration: 0.2)) {
            drag = direction * height
        } completion: {
            // Already off screen, so without the cover's own animation.
            var transaction = Transaction()
            transaction.disablesAnimations = true
            withTransaction(transaction) { dismiss() }
        }
    }
}

/// One photo, loaded from `url`, zoomable once it has loaded.
private struct ZoomablePhoto: View {
    let url: URL?
    /// Whether it's the page in view; it zooms back out when swiped away.
    let isShown: Bool
    let onDismissDrag: (CGFloat) -> Void
    let onDismissRelease: (CGFloat) -> Void
    @State private var image: UIImage?
    @State private var failed = false

    var body: some View {
        Group {
            if let image {
                ZoomingImage(
                    image: image,
                    isShown: isShown,
                    onDismissDrag: onDismissDrag,
                    onDismissRelease: onDismissRelease
                )
            } else if failed {
                Image(systemName: "photo").font(.largeTitle).foregroundStyle(.secondary)
            } else {
                ProgressView()
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        // The shared session, so a photo the detail screen loaded comes from
        // its cache.
        .task(id: url) {
            guard let url else {
                failed = true
                return
            }
            do {
                let (data, _) = try await URLSession.shared.data(from: url)
                image = UIImage(data: data)
                failed = image == nil
            } catch {
                failed = true
            }
        }
    }
}

/// A UIScrollView for its zooming and panning, which SwiftUI's ScrollView
/// doesn't do on iOS 18.
private struct ZoomingImage: UIViewRepresentable {
    let image: UIImage
    let isShown: Bool
    let onDismissDrag: (CGFloat) -> Void
    let onDismissRelease: (CGFloat) -> Void

    func makeUIView(context: Context) -> ZoomingScrollView { ZoomingScrollView() }

    func updateUIView(_ view: ZoomingScrollView, context: Context) {
        if view.image !== image { view.image = image }
        view.onDismissDrag = onDismissDrag
        view.onDismissRelease = onDismissRelease
        if !isShown && view.zoomScale != view.minimumZoomScale {
            view.setZoomScale(view.minimumZoomScale, animated: false)
        }
    }
}

/// Unzoomed, a vertical drag goes to `onDismissDrag` as it moves, then to
/// `onDismissRelease` with its velocity, both in points.
final class ZoomingScrollView: UIScrollView, UIScrollViewDelegate {
    var onDismissDrag: ((CGFloat) -> Void)?
    var onDismissRelease: ((CGFloat) -> Void)?
    private let imageView = UIImageView()
    private let dismissPan = UIPanGestureRecognizer()
    /// The bounds the image was last fitted to.
    private var fittedTo: CGSize = .zero

    var image: UIImage? {
        get { imageView.image }
        set {
            imageView.image = newValue
            fittedTo = .zero
            setNeedsLayout()
        }
    }

    init() {
        super.init(frame: .zero)
        delegate = self
        showsHorizontalScrollIndicator = false
        showsVerticalScrollIndicator = false
        contentInsetAdjustmentBehavior = .never
        decelerationRate = .fast
        addSubview(imageView)
        let doubleTap = UITapGestureRecognizer(target: self, action: #selector(toggleZoom))
        doubleTap.numberOfTapsRequired = 2
        addGestureRecognizer(doubleTap)
        dismissPan.addTarget(self, action: #selector(dragToDismiss))
        addGestureRecognizer(dismissPan)
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override func layoutSubviews() {
        super.layoutSubviews()
        // Fit the image again when it changes or the view does, as on
        // rotation, starting from zoomed out.
        if bounds.size != fittedTo, let image, bounds.width > 0, bounds.height > 0 {
            fittedTo = bounds.size
            zoomScale = 1
            let fit = min(bounds.width / image.size.width, bounds.height / image.size.height)
            let size = CGSize(width: image.size.width * fit, height: image.size.height * fit)
            imageView.frame = CGRect(origin: .zero, size: size)
            contentSize = size
            // Far enough in to see every pixel, and at least 3x.
            let pixels = image.size.width * image.scale
            minimumZoomScale = 1
            maximumZoomScale = max(3, pixels / (size.width * traitCollection.displayScale))
        }
        center()
    }

    /// Keep the image centered while it's smaller than the view.
    private func center() {
        let x = max(0, (bounds.width - contentSize.width) / 2)
        let y = max(0, (bounds.height - contentSize.height) / 2)
        contentInset = UIEdgeInsets(top: y, left: x, bottom: y, right: x)
    }

    override func gestureRecognizerShouldBegin(_ recognizer: UIGestureRecognizer) -> Bool {
        guard recognizer === dismissPan else {
            return super.gestureRecognizerShouldBegin(recognizer)
        }
        let velocity = dismissPan.velocity(in: self)
        return zoomScale <= minimumZoomScale && abs(velocity.y) > abs(velocity.x)
    }

    @objc private func dragToDismiss(_ pan: UIPanGestureRecognizer) {
        // In the window's space, since this view moves with the drag.
        switch pan.state {
        case .changed:
            onDismissDrag?(pan.translation(in: window).y)
        case .ended, .cancelled, .failed:
            onDismissRelease?(pan.state == .ended ? pan.velocity(in: window).y : 0)
        default:
            break
        }
    }

    func viewForZooming(in scrollView: UIScrollView) -> UIView? { imageView }

    func scrollViewDidZoom(_ scrollView: UIScrollView) { center() }

    @objc private func toggleZoom(_ tap: UITapGestureRecognizer) {
        if zoomScale > minimumZoomScale {
            setZoomScale(minimumZoomScale, animated: true)
        } else {
            let point = tap.location(in: imageView)
            let scale = min(maximumZoomScale, 3)
            let size = CGSize(width: bounds.width / scale, height: bounds.height / scale)
            let origin = CGPoint(x: point.x - size.width / 2, y: point.y - size.height / 2)
            zoom(to: CGRect(origin: origin, size: size), animated: true)
        }
    }
}
