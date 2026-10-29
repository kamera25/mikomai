# 再構築の実装・検証記録

基準: `a45dba0`。設計は `greenfield_redesign.md` v4、追加棚卸しは
`/Users/kamera25/Desktop/rebuild_findings.md`（2026-10-11）。
添付棚卸しは設計資料であり、実装上の完了判定はソースと検証結果に基づく。

## 実施順と残作業

- D1 / A3: 状態・エラー・イベント・入力DTOの型付け。
  - タスク状態: `TaskState` をRust / UniFFI / Swift / C#に導入。
    保存・CLIのsnake_case状態名は維持。不正な保存状態は復元時に拒否。
  - 公開APIのエラー型を導入（旧実行系のStringエラーは移行途中）。
  - Chat入力: version付きChatRequestと役割付き履歴・添付enum・機器Recordを導入。
  - イベントkind: TaskEventKindをRust / UniFFI / Swift / C#へ導入。
  - イベント本文: version 2のpayload enum / Recordを導入。
  - **未完了**: エラー型の全層適用、Choice/Resumeなど最終結果の型付け、旧callback変換撤去。
- B1 / B2 / B3: TaskContextの境界伝播、推論・Service・Engineのインスタンス化を実施。
  アプリテストのDB領域を分離し、標準並列実行を確認。callback引数化、
  環境変数・共通fixtureの完全分離、CIの直列制限撤去は未完了。
- A1 / A2 / A4 / A5: モデル・機器catalogとnetwork policyの13種を型付きQueryへ移行。
  移行した文字列RPCの分岐を撤去。旧ABI、残りのRPC、Paths/HostNetworkの移行は未完了。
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

### 推論状態のインスタンス化（B1 / F3）

llama.cppのMODEL_PATH / INFERENCE_CONFIG / LAST_STATS / VISION_CONFIG /
CANCEL_INFERENCEと固定WORKERを撤去。`LocalInference` が設定・キャンセル・
モデルパス・統計・Vision・専用ワーカーを所有し、Serviceが保持する。
Cloneは同じ推論インスタンスを共有し、Defaultは独立したインスタンスを作る。
モデル解放用のunloadと、最後の所有者のDropによるワーカー終了・joinを追加。
推論例と実モデルcanonicalization試験もインスタンス経由に切替。
Apple側のstatic CANCELLEDも撤去し、セッション/Serviceのキャンセル信号を使う。

llama.cppのライブラリ自体はプロセス内で一度しか初期化できない。
`NativeLifetime` はその初期化と終了順序だけを管理する。モデル・設定・
キャンセル・KVキャッシュは保持しない。終了時は弱参照から生存ワーカーを
終了させ、モデルとcontextを解放してからライブラリを終了する
（モデル初期化後にatexitを登録し、MetalのC++静的デストラクタより先に実行）。
このライブラリ寿命管理はService / Engineの互換singletonとは区別する。

- **合格**: ワークスペース全ターゲットの型検査。
- **合格**: llama.cpp単体10件（設定・Vision・キャンセル・統計分離、Drop/join含む）。
- **合格**: Apple単体5件（1件は実モデル環境が必要でignore）。
- **合格**: アプリ64件、5件ignore。まだ既存の環境ロックと直列実行を使用。
- **合格**: `/tmp/mikomai-owned-real.log` の実GGUFモデル試験。
  未ロードインスタンスは別モデルを参照せず、別インスタンスのcancelが波及せず、
  設定と統計が分離し、unload後に別インスタンスへロードできる。
- **合格**: `/tmp/mikomai-owned-vision.log` の実画像2試験。
  赤/青画像の回答と大画像の非クラッシュを確認。大画像TFTP試験は転送実行の証明ではない。
- **合格**: `/tmp/mikomai-test-rebuild-owned-llm-contracts` のSwift / C# / CLI契約。
- **合格**: 実モデルCLI終了コード0、JSONL全453行の連番と内部推論、
  最終status=0。回答のAccess/Trunk設定と出典をF220資料と照合。
  `/tmp/mikomai-rebuild-owned-llm-model.jsonl` / `.stderr`。
- **合格（形式・実行）**: モデル未設定CLIのJSONL全7行・内部処理・最終status=0。
  `/tmp/mikomai-rebuild-owned-llm-markdown.jsonl` / `.stderr`。
  この経路の既存回答品質問題は未解決。
- **未完了**: Service / Engine共有互換経路の撤去と各呼出元への明示的ハンドル化。
  Windows実行、Apple実モデル回答、GUI画面操作、実機は未検証。

### サービスとEngineの所有権（B1 / B2 / B3）

RustのSERVICE / ENGINE singletonを撤去。UniFFIのMikomaiServiceとCLIが
独立したEngineを作り、EngineがService・runtime・タスク・listenerを保持する。
legacyInvokeはサービスのメソッドへ移動し、所有者のscope内で実行する。
macOSはアプリが保持する同じサービスへsubmit/cancel/resume/互換操作を送る。
監視の保存・実行callbackには弱い所有者を渡し、通知listenerは実行中保持する。
Serviceの最終解放は背景runtime上でも安全に行い、UniFFIの解放はtaskをcancelし
listenerと監視schedulerを解除する。

旧callbackの所有者アクセスはTaskContext経由の互換関数として残る。
operationと推論キャンセル監視のspawnにもContextを伝播し、root互換scopeの
キャンセルchannelは仕事の完了まで保持する。C ABI / 文字列RPC撤去は未完了。

- **合格**: workspace全targetのcheck。
- **合格**: アプリ67試験、5件ignored。直列・標準並列の両方で通過。
  各試験が専用DBのServiceを保持。背景処理の終了待ちがあってもDBを取り合わない。
  2つのEngineのjournal/listener/推論設定/キャンセル分離、入れ子scope復元、
  asyncスレッド上の最終解放、spawnへのchannel保持を検証。
- **合格**: 再生成したSwift / C# / CLI契約。独立サービスから別所有者のtaskを
  cancelするとNotFoundになる。イベント列・日本語結果・callback/query復元も一致。
- **合格**: 実モデルVisionの2試験。画像のnative ABI経由処理と大型画像decodeを確認。
- **合格（形式・実行）**: モデル未設定CLIのJSONL全7行、連番、内部event、最終status=0。
  既存のMarkdown回答品質の不合格は継続（この改修の合格には含めない）。
- **合格（実モデル）**: F220 CLIのJSONL全453行を解析。queued/running/completed、
  llm_request/llm_response、連番、最終status=0を確認。Access/Trunkの設定templateと
  正しい2資料の出典を確認。内部抽出指示・無関係なCisco資料は表示されない。
- ログ: `/tmp/mikomai-owned-service-*`、契約fixtureは
  `/tmp/mikomai-test-owned-service-contracts-final`。
- **未完了**: callback引数化、環境変数を使う旧試験のlock撤去、appの具体adapter依存、
  OS別broker、Windows実行、実機・GUI操作。独立serviceが同じcanonical DBを使う
  場合の排他は既存brokerに依存し、E1/E2の検討事項として残る。

### Chat入力のRecord化（A3 / D1）

Command::ChatはChatRequestを受け取り、履歴はHistoryEntry(role,text)、
添付はChatAttachment::Text(name,text) / Image(name,mime_type,data)、
公開機器情報はRegisteredDevice(id,hostname,ip,device_type)を使う。
画像はUniFFIのbytesとして渡し、Swiftでのbase64 / JSON生成を撤去。
履歴はUIでターン選択したRecordを渡し、Rust内の旧callback向け変換だけが
従来の履歴文字列を作る。ChatRequest.version=1、未知version・NUL・不正画像・
画像数/合計容量・テキスト容量をタスク登録前にInvalidInputで拒否。

- **合格**: workspace全targetのcheck、アプリ70試験の標準並列実行（6件ignored）。
  マルチライン履歴・日本語添付・機器metadata・画像bytesの保持と、
  入力拒否時にタスクを登録しないことを検証。
- **合格**: Swift / C#の型付きChat送信、画像bytesのInvalidInput、正常Chat完了、
  Swift / C# / CLIの既存イベント列・callback/query一致。
- **合格（実モデル）**: 型付きChatRequestに赤い画像を渡すVision試験。
  queued→stream→completed、画像の色が「赤」と回答されることを確認。
- ログ: `/tmp/mikomai-chat-record-*`。
- **未完了**: app内部の旧native chatは文字列を受け取るため、legacy_argsに
  履歴・添付・機器情報の変換を隔離。A1で旧callback/ABIを撤去する際に消す。
  TaskEventのkind/payload、Paths、層ごとのエラー型は引き続き未完了。

- **合格（最終Swift）**: ChatHistoryPolicy / VisionAttachment / TaskContractの9試験。
  画面側のJSON添付encoderを削除した最終コードでappもビルド。
