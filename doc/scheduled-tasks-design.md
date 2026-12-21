# タスク画面（定期・予約実行）設計仕様

「CPU監視」機能を置き換え、チャット画面からの提案・承認を通じて起票した読み取り専用の定期・予約タスクの実行結果を閲覧・管理する「タスク」画面の設計ドキュメントです。

## 1. 目的・スコープ

- 既存の「CPU監視」タブのみを「タスク」画面に置き換える（「エージェント履歴」タブはそのまま維持）。
- Rust コア／アダプタ／アプリケーション／UniFFI バインディング、macOS（SwiftUI）、Windows（WinUI3）、`contracts/csharp` を一貫して置き換える。
- 既存の `watches` ドキュメント（CPU監視データ）との互換性・マイグレーションは行わず、新タスクモデルへ完全に置き換える。

## 2. ドメインモデルと IR（`mikomai-core/src/watch.rs`）

既存の `Watch*` / `ExecutionIr` モジュールを汎用的なタスク実行 IR へ拡張する。型互換の移行コストを抑え、スケジューラ所有権ロックやイベント経路（`watch_owner`, `Priority::Watch`）は基盤として再利用しつつ、ドキュメントキーは `scheduled_tasks` とする。

### 2.1 タスク状態（`TaskStatus` / `WatchStatus`）

| 状態 | 意味 |
|---|---|
| `enabled` | スケジュール有効（次回予定時刻に実行） |
| `paused`（または `disabled`） | 一時停止中（タスク画面・チャットから切り替え可能） |
| `completed` | 1回限りの予約タスクが実行完了した状態（再有効化はチャットからのみ） |

### 2.2 スケジュール種別（`TaskSchedule`）

ローカルタイムゾーン基準で次回実行時刻を算出する。

- `interval`: `{ every_seconds: u64 }`（正の秒数。毎N秒・毎N分・毎N時間・毎N日）
- `daily`: `{ hour: u8, minute: u8 }`（毎日 `HH:MM`）
- `weekly`: `{ weekdays: Vec<u8>, hour: u8, minute: u8 }`（`0=Sun..=6=Sat`、毎週指定曜日の `HH:MM`）
- `once`: `{ run_at: DateTime<Utc> }`（1回限りの予約実行。実行後に `completed` へ遷移）

### 2.3 許可する実行ステップ（`TaskStep`）

1タスク内に **複数ステップ（直列実行）** を保持可能とする。設定変更系ツールはバリデーション時点で拒否する。

- **読み取り専用の機器コマンド**:
  - `network_show`（`device`, `command`）
  - `get_state`（`device`, `resource`）
  - `fetch_config`（`device`）
  - `fetch_routing`（`device`）
  - `fetch_arp`（`device`）
- **ホスト側診断ツール**:
  - `self_network_ping`, `self_network_traceroute`, `self_network_route`, `self_network_ndp`
  - `network_get_ip_info`, `network_list_serial_ports`

### 2.4 成否判定（決定論的 IR ＋ Nev フォールバック）

各ステップの実行結果（コマンド・生出力・エラー・所要時間）を必ず保存した上で、タスク単位の成否を以下の順序で判定する。

1. **決定論的 IR 条件（`SuccessRule`）**:
   - `no_error`: 全ステップがエラーなしで完了
   - `contains`: 指定ステップ出力（または全体出力）が文字列を含む
   - `not_contains`: 指定ステップ出力が文字列を含まない
   - `numeric_compare`: 抽出済み数値（例: `cpu.usage`）に対する `eq / ne / gt / gte / lt / lte` 比較
   - 複数条件は AND（`all`）で評価する。
2. **Nev フォールバック（`semantic_criterion: Option<String>`）**:
   - 決定論的ルールで判定不能な場合（出力フォーマットが非定型、または自然言語の成功基準が設定されている場合）のみ、[nev.rs](../mikomai-core/src/nev.rs) の `DecisionPort`（`RUNTIME_DECISION_PORT`）を用いて 1 問・有界選択肢（`succeeded` / `failed` / `indeterminate`）で分類判定する。
   - 信頼度がしきい値（デフォルト `0.70`、`MIKOMAI_NEV_TASK_MIN` で調整可）未満、またはモデル未ロード時は `indeterminate`（要確認）として記録する。

