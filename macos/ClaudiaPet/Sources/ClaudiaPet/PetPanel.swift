import AppKit
import SwiftUI

/// Borderless, transparent, always-on-top panel that never activates the
/// app (so the frontmost app keeps focus) and follows you across Spaces and
/// full-screen apps.
final class PetPanel: NSPanel {
    var store: PetStore!
    private let defaultsKey = "ClaudiaPet.anchor"

    /// Screen point of the crab's bottom outer corner (bottom-right, or
    /// bottom-left when `store.anchorLeading`).
    private var anchor: NSPoint = .zero

    init() {
        super.init(contentRect: NSRect(x: 0, y: 0, width: 120, height: 100),
                   styleMask: [.borderless, .nonactivatingPanel],
                   backing: .buffered, defer: false)
        isFloatingPanel = true
        level = .statusBar
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        backgroundColor = .clear
        isOpaque = false
        hasShadow = false
        hidesOnDeactivate = false
        becomesKeyOnlyIfNeeded = true
        isReleasedWhenClosed = false
        animationBehavior = .none
    }

    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { false }

    func install<V: View>(root: V) {
        let host = FittingHostingView(rootView: root)
        host.sizingOptions = [.intrinsicContentSize]
        host.onFit = { [weak self] size in self?.contentSizeChanged(size) }
        contentView = host
        restoreAnchor()
        contentSizeChanged(host.fittingSize)
    }

    private func restoreAnchor() {
        let d = UserDefaults.standard
        if let arr = d.array(forKey: defaultsKey) as? [Double], arr.count == 2 {
            anchor = NSPoint(x: arr[0], y: arr[1])
        } else if let vf = NSScreen.main?.visibleFrame {
            anchor = NSPoint(x: vf.maxX - 24, y: vf.minY + 24)
        }
        store.anchorLeading = isLeftHalf(anchor)
        applyFrame(size: frame.size)
    }

    private func isLeftHalf(_ p: NSPoint) -> Bool {
        let screen = NSScreen.screens.first { $0.frame.contains(p) } ?? NSScreen.main
        guard let f = screen?.frame else { return false }
        return p.x < f.midX
    }

    /// Called whenever the SwiftUI content's size changes.
    func contentSizeChanged(_ size: CGSize) {
        guard size.width > 0, size.height > 0 else { return }
        applyFrame(size: size)
    }

    private func applyFrame(size: CGSize) {
        let screen = NSScreen.screens.first { $0.frame.contains(anchor) } ?? NSScreen.main
        setFrame(Self.frame(anchor: anchor, size: size, leading: store.anchorLeading, visible: screen?.visibleFrame),
                 display: true)
    }

    /// Panel frame for content of `size` whose crab corner (bottom-leading
    /// or bottom-trailing) sits at `anchor`, kept inside `visible` (cards
    /// are big). Pure, for tests.
    static func frame(anchor: NSPoint, size: CGSize, leading: Bool, visible: NSRect?) -> NSRect {
        var x = leading ? anchor.x : anchor.x - size.width
        var y = anchor.y
        if let vf = visible {
            x = min(max(x, vf.minX), vf.maxX - size.width)
            y = min(max(y, vf.minY), vf.maxY - size.height)
        }
        return NSRect(x: x, y: y, width: size.width, height: size.height)
    }

    func didFinishDrag() {
        let leading = isLeftHalf(NSPoint(x: frame.midX, y: frame.minY))
        anchor = NSPoint(x: leading ? frame.minX : frame.maxX, y: frame.minY)
        UserDefaults.standard.set([anchor.x, anchor.y], forKey: defaultsKey)
        if store.anchorLeading != leading {
            store.anchorLeading = leading
        }
        applyFrame(size: frame.size)
    }

    func resetPosition() {
        UserDefaults.standard.removeObject(forKey: defaultsKey)
        restoreAnchor()
    }

    /// Give focus back to whatever app the user was in.
    func giveBackFocus() {
        guard isKeyWindow else { return }
        orderOut(nil)
        orderFrontRegardless()
    }
}

/// Reports its fitting size whenever SwiftUI content changes size, so the
/// panel can hug the content (empty space must not block clicks).
final class FittingHostingView<Content: View>: NSHostingView<Content> {
    var onFit: ((CGSize) -> Void)?
    private var scheduled = false

    override func invalidateIntrinsicContentSize() {
        super.invalidateIntrinsicContentSize()
        guard !scheduled else { return }
        scheduled = true
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            self.scheduled = false
            let size = self.fittingSize
            if size != self.frame.size { self.onFit?(size) }
        }
    }
}
