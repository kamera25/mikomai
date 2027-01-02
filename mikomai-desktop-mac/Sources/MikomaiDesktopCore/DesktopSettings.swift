import Foundation

public enum LLMBackend: String, Codable, Sendable {
    case llamacpp
    case apple
}

public struct DesktopSettings: Codable, Equatable, Sendable {
    public var historyLimit: Int
    public var temperature: Double
    public var repetitionPenalty: Double
    public var documentsDirectory: String?
    public var knowledgeDirectory: String?
    public var modelPath: String?
    public var llmBackend: LLMBackend
    public var recentIps: [String]
    public var ipVersion: String?
    public var consolePort: String?
    public var consoleBaudRate: Int?
    public var cacheExpiryMinutes: Int?
    public var nCtx: Int
    public var maxGen: Int
    public var promptKeepTokens: Int
    public var visionEnabled: Bool
    public var autoDryRun: Bool
    public var mmprojPath: String?
    public var mtpEnabled: Bool
    public var mtpModelPath: String?
    public var disableKeyring: Bool

    public init(
        historyLimit: Int = 5, temperature: Double = 0.0, repetitionPenalty: Double = 1.1,
        modelPath: String? = nil, recentIps: [String] = [],
        ipVersion: String? = "auto", consolePort: String? = nil, consoleBaudRate: Int? = 9600,
        cacheExpiryMinutes: Int? = 10, nCtx: Int = 8192, maxGen: Int = 2048,
        promptKeepTokens: Int = 500, visionEnabled: Bool = false, autoDryRun: Bool = true,
        mmprojPath: String? = nil, llmBackend: LLMBackend = .llamacpp,
        documentsDirectory: String? = nil, knowledgeDirectory: String? = nil,
        mtpEnabled: Bool = true, mtpModelPath: String? = nil, disableKeyring: Bool = false
    ) {
        self.historyLimit = historyLimit
        self.temperature = temperature
        self.repetitionPenalty = repetitionPenalty
        self.documentsDirectory = documentsDirectory
        self.knowledgeDirectory = knowledgeDirectory
        self.modelPath = modelPath
        self.llmBackend = llmBackend
        self.recentIps = recentIps
        self.ipVersion = ipVersion
        self.consolePort = consolePort
        self.consoleBaudRate = consoleBaudRate
        self.cacheExpiryMinutes = cacheExpiryMinutes
        self.nCtx = nCtx
        self.maxGen = maxGen
        self.promptKeepTokens = promptKeepTokens
        self.visionEnabled = visionEnabled
        self.autoDryRun = autoDryRun
        self.mmprojPath = mmprojPath
        self.mtpEnabled = mtpEnabled
        self.mtpModelPath = mtpModelPath
        self.disableKeyring = disableKeyring
    }

    private enum CodingKeys: String, CodingKey {
        case historyLimit, temperature, repetitionPenalty, modelPath, recentIps, ipVersion
        case consolePort, consoleBaudRate, cacheExpiryMinutes, nCtx, maxGen, promptKeepTokens
        case visionEnabled, autoDryRun, mmprojPath, llmBackend, documentsDirectory, knowledgeDirectory
        case mtpEnabled, mtpModelPath, disableKeyring
    }

    public init(from decoder: Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            historyLimit: try values.decodeIfPresent(Int.self, forKey: .historyLimit) ?? 5,
            temperature: try values.decodeIfPresent(Double.self, forKey: .temperature) ?? 0.0,
            repetitionPenalty: try values.decodeIfPresent(Double.self, forKey: .repetitionPenalty) ?? 1.1,
            modelPath: try values.decodeIfPresent(String.self, forKey: .modelPath),
            recentIps: try values.decodeIfPresent([String].self, forKey: .recentIps) ?? [],
            ipVersion: try values.decodeIfPresent(String.self, forKey: .ipVersion) ?? "auto",
            consolePort: try values.decodeIfPresent(String.self, forKey: .consolePort),
            consoleBaudRate: try values.decodeIfPresent(Int.self, forKey: .consoleBaudRate) ?? 9600,
            cacheExpiryMinutes: try values.decodeIfPresent(Int.self, forKey: .cacheExpiryMinutes) ?? 10,
            nCtx: try values.decodeIfPresent(Int.self, forKey: .nCtx) ?? 8192,
            maxGen: try values.decodeIfPresent(Int.self, forKey: .maxGen) ?? 2048,
            promptKeepTokens: try values.decodeIfPresent(Int.self, forKey: .promptKeepTokens) ?? 500,
            visionEnabled: try values.decodeIfPresent(Bool.self, forKey: .visionEnabled) ?? false,
            autoDryRun: try values.decodeIfPresent(Bool.self, forKey: .autoDryRun) ?? true,
            mmprojPath: try values.decodeIfPresent(String.self, forKey: .mmprojPath),
            llmBackend: try values.decodeIfPresent(LLMBackend.self, forKey: .llmBackend) ?? .llamacpp,
            documentsDirectory: try values.decodeIfPresent(String.self, forKey: .documentsDirectory),
            knowledgeDirectory: try values.decodeIfPresent(String.self, forKey: .knowledgeDirectory),
            mtpEnabled: try values.decodeIfPresent(Bool.self, forKey: .mtpEnabled) ?? true,
            mtpModelPath: try values.decodeIfPresent(String.self, forKey: .mtpModelPath),
            disableKeyring: try values.decodeIfPresent(Bool.self, forKey: .disableKeyring) ?? false
        )
    }
}
