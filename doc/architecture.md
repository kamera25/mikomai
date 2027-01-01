# Mikomai Architecture

> [!NOTE]
> 旧設計書（`greenfield_redesign.md`、`refactoring-plan.md`、`mikomai-app-stage*.md`）は Git 履歴に保存されています。

## 1. 方針・決定事項

| 項目 | 決定 |
| --- | --- |
| 対象プラットフォーム | **macOS arm64（SwiftUI）+ Windows x64（WinUI 3）**。macOS Intel / Windows ARM64 / 32bit は対象外 |
| 言語間ブリッジ | **UniFFI + uniffi-bindgen-cs**（`crates/mikomai-bindings` 1 crate から Swift / C# を生成） |
| 永続化ストア | **SQLite STRICT / WAL + FTS5（正規化 + Fact/Intent ストア `0006_fact_intent_store.sql`）**（`crates/mikomai-store`）。旧 SurrealDB 方針は廃止済み |
| ベンダー抽象化 | 宣言的ドライバレジストリ（`crates/mikomai-vendors`） |
| 構成図生成 | 純 Rust の `nwdiag` パース・レイアウト・SVG レンダラー（`crates/mikomai-topology`）。Python `nwdiag` 非依存 |
| SNMP | RustCrypto ベースのネイティブ SNMPv2c / v3（通信 I/O はアダプター層へ分離予定） |
| 機器接続 | **Netmiko ワーカー維持**（SSH / Telnet / Serial TTL SessionPool + Cisco 設定変換ヘルパー） |
| 推論バックエンド | macOS: llama.cpp Metal / Apple FM。Windows x64: llama.cpp Vulkan（CPU 自動フォールバック） |
| 資格情報 | OS Keychain / Credential Manager（`keyring` 経由）。DB には参照 ID のみ保存 |
| 同時実行 | `TaskScheduler`（同時 5 タスク）+ `InferenceQueue`（直列・優先度付き）+ `DeviceLockManager` |
| 旧データ / 取込 | 旧 JSON 移行・CSV/JSON 接続インポートは廃止済み |

## 2. 目標レイヤー構成

```mermaid
flowchart TB
  subgraph UI["UI（表示・入力・通知・ファイル選択のみ）"]
    Mac["macOS: SwiftUI"]
    Win["Windows x64: WinUI 3 (C#)"]
    CLI["mikomai-cli"]
  end
  Mac --> Bind["mikomai-bindings<br/>(UniFFI / 合成ルート)"]
  Win --> Bind
  Bind --> App["mikomai-app<br/>(API / MikomaiService / Scheduler / Lock / Gate)"]
  CLI --> App
  Bind --> Ad["mikomai-adapters / llm-* / store"]
  CLI --> Ad
  App --> Core["mikomai-core<br/>(ドメイン・ポリシー・エージェント・Ports / I/O なし)"]
  App --> Vendors["mikomai-vendors"]
  App --> Topo["mikomai-topology"]
  Ad -.implements.-> Core
  Ad --> Store["mikomai-store (SQLite STRICT / WAL + FTS5 + Fact/Intent v6)"]
  Ad --> Worker["workers/device-worker (Python Netmiko)"]
```

### 各クレートの責務

| クレート | 責務 | 許可する内部依存 |
| --- | --- | --- |
| `mikomai-core` | 純粋ドメイン・承認ゲート・エージェント・Port trait（I/O なし） | なし |
| `mikomai-vendors` | 宣言的マルチベンダードライバ・CLI/SNMP ヒント | なし |
| `mikomai-store` | SQLite STRICT / WAL + FTS5 + 正規化・Fact/Intent スキーマ・マイグレーション（`0006`）・SQLite 集計 | なし |
| `mikomai-llm` | `InferencePort` 共通契約 | `mikomai-core` |
| `mikomai-topology` | `nwdiag` パース・レイアウト・日本語 SVG 生成 | `mikomai-core` |
| `mikomai-llm-llamacpp` | llama.cpp 推論バックエンド（Metal / Vulkan / CPU） | `mikomai-core`, `mikomai-llm` |
| `mikomai-llm-apple` | Apple Foundation Models バックエンド（macOS 専用、workspace exclude） | `mikomai-llm` |
| `mikomai-rag-ingest` | ドキュメント抽出・チャンク・FTS5 インジェスト（OpenConfig IR 対応） | `mikomai-core`, `mikomai-store`（※lib は純粋、bin は optional `store` feature） |
| `mikomai-adapters` | Graph / RAG / Keychain / HostNetwork / SNMP 通信 / Netmiko ワーカークライアント | `mikomai-core`, `mikomai-store`, `mikomai-vendors`, `mikomai-llm*` |
| `mikomai-app` | `MikomaiService`・型付き Command/Query/Event・Scheduler・DeviceLockManager | `mikomai-core`, `mikomai-vendors`, `mikomai-topology`, `mikomai-llm`（※`mikomai-llm-llamacpp`・`mikomai-rag-ingest`・`mikomai-adapters` 分離完了） |
| `mikomai-bindings` | UniFFI 公開 API + 合成ルート（Swift / C# 共通） | `mikomai-app`, `mikomai-adapters` 等 |
| `mikomai-cli` | CLI + `--debug-jsonl`（TaskEvent 出力）+ 合成ルート | `mikomai-app`, `mikomai-adapters` 等 |

