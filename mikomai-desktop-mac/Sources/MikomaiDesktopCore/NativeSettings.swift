import Foundation
import MikomaiBindings

extension DesktopSettings {
 var nativeRecord: SettingsRecord {
  SettingsRecord(historyLimit: Int64(historyLimit),
   temperature: temperature,
   repetitionPenalty: repetitionPenalty,
   documentsDirectory: documentsDirectory,
   knowledgeDirectory: knowledgeDirectory,
   modelPath: modelPath,
   llmBackend: llmBackend == .apple ? .apple : .llamacpp,
   recentIps: recentIps,
   ipVersion: ipVersion,
   consolePort: consolePort,
   consoleBaudRate: consoleBaudRate.map(Int64.init),
   cacheExpiryMinutes: cacheExpiryMinutes.map(Int64.init),
   nCtx: Int64(nCtx),
   maxGen: Int64(maxGen),
   promptKeepTokens: Int64(promptKeepTokens),
   visionEnabled: visionEnabled,
   autoDryRun: autoDryRun,
   mmprojPath: mmprojPath,
   mtpEnabled: mtpEnabled,
   mtpModelPath: mtpModelPath,
   disableKeyring: disableKeyring)
 }
 init(record: SettingsRecord) {
  historyLimit = Int(record.historyLimit)
  temperature = record.temperature
  repetitionPenalty = record.repetitionPenalty
  documentsDirectory = record.documentsDirectory
  knowledgeDirectory = record.knowledgeDirectory
  modelPath = record.modelPath
  llmBackend = record.llmBackend == .apple ? .apple : .llamacpp
  recentIps = record.recentIps
  ipVersion = record.ipVersion
  consolePort = record.consolePort
  consoleBaudRate = record.consoleBaudRate.map(Int.init)
  cacheExpiryMinutes = record.cacheExpiryMinutes.map(Int.init)
  nCtx = Int(record.nCtx)
  maxGen = Int(record.maxGen)
  promptKeepTokens = Int(record.promptKeepTokens)
  visionEnabled = record.visionEnabled
  autoDryRun = record.autoDryRun
  mmprojPath = record.mmprojPath
  mtpEnabled = record.mtpEnabled
  mtpModelPath = record.mtpModelPath
  disableKeyring = record.disableKeyring
 }
}
public enum NativeSettings {
 public static func load(service: any MikomaiServiceProtocol = desktopService) throws -> DesktopSettings? {
  guard case let .settings(record) = try service.query(query: .loadSettings) else {throw AppError.Failure(code: .internal,retryable: false,userMessage: "Settings query returned a different result")}
  return record.map(DesktopSettings.init(record:))
 }
 public static func save(_ settings: DesktopSettings, service: any MikomaiServiceProtocol = desktopService) throws {
  let taskId = try service.submit(command: .saveSettings(settings: settings.nativeRecord))
  try NativeTaskCompletion.waitForStore(taskId: taskId, service: service)
 }
}
