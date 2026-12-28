import Foundation

/// Metadata only: no document contents, selected text, URLs, or clipboard history.
public struct InsertionContext: Equatable, Sendable {
    public enum Selection: Equatable, Sendable {
        case range(location: Int, length: Int)
        // WebKit can expose opaque endpoints instead of character offsets.
        case textMarkers(start: Data, end: Data)

        package var isValid: Bool {
            switch self {
            case let .range(location, length):
                location >= 0 && length >= 0 && length < NSNotFound - location
            case let .textMarkers(start, end):
                !start.isEmpty && !end.isEmpty
            }
        }
    }

    public var processID: Int32
    public var processStartedAt: Date
    public var bundleID: String
    public var role: String
    public var selection: Selection
    public var isWebContent: Bool
    public var editable: Bool
    public var secure: Bool

    public init(processID: Int32, processStartedAt: Date, bundleID: String, role: String,
                selection: Selection, editable: Bool, secure: Bool, isWebContent: Bool = false) {
        self.processID = processID
        self.processStartedAt = processStartedAt
        self.bundleID = bundleID
        self.role = role
        self.selection = selection
        self.isWebContent = isWebContent
        self.editable = editable
        self.secure = secure
    }
}

public enum DeliveryPolicy {
    private static let terminalBundles: Set<String> = [
        "com.apple.Terminal", "com.googlecode.iterm2", "dev.warp.Warp", "dev.warp.Warp-Stable",
        "com.mitchellh.ghostty", "net.kovidgoyal.kitty", "org.alacritty"
    ]

    package static func isTextControl(_ role: String) -> Bool {
        ["AXTextField", "AXTextArea", "AXSearchField", "AXComboBox"].contains(role)
    }

    package static func isWebEditorContainer(_ role: String) -> Bool {
        role == "AXGroup" || role == "AXWebArea"
    }

    public static func blockedReason(snapshot: InsertionContext, current: InsertionContext,
                                     sameElement: Bool, ownProcessID: Int32, text: String) -> String? {
        if snapshot.processID == ownProcessID { return "Place the cursor in another app before stopping dictation. Your transcript is available to copy." }
        if snapshot.secure || current.secure { return "Automatic insertion is unavailable in secure fields. Review the transcript here." }
        if !sameElement || snapshot != current { return "The focused field or selection changed. Review and copy your transcript instead." }
        let supportedRole = isTextControl(snapshot.role) || (snapshot.isWebContent && isWebEditorContainer(snapshot.role))
        if !snapshot.editable || !supportedRole || !snapshot.selection.isValid {
            return "This field does not expose an editable text selection. Use Copy instead."
        }
        if terminalBundles.contains(snapshot.bundleID) {
            return "Automatic insertion is disabled in terminals. Review the text before copying it."
        }
        if text.unicodeScalars.contains(where: { ($0.value < 32 && $0.value != 10 && $0.value != 9) || (127...159).contains($0.value) }) {
            return "The transcript contains control characters. Review it and use Copy if appropriate."
        }
        return nil
    }
}