## 3. 公開 API 契約（UniFFI / CLI）

- 呼び出し: `submit(Command) -> TaskId` / `query(Query) -> Snapshot` / `cancel(TaskId)` / `subscribe(EventListener)`。
- 状態: `TaskState` enum（`Queued`, `Running`, `AwaitingUser`, `AwaitingApproval`, `WaitingDevice`, `Completed`, `Failed`, `Cancelled`）。
- イベント: `TaskEvent { task_id, seq, version, kind, payload }`（version 2、型付き enum / Record）。
- エラー: 層別型（`CoreError` / `AdapterError` / `AppError`）から境界で `ApiError` へ変換する。公開 API に `String` エラーや生 `serde_json::Value` を漏らさない。
- 契約テスト: `contracts/fixtures/task-lifecycle.json` で Swift / C# / CLI のイベント列一致を検証する。

## 4. 機器単位の排他制御・同時実行

- `TaskScheduler`: 同時実行 5 タスク（設定変更可）。待機・承認待ち中は実行枠を解放。
- `InferenceQueue`: ローカル LLM 推論は直列実行（優先度: 対話最終回答 > Planner > Watch）。
- `DeviceLockManager`:
  - R1: 機器ごとに読み取り共有・変更排他（変更待機中は後続読み取りも待機）。
  - R2: シリアルポートは読み取り/変更を問わず常に排他。
  - R3: 登録機器 ID を正とし、未登録時は解決 IP + port で識別。
  - R4: 待機中は `WaitingDevice` 表示。期限超過（読取 60s / 変更 5m）は `AwaitingUser`。
  - R5: Watch は変更ロック中の機器をスキップして記録。
  - R6: プロセス間排他（変更・シリアル）はデータディレクトリ内の advisory file lock。
  - R7: ロック取得・待機・タイムアウトを監査ログに記録。

## 5. 品質ゲート（CI）

- `cargo fmt --all --check` / `cargo clippy --workspace --all-targets -- -D warnings` / `cargo test --workspace`
- `python3 scripts/ratchet_check.py`: 負債メトリクス（`shared_service`, `current_engine`, `Result<_, String>`, `serde_json::Value`, `extern "C"`, UI ロジック行数）の増加を防止する。
- `scripts/test-contracts.sh`: Rust / Swift / C# / CLI の契約テスト。
- FTS5 回帰評価（`eval/rag_cases.json` / `eval/cmdref_cases.json`）。

## 6. データモデルと設計上の不変条件

### Fact / Intent ストア（`0006_fact_intent_store.sql`）

- 主要テーブル:
  - `runs`: 1 回のユーザー依頼単位の実行状態（`running` / `waiting_choice` / `waiting_approval` / `completed` / `failed` / `cancelled`）。
  - `canonical_snapshots`: 観測の append-only スナップショット。`status` で `observed_data` / `observed_empty` / `error` を明示区別し、`ttl_sec` と `content_hash` で鮮度と重複を管理する。
  - `facts`: 決定論的生成またはユーザー入力（`provenance`: `deterministic` / `user_input`）の階層 Fact（`tier`: `1` / `2`）。`dedup_key` で集約し、`valid` / `stale` フラグを持つ。
  - `fact_refs`: `facts` から `canonical_snapshots` または上位 `facts` への DAG 参照。逆引きインデックスで元データの更新・失効時の `stale` 伝播を行う。
  - `intents`: 実行待ち・実行済みのツール呼び出しキュー。`lane` は `local_db` / `stateless_io` / `session_io` / `write_gate` の 4 区分でルーティングする。
  - `episodic_cards` / `cards_fts`: 過去 Run の要約カードと FTS5 検索インデックス。