- **合格（必須JSONL・実モデル）**: F220質問の全453行を解析し、連番・
  queued/running/completed・llm_request/llm_response・最終status=0を確認。
  Access/Trunk templateと正しい2資料の出典を確認。内部指示・Cisco資料は出ない。

### イベント種類の型付けとversion検証（A3）

TaskEvent.kindはTaskEventKind enumを使い、ライフサイクル・stream・承認要求・
内部診断の既存語彙を明示する。Engineの状態更新と完了イベントもenumで扱う。
CLIは内部診断の種類を型へ変換してから正本に記録する。未定義の種類を任意の
状態イベントとして保存しない。Swift / C#の契約exportのみで安定wire名に変換する。
serialized kindのsnake_caseとversion=1は維持し、保存DTOのDeserialize時に
未知の種類・未知versionを拒否する。

- **合格**: workspace全targetのcheck、アプリ72試験の標準並列実行（6件ignored）。
  全種類の一意wire名・serde往復、未知名/未知versionの拒否を確認。
- **合格**: 正本DBからSnapshot/Eventを復元する実経路。
  保存イベントの種類・versionを未定義に変えた場合、queryはStorage errorを返す。
- **合格**: 再生成したSwift / C# / CLI契約。イベント列・連番・日本語結果・
  callback/query復元は従来fixtureと一致。Swiftアプリもビルド。
- **合格（形式・実行）**: モデル未設定CLI全7行をJSON解析し、入力・内部event・
  連番・最終status=0を確認。既存Markdown回答品質の不合格は継続。
- ログ: `/tmp/mikomai-event-kind-*`、契約fixtureは
  `/tmp/mikomai-test-event-kind-contracts`。
- **未完了**: TaskEvent.payloadのRecord化。stream/debug/operation_planの旧prefixと
  JSON本文はまだ残る。A3の全体完了とはしない。

- **合格（必須JSONL・実モデル）**: F220質問の全453行を解析し、連番・
  queued/running/completed・llm_request/llm_response・最終status=0を確認。
  Access/Trunk templateと正しい2資料の出典を確認。内部指示・Cisco資料は出ない。

### イベント本文のRecord化（A3）

TaskEvent.payloadはTaskEventPayload enumへ移行。Lifecycle / Stream / LockWait /
Progress / Diagnostic / Approval / Response / Dataの本文を区別する。
DeviceLockWait、AgentProgress、DiagnosticRecord、ToolObservation、ApprovalRequestを
公開Recordにする。可変の診断・操作引数はStructuredValue（null/bool/string/
i64/u64/f64/array/map）の再帰型で保持し、UniFFI上でJSON文字列を渡さない。
診断時刻も保持する。旧C callbackのJSON/prefixはapp境界で一度だけ変換する。

SwiftのChatイベント処理はpayloadのcaseを直接選び、JSON解析とdebug/approval/
progress prefix判定を削除。進捗を回答本文へ混ぜない。承認画面は型付きplanと
argsを直接使い、待機判断はLockWait recordで行う。CLIは公開レコードから
従来の診断JSONLを作る。診断表示のJSON exportは表示用の再エンコードのみ。

保存TaskEventはversion=2。version 1 / 未知version / kindと本文の不一致を
復元時にStorage errorとして返す。旧イベントの取込は追加しない。
CLI診断JSONLと契約summaryのversion=1は別の形式であり、その語彙は維持する。

- **合格**: workspace全targetのcheck、アプリ74試験の標準並列実行（6件ignored）。
  prefix境界のdecode、進捗・承認messageの分離、入れ子値・null・u64最大値・
  日本語の保持、本文とkind不一致の検出を確認。
- **合格**: Swift / C# / CLIの従来イベント列・callback/query復元契約。
  追加fixture `contracts/fixtures/task-payloads.json` のstream/progress/lock/
  diagnostic/approvalを実際にSwift・C#へ送信し、型付き本文の値を確認。
  Swiftアプリもビルド。
- ログ: `/tmp/mikomai-event-payload-*`、契約fixtureは
  `/tmp/mikomai-test-event-payload-contracts-final2`。
- **未完了**: Choice/Resumeなどの最終結果はSnapshot.resultの旧表現が残る。
  旧C ABI、thread-local診断callback、Stringの内部エラーも残る。
  A1/D1の移行で旧文字列変換と業務結果のprefixを撤去する。

- **合格（正本DB）**: 本文型の不一致、version 1・未知versionを保存した場合の
  query実経路でStorage errorを確認（`event-payload-recovery.log`）。
- **合格（必須JSONL・実モデル）**: 最終コードのF220質問全453行をJSON解析。
  連番・queued/running/completed・llm_request/llm_response・最終status=0、
  Access/Trunk templateと正しい2資料の出典を確認。内部指示・Cisco資料は出ない。
- **合格（形式・実行）**: モデル未設定の全7行をJSON解析し、入力・内部event・
  連番・最終status=0を確認。既存Markdown回答品質の不合格は継続。

### カタログ・network policyの型付きQuery（A2 / A5）

Query / QueryResponseにModelPresets・DeviceCatalog・CanonicalDeviceId・PublicIp・
CpuCommand・CpuUsage・ArpCommand・InterfaceCommand・PingParse・PingArguments・
NetworkError・DiagnosticHost・DryRunを導入。カタログ・ping引数・宛先metadataは
専用Recordを使う。機器出力エラーと宛先解決結果をenumで返し、Swiftは文字列の
kind/errorを照合しない。Yamahaの不正LAN指定はAppError.InvalidInputとして返す。
TaskのQueryもQueryResponse::Taskで返し、クライアントのsnapshot取得を明示する。

Swiftの該当RustPolicy.call / JSONDecoder / op辞書を撤去し、サービスのQueryを
直接呼ぶ。移行した13個のnative_features.query分岐も削除する。
登録機器の宛先解決はnative tool実行とtyped Queryで同じロジックを使う。
Rust内の既存ping/driver政策のJSON値変換は残るが、外国語ABIには渡さない。

- **合格**: workspace全targetのcheck、アプリ74試験の標準並列実行（6件ignored）。
- **合格**: Swift app build、ModelPreset / DeviceTypeCatalog / NetworkUtility /
  InterfaceObservation / OperationWorkflow / TaskContractの19試験。
  全driver ID、別名、検索、public IP、ping引数・数値範囲、CPU、ARP、LAN指定、
  宛先解決、dry-run gateを型付きQueryの実呼び出しで確認。
- **合格**: Swift / C#でカタログ・ping解析/引数・機器エラーenum・InvalidInputを確認。
  従来のSwift / C# / CLI契約のイベント列・日本語結果・callback/query復元も一致。
- **合格（必須JSONL・形式/実行）**: CLI全7行を解析。入力・内部agent_event・
  連番・最終status=0と非空textを確認。モデル未設定の既存Markdown回答品質は
  不合格のまま。今回の変更は純粋Queryであり、LLM/実機の新しい成功は主張しない。
- ログ: `/tmp/mikomai-policy-query-*`。
- **未完了**: 旧native_queryのstore/connection/sessions/credentials/native_tool/
  operation_prepare/legacy_locations、旧C ABIのmodel lifecycle等。
  HostNetworkPort、PathsPort、app→adapterの依存整理、Windows動作も未完了。

### 接続metadataと編集・保存の型付きAPI（A2 / A3 / D1）

ConnectionRecord / ConnectionPolicy / ConnectionIssueCodeを導入。LoadConnections、
ConnectionPolicy、SelectConnectionType、ApplyCredentialFlags、SaveConnectionInList、
RemoveConnectionFromListとSaveConnections commandでSwiftの接続編集・正本保存を
型付きAPIへ移行。旧connection / connection_select_type / credential_flags /
connection_save / connection_removeのJSON RPC分岐を削除。
パスワード本体をmetadata recordに含めず、任意のpresence booleanだけを受け取る。
保存前にUUID・重複ID・名前/宛先/port等を検証しInvalidInputで拒否する。

- **合格**: workspace全targets check、app75試験（6件ignored）の標準並列実行。
  独立サービスの実ストア往復、無効/重複入力の拒否と既存metadata保持、
  password fieldのdeserialize拒否を確認。
- **合格**: Swiftアプリビルドと接続編集・全driver・専用DB保存/読込・
  TaskContractの12試験（別プロセス再開試験はdisabled）。
- **合格**: C#でtelnet port/driver、任意presence flags、InvalidInput、
  typed SaveConnections/LoadConnectionsの実DB往復、既存TaskContract一致。
  C#のrecord項目名との衝突を避け、一覧取得はLoadConnectionsとした。
