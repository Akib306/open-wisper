import Foundation
import Security
import WisperCore

/// Use the login Keychain for the ad-hoc-signed macOS app. No iCloud sync,
/// preferences, environment variables, or command-line arguments.
public actor OpenAIKeyStore {
    private let service: String
    private var query: [String: Any] {
        [kSecClass as String: kSecClassGenericPassword,
         kSecAttrService as String: service,
         kSecAttrAccount as String: "OpenAI"]
    }

    public init() { service = "dev.akib.openwisper.swift.grammar" }
    init(service: String) { self.service = service }

    public func load() throws -> String {
        var request = query
        request[kSecReturnData as String] = true
        request[kSecMatchLimit as String] = kSecMatchLimitOne
        var item: CFTypeRef?
        guard SecItemCopyMatching(request as CFDictionary, &item) == errSecSuccess,
              let data = item as? Data, let key = String(data: data, encoding: .utf8) else {
            throw WisperError.message("Can’t read the OpenAI key. Unlock Keychain or replace the key in Settings.")
        }
        return key
    }

    public func save(_ key: String) throws {
        let value = [kSecValueData as String: Data(key.utf8)]
        var entry = query
        entry[kSecAttrLabel as String] = "Open Wisper Swift – OpenAI grammar"
        entry.merge(value) { _, new in new }
        var status = SecItemAdd(entry as CFDictionary, nil)
        if status == errSecDuplicateItem {
            status = SecItemUpdate(query as CFDictionary, value as CFDictionary)
        }
        guard status == errSecSuccess else {
            throw WisperError.message("Can’t save the OpenAI key. Check Keychain access and try again.")
        }
    }

    public func remove() throws {
        let status = SecItemDelete(query as CFDictionary)
        guard status == errSecSuccess || status == errSecItemNotFound else {
            throw WisperError.message("Can’t remove the OpenAI key. Check Keychain access and try again.")
        }
    }
}
