# 再構築の実装・検証記録

基準: `a45dba0`。設計は `greenfield_redesign.md` v4、追加棚卸しは
`/Users/kamera25/Desktop/rebuild_findings.md`（2026-10-11）。
添付棚卸しは設計資料であり、実装上の完了判定はソースと検証結果に基づく。

## 実施順と残作業

- D1 / A3: 状態・エラー・イベント・入力DTOの型付け。
  - タスク状態: `TaskState` をRust / UniFFI / Swift / C#に導入。
    保存・CLIのsnake_case状態名は維持。不正な保存状態は復元時に拒否。
  - **未完了**: エラー型、イベントkind/payload、Chat入力のRecord化。
- B1 / B2 / B3: サービス所有の状態、明示的TaskContext、並列テスト。未着手。
- A1 / A2 / A4 / A5: 旧ABI・文字列RPCの撤去、Paths/HostNetwork、エラーコード分岐。未着手。
- C1–C4: ポートと合成ルート、依存整理。未着手。
- E1 / E2 / G1: OS別ブローカー、SurrealDB正本化、Windows CI。未着手。
- C5 / F1 / F2: ワーカー資産・配布整理、旧バイナリ撤去。未着手。
- Windows platform / WinUI、残りのG項目: 未着手。

前の計画の「完了」表示をこの再構築の完了として流用しない。
段階ごとに検証し、機能を維持したまとまりでコミットする。

## 状態型の受入条件

1. 9状態が旧保存形式と往復でき、不正状態を拒否する。
2. Swift / C# / CLIの契約fixtureでイベント列、結果、callback/query復元が一致する。
3. `chat --debug-jsonl` 全行を解析し、内部処理と最終応答status=0を確認する。

ログは `/tmp/mikomai-state-*`、`/tmp/mikomai-rebuild-state.*`。
CLIのモデル未設定経路はMarkdown検索。LLM・実機・UI操作の成功とは扱わない。

### 検証結果（2026-10-11、状態型）

- **合格**: Rustの全状態往復・不正状態拒否、ロック待機後の明示的再開。
- **合格**: Swiftアプリをビルド。Swift / C# / CLIのfixture結果をJSON解析し、
  既存のイベント列・日本語結果・連番・callback/query一致を確認。
- **合格（形式・実行）**: CLI終了コード0、JSONL全7行の入力・agent_event・
  core_responseを確認、最後のstatus=0、連番1–7。
- **不合格（既存回答品質）**: モデル未設定のMarkdown検索はF220資料に加え、
  無関係なCisco資料と資料中の内部向け抽出説明を表示する。
  既存経路の問題として記録し、回答品質・LLM検証の合格に含めない。
- **未検証**: 実機接続、GUI画面操作、Windows実行。

### 公開APIのエラー型

`query/submit/cancel/resume` は `AppError { code, retryable, user_message }`
を返す。UniFFIにも同じErrorCodeを公開し、表示文言から分類しない。
NotFound / InvalidState / Storage / Internalを発生箇所で分類。
Cancelled / Timeout / Unknown / InvalidInputのコードも定義するが、
旧実行系のStringエラーからの移行は未完了（D1全体の完了とはしない）。
保存失敗は自動再試行不可。終端状態のcancelはInvalidState。
Runtime初期化失敗時にはqueuedタスクを登録しない。

- **合格**: Rustの不存在・終端状態のcancel/resume・文言変更時のcode保持。
- **合格**: Swift / C#も不存在cancelでNotFound、retryable=false、非空messageを確認。
  `/tmp/mikomai-test-rebuild-errors` の3言語fixture結果は既存契約と一致。
- **合格（形式・実行）**: `/tmp/mikomai-rebuild-error.jsonl` 全7行を解析し、
  入力・agent_event・連番・最終status=0を確認（CLI終了コード0）。
- 回答品質の既存問題、LLM・実機・Windows未検証は前項と同じ。

### TaskContextの境界伝播（B2）

タスクID・キャンセル・実行枠の3つの `thread_local!` を撤去。
`TaskContext { id, cancel, engine, slot }` をsubmit/run、spawn_blocking、
同期run→別スレッドblock_onの境界で明示的に渡す。
旧callbackの引数を移行する間だけ `tokio::task_local!` からアクセスする。
ロック待機・実行枠の再取得はContextのengineを使い、グローバルengineに
別タスクを探しに行かない。InferenceQueueはstaticからService所有に変更。

- **合格**: 4ワーカー・20並行タスクでyield、blocking、同期→非同期を往復し、
  ID・個別キャンセル・engine・実行枠が混ざらず、scope終了時に復元される。
- **合格**: API4試験とScheduler3試験（標準の並列設定）。
- **合格**: `/tmp/mikomai-test-rebuild-context` のSwift / C# / CLI契約。
- **合格（形式・実行）**: CLI終了コード0、
  `/tmp/mikomai-rebuild-context.jsonl` 全7行・内部処理・最終status=0。
- **未完了**: Service / Engine / llamaのグローバル互換インスタンスの撤去（B1）、
  callback自体へのContext引数化、全テストの環境依存撤去（B3）。
  LLMキャンセルの実モデル検証、実機・Windows検証は未実施。
  debug_traceの同期C callback用thread_localはまだ残る。