- **合格（必須JSONL・形式/実行）**: 専用DB・モデル未設定の全7行を解析。
  cli_request・内部agent_event・連番・最終status=0・VLAN textを確認。
  既存Markdown回答の内部指示/Cisco資料混入は品質不合格のまま。
  共有DBを使った最初のCLIはrunning後に待機が続いたため終了し、専用DBで再検証。
- ログ: `/tmp/mikomai-connection-*`。
- **未完了**: sessions/settings/credentials/native_tool/operation_prepare等の
  文字列RPC、async task失敗の内部String表現、旧C ABI、OS/port/dependency整理。

### 会話履歴の編集・正本保存の型付きAPI（A2 / A3）

SessionStateRecord / SessionRecord / SessionMessageRecordと進捗・観測結果の専用
Recordを導入。役割はChatRole enum、編集操作はSessionEdit enum。
LoadSessions / EditSessions / SaveSessionsでSwiftの会話管理と正本保存を移行。
旧sessions JSON RPCと文字列action分岐を削除した。
会話・message・進捗・観測のIDと、選択中会話の参照・重複を保存前に検証する。
UUID表記の大小文字を同一IDとして扱い、最後の会話削除時は新規会話を作る。
日付は従来のreference-date秒数を専用f64 fieldで保持する。

- **合格**: workspace全targets check、app76試験（6件ignored）の標準並列実行。
  改名時の本文保持、UUID大小文字の同一性、最後の会話削除、不正保存の拒否。
- **合格**: Swiftアプリビルド、会話管理・接続編集・正本保存・契約の16試験。
  日本語/改行/引用符、進捗ID・観測結果・command・関連session/message ID・
  historical flag・添付名・日付の保存/読込後の全フィールド一致を確認。
- **合格**: C#で型付き改名と保存/読込、進捗・観測の入れ子を確認。
  既存TaskContract結果も一致。
- **合格（必須JSONL・形式/実行）**: モデル未設定・専用DBの全7行をJSON解析。
  入力/内部agent_event/連番/最終status=0/非空VLAN textを確認。
  既存Markdown回答品質は不合格のまま、LLM・実機の新しい成功は主張しない。
- ログ: `/tmp/mikomai-session-*`。
- **未完了**: settings/credentials/native_tool/operation_prepare/legacy_locationsの
  文字列RPC、旧C ABI、残りのD1・port/依存/Windows対応。

### 設定・旧データ所在確認の型付きAPI、汎用保存RPC撤去（A2 / A3）

SettingsRecordとRuntimeLlmBackend enumを導入。既定値はRustで定義し、
LoadSettings / SaveSettingsでSwiftの正本設定保存・読込を移行。
LegacyLocations queryで旧ディレクトリの所在を専用listとして返す。
CLIのモデル設定とdevicesの読込もtyped Queryへ移行した。
store_load/store_save/legacy_locationsのJSON RPC分岐、Swift NativePersistence、
未使用RustPolicy.call/objectを撤去。正本のcollection名をUIから渡さない。
NaN/Infinityは保存タスクの登録前にInvalidInputで拒否する。

- **合格**: workspace全targets check、app78試験（6件ignored）とCLI6試験。
  部分設定の既定値、backend enum、console port、secret field拒否、不正数値拒否。
- **合格**: Swift app build、設定・接続編集・正本保存・TaskContractの12試験。
  最終ヘルパー削除後もビルドし、別プロセスで会話/接続/設定を再読込する1試験。
- **合格**: C#で全25設定fieldの保存・読込後の一致、不正数値のInvalidInput、
  旧データ所在確認のresult型。C#が保存した接続をCLI devices --jsonで読込。
- **合格（必須JSONL・形式/実行）**: 最終変更後の専用DB、モデル未設定の全7行を
  JSON解析。入力・内部agent_event・連番・status=0・VLAN textを確認。
  既存Markdown品質の不合格は継続、LLM/実機/Windowsの新しい成功は主張しない。
- ログ: `/tmp/mikomai-settings-*`。
- **未完了**: credentials/native_tool/operation_prepare等の実行RPC、
  旧C ABI、PathsPort/HostNetworkPort、async内部Stringエラーと残りの全体計画。

### NDP・経路取得のHostNetworkPortへの集約（A5 / C3、部分実装）

coreにHostNetworkPort / HostNetworkRequest / RouteScope / HostNetworkObservationと
HostNetworkErrorを導入。Serviceがportを保持し、テストで差し替え可能にした。
MacのNDP・default/destination/table経路取得はadapterの固定capabilityとして実装。
Swiftはtyped HostNetwork queryを使い、OS command pathと文字列scopeを持たない。
native tool実行も同じportを使う。exit code/stdout/stderr/command/succeededを
個別に返し、process failureを成功として包み直さない。

- **合格**: workspace全targets check、app79試験（6件ignored）、adapterの
  固定command・IPv6・不正destination拒否1試験。差替えportの非0終了codeと
  stdout/stderr保持、InvalidInput分類も確認。
- **合格**: Swift app build、実Macの経路表・NDP、入力拒否、保存と契約の6試験。
  NDP実行はこの環境で約25秒。timeout/cancellationは今後の実行port整理で扱う。
- **合格**: C#で実Macの経路表とInvalidInputを確認、既存契約も一致。
- **合格（必須JSONL・形式/実行）**: 基本F220全7行、定型経路全5行、
  自然文next-hop全5行を解析。連番・status=0・内部処理を確認。
  定型/自然文とも1回の観測であり、実測outputが回答に含まれる。
  自然文next-hopはAgent mode、destination=8.8.8.8で実経路を取得。
  基本質問の既存Markdown品質不合格は継続。
- **合格（Swift実経路）**: LocalRoutingChecksを型付きsubmit/query/listenerへ更新。
  旧tool callbackを呼ぶ前提は現在のCompatibility層に合わず、旧検証は失敗した。
  現APIで4つの定型/自然文入力の1回の観測、callback/queryのseq一致、
  streamと最終結果の一致、実測根拠と最終回答の一致を確認。
  検証スクリプトの古いmodule-map参照と未検出test名も修正。
- ログ: `/tmp/mikomai-host-*`。実経路は`route-integration-typed.log`。
- **未完了**: WindowsのHostNetworkPort、Ping/Trace/TCP/interface/serialの集約、
  platform crate・合成ルートへの移動、PathsPort。C3全体は未完了。

### 未使用レガシー実装の撤去（利用元調査に基づく削除）

現在の製品・CLI・現行ワーカーから参照されない試作アダプターを撤去。
FileAuditLog、JSONファイルRepository/GraphStore、DeviceAdapter/JsonDeviceRegistry、
PythonAdapter、StaticSearch、試作Reporter/Memory、未使用Inference wrapperと
EchoPlanner/RecordingHistoryを削除した。利用中のSurrealDB保存、WorkerClient、
FnInference、CLIのRepository/Reporterは維持する。
旧netmiko_wrapper.pyと専用spec/testを削除し、資料を現行device-workerへ更新。
CLIの未使用crate_boundaryライブラリも撤去。

未使用Swift互換関数12個とcallback型、旧JSON機器インポート、未使用model_chat、
旧chat/chat_with_paths C入口と既定パスhelper、承認済み操作の同期/非同期C入口と
専用operation_workerを撤去。文字列bridgeの利用元がない8分岐と到達不能な
重複execute分岐を削除した。監視の無視されていたSwift tool callback引数も撤去。
FTP/TFTP実転送・非同期実行・二重実行拒否の検証は現行の共通処理で維持し、
資料検索の検証も旧C入口から共通処理へ変更した。

- **合格**: workspace全targets check、Rust281試験
  （core152 / adapters47 / app76 / CLI6、ignored9）。最終chat入口削除後も
  app76試験を再実行して合格。
- **合格**: Swiftアプリbuild、実測route/NDPと入力拒否3試験。
  専用DBでTaskContractと正本保存2試験も実行して合格。
  別プロセス再読込試験は今回の範囲では未実行。
- **合格**: C#現行契約、配布済み現行device-workerの
  config_validate/config_convert/nwdiag_render。
- **CLI形式合格 / 回答品質不合格**: 必須F220質問7行を全行JSON解析し、
  連続seq、内部agent_event、最終status0・本文ありを確認。
  モデル未設定のMarkdown fallbackが内部指示や対象外資料を出す既存問題は残る。
- ログ: `/tmp/mikomai-unused-*`。
- **未完了**: 利用中の旧API/互換bridgeの型付き移行、残りの再構築計画。
  この削除だけでA1や計画全体を完了とはしない。

### モデル設定・状態の型付きAPIと旧モデル入口撤去（A1 / A3 / A5、部分実装）

