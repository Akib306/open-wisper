import ApplicationServices
import Foundation
import WisperCore

/// Resolve macOS's global focus first. Some editors return a document/container
/// for app-local focus even while the system-wide focus points to its text input.
/// A candidate from another process must never become a dictation destination.
@MainActor enum FocusedElementResolver {
    struct Candidate {
        let element: AXUIElement
        let processID: Int32?
        let role: String?
    }

    static func resolve(systemWide: Candidate?, application: Candidate?, processID: Int32,
                        focusedWindow: () -> Candidate? = { nil },
                        isFocusedContainer: (Candidate) -> Bool = { _ in false },
                        focusedChild: (Candidate) -> Candidate? = { _ in nil }) -> Candidate? {
        // Conflicting global focus means the frontmost-app observation is stale.
        if let systemWide, systemWide.processID != processID { return nil }
        let deadline = ContinuousClock.now.advanced(by: .milliseconds(250))
        var roots = [systemWide, application].compactMap { $0 }
        // Some apps publish focus on the key window alone. Never substitute a
        // window's last editor when the app reports a different focused control.
        if roots.isEmpty, let window = focusedWindow(), window.role == kAXWindowRole {
            roots.append(window)
        }
        var container: Candidate?
        for root in roots {
            var candidate = root
            var visited: [AXUIElement] = []
            for _ in 0..<16 {
                guard ContinuousClock.now < deadline, candidate.processID == processID,
                      !visited.contains(where: { CFEqual($0, candidate.element) }) else { return nil }
                visited.append(candidate.element)
                if let role = candidate.role, DeliveryPolicy.isTextControl(role), role != kAXComboBoxRole {
                    return candidate
                }
                if visited.count == 16 { return nil }
                guard let child = focusedChild(candidate) else {
                    guard ContinuousClock.now < deadline else { return nil }
                    if candidate.role == kAXComboBoxRole { return candidate }
                    // An editable web group can itself be the focused editor.
                    // Prefer a concrete input from either focus chain first.
                    if let role = candidate.role, DeliveryPolicy.isWebEditorContainer(role),
                       isFocusedContainer(candidate) {
                        if let container, !CFEqual(container.element, candidate.element) { return nil }
                        container = candidate
                    }
                    break
                }
                candidate = child
            }
        }
        return ContinuousClock.now < deadline ? container : nil
    }
}
