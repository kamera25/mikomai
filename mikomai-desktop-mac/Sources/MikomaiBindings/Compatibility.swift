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
public func mikomai_dispatch_mode(_ message: UnsafePointer<CChar>?,_ devices_json: UnsafePointer<CChar>?)->MikomaiResult { invoke("mikomai_dispatch_mode",[message.map { String(cString:$0) } ?? "",devices_json.map { String(cString:$0) } ?? ""],nil) }
public func mikomai_agent_task_list()->MikomaiResult { invoke("mikomai_agent_task_list",[],nil) }
public func mikomai_agent_task_history(_ id: UnsafePointer<CChar>?)->MikomaiResult { invoke("mikomai_agent_task_history",[id.map { String(cString:$0) } ?? ""],nil) }
public func mikomai_agent_task_delete(_ id: UnsafePointer<CChar>?)->MikomaiResult { invoke("mikomai_agent_task_delete",[id.map { String(cString:$0) } ?? ""],nil) }
public func mikomai_agent_task_delete_all()->MikomaiResult { invoke("mikomai_agent_task_delete_all",[],nil) }
public func mikomai_watch_start(_ storage_path: UnsafePointer<CChar>?,_ notification_callback: MikomaiWatchNotificationCallback?,_ context: UnsafeMutableRawPointer?)->MikomaiResult { invoke("mikomai_watch_start",[storage_path.map { String(cString:$0) } ?? ""],CompatListener(notification_callback,context)) }
public func mikomai_watch_stop()->MikomaiResult { invoke("mikomai_watch_stop",[],nil) }
public func mikomai_watch_list()->MikomaiResult { invoke("mikomai_watch_list",[],nil) }
public func mikomai_watch_create(_ request_json: UnsafePointer<CChar>?)->MikomaiResult { invoke("mikomai_watch_create",[request_json.map { String(cString:$0) } ?? ""],nil) }
public func mikomai_watch_update(_ id: UnsafePointer<CChar>?,_ request_json: UnsafePointer<CChar>?)->MikomaiResult { invoke("mikomai_watch_update",[id.map { String(cString:$0) } ?? "",request_json.map { String(cString:$0) } ?? ""],nil) }
public func mikomai_watch_enable(_ id: UnsafePointer<CChar>?)->MikomaiResult { invoke("mikomai_watch_enable",[id.map { String(cString:$0) } ?? ""],nil) }
public func mikomai_watch_disable(_ id: UnsafePointer<CChar>?)->MikomaiResult { invoke("mikomai_watch_disable",[id.map { String(cString:$0) } ?? ""],nil) }
public func mikomai_watch_delete(_ id: UnsafePointer<CChar>?)->MikomaiResult { invoke("mikomai_watch_delete",[id.map { String(cString:$0) } ?? ""],nil) }
public func mikomai_watch_run_now(_ id: UnsafePointer<CChar>?)->MikomaiResult { invoke("mikomai_watch_run_now",[id.map { String(cString:$0) } ?? ""],nil) }
public func mikomai_model_load(_ path: UnsafePointer<CChar>?)->MikomaiResult { invoke("mikomai_model_load",[path.map { String(cString:$0) } ?? ""],nil) }
public func mikomai_model_status()->MikomaiResult { invoke("mikomai_model_status",[],nil) }
public func mikomai_model_select_backend(_ name: UnsafePointer<CChar>?)->MikomaiResult { invoke("mikomai_model_select_backend",[name.map { String(cString:$0) } ?? ""],nil) }
public func mikomai_model_cancel()->MikomaiResult { invoke("mikomai_model_cancel",[],nil) }
public func mikomai_configure_vision(_ enabled: Int32,_ projector_path: UnsafePointer<CChar>?)->MikomaiResult { invoke("mikomai_configure_vision",[String(enabled),projector_path.map { String(cString:$0) } ?? ""],nil) }
public func mikomai_test_tcp_connection(_ host: UnsafePointer<CChar>?,_ port: UInt16,_ timeout_ms: UInt32)->MikomaiResult { invoke("mikomai_test_tcp_connection",[host.map { String(cString:$0) } ?? "",String(port),String(timeout_ms)],nil) }
public func mikomai_set_inference_params(_ temperature: Float,_ repetition_penalty: Float,_ n_ctx: UInt32,_ max_new_tokens: UInt32)->MikomaiResult { invoke("mikomai_set_inference_params",[String(temperature),String(repetition_penalty),String(n_ctx),String(max_new_tokens)],nil) }
public func mikomai_operation_plan_approve(_ id: UnsafePointer<CChar>?,_ plan_hash: UnsafePointer<CChar>?)->MikomaiResult { invoke("mikomai_operation_plan_approve",[id.map { String(cString:$0) } ?? "",plan_hash.map { String(cString:$0) } ?? ""],nil) }
public func mikomai_operation_plan_get(_ id: UnsafePointer<CChar>?)->MikomaiResult { invoke("mikomai_operation_plan_get",[id.map { String(cString:$0) } ?? ""],nil) }
public func mikomai_operation_audit_list()->MikomaiResult { invoke("mikomai_operation_audit_list",[],nil) }
public func mikomai_native_query(_ request: UnsafePointer<CChar>?)->MikomaiResult { invoke("mikomai_native_query",[request.map { String(cString:$0) } ?? ""],nil) }