ConfigureModel commandにbackend、GGUF path、推論値、Vision/projectorを集約。
ModelStatus queryはbackend、readiness enum、optional path/reasonを返す。
不正な範囲・NaN/Infinity・NUL path・AppleへのGGUF指定・projectorなしVisionを
タスク登録前にInvalidInputで拒否する。モデルの処理はblocking workerで行い、
サービスごとのFIFOを受付時に予約して、設定変更・読み込みの順序を保証する。
待機中のキャンセルは後続設定を妨げない。

Swiftのモデル準備・設定・表示をNativeModelへ移行し、文字列先頭による
成功判定を撤去。チャット自動読み込みの失敗時は、その要求をエラーで終了する。
モデル設定中のtask IDをキャンセル操作へ接続した。Swift旧モデル関数6個、
Rustの同名C入口6個と文字列bridge分岐を撤去。CLIのload helperもRust実装を
直接呼ぶ形に変更した。未使用MikomaiFFIBridgeモデルhelperも撤去。
実機・図生成検証コードのモデル準備を現APIへ更新し、残存していた旧
資格情報型/UserDefaults接続読込を正本接続Queryへ変更した。

- **合格**: workspace全targets check、app79試験とCLI6試験（app6件ignored）。
  不正入力、未ロード・読み込み失敗、サービス間の推論設定/選択の分離、
  設定16件の受付順・待機中1件キャンセル・最後の値の反映を確認。
- **合格**: Swift app build。単一所有者のModelRuntimeTestsで不正値、
  missing model、実GGUF読み込み、readiness/path/UI表示を確認。
  TaskContractと正本保存の2試験も別の実行で合格（別プロセス再読込はskipped）。
- **合格**: C#のモデル設定・ModelStatus・NaN拒否/InvalidInputと既存契約。
- **合格**: 実GGUF + mmprojをConfigureModelで準備し、typed ChatRequestの
  画像入力から赤い四角の認識、Streamイベント、最終Completedを確認。
- **合格**: 最終タスク実行境界で必須F220質問の実モデルJSONL453行を全行解析。
  入力backend=local_model、連続seq、llm_request/response、status0、
  Access/Trunkと対応する実資料の出典を確認。内部指示の露出なし。
  最終Swift公開変換後の追加Markdown検証7行も形式合格。
  Markdown fallbackの既存品質問題は不合格のまま。
- 実機InterfaceChecksとNetworkDiagramChecksは型検査を実施。
  今回は実機接続・図のUI描画の再実行は行っていない。
- **発見した未解決の保存問題**: Swiftの複数suiteで同じDBを複数サービスから
  開くと、broker所有者終了後に後続タスクがcanonical store owner unavailableで
  結果保存に失敗する。再現ログは`model-swift-verified.log`。
  単一所有者の製品経路の合格で、この並行所有の問題を解決したとは扱わない。
  次に保存接続/owner/runtimeの寿命を明示して修正・再現検証する。
- ログ: `/tmp/mikomai-model-*`。
- **未完了**: 監視/履歴/計画/チャットの旧API移行、保存owner寿命、
  内部エラー型・port/合成ルート/Windows対応を含む再構築計画の残り。


### 正本DBの所有者終了と接続の引き継ぎ（B1 / E1 / E2、部分実装）

前節のSwift複数サービスでの保存失敗を修正。接続はDBの場所と取得した所有権を
保持し、送信前の接続失敗時だけ正本DBを再度開く。最初の所有者が終了しても、
残ったサービスは保存済み設定・タスクを読み出し、新しい結果を保存できる。
所有権を引き継いでも、別サービスのタスクのキャンセル権限は移さない。

broker終了時は新規受付を止め、受付済み要求を終えてDB接続を解放する。
Serviceは所有するRuntimeを終了処理スレッドへ移し、DBの後処理を待ってから
終了する。補助ファイルの所有ロックはRuntime終了まで保持し、RocksDBの
ファイル後処理と次の接続の競合を防ぐ。プロセス全体のServiceやRuntimeは追加しない。
送信後の応答喪失・期限超過はunknownとして返し、書き込みの再送は行わない。
異常終了で残ったexecuting操作と承認はunknownへ移し、再claimを拒否する。

- **合格**: workspace全targets check、関連Rust135試験
  （adapters49 / app80 / CLI6、ignored10）。同一プロセスの連続2回の所有者交代、
  fixture子プロセスの異常終了後の読み出し・更新・操作再実行拒否、
  書き込み送信後の応答喪失でDB再open/再送しないことを確認。
  制限内の最初の試験はSIGABRTしたため、ローカルソケットを許可した実行で全件を再検証。
- **合格**: Swift app buildと独立した所有者解放試験。実際のUniFFI handle解放後に
  新規タスクがCompletedとして保存され、元のタスクもCompletedとして読める。
- **合格**: C#モデル/状態・入力拒否と既存のタスク契約。
- **合格**: 元のSwift複数suite再現ケース（ModelRuntime / TaskContract / 正本保存）を
  最終修正後に専用DBで再実行。実GGUFを含め3件合格、別プロセス再読込1件はskipped。
- **合格**: 必須F220質問を実モデルで実行し、JSONL453行すべてを解析。
  単一task ID、連続seq、local_model、llm_request/response、最終status0、
  Access/Trunkとそれぞれの実資料の出典、内部指示が露出しないことを確認。
  Markdown fallbackの既存品質問題は今回の修正対象外で、未解決のまま。
- ログ: `/tmp/mikomai-store-*`。
- **未完了**: Windowsの共有ストア経路、残存旧APIの移行・削除、
  内部エラー型・port/合成ルートなど再構築計画の残り。


### 実行方式判定の型付きQueryと旧TCP入口撤去（A1 / A3 / A5、部分実装）

チャット送信前の実行方式判定をQuery::Dispatchへ移した。入力はmessageと公開の
機器名/IP配列、出力はWorker / FastRouter / Agentのenum。判定ポリシーはcoreの
共有実装を維持し、SwiftはRegisteredDeviceのJSON生成、CString変換、
文字列によるagent判定を行わない。問い合わせ失敗は要求をエラーで終了する。
Rust旧mikomai_dispatch_mode、bridge分岐、Swift互換関数を撤去。

SwiftのMikomaiFFIBridge.testTCPとdispatchModeには利用元がなく、これらも撤去。
TCP確認の旧C入口mikomai_test_tcp_connection、文字列bridge分岐、Swift互換関数と
結果文からlatencyを推測する処理を削除した。利用中のCLI/native executionの
共通TCP実装は維持し、成功/接続拒否/空host/port0を直接検証する。

- **合格**: workspace全targets check、app80試験・CLI6試験（ignored6）。
  文書質問、機器の自然文問い合わせ、定型trace、複合依頼のQuery判定と共通TCPを確認。
- **合格**: Swift/C# bindings再生成とC#現行契約。
  両言語で3種類のDispatchModeを実際のUniFFI経由で確認。
- **合格**: Swiftアプリbuildと最終NativeDispatch helper/TaskContractのFFI検証。
- **合格**: 最終変更後の必須F220実モデルJSONL453行を全行解析。
  単一task ID・連続seq・内部llm_request/response・status0、Access/Trunkと
  対応する実資料の出典を確認し、内部指示の露出なし。
  CLIは新QueryのUI用途を通らないため、その動作はRust/Swift/C#の契約検証で確認。
  実機接続・UI操作は今回の移行で再実行していない。
- 削除した旧入口名・未使用Swift helperのコード参照は0件。
- ログ: `/tmp/mikomai-dispatch-*`。
- **未完了**: 利用中の監視/履歴/計画/チャットの旧API、
  CLIの具象依存とポート/合成ルート、内部エラー型、Windows対応など計画の残り。


### 履歴一覧・削除の型付きAPIと旧入口撤去（A1 / A3 / A5、部分実装）

Query::AgentTasksはAgentTaskSummaryの配列を返す。状態はPending / Running /
AwaitingApproval / AwaitingInput / Completed / Failed / Unknownのenum、件数はu64。
Swiftの一覧JSONDecoderと文字列による状態判定を撤去し、元の日時順を維持する。
一覧処理は対象Serviceを明示して正本を読み、暗黙のtask contextへ依存しない。

単件・全件削除をDeleteAgentTask / DeleteAllAgentTasks commandに変更。
不正UUIDは登録前にInvalidInputで拒否する。削除の完了・失敗をjournalに保存し、
agent履歴だけを更新してscheduledタスクは保持する。agent集合の型が不正な場合は
削除を失敗させ、元のデータを残す。Swiftは完了を待ってから再読込し、失敗時は
行を消さず履歴画面にエラーを表示する。削除前に取得した古い非同期一覧が
削除後の画面へ戻らないよう、更新世代を確認する。
Rust旧list/delete/delete_allの3入口・bridge分岐とSwift互換関数を削除。