### 2.5 通知設定（タスク単位）

チャットでの起票・編集時にタスクごとに設定する（タスク画面では編集不可）。

- `enabled: bool`: 通知有効フラグ
- `on_failure: bool`: 失敗・要確認時に通知
- `on_condition_match: bool`: 判定条件一致時（成功/異常トリガー）に通知
- `message: String`: 通知メッセージ
- 通知手段はアプリ内アラート／サウンド通知＋一覧バッジ表示（OSネイティブ通知は対象外）。

### 2.6 実行ログと保持ポリシー

- アプリ起動中のみ実行。アプリ終了中の未実行分はスキップし、次回予定境界から再開する。
- タスクあたり最新 **256件** の実行ログ（`RunRecord`）を保持する。
- 各 `RunRecord` は以下を持つ：
  - `run_id`, `started_at`, `completed_at`
  - `outcome`: `succeeded` / `failed` / `indeterminate` / `cancelled`
  - `judgment_source`: `deterministic` / `nev`
  - `confidence`: `Option<f32>`
  - `steps`: 各ステップの `step_id`, `tool`, `target`, `command`, `output`, `error`
  - `notifications`: 発火した通知一覧
  - `error`: 全体エラー（あれば）

## 3. チャット画面からの起票・管理フロー

タスクの **新規起票・変更・停止・再開・削除** はチャット画面から依頼できる。

1. ユーザー発話を検出し、構造化された提案カード用データ（`TaskProposal`）を生成する。
   - `action`: `create` / `update` / `pause` / `resume` / `delete`
   - 対象タスク（変更・停止・再開・削除時）、タスク名、ステップ一覧、スケジュール、成否判定ルール、通知設定
2. チャット上に **提案カード** を表示し、「承認して実行」「却下」ボタンを提示する。
3. ユーザーの承認時に `MutateWatch`（`Create` / `Update` / `SetEnabled` / `Delete` / `DeleteRun`）を実行して永続化・スケジューラ反映する。

## 4. タスク画面 UI と操作制限

### 4.1 許可する操作・禁止する操作

- **許可**: 実行内容・判定根拠の確認、一時停止／再開、タスク自体の削除（スケジュール停止＋履歴削除）、個別実行ログの削除。
- **禁止（UI に配置しない）**: 新規作成フォーム、編集フォーム、「今すぐ実行」ボタン。

### 4.2 レイアウト（macOS SwiftUI）

2ペイン構成とし、既存の `HistorySelectionRow` を再利用して全幅クリック領域と最低 36pt の行高を確保する。

- **左ペイン**: タスク一覧（タスク名、状態アイコン/バッジ、スケジュール概要、未確認通知バッジ、直近実行時刻）
- **右ペイン**:
  - 上部ヘッダー: タスク名、状態、スケジュール、ステップ概要、通知設定サマリー、**一時停止／再開**ボタン、**タスク削除**ボタン（確認ダイアログ付き）
  - 下部タイムライン: 実行結果一覧（成否アイコン、日時、判定元 `deterministic` / `nev (信頼度%)`、個別ログ削除ボタン）。選択・展開で各ステップのコマンド・生出力・エラーを表示。

### 4.3 Windows（WinUI3）

- ナビゲーションラベルを「タスク」へ変更し、作成フォーム・「今すぐ実行」ボタンを削除。
- 2ペイン構成でタスク一覧・一時停止／再開・タスク削除・実行履歴表示／個別ログ削除を提供する。

## 5. 実装上の検証計画

- `cargo test -p mikomai-core -p mikomai-adapters -p mikomai-app`（IR バリデーション、スケジュール算出、決定論判定、Nev フォールバック、永続化・個別ログ削除）
- `scripts/generate-bindings.sh` で Swift / C# バインディング再生成
- `scripts/test-contracts.sh` で C# 契約テスト実行
- `swift test`（`mikomai-desktop-mac`）および `dotnet test`（`mikomai-desktop-win/Mikomai.Desktop.Core.Tests`）
- `AGENTS.md` 必須検証: `npm run --silent cli -- chat "F220のVLAN設定方法を教えて" --debug-jsonl`
