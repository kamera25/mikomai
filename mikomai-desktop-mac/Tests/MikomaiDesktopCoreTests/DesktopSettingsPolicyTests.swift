import Foundation
import Testing
@testable import MikomaiDesktopCore

@Suite
struct DesktopSettingsPolicyTests {
    @Test func loadsLegacySettingsAndAppliesDefaultsForMissingValues() throws {
        let json = Data(#"""
        {
          "historyLimit": 8,
          "temperature": 0.5,
          "repetitionPenalty": 1.2,
          "modelPath": "/path/to/model.gguf",
          "recentIps": ["8.8.8.8"],
          "cacheExpiryMinutes": 5,
          "ipVersion": "ipv4",
          "consolePort": "COM3",
          "consoleBaudRate": 115200
        }
        """#.utf8)

        let settings = try JSONDecoder().decode(DesktopSettings.self, from: json)

        #expect(settings.historyLimit == 8)
        #expect(settings.temperature == 0.5)
        #expect(settings.repetitionPenalty == 1.2)
        #expect(settings.modelPath == "/path/to/model.gguf")
        #expect(settings.recentIps == ["8.8.8.8"])
        #expect(settings.consolePort == "COM3")
        #expect(settings.consoleBaudRate == 115200)
        #expect(settings.nCtx == 8192)
        #expect(settings.visionEnabled == false)
        #expect(settings.llmBackend == .llamacpp)
    }

    @Test func appleSelectionRoundTripsAndRetainsPreviousGGUFPath() throws {
        var settings = DesktopSettings(modelPath: "/previous.gguf", llmBackend: .apple)
        settings.temperature = 0.7
        let restored = try JSONDecoder().decode(DesktopSettings.self, from: JSONEncoder().encode(settings))
        #expect(restored.llmBackend == .apple)
        #expect(restored.modelPath == "/previous.gguf")
        settings.llmBackend = .llamacpp
        #expect(settings.llmBackend == .llamacpp)
    }

    @Test func partialSaveOverridePreservesOtherSettingsAndEncodesFullPayload() throws {
        var settings = DesktopSettings(
            historyLimit: 8,
            temperature: 0.5,
            repetitionPenalty: 1.2,
            modelPath: "/path/to/model.gguf",
            recentIps: ["8.8.8.8"],
            consolePort: "COM3",
            consoleBaudRate: 115200
        )

        settings.temperature = 0.9
        let payload = try JSONEncoder().encode(settings)
        let decoded = try JSONDecoder().decode(DesktopSettings.self, from: payload)

        #expect(decoded.temperature == 0.9)
        #expect(decoded.historyLimit == 8)
        #expect(decoded.repetitionPenalty == 1.2)
        #expect(decoded.modelPath == "/path/to/model.gguf")
        #expect(decoded.recentIps == ["8.8.8.8"])
        #expect(decoded.consolePort == "COM3")
        #expect(decoded.consoleBaudRate == 115200)
    }
}