- **合格**: workspace全targets check、app81 / CLI6試験（ignored7）。
  型付き一覧・単件/全件削除、不正ID拒否、agent集合不正時のStorageエラーと
  データ保持を検証。追加の失敗CommandもFailedとして保存され、別Engineから
  読めることを確認。最初の異常終了は試験が内部collectionへ公開save_documentを
  使っていたためで、内部fixture保存へ修正後に全試験を再実行。
- **合格**: Swift app build、履歴表示・型付き履歴契約15試験。
  Rustが専用DBへ保存した同一fixtureをSwift/C#で読込み、全7状態・日本語・
  日時順・件数、単件削除、全件削除後も削除Commandの記録が残ることを確認。
  履歴行は引き続き既存HistorySelectionRowを利用する。
- **合格**: C#履歴fixtureと既存タスク/モデル/保存契約。
- **合格**: 必須F220質問の実モデルJSONL453行を全行解析。連続seq・単一task ID・
  内部llm_request/response・最終status0、Access/Trunkとそれぞれの資料出典、
  内部指示の露出なしを確認。履歴一覧/削除はCLI質問だけでは通らず、上記契約で検証。
- 履歴画面の実クリック・エラー表示の目視確認は未実施。
  Markdown fallbackの既存回答品質問題も未解決。
- ログ: `/tmp/mikomai-history-*`。
- **未完了**: 履歴詳細と操作監査のJSON入口、監視/計画/チャットの残存旧API、
  port/合成ルート・内部エラー型・Windows対応など再構築計画の残り。


### 履歴詳細・操作監査の型付きQueryと旧入口撤去（A1 / A3 / A5、部分実装）

AgentHistory queryはsummary、initial_prompt、型付きイベント配列を返す。
Started / GoalSet / Decision / Action / Result / Observation / State / Approval /
Finished / Otherのpayloadを定義し、動的な診断値だけをStructuredValueで保持する。
過去イベントの読み取りと状態名のalias、JSON文字列で保存された進捗の変換は
Rustのhistoryモジュールで行う。最初の空白でない開始/目標を再実行の依頼に使い、
なければ保存済みgoalを返す。未知イベント、無効な日時、u64::MAXを失わない。
無効UUID・未登録ID・不正な正本をInvalidInput / NotFound / Storageで区別する。
正本のagent集合・tasksルートの型を読込時に検査する。

OperationAudit queryは整合性を検証した最大500件の型付き記録を返す。
操作種別をenum、detailsをStructuredValueにし、秘匿化とintegrity_hashを維持。
Swiftは履歴JSONの解釈と進捗JSONの再解釈を行わず、型付きpayloadを表示へ変換する。
監査も型付き記録から表示する。診断値のJSONは出力形式としてだけ使用する。
Rust旧history/audit_list入口、bridge分岐、Swift互換関数を撤去。
利用元のないSwift進捗prefix/parserも削除した。

- **合格**: workspace全targets check、app85 / CLI6試験（ignored7）。
  旧形式11イベント、初回依頼/空白/欠落時のfallback、状態alias、直接観測出力、
  不正正本・未登録ID・監査改ざん拒否を確認。旧Swift JSON parserの検証は
  Rustの旧形式変換とSwiftの型付き表示の検証へ置き換えた。
- **合格**: Swiftアプリbuild、表示/履歴・監査契約8試験。
  同一Rust保存fixtureをSwift/C#で読み、全payload・進捗・初回依頼・未知イベント、
  読込エラー分類、秘匿化とu64::MAX、削除後のjournal保持を確認。
- **合格**: C#の新規履歴/監査と既存契約。最初の生成コードでnested recordと
  項目名の衝突を検出し、API名をGoalSet / action_typeへ調整して再生成。
  生成コードを直接修正せず、最終版で両言語を再検証した。
- **合格**: 最終変更後の必須F220実モデルJSONL453行を全行解析。
  単一task ID・連続seq・llm_request/response・status0、Access/Trunkと
  対応する資料出典、内部指示が露出しないことを確認。
  履歴/監査QueryはCLIの質問では通らず、上記契約試験で検証している。
- 履歴・監査画面の目視/実クリックと実機接続は今回再実行していない。
  Markdown fallbackの既存回答品質問題は未解決。
- ログ: `/tmp/mikomai-history-detail-*`。
- **未完了**: 監視・操作計画・チャット等の旧API、内部エラー型、port/合成ルート、
  Windows共有ストア/配布/UIなど再構築計画の残り。


### 未使用の旧操作開始・終了APIと旧保存fixture撤去（A1 / E2、部分実装）

製品コードから呼ばれないmikomai_operation_plan_begin / finishの旧C風入口と
Rust再公開を削除。使用先は試験だけで、現行native_executionは正本DBのclaimと
共通実行処理を利用している。低レベル転送の試験も同じ正本DBのclaimを通し、
未承認・重複claimの拒否を確認する。終了条件はcoreのOperationGate試験と
現行転送/実行試験で検証し、不要なC wrapperを試験のために残さない。

旧JSON実行権ファイルの読込/書込helper（cfg(test)専用）も撤去し、
「Runtime再初期化後の記録」試験を正本DBへ変更した。最初のService終了後に
別Service/Engineで同じDBを開き、generic_execution_claimsの記録を読み直す。

- **合格**: workspace全targets check、Rust243試験
  （core152 / app85 / CLI6、ignored7）。共通Gate、正本の二重claim拒否、
  実FTP/TFTP転送・二重実行拒否、Service終了後の実行権の再読込を確認。
- **合格**: Swift app build / TaskContract、C#現行契約。
- **合格**: 最終変更後の必須F220実モデルJSONL453行を全行解析。
  単一task ID・連続seq・内部llm_request/response・status0、Access/Trunkと
  対応資料の出典、内部指示の露出なしを確認。CLI質問で実行権の経路は通らず、
  その検証は上記の変更別試験で行う。Markdown fallbackの既存品質問題は未解決。
- 実機変更・画面操作は今回再実行していない。
- 削除した入口/helperの製品・試験コード参照は0件。
- ログ: `/tmp/mikomai-operation-unused-*`。
- **未完了**: 利用中の操作計画作成・取得・承認の型付きAPI移行、
  監視/チャットの残存旧API、内部エラー型・port/合成ルート・Windows対応等。


### 操作計画の型付き取得・承認と正本状態照合（A1 / A3 / E2、部分実装）

Query::OperationPlanとCommand::ApproveOperationを追加。計画のstatusと承認イベントの
statusを共通OperationStatus enumへ変更し、argsはStructuredValueで渡す。
Swift/C# bindingsを再生成し、Swift画面の状態判定もenumへ変更した。
Swiftの承認は非同期タスクの終了を待ち、正本Queryで計画を読み直す。
CLIのoperation-approveも同じCommandを利用する。

旧mikomai_operation_plan_get / approveのC風入口、Rust再公開、legacyInvokeの
振り分けとSwift互換wrapperを削除。Swiftの旧JSON計画デコードとエラーprefix判定も
撤去した。利用中の計画作成経路はまだ旧native queryを使うが、Swiftは作成結果のID
だけを取り出し、内容は型付きQueryから読む。作成API移行は未完了。

取得QueryはServiceの読込済みcacheを使わず、毎回正本DBから読む。
承認はDB所有者のoperations lock内で現在の計画にOperationGateを適用し、
operations / approvalsを一つのtransactionで更新する。実行権の取得と同じlockを使い、
古い承認がExecutingへ戻ったり、重複承認が成功したりしない。
実行前の計画確認も正本から読み、そのServiceの互換cacheへ反映する。
不正UUID/不正hash形式は承認タスク登録前に拒否し、取得は不正IDと未登録を区別する。

- **合格**: workspace全targets check、Rust244試験
  （core152 / app86 / CLI6、app ignored8）。追加の共有DB試験1件も合格。
  別Serviceに残るPending cacheを経由しない取得、誤hashの拒否、承認後の共有、
  実行開始後の重複承認拒否、approval記録のExecuting維持を確認。
  broker経由で承認・claimを実行し、transaction失敗時にPending/Approvedを保持する。
- **合格**: Swift app build、操作計画契約と既存TaskContractの2試験。
  同じRust fixtureをSwift/C#で読み、型付きstatus/args、日本語内容、誤hashと
  重複承認、別Serviceでの最新状態、不正入力/未登録Queryのエラー分類を確認。
- **合格**: C#操作計画契約と既存契約。CLI承認実行は初回exit0、重複exit1。
- **合格**: 必須F220実モデルJSONL453行を全行解析。単一task ID・連続seq・
  llm_request/response・最終status0、Access/Trunkと対応資料の出典、内部指示の
  露出なしを確認。操作計画の経路は上記の変更別試験で検証する。
