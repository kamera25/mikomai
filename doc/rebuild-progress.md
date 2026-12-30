# 再構築チェックリスト

設計正本: [`architecture.md`](architecture.md)
過去の検証ログ: [`archive/rebuild-progress-log.md`](archive/rebuild-progress-log.md)

## フェーズ別ステータス

- [x] **P0. 設計書の一本化と品質ゲート**
  - [x] `doc/architecture.md` を唯一の設計正本として作成（SQLite WAL + FTS5 に整合）
  - [x] 旧設計書・stage 記録・ログを `doc/archive/` へ退避
  - [x] `scripts/ratchet_check.py` と `scripts/ratchet_baseline.json` を追加
  - [x] CI（`.github/workflows/quality.yml`）へ ratchet チェックと FTS5 eval ゲートを追加
- [x] **P1. 公開 API のエラー・DTO 型確定（コア基盤完了）**
  - [x] 層別エラー型（`CoreError` / `StoreError` / `AdapterError` / `AppError` / `AppResult`）を追加・接続
  - [x] `secrets.rs` をゼロ消去付き型付き構造体（`DeviceSecrets` / `SnmpSecrets`）+ `AdapterResult` へ移行
  - [x] `portable_watch.rs` と `mikomai-store/src/lib.rs` の公開エラーを型付き化（`Result<_, String>`: 467 → 435）
  - [x] `Snapshot::outcome() -> TaskOutcome` を追加（wire 互換を維持）
- [x] **P2. グローバル状態の撤去（第一段階完了）**
  - [x] `llm_runtime.rs` の内部関数を明示的 `*_for(&MikomaiService)` へ移行し、旧ラッパーを削除
  - [x] `scheduling.rs` / `chat.rs` / `api/context.rs` / `api/tests.rs` の `shared_service()` 呼び出しを整理（`shared_service`: 79 → 61、`shared_service + current_engine`: 103 → 90）
  - [x] `thread_local!` が 0 件であることを確認（`ratchet_check.py` で継続監視）
- [x] **P3. 依存方向の整理（port / adapter 基盤完了）**
  - [x] `mikomai-core` に `PathsPort` / `HostNetworkPort` / `SnmpTransportPort` / `SecretPort` / `StorePort` を追加
  - [x] `mikomai-adapters/src/ports.rs` に `OsSecretPort` / `SqliteStorePort` / `UdpSnmpTransport` 実装を追加
  - [x] `mikomai-core/src/snmp.rs` にトランスポート注入可能な `snmp_get_with` / `execute_pdu_with_transport` を導入
  - [x] `planner.rs` と `agent/planner.rs` の責務コメントを整理
  - [x] `ratchet_check.py --check-deps` で `mikomai-rag-ingest` の純粋依存（`mikomai-store` のみ）と `mikomai-app` からの `mikomai-rag-ingest` 分離を確認（残: `mikomai-app` → `mikomai-adapters` のみ）
- [x] **P4. UI ロジックの Rust 移行（`HostSuggestionPolicy` 切替完了）**
  - [x] `mikomai-core/src/ui_policy.rs` に `suggest_hosts` / `update_recent_hosts` / `select_history_indices` / `MINIMUM_SELECTION_ROW_HEIGHT_PT` を追加
  - [x] UniFFI `Query::SuggestHosts` / `Query::UpdateRecentHosts` を公開し、Swift / C# バインディングを再生成
  - [x] Swift `HostSuggestionPolicy` を Rust `NativeQueries.request` 経由へ切替（`swift_core_lines`: 2499 → 2492）
  - [x] Swift `ChatHistoryPolicy` / Windows ViewModel（`IMikomaiClient` 経由 `SuggestHosts`・`ExtractRecentHosts`・`UpdateRecentHosts`・`SelectHistoryIndices`・`SubmitResumeTask`）を Rust `ui_policy` へ切替（`swift_core_lines`: 2492 → 2491、`win_policies_lines`: 558 → 545）
- [x] **P5. 配布・ABI・後始末**
  - [x] `mikomai-adapters` の不要な本番依存 `mikomai-llm-llamacpp` を `[dev-dependencies]` へ移動（`vulkan` feature は `mikomai-app` から直接委譲）
  - [x] 旧バイナリの追跡残存なしを確認（`workers/device-worker` 構成確認済み）
  - [x] `mikomai-app` 本番依存から `mikomai-llm-llamacpp` を分離（`mikomai-llm::LocalModelBackend` 経由へ注入化）
  - [x] ワークスペース全体を `cargo fmt --all` で整形、`cargo clippy --workspace --all-targets -- -D warnings` 通過
  - [x] 旧 `__MIKOMAI_RESUME__*` / `__MIKOMAI_RESUME_SAVED__*` 受信分岐を削除し、`ChatSink::stream` で通常ストリームを型付き直接送出
  - [x] `KnowledgeStore` を `doc-*.json` 群から SQLite `knowledge_docs` テーブルへ移行し、`chat.rs` の重複フォールバックを撤去
  - [x] `__MIKOMAI_CHOICE__` を型付き `TaskEventPayload::Choice` イベントへ置換し、`TaskEventPayload::from_legacy` および `Engine::event(String)` を完全撤去
  - [x] `Result<_, String>`（`result_string`: 379 → 5 → 0、`PortDiagramError` 型付き化＋`ratchet_check.py` 正規表現修正で誤マッチ解消、baseline=0）
  - [x] `shared_service()`（34 → 15 → 0）/ `implicit_context_lookups`（53 → 35 → 0）の完全撤去（baseline=0）
  - [x] `DeviceLockManager` の最終仕上げ（`AppError::cancelled` 統一、`lock_recover` poison 回復、`OperationClass::Change`/`ReadOnly` 監査ログ正確化、`service.data_dir()` 優先ロックルート、単体テスト追加）
  - [ ] 残タスク（継続改善・2026-12-30 実測 `scripts/ratchet_check.py --check-deps`）:
    - [ ] `mikomai-app` から `mikomai-adapters` 具象依存の分離（`secrets` / `inference` / `headless` / `watch_owner` / `doc_ingest` / `transfer` / `router_schema` / `router_canonicalization` / `apple` 分離完了、`RagPort` 抽出済み、`host_network` / `ports` / `rag` は `service.rs` の既定初期化のみ、非テスト参照 115 → 75 / 12 モジュール残存: `graph` 20, `device` 15, `error` 15, `watch` 6, `device_worker` 5 等）
    - [ ] Windows 実機 / CI 項目の確認（macOS 環境のため未検証）
    - [ ] その他 baseline 超過指標の整理（`serde_json_value`: 373 / baseline 267、`swift_core_lines`: 2971 / baseline 2491）
