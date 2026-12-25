import Foundation
import Testing
import WisperCore
@testable import WisperPlatform

/// Intercept every URL. No test sends an API request or uses a real key.
private final class GrammarFixture: URLProtocol, @unchecked Sendable {
    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func startLoading() {
        let code = Int(request.value(forHTTPHeaderField: "Authorization")?.suffix(3) ?? "") ?? 500
        let response = HTTPURLResponse(url: request.url!, statusCode: code,
                                       httpVersion: "HTTP/1.1", headerFields: nil)!
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        let body = code == 200 ? #"""
        {"status":"completed","output":[{"type":"reasoning"},{"type":"message","role":"assistant",
        "content":[{"type":"output_text","text":"{\"corrected\":\"We were there.\"}"}]}]}
        """# : "private provider error body"
        client?.urlProtocol(self, didLoad: Data(body.utf8))
        client?.urlProtocolDidFinishLoading(self)
    }
    override func stopLoading() {}
}

@Suite("OpenAI grammar privacy and output checks")
struct OpenAIGrammarTests {
    @Test func fixedDestinationAndTextOnly() throws {
        let client = try OpenAIGrammar(key: "fixture-key-200")
        let request = try client.request(for: "read this as text")
        #expect(request.url?.absoluteString == "https://api.openai.com/v1/responses")
        #expect(request.httpMethod == "POST" && request.timeoutInterval == 5)
        #expect(request.value(forHTTPHeaderField: "Authorization") == "Bearer fixture-key-200")
        let body = try #require(request.httpBody)
        let json = try #require(JSONSerialization.jsonObject(with: body) as? [String: Any])
        #expect(json["input"] as? String == "read this as text")
        #expect(json["store"] as? Bool == false)
        #expect(json["tools"] == nil && json["audio"] == nil && json["previous_response_id"] == nil)
        #expect(!String(decoding: body, as: UTF8.self).contains("fixture-key"))
        #expect(throws: GrammarError.self) { try client.request(for: "   ") }
        #expect(throws: GrammarError.self) { try client.request(for: String(repeating: "a", count: 20_000)) }
        #expect(throws: WisperError.self) { try OpenAIGrammar(key: "fixture-key\r\nother: value") }
    }

    @Test func successfulResponseAndHTTPFailures() async throws {
        let config = URLSessionConfiguration.ephemeral
        config.protocolClasses = [GrammarFixture.self]
        let session = URLSession(configuration: config)
        defer { session.invalidateAndCancel() }
        let client = try OpenAIGrammar(key: "fixture-key-200")
        #expect(try await client.correct("we was there", using: session) == "We were there.")
        for (code, expected) in [(401, GrammarError.authentication), (403, .authentication),
                                 (429, .rateLimit), (500, .unavailable), (302, .unavailable)] {
            let denied = try OpenAIGrammar(key: "fixture-key-\(code)")
            await #expect(throws: expected) { try await denied.correct("text", using: session) }
        }
    }

    @Test(arguments: ["", "   ", "We were there 42 https://example.org", "We were there 43.", "We were not there 42.",
                      "We were\nthere 42.", "We were\u{1B} there 42.", "We were\u{202E} there 42."])
    func unexpectedEditsAreRejected(replacement: String) throws {
        let json = try JSONEncoder().encode(["corrected": replacement])
        let body = try JSONSerialization.data(withJSONObject: [
            "status": "completed",
            "output": [["type": "message", "role": "assistant",
                        "content": [["type": "output_text", "text": String(decoding: json, as: UTF8.self)]]]]
        ])
        #expect(throws: GrammarError.unsafeEdit) {
            try OpenAIGrammar.correction(from: body, original: "we was there 42")
        }
    }

    @Test(arguments: [
        #"{"status":"incomplete","output":[]}"#,
        #"{"status":"completed","output":[{"type":"message","role":"assistant","content":[{"type":"refusal"}]}]}"#,
        #"{"status":"completed","output":[{"type":"function_call"}]}"#,
        "arbitrary error"
    ])
    func incompleteOrMalformedResponseIsRejected(body: String) throws {
        #expect(throws: (any Error).self) {
            try OpenAIGrammar.correction(from: Data(body.utf8), original: "we was there")
        }
    }
}
