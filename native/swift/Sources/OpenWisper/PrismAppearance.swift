import SwiftUI
import WisperCore

struct PrismPalette {
    let accent: Color
    let ink: Color
    let secondary: Color
    let depth: Color
    let night: Color
    let light: Color
    let highlight: Color
    let indicator: Color
    let warning = Color(srgb: 0xffb8b7)
    let warningSurface = Color(srgb: 0x492535)
    let recording = Color(srgb: 0x8c3f54)

    init(_ theme: PrismTheme) {
        switch theme {
        case .midnightBlue:
            self.init(0xa8baff, 0xf5f2ff, 0xcccbe3, 0x10132c, 0x080e26, 0x3e5dd4, 0x8f9af5, indicator: 0x272e58)
        case .smokedAmber:
            self.init(0xffc89d, 0xfff3ea, 0xe3cbbb, 0x201418, 0x1b1119, 0xa04339, 0xffbd78, indicator: 0x482b2a)
        case .blackCherry:
            self.init(0xffc0e8, 0xfff1fb, 0xe5cce0, 0x1f122b, 0x190d24, 0x7138a4, 0xed77af, indicator: 0x41284d)
        case .graphite:
            self.init(0xe1e3e8, 0xf7f7fa, 0xd3d4db, 0x191a1f, 0x111216, 0x585c67, 0xc1c4ce, indicator: 0x35363e)
        }
    }

    private init(_ accent: UInt32, _ ink: UInt32, _ secondary: UInt32, _ depth: UInt32,
                 _ night: UInt32, _ light: UInt32, _ highlight: UInt32, indicator: UInt32) {
        self.accent = Color(srgb: accent)
        self.ink = Color(srgb: ink)
        self.secondary = Color(srgb: secondary)
        self.depth = Color(srgb: depth)
        self.night = Color(srgb: night)
        self.light = Color(srgb: light)
        self.highlight = Color(srgb: highlight)
        self.indicator = Color(srgb: indicator)
    }
}

private extension Color {
    init(srgb: UInt32) {
        self.init(.sRGB, red: Double((srgb >> 16) & 255) / 255,
                  green: Double((srgb >> 8) & 255) / 255, blue: Double(srgb & 255) / 255)
    }
}

struct PrismWindowBackground: View {
    let palette: PrismPalette
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency

    var body: some View {
        GeometryReader { geometry in
            let size = geometry.size
            ZStack {
                palette.night
                if !reduceTransparency {
                    RadialGradient(stops: [.init(color: palette.highlight, location: 0),
                                           .init(color: palette.light, location: 0.42),
                                           .init(color: .clear, location: 1)],
                                   center: .center, startRadius: 0, endRadius: size.width * 0.5)
                        .frame(width: size.width, height: size.width)
                        .scaleEffect(x: 1.55, y: size.height * 0.73 / size.width)
                        .rotationEffect(.degrees(-23))
                        .position(x: size.width * 0.48, y: size.height * 0.53)
                    RadialGradient(colors: [palette.highlight, .clear], center: .center,
                                   startRadius: 0, endRadius: size.width * 0.5)
                        .frame(width: size.width, height: size.width)
                        .scaleEffect(x: 1.28, y: size.height * 0.22 / size.width)
                        .rotationEffect(.degrees(-23))
                        .opacity(0.45)
                        .position(x: size.width * 0.72, y: size.height * 0.74)
                }
                palette.depth.opacity(reduceTransparency ? 1 : 0.72)
                LinearGradient(stops: [.init(color: .white.opacity(0.12), location: 0),
                                       .init(color: .clear, location: 0.3),
                                       .init(color: .clear, location: 0.7),
                                       .init(color: palette.accent.opacity(0.10), location: 1)],
                               startPoint: .topLeading, endPoint: .bottomTrailing)
            }
        }
        .clipped()
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

struct PrismHighlight: View {
    let palette: PrismPalette
    let useLiveEffects: Bool
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
    private let shape = RoundedRectangle(cornerRadius: 10)

    var body: some View {
        base
            .overlay {
                shape.fill(.linearGradient(colors: [palette.accent.opacity(0.35), palette.accent.opacity(0.13)],
                                           startPoint: .topLeading, endPoint: .bottomTrailing))
            }
            .overlay {
                shape.strokeBorder(.linearGradient(colors: [.white.opacity(0.34), palette.accent.opacity(0.16)],
                                                   startPoint: .top, endPoint: .bottom))
            }
            .accessibilityHidden(true)
            .allowsHitTesting(false)
    }

    @ViewBuilder private var base: some View {
        #if compiler(>=6.2)
        if #available(macOS 26, *), useLiveEffects, !reduceTransparency {
            Color.clear.glassEffect(.regular.tint(palette.depth.opacity(0.58)), in: shape)
        } else {
            shape.fill(palette.depth.opacity(reduceTransparency ? 1 : 0.55))
        }
        #else
        shape.fill(palette.depth.opacity(reduceTransparency ? 1 : 0.55))
        #endif
    }
}

struct PrismControlStyle: ButtonStyle {
    var hoverTint: Color = .clear
    var navigation = false
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        Control(label: configuration.label, isEnabled: isEnabled,
                isPressed: configuration.isPressed, hoverTint: hoverTint, navigation: navigation)
    }

    private struct Control: View {
        let label: ButtonStyleConfiguration.Label
        let isEnabled: Bool
        let isPressed: Bool
        let hoverTint: Color
        let navigation: Bool
        @State private var hovering = false

        var body: some View {
            label
                .background {
                    if navigation && hovering && isEnabled {
                        RoundedRectangle(cornerRadius: 10).fill(hoverTint.opacity(0.12))
                    }
                }
                .brightness(hovering && isEnabled && !navigation ? 0.07 : 0)
                .opacity(isEnabled ? (isPressed ? 0.76 : 1) : 0.48)
                .onHover { hovering = $0 }
        }
    }
}

struct PrismActionStyle: ButtonStyle {
    let palette: PrismPalette
    var prominent = false

    func makeBody(configuration: Configuration) -> some View {
        let shape = RoundedRectangle(cornerRadius: 10)
        configuration.label
            .font(.system(size: 12, weight: .semibold))
            .padding(.horizontal, 11)
            .frame(minHeight: 35)
            .foregroundStyle(prominent ? palette.night : palette.ink)
            .background(prominent ? palette.accent : palette.depth.opacity(0.78), in: shape)
            .overlay { shape.strokeBorder(palette.accent.opacity(0.36)).allowsHitTesting(false) }
            .opacity(configuration.isPressed ? 0.76 : 1)
    }
}
