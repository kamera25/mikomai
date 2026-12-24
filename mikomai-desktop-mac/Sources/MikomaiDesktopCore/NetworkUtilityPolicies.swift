import Foundation
import MikomaiBindings
public enum IPAddressPolicy {
    public static func isGlobalIP(_ value:String)->Bool {
        guard case let .publicIp(value) = NativeQueries.request(.publicIp(value: value)) else { NativeQueries.unexpected() }
        return value
    }
}
public struct PingCommand:Equatable,Codable {
    public var host:String;public var size:Int?;public var count:Int?;public var df:Bool?
    public init(host:String,size:Int?=nil,count:Int?=nil,df:Bool?=nil){self.host=host;self.size=size;self.count=count;self.df=df}
    var nativeSpec: PingSpec { PingSpec(host: host, size: size.map(Int64.init), count: count.map(Int64.init), df: df) }
    public var processArguments:[String]? {
        guard case let .pingArguments(arguments) = NativeQueries.request(.pingArguments(command: nativeSpec)) else { NativeQueries.unexpected() }
        return arguments
    }
}
public enum PingCommandParser {
    public static func parse(_ input:String)->PingCommand? {
        guard case let .pingParse(command) = NativeQueries.request(.pingParse(input: input)) else { NativeQueries.unexpected() }
        return command.map { PingCommand(host: $0.host, size: $0.size.map(Int.init), count: $0.count.map(Int.init), df: $0.df) }
    }
}
public enum CPUUsagePolicy {
    public static func command(for deviceType:String)->String {
        guard case let .cpuCommand(command) = NativeQueries.request(.cpuCommand(deviceType: deviceType)) else { NativeQueries.unexpected() }
        return command
    }
    public static func parse(_ output:String)->Double? {
        guard case let .cpuUsage(usage) = NativeQueries.request(.cpuUsage(output: output)) else { NativeQueries.unexpected() }
        return usage
    }
}
public enum NetworkDeviceError: Error, Equatable, Sendable {
    case invalidInput(String)
    case incompleteCommand(String)
    case ambiguousCommand(String)
    case syntaxError(String)
    case netmikoError(String)
    case deviceError(String)

    public var localizedDescription: String {
        switch self {
        case .invalidInput(let detail): return "無効なコマンド入力: \(detail)"
        case .incompleteCommand(let detail): return "不完全なコマンド: \(detail)"
        case .ambiguousCommand(let detail): return "曖昧なコマンド: \(detail)"
        case .syntaxError(let detail): return "構文エラー: \(detail)"
        case .netmikoError(let detail): return "Netmiko 実行エラー: \(detail)"
        case .deviceError(let detail): return "機器エラー: \(detail)"
        }
    }
}


public enum NetworkCommandOutputPolicy {
    public static func detectError(in output:String)->NetworkDeviceError?{
        guard case let .networkError(error) = NativeQueries.request(.networkError(output: output)) else { NativeQueries.unexpected() }
        guard let value = error else { return nil }
        switch value.kind{
        case .invalidInput:return .invalidInput(value.detail)
        case .incompleteCommand:return .incompleteCommand(value.detail)
        case .ambiguousCommand:return .ambiguousCommand(value.detail)
        case .syntaxError:return .syntaxError(value.detail)
        case .netmikoError:return .netmikoError(value.detail)
        case .deviceError:return .deviceError(value.detail)
        }
    }
    public static func hasError(in output:String)->Bool{detectError(in:output) != nil}
}
public enum ARPCommandPolicy {
    public static func command(for deviceType:String)->String {
        guard case let .arpCommand(command) = NativeQueries.request(.arpCommand(deviceType: deviceType)) else { NativeQueries.unexpected() }
        return command
    }
}
public enum RegisteredDiagnosticHostPolicy {
    public static func resolve(_ host:String,connections:[SavedConnection],service: any MikomaiServiceProtocol = desktopService)throws->String{
        let records = connections.map { DeviceAddressRecord(id: $0.id.uuidString, sourceId: $0.sourceID, name: $0.name, host: $0.host) }
        guard case let .diagnosticHost(resolution) = try service.query(query: .diagnosticHost(host: host, connections: records)) else { NativeQueries.unexpected() }
        switch resolution {
        case let .resolved(host): return host
        case .missingAddress: throw ResolutionError.missingAddress
        case .invalidAddress: throw ResolutionError.invalidAddress
        case .ambiguous: throw ResolutionError.ambiguous
        }
    }
    public enum ResolutionError:LocalizedError {
        case ambiguous,missingAddress,invalidAddress
        public var errorDescription:String?{switch self{
        case .ambiguous:return "同じ名前の登録機器が複数あります。対象のIPアドレスを指定してください。"
        case .missingAddress:return "登録機器の接続先が未設定です。IPアドレスを設定してください。"
        case .invalidAddress:return "登録機器のホスト欄に有効なIPアドレスがありません。名前解決を避けるため、IPアドレスを登録してください。"
        }}
    }
}
