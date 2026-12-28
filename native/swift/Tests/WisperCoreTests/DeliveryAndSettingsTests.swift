import Foundation
import Testing
@testable import WisperCore

@Suite("Whisper model selection")
struct WhisperModelSettingsTests {
    @Test func retiredTinyMovesToBaseWithoutLosingOtherPreferences() throws {
        let old = Data("""
        {"version":2,"engineProfilePath":"/old/Wisper.app/Contents/Resources/engine-profile-tiny.en-q5_1.json",
         "whisperModel":"tiny.en-q5_1","hotkey":{"keyCode":2,"modifiers":4},"prismTheme":"graphite",
         "automaticInsertion":false,"workerTimeout":60,"maximumDuration":180}
        """.utf8)
        var settings = try JSONDecoder().decode(AppSettings.self, from: old)
        let resources = URL(fileURLWithPath: "/Applications/Open Wisper Swift.app/Contents/Resources")
        settings.resolveModelProfile(resources: resources)
        #expect(WhisperModel.allCases == [.base, .small, .custom])
        #expect(settings.whisperModel == .base)
        #expect(settings.engineProfilePath == resources.appendingPathComponent("engine-profile-base.en.json").path)
        #expect(settings.hotkey == HotkeyCombination(keyCode: 2, modifiers: .option))
        #expect(!settings.automaticInsertion && settings.colorTheme == .graphite)
        #expect(settings.workerTimeout == 60 && settings.maximumDuration == 180)
        let encoded = try JSONEncoder().encode(settings)
        #expect(!String(decoding: encoded, as: UTF8.self).contains("tiny"))
        #expect(throws: DecodingError.self) {
            try JSONDecoder().decode(WhisperModel.self, from: Data(#""unknown""#.utf8))
        }
    }

    @Test func legacyCustomProfileInsideAnotherBundleIsPreserved() {
        var settings = AppSettings()
        settings.engineProfilePath = "/Applications/Other.app/Contents/Resources/engine-profile-custom.json"
        settings.resolveModelProfile(resources: URL(fileURLWithPath: "/Applications/Wisper.app/Contents/Resources"))
        #expect(settings.whisperModel == .custom)
        #expect(settings.engineProfilePath == "/Applications/Other.app/Contents/Resources/engine-profile-custom.json")
    }

    @Test func legacySettingsPreserveCustomAndDefaultBundledToBase() throws {
        let legacy = Data("""
        {"version":2,"engineProfilePath":"/custom/profile.json","hotkey":{"keyCode":49,"modifiers":3},"automaticInsertion":true,"workerTimeout":120,"maximumDuration":300}
        """.utf8)
        var settings = try JSONDecoder().decode(AppSettings.self, from: legacy)
        #expect(settings.appleSpeech == nil && settings.openAIGrammar == nil)
        let resources = URL(fileURLWithPath: "/Applications/Open Wisper.app/Contents/Resources")
        settings.resolveModelProfile(resources: resources)
        #expect(settings.whisperModel == .custom)
        #expect(settings.engineProfilePath == "/custom/profile.json")
        settings.engineProfilePath = "/old/App.app/Contents/Resources/engine-profile.json"
        settings.whisperModel = nil
        settings.resolveModelProfile(resources: resources)
        #expect(settings.whisperModel == .base)
        #expect(settings.engineProfilePath.hasSuffix("/engine-profile-base.en.json"))
        settings.whisperModel = .small
        settings.resolveModelProfile(resources: resources)
        let restored = try JSONDecoder().decode(AppSettings.self, from: JSONEncoder().encode(settings))
        #expect(restored.whisperModel == .small)
        #expect(restored.engineProfilePath.hasSuffix("/engine-profile-small.en.json"))
    }

    @Test func appleSelectionPreservesWhisperAndStoresOnlyTheGrammarPreference() throws {
        var settings = AppSettings()
        settings.whisperModel = .small
        settings.appleSpeech = .speech
        settings.openAIGrammar = true
        let data = try JSONEncoder().encode(settings)
        let json = try #require(JSONSerialization.jsonObject(with: data) as? [String: Any])
        #expect(json["openAIGrammar"] as? Bool == true)
        #expect(!json.keys.contains { $0.lowercased().contains("apikey") })
        var restored = try JSONDecoder().decode(AppSettings.self, from: data)
        restored.resolveModelProfile(resources: URL(fileURLWithPath: "/other/app/Contents/Resources"))
        #expect(restored.appleSpeech == .speech && restored.whisperModel == .small)
        #expect(restored.engineProfilePath.hasSuffix("engine-profile-small.en.json"))
    }
}

@Suite("Fail-closed delivery policy")
struct DeliveryPolicyTests {
    func context() -> InsertionContext {
        InsertionContext(processID: 123, processStartedAt: Date(timeIntervalSince1970: 10), bundleID: "com.example.editor",
                         role: "AXTextArea", selection: .range(location: 5, length: 0), editable: true, secure: false)
    }
    @Test(arguments: ["AXComboBox", "AXSearchField", "AXGroup", "AXWebArea"])
    func supportedControlsRequireEditableSelectionsAndContainersRequireWebContent(role: String) {
        var field = context()
        field.role = role
        func blocked(_ target: InsertionContext) -> Bool {
            DeliveryPolicy.blockedReason(snapshot: target, current: target, sameElement: true,
                ownProcessID: 999, text: "Hello") != nil
        }
        #expect(blocked(field) == (role == "AXGroup" || role == "AXWebArea"))
        field.isWebContent = true
        #expect(!blocked(field))
        field.editable = false
        #expect(blocked(field))
        field.editable = true
        field.selection = .range(location: -1, length: 0)
        #expect(blocked(field))
        field.selection = .textMarkers(start: Data(), end: Data([1]))
        #expect(blocked(field))
    }
    @Test func onlyUnchangedSupportedTargetIsEligible() {
        let snapshot = context()
        #expect(DeliveryPolicy.blockedReason(snapshot: snapshot, current: snapshot, sameElement: true, ownProcessID: 999, text: "Hello") == nil)
        var alternatives: [InsertionContext] = []
        var changed = snapshot; changed.processStartedAt = Date(); alternatives.append(changed)
        changed = snapshot; changed.processID += 1; alternatives.append(changed)
        changed = snapshot; changed.selection = .range(location: 6, length: 0); alternatives.append(changed)
        changed = snapshot; changed.selection = .range(location: 5, length: 3); alternatives.append(changed)
        changed = snapshot; changed.isWebContent = true; alternatives.append(changed)
        changed = snapshot; changed.secure = true; alternatives.append(changed)
        changed = snapshot; changed.editable = false; alternatives.append(changed)
        changed = snapshot; changed.bundleID = "com.other.app"; alternatives.append(changed)
        for current in alternatives {
            #expect(DeliveryPolicy.blockedReason(snapshot: snapshot, current: current, sameElement: true, ownProcessID: 999, text: "Hello") != nil)
        }
        #expect(DeliveryPolicy.blockedReason(snapshot: snapshot, current: snapshot, sameElement: false, ownProcessID: 999, text: "Hello") != nil)
        #expect(DeliveryPolicy.blockedReason(snapshot: snapshot, current: snapshot, sameElement: true, ownProcessID: 123, text: "Hello") != nil)
    }
    @Test func secureFieldsTerminalsAndControlCharactersAreBlocked() {
        var current = context()
        current.secure = true
        #expect(DeliveryPolicy.blockedReason(snapshot: current, current: current, sameElement: true, ownProcessID: 999, text: "word") != nil)
        current = context(); current.bundleID = "com.apple.Terminal"
        #expect(DeliveryPolicy.blockedReason(snapshot: current, current: current, sameElement: true, ownProcessID: 999, text: "echo hello\n") != nil)
        current = context()
        #expect(DeliveryPolicy.blockedReason(snapshot: current, current: current, sameElement: true, ownProcessID: 999, text: "word\u{1b}[A") != nil)
        current.role = "AXButton"
        #expect(DeliveryPolicy.blockedReason(snapshot: current, current: current, sameElement: true, ownProcessID: 999, text: "word") != nil)
    }
}

@MainActor final class FakeHotkeys: HotkeyRegistration {
    var combination: HotkeyCombination? = HotkeyCombination()
    var reject: HotkeyCombination?
    func replace(with combination: HotkeyCombination) throws {
        if combination == reject { throw WisperError.message("Shortcut conflict") }
        self.combination = combination
    }
}

@Suite("Atomic settings and shortcut rollback") @MainActor
struct SettingsTests {
    @Test func previewSettingsAdoptCursorInsertionAndLaterOptOutPersists() throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("settings-migration-\(UUID())")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
        defer { try? FileManager.default.removeItem(at: directory) }
        let store = SettingsStore(fileURL: directory.appendingPathComponent("settings.json"))
        #expect(try store.load().automaticInsertion)
        var legacy = AppSettings()
        legacy.version = 1
        legacy.automaticInsertion = false
        legacy.engineProfilePath = "/custom/profile.json"
        legacy.hotkey = HotkeyCombination(keyCode: 2, modifiers: [.option])
        try JSONEncoder().encode(legacy).write(to: store.fileURL)
        var migrated = try store.load()
        #expect(migrated.version == 2 && migrated.automaticInsertion)
        #expect(migrated.colorTheme == .midnightBlue)
        #expect(migrated.hotkey == legacy.hotkey && migrated.engineProfilePath == legacy.engineProfilePath)
        migrated.automaticInsertion = false
        try store.save(migrated)
        #expect(try !store.load().automaticInsertion)
    }
    @Test func persistenceAndValidation() throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("settings-test-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        let store = SettingsStore(fileURL: directory.appendingPathComponent("settings.json"))
        #expect(try store.load() == AppSettings())
        var settings = AppSettings(); settings.engineProfilePath = "/path with spaces/profile.json"
        settings.prismTheme = .blackCherry
        try store.save(settings)
        #expect(try store.load() == settings)
        #expect(try store.load().colorTheme == .blackCherry)
        #expect((try FileManager.default.attributesOfItem(atPath: store.fileURL.path)[.posixPermissions] as? NSNumber)?.intValue == 0o600)
        settings.maximumDuration = .infinity
        #expect(throws: (any Error).self) { try store.save(settings) }
        #expect(try store.load().maximumDuration == 300)
        var unknown = AppSettings(); unknown.version = 99
        try JSONEncoder().encode(unknown).write(to: store.fileURL)
        #expect(throws: (any Error).self) { try store.load() }
    }
    @Test func failedRegistrationAndPersistencePreservePreviousShortcut() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("settings-rollback-\(UUID())")
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: false)
        defer { try? FileManager.default.removeItem(at: root) }
        let store = SettingsStore(fileURL: root.appendingPathComponent("settings.json"))
        let previous = AppSettings()
        try store.save(previous)
        var proposed = previous; proposed.hotkey.keyCode = 2
        let keys = FakeHotkeys(); keys.reject = proposed.hotkey
        #expect(throws: (any Error).self) { try saveSettingsTransaction(proposed, previous: previous, store: store, hotkeys: keys) }
        #expect(keys.combination == previous.hotkey)
        #expect(try store.load() == previous)
        keys.reject = nil
        // A regular file cannot be used as the settings directory.
        let failingStore = SettingsStore(fileURL: store.fileURL.appendingPathComponent("invalid.json"))
        #expect(throws: (any Error).self) { try saveSettingsTransaction(proposed, previous: previous, store: failingStore, hotkeys: keys) }
        #expect(keys.combination == previous.hotkey)
    }
}
