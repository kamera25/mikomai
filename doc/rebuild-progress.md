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
- [ ] **P3. 依存方向の整理（port / adapter）**
  - [ ] `mikomai-core` に `PathsPort` / `HostNetworkPort` / `SnmpTransportPort` / `SecretPort` / `StorePort` を定義
  - [ ] `mikomai-core/src/snmp.rs` の純粋処理と UDP I/O を分離
  - [ ] `mikomai-app` と `mikomai-rag-ingest` の不要な具象依存を解消
  - [ ] `python3 scripts/ratchet_check.py --check-deps` を CI で有効化
- [ ] **P4. UI ロジックの Rust 移行**
  - [ ] `MikomaiDesktopCore`（Swift）と `DesktopPolicies.cs`（Win）の重複判定ロジックを Rust へ集約
- [ ] **P5. 配布・ABI・後始末**
  - [ ] 不要な互換ブリッジ・旧資産の整理
  - [ ] Windows 実機 / CI 項目および `DeviceLockManager` の仕上げ
