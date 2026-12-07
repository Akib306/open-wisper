import AppKit
import SwiftUI
import Testing
import WisperCore
@testable import OpenWisper

@Suite("Bottom indicator appearance") @MainActor
struct IndicatorAppearanceTests {
    @Test(arguments: [true, false])
    func renderedShellFollowsThemeChangesOnEveryDisplay(hasCamera: Bool) throws {
        _ = NSApplication.shared
        let session = UIPreview.makeSession()
        let model = AppModel(preview: true, previewSession: session)
        let layout = IndicatorLayout(screen: CGRect(x: 0, y: 0, width: 1800, height: 1169),
            visibleFrame: CGRect(x: 0, y: 0, width: 1800, height: 1130),
            cameraWidth: hasCamera ? 220 : 0, cameraHeight: hasCamera ? 38 : 0)
        let view = IndicatorHostingView(rootView: RecordingIndicatorView(model: model, session: session,
            layout: layout, feedback: .active, setupRequired: false,
            stop: {}, cancel: {}, review: {}, copy: {}, dismiss: {}))
        let window = NSWindow(contentRect: CGRect(origin: .zero, size: layout.frame.size),
            styleMask: [.borderless], backing: .buffered, defer: false)
        window.isOpaque = false
        window.backgroundColor = .clear
        window.contentView = view
        defer { window.orderOut(nil) }
        let samples: [(PrismTheme, CGFloat, CGFloat, CGFloat)] = [
            (.midnightBlue, 39, 46, 88), (.smokedAmber, 72, 43, 42),
            (.blackCherry, 65, 40, 77), (.graphite, 53, 54, 62)
        ]
        for (theme, red, green, blue) in samples {
            model.settings.prismTheme = theme
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.06))
            view.layoutSubtreeIfNeeded()
            let bitmap = try #require(view.bitmapImageRepForCachingDisplay(in: view.bounds))
            view.cacheDisplay(in: view.bounds, to: bitmap)
            let color = try #require(bitmap.colorAt(x: bitmap.pixelsWide / 2, y: bitmap.pixelsHigh / 4)?.usingColorSpace(.sRGB))
            #expect(color.alphaComponent > 0.99)
            // AppKit bitmap caching can shift brightness with the display profile.
            let redGreen = (color.redComponent - color.greenComponent) * 255
            let blueGreen = (color.blueComponent - color.greenComponent) * 255
            #expect(abs(redGreen - (red - green)) < 5, "Red tint for \(theme.title)")
            #expect(abs(blueGreen - (blue - green)) < 5, "Blue tint for \(theme.title)")
        }
    }
}