- 実機変更・画面目視/クリックは今回再実行していない。タスク内部のStringエラーと
  Swiftの失敗時表示分類は引き続き移行対象。Markdown fallbackの既存品質問題は未解決。
- 削除した取得/承認入口の製品・試験コード参照は0件。
- ログ: `/tmp/mikomai-operation-typed-*`、各言語fixtureログは
  `/tmp/mikomai-operation-{swift,csharp,cli}-*`。
- **未完了**: 計画作成、実行結果・監視/チャットの旧API、内部エラー型、
  port/合成ルート、Windows共有ストア/配布/UI等の再構築計画の残り。


### 操作計画作成Commandと旧作成ラッパー撤去（A1 / A2 / A3、部分実装）

Command::CreateOperationPlan { connection_id, proposal, rationale }を追加。
Rustで提案の行を整理・検証し、正本の登録機器とsecret store由来の指紋から
deviceSnapshotを確定する。保存した計画は既存の型付きOperationPlan/Approval
イベントで返し、完了結果にJSONを詰めない。Swiftは非同期タスクを待ち、
イベントのIDを使ってQuery::OperationPlanで正本を取得する。
SwiftのNativeCommands.prepareOperation、DesktopModelの同期作成処理、
native_featuresの文字列operation_prepare振り分けを削除した。

旧mikomai_operation_plan_create / create_genericのC風入口とRust再公開を削除。
内部の作成はcreate_config_plan / create_generic_planから共通persist_new_planへ進む。
Agentの現行plan_callbackもRust処理を直接呼び、途中のCString→旧C入口→
MikomaiResult→JSONの往復を撤去した。モデル側のdeviceSnapshot/deviceNameは
登録情報で上書きし、モデルが渡した秘密情報は従来どおり再帰的に除去する。
plan_callback自体は現行チャットが使用しているため残し、null入力を拒否する。
未使用入口は削除するが、利用中のチャットcallbackまで未使用扱いで削除しない。

- **合格**: workspace全targets check、Rust247試験
  （core152 / app89 / CLI6、app ignored8）。型付き作成イベント、正本計画との
  hash一致、登録snapshot、空行/余白の整理、危険なコマンド・未登録対象の拒否、
  秘密情報除去、共通承認、FTP/TFTP実転送と二重実行拒否を確認。
  本番plan_callbackでも登録snapshotを利用し、null・不許可toolの拒否を確認。
- **合格**: Swiftアプリbuild、作成契約と既存TaskContractの2試験。
  型付き作成から取得・承認まで、日本語rationale、commands、登録対象と指紋、
  不正コマンドのInvalidInputを確認。C#でも同じCommand・イベント・Queryを
  実行し、既存契約と合わせて合格。
- **合格**: 最終実処理変更後の必須F220実モデルJSONL453行を全行解析。
  単一task ID・連続seq・llm_request/response・最終status0、Access/Trunkと
  対応資料の出典、内部指示の露出なしを確認。
  質問CLIは作成経路を通らず、作成の検証は上記の変更別試験で行う。
- 実機変更・画面目視/クリックは今回再実行していない。内部Stringエラー、
  チャットのlegacy callback、実行結果のJSONは引き続き移行対象。
  Markdown fallbackの既存回答品質問題は未解決。
- 削除した作成入口・文字列op・Swift旧作成helperの製品/試験参照は0件。
- ログ: `/tmp/mikomai-operation-create-*`。
- **未完了**: 操作実行結果・監視/チャット・credential/native tool等の旧API、
  内部エラー型、port/合成ルート、Windows共有ストア/配布/UI等の再構築計画の残り。


### 型付き認証更新と未使用JSON/C風入口撤去（A1 / A2 / D2、部分実装）

Command::UpdateCredentialsとCredentialUpdate recordを追加し、SwiftとCLIの
credentials-stdinを同じアプリ処理へ接続した。秘密情報はCommandの直列化から除外し、
Rust入力recordはDrop時に文字列をzeroizeする。タスクの完了結果は空で、Queryや
イベントへパスワードを返さない。不正な認証参照IDはタスク登録前にInvalidInputで拒否。
未指定項目は保持し、明示的な空文字は削除するという既存の更新意味を維持する。

Swiftは認証更新の終了後に接続メタデータを更新する。保存/削除を非同期にし、
同じ機器の更新中は編集/削除を抑える。遅れて完了した保存が別の編集画面を閉じない。
NativeCommandsとRustPolicy/NativeStoreErrorを撤去し、LegacyDataNoticeは別ファイルへ
移した。利用がなくなったmikomai_native_query、native_query.rs、legacyInvoke振り分け、
Swift互換wrapperとcredential_update文字列Queryを削除した。
CLIのnative-queryは現行device_snapshot/native_tool経路が残るため、未使用扱いで
削除しない。GUIはこのJSON経路を使わない。

未使用のmikomai_operation_execute_approved文字列入口と、そのためだけの
同期execute_approved helperも削除した。現行ExecuteApproved Commandはキャンセル付き
共通実行処理を直接使う。利用中の監視/チャット旧入口は引き続き移行対象。

- **合格**: workspace全targets check、Rust248試験
  （core152 / app90 / CLI6、app ignored9）。追加の明示実行OS資格情報試験1件も合格。
  Command直列化から秘密情報が除外され、不正入力が拒否される。
  専用の使い捨てIDで実Keychainの保存・未指定項目の保持・空文字削除を確認し、
  正本tasks文書にも秘密情報がないことを確認。試験終了時に認証エントリを削除した。
- **合格**: Swiftアプリbuild、認証情報契約と既存TaskContractの2試験。
  実Keychain更新によりRust由来のsnapshot指紋が変化し、未指定更新では保持、
  削除後には元の指紋へ戻る。C#の型付き認証更新と既存契約も合格。
- **合格**: CLI credentials-stdinで保存・未指定更新・削除を実行。
  秘密をargvへ渡さず、stdout/stderrにも出ないことを確認。
- **合格**: 既存の接続画面ハーネス4項目。全幅/36pt行、選択と編集の区別、
  double-actionによる対象編集、編集/削除操作、password/Enableの4状態表示、
  未変更保存の既存意味を確認。更新中状態の手動操作・目視は未実施。
- **合格**: 最終変更後の必須F220実モデルJSONL453行を全行解析。
  単一task ID・連続seq・llm_request/response・最終status0、Access/Trunkと
  対応資料の出典、内部指示の露出なしを確認。
  認証更新は質問CLIの経路では通らず、上記の変更別試験で確認する。
- Rustの入力recordはzeroizeするが、Swift/C#の入力文字列やOS内部メモリの
  全複製消去まで保証したものではない。現行OS更新の複数項目は一括transactionではない。
  Windowsの資格情報providerとService-owned SecretsPortは未実装であり、
  macOSでの検証をWindowsの合格と扱わない。
- 削除した入口/Swift helperの製品・試験参照は0件。過去の段階3の設計記録には
  当時の入口名が残る。Markdown fallbackの既存回答品質問題は未解決。
- ログ: `/tmp/mikomai-credentials-*`。
- **未完了**: CLIのnative query、操作実行結果・監視/チャットの旧API、
  内部エラー型、port/合成ルート、Windows共有ストア/配布/UI等の再構築計画の残り。


### 操作実行結果の型付きイベントと不明結果の保持（A3 / B3 / D1、部分実装）

OperationExecutionRecordとOperationOutcome / OperationVerification enumを追加し、
TaskEventKind::OperationExecutionから渡す。実行結果は完了・失敗・中止・不明を
閉じた型で表し、変更前/後の設定、差分、出力、理由、読戻し状態をrecordに保存する。
Snapshot.resultは表示用テキストとし、成功結果のJSON DTOを詰めない。
SwiftのOperationCoordinatorからJSONSerializationとbefore_config等の辞書参照を削除し、
型付きイベントを表示に利用する。計画Queryの失敗で、既に得られた実行結果を捨てない。

送信後/読戻しの失敗ではUnknownを型で返し、変更前の観測と送信時の出力を保持する。
読戻しが成功しても操作計画の最終保存に失敗した場合はUnknownとし、観測できた
変更後設定/差分と保存エラーを併存させる。ワーカー停止で結果が得られない場合も
結果不明として扱う。中止時にも理由のテキストをタスクへ保存する。
正本operationsがobjectではない場合、更新中のpanicを避けて保存エラーを返し、
型付き計画QueryはNotFoundではなくStorageとして拒否する。

- **合格**: workspace全targets check、Rust249試験
  （core152 / app91 / CLI6、app ignored9）。追加の共有DB/transaction試験1件も合格。
