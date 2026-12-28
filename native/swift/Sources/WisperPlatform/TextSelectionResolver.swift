import ApplicationServices
import Foundation
import WisperCore

/// Compare the selection itself at Stop and before delivery. A missing range
/// never means a caret at zero, and a malformed response cannot be ignored.
enum TextSelectionResolver {
    typealias Selection = InsertionContext.Selection

    static func resolve(isWebContent: Bool, read: (String) -> (AXError, CFTypeRef?)) -> Selection? {
        let (status, value) = read(kAXSelectedTextRangeAttribute)
        if status == .success { return range(value) }
        guard status == .attributeUnsupported || status == .noValue else { return nil }

        let (listStatus, list) = read(kAXSelectedTextRangesAttribute)
        if listStatus == .success {
            guard let ranges = list as? [AnyObject], ranges.count == 1 else { return nil }
            return range(ranges[0])
        }
        guard isWebContent, listStatus == .attributeUnsupported || listStatus == .noValue else { return nil }

        let (markerStatus, markers) = read(kAXSelectedTextMarkerRangeAttribute)
        guard markerStatus == .success, let markers, CFGetTypeID(markers) == AXTextMarkerRangeGetTypeID() else { return nil }
        let pair = markers as! AXTextMarkerRange
        guard let start = bytes(AXTextMarkerRangeCopyStartMarker(pair)),
              let end = bytes(AXTextMarkerRangeCopyEndMarker(pair)) else { return nil }
        return .textMarkers(start: start, end: end)
    }

    private static func range(_ value: CFTypeRef?) -> Selection? {
        guard let value, CFGetTypeID(value) == AXValueGetTypeID() else { return nil }
        let axValue = value as! AXValue
        var range = CFRange()
        guard AXValueGetType(axValue) == .cfRange, AXValueGetValue(axValue, .cfRange, &range) else { return nil }
        let selection = Selection.range(location: range.location, length: range.length)
        return selection.isValid ? selection : nil
    }

    private static func bytes(_ marker: AXTextMarker) -> Data? {
        let count = AXTextMarkerGetLength(marker)
        guard (1...4096).contains(count) else { return nil }
        return Data(bytes: AXTextMarkerGetBytePtr(marker), count: count)
    }
}
