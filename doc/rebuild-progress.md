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
- [ ] **P2. グローバル状態の撤去**
  - [ ] `shared_service()` / `current_engine()` の呼び出しを削減・撤去
  - [ ] `secrets::STORE` / `llamacpp::LIFETIME` 等の静的状態を見直し
  - [ ] 診断イベントを `TaskContext` の `EventSink` 経由へ統一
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
