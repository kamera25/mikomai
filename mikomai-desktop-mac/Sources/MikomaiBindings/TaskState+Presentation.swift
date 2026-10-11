// Stable journal names for existing presentation callbacks during API migration.
public extension TaskState {
    var wireValue: String {
        switch self {
        case .queued: "queued"
        case .running: "running"
        case .waitingDevice: "waiting_device"
        case .awaitingUser: "awaiting_user"
        case .awaitingApproval: "awaiting_approval"
        case .completed: "completed"
        case .failed: "failed"
        case .cancelled: "cancelled"
        case .unknown: "unknown"
        }
    }
}