- **合格**: 本番のCreate/Approve/ExecuteApprovedと実ワーカープロセス境界を使う
  模擬機器試験の6ケース。読戻し成功、送信後失敗、読戻し失敗、送信前拒否、
  送信前中止、送信後の正本保存障害を確認。後者は送信後に正本を不正形状へ変更し、
  Unknownと読戻し観測が保存される。全ケースで再実行を拒否し、config要求が
  一度だけであること、別Serviceで型付き結果とterminal状態を再読込できることを確認。
- **合格**: Swiftアプリbuild/TaskContract、C#現行契約。共通fixtureで4種類の
  outcome、日本語出力、変更前/後、diff、nullable項目、読戻しenumを確認。
- 全体試験で新イベント名のfrom_wire追加漏れを検出し、修正後に全体を再実行した。
  最初の模擬機器試験の末尾改行期待も、既存の出力正規化へ合わせて修正した。
- **合格**: 最終変更後の必須F220実モデルJSONL453行を全行解析。
  単一task ID・連続seq・llm_request/response・最終status0、Access/Trunkと
  対応資料の出典、内部指示の露出なしを確認。
  設定変更の経路は質問CLIでは通らず、上記の変更別試験で確認する。
- 模擬ワーカー試験は本番の実行経路を通すが、実Netmiko/実機設定変更を
  今回実施したものではない。画面の目視・クリックも未実施。
- 操作計画の保存障害はUnknownへ改善したが、TaskEvent journal自体の保存障害と
  内部Stringエラーの全経路は引き続きD1/B3の対象。ワーカー境界や一部転送/観測の
  内部JSONも残る。Markdown fallbackの既存回答品質問題は未解決。
- ログ: `/tmp/mikomai-operation-result-*`。
- **未完了**: CLI native query、ReadDevice結果・監視/チャットの旧API、
  内部エラー型、port/合成ルート、Windows共有ストア/配布/UI等の再構築計画の残り。

### 未使用の監視JSON保存経路と保存先引数の撤去（A4 / E2、部分実装）

PortableWatchService::at / storage_path と、JSONファイルの読込・一時ファイルへの
書込・renameによる保存を削除した。atの参照は旧保存経路の単体試験だけであり、
本番は既にServiceのwatches正本を読むwith_storeを使用していた。
保存callbackを必須にし、保存先が指定されない場合のファイルfallbackをなくす。
監視の初期状態は引き続き検証し、不正なIRを空の監視一覧に置き換えない。

監視開始から使われていなかったstorage_path引数も削除した。
SwiftのApplication Support / watches.jsonパス生成とフォルダ作成、そのためだけの
エラー分岐を削除する。現行画面で使う開始・停止・CRUD・即時実行・通知の旧APIは
まだ利用中であり、この段階で未使用と扱って削除していない。

- **合格**: workspace全targets check。監視アダプター7試験。
  時刻による実行、数値範囲/機器エラー、通知、無効監視の抑止、停止後のポーリング抑止、
  必須保存callbackでの再読込を確認。保存失敗で定義・履歴を復元し、失敗したrunの
  予約が残らず、次の実行を保存できることを確認した。
- **合格**: アプリの監視ライフサイクル試験1件。本番の監視開始/作成/即時実行/停止と
  実SurrealDB保存を使い、成功/失敗の履歴を保存する。停止後に新しいschedulerを
  起動し、正本と同じ監視一覧・通知履歴・最終エラーを再読込できる。
  機器の観測と通知先は模擬callbackであり、実機CPU観測や画面クリックは未実施。
- **合格**: Swiftアプリbuild/TaskContract、C#現行契約。外国語境界の型は変更せず、
  利用中のSwift監視wrapperだけを新しい引数数に合わせた。
- **合格**: 最終コード変更後の必須F220実モデルJSONL453行を全行解析。
  単一task ID・連続seq・llm_request/response・最終status0、Access/Trunkと
  対応資料の出典、内部指示の露出なしを確認。
  質問CLIは監視経路を通らず、監視の変更は上記の変更別試験で確認した。
- Markdown fallbackの既存回答品質問題は引き続き未解決。
- ログ: `/tmp/mikomai-watch-store-*`。
- **未完了**: 監視Command/Queryと通知の型付け、チャット旧API、CLI native query、
  内部エラー型、port/合成ルート、Windows共有ストア/配布/UI等。

### 監視設定の型付きCommand / Query / 更新イベント（A1 / A3 / C1、部分実装）

監視プログラム・定義・履歴・通知の型とIR検証をmikomai-core::watchへ移した。
アダプターはこれを再公開し、スケジュール実行と保存の責務を保持する。
UniFFIにWatchProgram / WatchStep、状態・比較enum、定義・履歴・通知recordを追加し、
複数の観測/条件/通知を含む現行IRを保持する。UUID/日時は境界の表示recordでは文字列。

MutateWatch Command（作成・更新・有効化/無効化・削除）とLoadWatches Queryを追加した。
不正UUID・監視名・IRはタスク登録前にInvalidInputとして拒否する。
変更は共通タスク経路で実行し、WatchChanged / WatchChangeRecordをjournalへ保存する。
削除結果はIDとdefinition=None、他の変更は更新した定義を返す。
Snapshot.resultに設定JSONを返さない。Queryは稼働中のcacheではなくwatches正本を読み、
不正保存データをStorageとして拒否する。停止中にも一覧を取得できる。

Swiftは型付きNativeWatchesで作成/更新の完了を待ち、更新結果イベントとQueryの
recordを利用する。手書きのNativeWatch Codable/IR decoderと設定作成用JSON辞書を削除。
更新中は作成/行操作を抑止し、完了後に一覧を再読込する。遅れて完了した更新/削除が
別の編集対象を閉じないようIDを比較する。利用されていない通知boxの接続cacheも削除。
旧list/create/update/enable/disable/delete Rust入口、owned_bridgeケース、Swift wrapperを
削除した。開始・停止・即時実行と通知は利用中であり、次の移行対象として残す。

- **合格**: workspace全targets check。Rust250試験
  （core152 / app92 / CLI6、app ignored9）と監視アダプター7試験。
  型付きCommand経由の作成・更新・切替・削除、登録前入力拒否、未起動時の失敗、
  同一Serviceでの並行作成、別Serviceでの定義/タスクjournal再読込、正本形状の
  エラー分類を確認。既存の模擬callbackによるCPU観測・通知・停止/再起動試験も
  作成/取得を新経路へ移して合格した。最終の監視関連2試験も再確認した。
- **合格**: Swiftアプリbuild、監視実サービス契約/既存TaskContractの2試験。
  C#監視実サービス契約と既存契約も合格。複数通知を持つプログラム、状態enum、
  日本語/改行、入力エラー、全変更を確認。共通fixtureで通知履歴・日時・最終エラー・
  比較enum・削除時nullable定義がSwift/C#へ変換されることを確認。
- 定期実行の機器callbackは模擬であり、今回実Netmiko CPU取得や画面の
  目視/クリックを検証したものではない。foreign契約のCRUDでは実機観測を行わない。
- 同一Service内の並行作成と別Serviceからの読込を検証したが、複数Serviceが
  独立したwatch scheduler/cacheを持つ場合の同時更新・二重実行防止は未完了。
  canonical watch mutation/所有権を次の監視runtime移行で扱う。
- **合格**: 最終変更後の必須F220実モデルJSONL453行を全行解析。
  単一task ID・連続seq・llm_request/response・最終status0、Access/Trunkと
  対応資料の出典、内部指示の露出なしを確認。監視経路はこの質問CLIでは通らず、
  上記の変更別試験で確認した。Markdown fallbackの既存回答品質問題は未解決。
- 削除した6種の入口と接続cacheの製品/試験参照は0件。
- ログ: `/tmp/mikomai-watch-typed-*`。
- **未完了**: 監視開始/停止/即時実行/通知の旧API、チャット旧API、CLI native query、
  内部エラー型、port/合成ルート、Windows共有ストア/配布/UI等。

### 監視runtimeのタスク化・単独所有・外国語旧RPCの撤去（A1 / A3 / B1 / B2 / B3、部分実装）

StartWatch / StopWatch / RunWatch Commandを追加した。アプリ層のdriverは時刻判定で
得た監視IDごとにRunWatchをsubmitし、即時実行と同じTaskContext/キャンセル/保存/通知の
経路を使う。WatchRunOutcome（完了・失敗・中止・見送り）とWatchRunResultを型付き
TaskEventとして保存し、履歴と通知recordを外国語境界へ渡す。無効/同時実行中の監視は
record=Noneで見送る。Snapshot.resultは表示テキストであり、実行結果JSONではない。

