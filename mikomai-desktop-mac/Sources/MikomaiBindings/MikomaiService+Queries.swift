public extension MikomaiServiceProtocol {
    func taskSnapshot(taskId: String) throws -> Snapshot {
        guard case let .task(snapshot) = try query(query: .task(taskId: taskId)) else {
            throw AppError.Failure(code: .internal, retryable: false, userMessage: "Task query returned a different result")
        }
        return snapshot
    }
}
