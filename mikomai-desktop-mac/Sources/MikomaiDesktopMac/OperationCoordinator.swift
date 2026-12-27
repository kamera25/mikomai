import Foundation
import SwiftUI
import MikomaiDesktopCore
import MikomaiBindings

@MainActor
final class OperationCoordinator: ObservableObject {
    private weak var model: DesktopModel?
    private let service: any MikomaiServiceProtocol

    init(model: DesktopModel, service: any MikomaiServiceProtocol = desktopService) {
        self.model = model
        self.service = service
    }

    func preparePlan(connectionID: UUID, rationale: String) async -> String? {
        guard let model, let connection = model.connections.first(where: { $0.id == connectionID }) else { return "対象機器が見つかりません。" }
        do {
            model.operationPhase = "現状のConfigを取得中…"
            model.operationBeforeConfig = ""
            model.operationAfterConfig = ""
            model.operationDiffLines = []
            let before = try await NativeOperations.readBeforeConfig(connectionID: connection.id.uuidString, deviceType: connection.deviceType, service: service)
            model.operationBeforeConfig = before
            model.operationLogs.append("[STATUS] 現状のConfigを取得しました")
            model.operationPhase = "変更計画を作成中…"
            let record = try await NativeOperations.create(connectionID: connection.id.uuidString, proposal: model.operationProposal, rationale: rationale, service: service)
            guard let plan = NativeOperationPlan(record: record) else { return "変更計画の対象情報を読み取れませんでした。" }
            model.operationPlan = plan
            model.operationPhase = "計画作成済み・差分を確認"
            return nil
        } catch {
            model.operationPhase = "計画作成に失敗"
            return error.localizedDescription
        }
    }

    func rejectPlan() async -> String? {
        guard let model, let plan = model.operationPlan else { return "変更計画がありません。" }
        model.operationPhase = "計画を却下中…"
        do {
            let rejected = try await NativeOperations.reject(plan.id, hash: plan.planHash, service: service)
            model.operationPlan = NativeOperationPlan(record: rejected)
            model.operationLogs.append("[STATUS] 変更計画を却下しました")
            model.operationPhase = "計画を却下しました"
            return nil
        } catch {
            model.operationPhase = "計画の却下に失敗"
            return error.localizedDescription
        }
    }

    func clearPlan() {
        guard let model else { return }
        model.operationProposal = ""
        model.operationPlan = nil
        model.operationBeforeConfig = ""
        model.operationAfterConfig = ""
        model.operationDiffLines = []
        model.operationLogs = []
        model.operationPhase = "idle"
    }

    func approveAndExecutePlan() async -> String? {
        guard let model, let plan = model.operationPlan else { return "変更計画がありません。" }
        model.operationPhase = "計画を承認中…"
        let service = self.service
        do {
            let approved = try await NativeOperations.approve(plan.id, hash: plan.planHash, service: service)
            guard let nativePlan = NativeOperationPlan(record: approved) else { return "承認した計画の対象情報を読み取れませんでした。" }
            model.operationPlan = nativePlan
            model.operationLogs.append("[STATUS] ハッシュを照合し、計画を承認しました")
            model.operationPhase = "承認済み操作を実行中…"
            let id = try service.submit(command: .executeApproved(planId: plan.id, planHash: plan.planHash))
            model.operationTaskID = id
            defer { model.operationTaskID = nil; model.operationWaitingDecision = false }
            while true {
                let snapshot = try service.taskSnapshot(taskId: id)
                model.operationWaitingDecision = snapshot.state == .awaitingUser
                if model.operationWaitingDecision { model.operationPhase = "機器のロック待ちが続いています。継続か中止を選んでください。" }
                if [.completed, .failed, .cancelled, .unknown].contains(snapshot.state) {
                    model.operationLogs.append(snapshot.result)
                    let execution = snapshot.events.reversed().compactMap { event -> OperationExecutionRecord? in
                        if case let .operationExecution(result) = event.payload { return result }
                        return nil
                    }.first
                    if let execution {
                        model.operationBeforeConfig = execution.beforeConfig ?? ""
                        model.operationAfterConfig = execution.afterConfig ?? ""
                        model.operationDiffLines = execution.diff
                    }
                    do { model.operationPlan = NativeOperationPlan(record: try NativeOperations.plan(plan.id, service: service)) }
                    catch { model.operationLogs.append("計画の最新状態を読み取れませんでした: \(error.localizedDescription)") }
                    if snapshot.state == .completed {
                        guard execution?.outcome == .completed else { return "操作結果の記録を読み取れませんでした。" }
                        model.operationPhase = "操作完了・差分を確認"; return nil
                    }
                    model.operationPhase = snapshot.state == .unknown ? "結果不明・実機を確認してください" : "操作を完了できませんでした"
                    return snapshot.result.isEmpty ? "操作を中止しました。" : snapshot.result
                }
                try await Task.sleep(for: .milliseconds(20))
            }
        } catch { return error.localizedDescription }
    }
}