監視probeはタスクcontextをspawn_blockingへ明示的に渡し、Rustのread-only get_stateを
直接呼ぶ。CString・固定16KB buffer・C tool callbackの往復を削除した。
アダプターはdue_atによる時刻判定と実行/履歴保存を担当し、旧schedulerと通知sinkを
削除した。通知は正本とTaskEventへ保存された実行recordから表示し、保存前に外国語の
callbackを呼ばない。driverのEngine/runtime参照と保存closureのService参照はWeakとする。

正本DBごとのファイルleaseで、別Service/別プロセスの重複起動を拒否する。
正本を初期化してからleaseを取得し、その後に定義を読むことで引き継ぎ時の古いcacheを
避ける。停止は新規実行を止め、driverを終了し、進行中の監視をcancelしてその終了を待つ。
実行guardは結果のjournal/callbackまで保持し、停止はterminal journalも確認してから
所有権を解放する。probe終了後のterminal確認は5秒でエラーにし、保存障害で無期限に
待たない。保存障害全般のD1対応を完了したものではない。

開始・停止・定義変更はsubmit時にFIFO位置を予約する。Queued通知の再入で、先の開始
より後の停止が先に走るケースを修正前に再現した。予約を通知より前に移し、共通の
モデル設定laneにも適用した。修正後の再入試験では開始の後に停止が適用され、停止後の
変更が拒否される。既存のモデル設定順序/キャンセル試験も合格した。

Swiftは非同期の型付き開始/停止/即時実行を使い、1つのEventListenerがWatchRun record
から通知と一覧/履歴更新を行う。生ポインタ通知、Unmanaged callback box、JSON decoder、
Compatibility.swift、MikomaiFFIBridge.swift、未使用callRust/consumeRustを削除した。
デスクトップの持続Rust handleはDesktopService.swiftへ移し、表示用型/observerを
WatchPresentation.swiftへ整理した。停止/起動後のUI状態の手動操作と終了通知時の
非同期処理完了は今回の検証対象外。

監視の最後の3種の旧Rust入口とowned_bridgeケースを削除した。外国語のlegacy_invokeは
監視以外の製品呼出が0件となったため、UniFFIのLegacyResult / LegacyListener / LegacySink /
MikomaiService.legacy_invokeも削除した。旧履歴入口の拒否を確認していた負のSwift試験は、
公開入口自体をなくしたので削除した。生成Swift/C#/headerを更新した。
チャットで使用中のowned_bridgeは内部moduleとして残し、今後直接Rust APIへ移す。

- **合格**: workspace全targets check。Rust251試験
  （core152 / app93 / CLI6、app ignored9）。最終の再入修正後に全体を確認した。
- **合格**: 本番のCommandと実ワーカープロセス境界を使う模擬機器試験。
  CPU観測/通知成功、数値なしの失敗、中止、停止が中止結果/terminal保存を待つこと、
  別Serviceで同一snapshotを読めること、定期実行が独立したjournal/通知を持つこと、
  停止後に実行/通知が増えないこと、引き継ぎ後の正本履歴、無効監視の見送りを確認。
  ワーカー要求がshowだけであることも確認。旧C callbackの監視試験はこの実経路へ置換。
- **合格**: 監視アダプター6試験とlease試験1件。別ハンドル/子プロセスの取得拒否と
  解放後の取得を確認。ignoredの子プロセスhelperは親試験から2回明示実行した。
- **合格**: 最新ライブラリのSwiftアプリbuild、WatchContract/TaskContractの2試験。
  C#監視実サービス契約と既存契約も合格。型付き開始/再開始/停止、無効監視の即時実行、
  不正ID、共通fixtureの4種類のoutcomeと通知・日本語・nullable recordを確認。
- 実Netmiko/実機CPU観測や画面の目視/クリックを実施したものではない。
  leaseの実プロセス検証はmacOSであり、Windows共有DB/配布/CIの合格ではない。
- 他Serviceは正本を読めるが、稼働中の所有Serviceへの設定変更の転送は未実装。
  所有していないServiceでの起動/変更は拒否し、古い独立cacheによる上書きを避ける。
  内部Stringエラーやdevice busy理由の全経路、task journal保存障害、port/合成ルートは
  引き続き再構築対象。
- **合格**: 最終の処理順修正後の必須F220実モデルJSONL453行を全行解析。
  単一task ID・連続seq・llm_request/response・最終status0、Access/Trunkと
  対応資料の出典、内部指示の露出なしを確認。監視経路は質問CLIでは通らず、
  上記の変更別試験で確認した。Markdown fallbackの既存回答品質問題は未解決。
- ログ: `/tmp/mikomai-watch-runtime-*`。
- **未完了**: チャット内部の旧C/文字列呼出、CLI native query、内部エラー型、
  port/合成ルート、Windows共有ストア/配布/UI、計画のその他の未完了項目。

### 通常チャットの直接Rust呼出と旧入口削除（A1 / A3 / B2、部分実装）

`Command::Chat` のassistant側は `ChatRequest` と所有されたRustの `ChatListener` を
直接 `assistant_chat` へ渡す。`CString` / 生ポインタ / C形式結果の返却・解放を撤去した。
履歴はRecordからモデル用表示文へ組み立て、画像は `ChatAttachment::Image` のバイト列を
直接Coreの `ImageInput` へ渡す。assistantでのBase64/JSONへの再符号化とdecodeをなくした。
入力検証、画像/PDFをテキストとして渡す場合の拒否、128KiBの上限、AFM画像拒否は維持。
通常チャットの診断通知は所有されたlistenerを `tokio::task_local!` の同期scopeで扱い、
生ポインタの診断sinkを経由しない。nested scopeの復元、同時要求の分離、別スレッドや
要求終了後への漏れがないことを試験した。内部診断の公開DTOの型は変えていない。

製品からの参照がなくなった `mikomai_assistant_chat` / `_with_attachments` /
`_streaming` と、テストのみで使用されていた `local_model_chat` /
`local_model_chat_with_callback` / 内部変換関数を削除した。
既存の内容・上限・モデル未ロード・通知寿命・挨拶の試験を直接Rust経路へ移した。
null pointer拒否試験は入口自体がなくなったため削除し、型付き入力の事前拒否試験を維持。
実モデルのVision試験も直接Rust入力へ移したが、この段階では実行していない。

owned_bridgeはエージェントのみで使用中。不要になったop文字列の選択を削除し、
残った呼出を `invoke_agent(&ChatRequest, listener)` に限定した。
エージェント内部のC callback・固定長バッファ、診断の旧thread-local sink、
添付のwire encode/decodeは残っている。A1 / B2全体の完了とはしない。
CLIのモデルコマンドから使用中の `load_local_model` も残す。

- **合格**: workspace全targets check。Rust251試験
  （core152 / app93 / CLI6、app ignored9）。新しい通知分離試験を含む。
- **合格**: 最新ライブラリを含むSwiftアプリbuildとTaskContract 1試験。
  C#契約も合格。両言語からassistant/agentをそれぞれ実行し、挨拶結果、
  stream本文1件とdone1件、型付き画像の事前拒否、既存共通fixtureを確認。
- **合格**: 必須F220実モデルJSONL453行を全行解析。
  単一task ID・連続seq・llm_request/response各1件・最終status0、
  Access/Trunk・対応資料2件の出典、内部指示の露出なしを確認。
  task ID: `4fda8ae4-dd4f-4699-98be-5113839a5d54`。
- **未検証**: 今回の実モデル画像解析、AFMの実モデル、UIの画面操作。
  既存Markdown fallbackの回答品質問題も未解決。
- ログ: `/tmp/mikomai-assistant-*`。
- **未完了**: エージェントの旧内部ブリッジ、文字列エラー・チャット制御文字列、
  CLI native query、port/合成ルート、Windows共有ストア/配布/UI、計画のその他の項目。

### エージェントの操作計画をRustポートへ移行（A1 / C3、部分実装）

エージェントの計画作成と添付転送計画を `OperationProposalPort` 経由に変更し、
登録済み接続から信頼できるスナップショットを取得して正本へ保存する。
旧C計画コールバック、文字列・生ポインタ変換、256KiB固定バッファを削除した。
型付きチャットから添付転送の計画が保存され、添付の元バイト列が保たれ、
承認前の実行が拒否されることを実経路で確認。登録情報の偽装・不正な対象と
ツールの拒否、256KiBを超える計画の保存も試験した。
資料検索試験の一時ディレクトリ削除はDB終了と競合するため失敗を強制しない。
エージェントのツール実行・通知には旧Cブリッジが残っており、引き続き移行する。

- Rust 252試験合格（core 152 / app 94 / CLI 6、app ignored 9）。
- 実機への転送は実行していない。実モデル画像解析は未検証。
- 検証ログ: `/tmp/mikomai-proposal-*`。
