import ApplicationServices
import Foundation
import Testing
import WisperCore
@testable import WisperPlatform

@Suite("Accessibility selection metadata")
struct TextSelectionResolverTests {
    private func range(_ location: Int, _ length: Int) -> AXValue {
        var range = CFRange(location: location, length: length)
        return AXValueCreate(.cfRange, &range)!
    }

    @Test func singleRangeInAListCanRepresentACaretOrSelection() {
        for length in [0, 7] {
            let selection = TextSelectionResolver.resolve(isWebContent: false) { name in
                if name == kAXSelectedTextRangesAttribute {
                    return (.success, [range(3, length)] as CFArray)
                }
                return (.attributeUnsupported, nil)
            }
            #expect(selection == .range(location: 3, length: length))
        }
    }

    @Test func malformedOrAmbiguousSelectionsCannotFallThroughToAnotherRepresentation() {
        let invalid: [CFTypeRef] = [range(-1, 0), range(0, -1), range(NSNotFound, 0),
            range(Int.max - 2, 4), "not a range" as CFString]
        for value in invalid {
            let selection = TextSelectionResolver.resolve(isWebContent: true) { name in
                #expect(name == kAXSelectedTextRangeAttribute)
                return (.success, value)
            }
            #expect(selection == nil)
        }
        for ranges in [[] as CFArray, [range(0, 1), range(4, 0)] as CFArray, ["invalid"] as CFArray] {
            let selection = TextSelectionResolver.resolve(isWebContent: true) { name in
                #expect(name != kAXSelectedTextMarkerRangeAttribute)
                return name == kAXSelectedTextRangesAttribute ? (.success, ranges) : (.noValue, nil)
            }
            #expect(selection == nil)
        }
        let failed = TextSelectionResolver.resolve(isWebContent: true) { name in
            #expect(name == kAXSelectedTextRangeAttribute)
            return (.cannotComplete, nil)
        }
        #expect(failed == nil)
    }

    @Test func webMarkersPreserveBothEndpointsWithoutReadingText() {
        let start: [UInt8] = [1, 2, 3], end: [UInt8] = [4, 5, 6]
        let markers = AXTextMarkerRangeCreateWithBytes(nil, start, start.count, end, end.count)
        func resolve(_ web: Bool, _ value: CFTypeRef) -> InsertionContext.Selection? {
            TextSelectionResolver.resolve(isWebContent: web) { name in
                switch name {
                case kAXSelectedTextRangeAttribute: return (.noValue, nil)
                case kAXSelectedTextRangesAttribute: return (.attributeUnsupported, nil)
                case kAXSelectedTextMarkerRangeAttribute: return (.success, value)
                default: Issue.record("Unexpected Accessibility read"); return (.failure, nil)
                }
            }
        }
        #expect(resolve(true, markers) == .textMarkers(start: Data(start), end: Data(end)))
        #expect(resolve(false, markers) == nil)
        #expect(resolve(true, range(1, 2)) == nil)
    }
}
