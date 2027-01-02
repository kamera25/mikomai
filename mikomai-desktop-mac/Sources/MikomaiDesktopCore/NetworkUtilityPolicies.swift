import Foundation
import MikomaiBindings
public enum IPAddressPolicy {
    public static func isGlobalIP(_ value:String)->Bool {
        guard case let .publicIp(value) = NativeQueries.request(.publicIp(value: value)) else { NativeQueries.unexpected() }
        return value
    }
}