- 鮮度とプルーニング:
  - 取得系は `ttl_sec` 内の有効スナップショットを再利用する（ユーザー明示の再取得時は除く）。
  - 未参照かつ古い L0 / L1 / L2 レコードは自動・手動でプルーニングし、非期限切れの RAG 参照は保持する。
- スキーマ方針:
  - SQLite の通常テーブルは原則 `STRICT` モードで作成する。
  - 既存の `recent_runs` / `recent_intents` はインメモリキャッシュとして Run → Intent → Fact のリネージ表示を補助する。

### 変更・機密情報の不変条件

- **書き込み承認ゲート**: 変更系操作は必ず `intents.lane = 'write_gate'` を通り、SHA-256 ハッシュ・有効期限付きの `OperationPlan` とユーザー承認（`AwaitingApproval`）が揃うまで機器へ送信しない。
- **機密情報の分離**: 認証情報は OS Keychain / Credential Manager（無効環境では `MIKOMAI_DISABLE_KEYRING=1` / `disableKeyring` + `.env` フォールバック）に置き、DB には参照 ID のみ保存する。メモリ上ではゼロ消去付き構造体（`DeviceSecrets` / `SnmpSecrets`）で扱い、LLM プロンプト・ログ・Fact グラフへ出力しない。
- **テスト・ドキュメントのアドレス**: 実環境の IPv4 / IPv6 / MAC アドレスは使用せず、RFC 5737 / RFC 3849 / RFC 7042 のドキュメント用アドレスを使用する。

## 7. 拡張時の実装規約

| 変更内容 | 実装先とルール |
| --- | --- |
| 新ベンダー追加 | `crates/mikomai-vendors` の宣言的ドライバに追加。`mikomai-core` にベンダー固有分岐を増やさない。 |
| 新ツール / Intent 追加 | `mikomai-core` に契約、`mikomai-adapters` に実装を追加し、`intents.lane`（`local_db` / `stateless_io` / `session_io` / `write_gate`）を明示する。 |
| DB スキーマ変更 | `crates/mikomai-store/migrations/` に連番 SQL を追加（通常テーブルは `STRICT` 必須）。マイグレーション互換性とテストを同時に入れる。 |
| 構成図・ポート収容図 | `crates/mikomai-topology`（純 Rust）に実装し、Python `nwdiag` へ依存しない。 |
| macOS / Windows UI | 業務ロジックや LLM プロンプトを UI に書かず、`mikomai-bindings`（UniFFI）経由で `mikomai-app` を呼ぶ。 |

## 8. 最近のアーキテクチャ拡張（概要）

- **Fact カードによるコンテキスト圧縮 & 決定論的補助**: 生の会話履歴の代わりに Fact カードで文脈を引き継ぎ（送信履歴は直近 1 ターンに抑制）。再帰的な Fact 参照ツール、決定論的な uptime マイルストーン・相対日付計算、LLM プロンプトへのローカル時刻注入を実装。
- **ポート収容図・マルチベンダー正規化**: `mikomai-topology` にポート収容図（RJ45 アイコン、remarks / IP 情報、実機モデル、物理ポート状態）の SVG レンダリングを追加。機器保存時の `show version` 自動取得・グラフ DB 格納、Yamaha 物理ポート / MAC テーブル / NDP 正規化、デバイス側パイプ除去（Junos `no-more` を除く）に対応。
- **macOS デスクトップ UI**: 開発者向け **Fact グラフ** ビュー（Run → Intent → L1 → L0 → L2 → L3 カラム表示、パン/ズーム、モノクロカード、ローカル TTL 表示、アイコンクリック更新）、回答下の引用 Fact / RAG ボタンと右ペイン Fact インスペクタ連携、監視（Watch）登録メタデータ永続化・フィードバック UI を追加。
- **資格情報・CLI**: `MIKOMAI_DISABLE_KEYRING` / `disableKeyring` と `.env` フォールバック（`scripts/export-keyring-to-env.sh` で移行可能）、CLI の `chat --bad` フィードバック記録を追加。
