import Foundation
// The desktop owns one persistent Rust handle for its complete application lifecycle.
public let desktopService = MikomaiService()
public struct MikomaiResult { public let status: Int32; public let message: UnsafeMutablePointer<CChar>? }
public typealias MikomaiWatchNotificationCallback = (UnsafePointer<CChar>?, UnsafeMutableRawPointer?) -> Void
private final class CompatListener: LegacyListener, @unchecked Sendable {
let notice: MikomaiWatchNotificationCallback?; let context: UnsafeMutableRawPointer?
init(_ notice: MikomaiWatchNotificationCallback?, _ context: UnsafeMutableRawPointer?) { self.notice=notice; self.context=context }
func event(kind:String,text:String,done:Bool) { text.withCString { p in if kind == "notification" { notice?(p,context) } } }
}
public func mikomai_result_free(_ value:MikomaiResult) { free(value.message) }
private func invoke(_ op:String,_ args:[String],_ listener: LegacyListener? = nil)->MikomaiResult { let result=desktopService.legacyInvoke(op:op,args:args,listener:listener); return MikomaiResult(status:result.status,message:strdup(result.text)) }
public func mikomai_watch_start(_ notification_callback: MikomaiWatchNotificationCallback?,_ context: UnsafeMutableRawPointer?)->MikomaiResult { invoke("mikomai_watch_start",[],CompatListener(notification_callback,context)) }
public func mikomai_watch_stop()->MikomaiResult { invoke("mikomai_watch_stop",[],nil) }
public func mikomai_watch_run_now(_ id: UnsafePointer<CChar>?)->MikomaiResult { invoke("mikomai_watch_run_now",[id.map { String(cString:$0) } ?? ""],nil) }
