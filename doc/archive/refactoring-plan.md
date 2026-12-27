# Mikomai リファクタリング計画書

- **作成日**: 2026-12-21
- **基準コミット**: `adc631b`（作業ツリークリーン）
- **対象範囲**: `mikomai-core`, `crates/*`, `mikomai-desktop-mac`, `mikomai-desktop-win`, `workers/device-worker`, `scripts/`, `doc/`, `.github/workflows/`
- **前提**: 旧 Tauri/React 版の計画書は [archive/refactoring-plan-tauri.md](archive/refactoring-plan-tauri.md) へ退避済みであり、本計画は現行の **Rust 共有コア + UniFFI + ネイティブ UI（macOS SwiftUI / Windows WinUI 3）+ Python Worker** 構成を対象とする。

---

## 1. 目的・基本方針・守るべき不変条件

### 目的
機能追加（スケジュールタスク、Nev、Windows 版初期実装など）が急速に進んだ結果として蓄積した **レイヤー飛び越し、レガシー C-ABI ループバック、文字列エラー、肥大化ファイル、OS 間の仕様乖離、CI の検証漏れ** を段階的に解消し、安全かつ変更しやすい構造へ整える。

### 基本方針
1. **検証基盤と安全性の底上げを先行させる**: 構造分割の前に、本番 `unwrap()` の除去・CI のテスト盲点解消・並列テスト阻害要因の排除を行う。
2. **境界（Rust 内部・CLI・UniFFI）を純化してから分割する**: レガシー互換経路や文字列プロトコルを撤去してから巨大ファイルを分割し、二重作業を避ける。
3. **UI 層のロジック重複を Rust 側へ寄せる**: macOS / Windows で重複・乖離しているポリシー（パス解決、ホスト補完、履歴切り詰め、送信前処理等）は可能な限り `mikomai-core` / `mikomai-app` へ集約する。
4. **小さな PR 単位で進める**: 全面書き換えは行わず、各ステップ完了ごとに既存テストと必須 CLI 検証を通す。

### 変更をまたいで維持する不変条件
- 設定変更・ファイル転送は必ず SHA-256 ハッシュ付きの承認済み `OperationPlan` を経由し、未承認・内容不一致・期限切れで外部変更を起こさない。
- 認証情報（パスワード・Enable パスワード等）は OS Keychain / Credential Manager に保持し、LLM プロンプトやログへ露出させない。
- 既存 SurrealDB 保存データ・履歴・タスク状態の後方互換を維持する。
- UI の履歴・リスト選択行は全幅・上下余白込み・最低行高 36pt のクリック領域を維持する（既存 `HistorySelectionRow` を再利用）。

---

## 2. 現行コードベース棚卸しサマリ

### 規模（基準: `adc631b`）
| 領域 | ファイル数 | 物理行数 | 主なホットスポット |
| --- | ---: | ---: | --- |
| Rust (`mikomai-core`, `crates/*`) | 129 | 44,032 | `mikomai-bindings/src/lib.rs` (2,060), `mikomai-app/src/tests.rs` (2,128), `mikomai-core/src/watch.rs` (1,690), `portable_graph.rs` (1,650), `api.rs` (1,529), `mikomai-llm-llamacpp/src/lib.rs` (1,511) |
| Swift (`mikomai-desktop-mac`) | 118 | 23,617 | 手書き約 13,923 行（生成 `MikomaiBindings.swift` 9,694 行除く）。`DesktopWindow.swift` (1,134), `SettingsWorkspace.swift` (727), `DesktopModel.swift` (542) |
| C# / XAML (`mikomai-desktop-win`) | 20+ | 4,557 | `MainViewModel.cs` (852), `UniFfiMikomaiClient.cs` (609), `DesktopModels.cs` (360) |
| Python (`workers/`, `scripts/`) | 6+ | 569 | `worker.py` (236), `rag_eval.py` (54), `llm_eval.py` (43) + 未使用 15 MB バイナリ残存 |

### 現状の構造課題（依存・境界の歪み）
```mermaid
flowchart TD
  CLI["mikomai-cli"] -->|迂回・直結| Adapters["mikomai-adapters"]
  CLI -->|直結| Core["mikomai-core"]
  CLI -->|logging 1行のみ| Llama["mikomai-llm-llamacpp"]
  CLI --> App["mikomai-app"]

  SwiftUI["macOS SwiftUI<br/>(DesktopWindow 1,134行 / global desktopService)"] --> UniFFI["mikomai-bindings<br/>(lib.rs 2,060行 / テスト0件)"]
  WinUI["Windows WinUI 3<br/>(MainViewModel 852行 / 機能ギャップあり)"] --> UniFFI
  UniFFI --> App

  App -->|"CString / extern C / 文字列マーカー<br/>(レガシー C-ABI ループバック)"| App
  App -->|具象型を直接保持| Adapters
  Adapters --> Llama
```

---

## 3. 優先課題カタログ

### P0: 安全性・クラッシュ防止・CI 検証ギャップ（最優先）
| ID | 領域 | 確認済みの事実・根拠 | 対応方針 |
| --- | --- | --- | --- |
| **P0-1** | Rust 安全性 | 本番経路に panic しうる `unwrap()` が残存（[callback_transport.rs](../crates/mikomai-app/src/callback_transport.rs#L57-L60) の `CString::new().unwrap()`、[native_execution.rs](../crates/mikomai-app/src/native_execution.rs#L746-L850) の DB フィールド `unwrap()`、[agent_chat.rs](../crates/mikomai-app/src/agent_chat.rs#L146)、[planner.rs](../mikomai-core/src/planner.rs#L55)、[device_worker.rs](../crates/mikomai-adapters/src/device_worker.rs#L76)、[main.rs](../crates/mikomai-cli/src/main.rs#L344-L345)）。 | 本番コードの `unwrap()` を型付きエラー返却または安全なフォールバックへ置換。 |
| **P0-2** | Rust ロック | `Mutex::lock()` の poison 扱いが `.unwrap()`（[api.rs](../crates/mikomai-app/src/api.rs#L269)、[scheduling.rs](../crates/mikomai-app/src/scheduling.rs#L72)）、`map_err`、`into_inner`、`if let Ok` 黙殺の 4 通りに分裂。 | ロック取得ヘルパーで方針を統一（状態整合が必要な箇所はエラー返却、クリーンアップ・`Drop`・permit 解放等は回復方針を明文化）。 |
| **P0-3** | CI 盲点 | [quality.yml](../.github/workflows/quality.yml#L13-L33) の `native-contracts` は `TaskContractTests` のみ実行し、`MikomaiDesktopCoreTests` の残り約 30 テストファイルや macOS アプリビルドを実行していない。また `rust` ジョブに `clippy` / `fmt --check` がない。 | CI で `MikomaiDesktopCoreTests` 全件実行、macOS ビルド、`cargo clippy` を有効化。なお `rustfmt.toml` は nightly 限定オプション（`unstable_features = true`, `brace_style = "AlwaysNextLine"`）を使用しており stable 1.100.1 では差分が発生するため、`cargo fmt --check` の CI ゲート化は `rustfmt.toml` 整理と合わせた別 PR で行う。 |
| **P0-4** | Windows ビルド | [quality.yml](../.github/workflows/quality.yml#L56-L77) と [Mikomai.Desktop.WinUI.csproj](../mikomai-desktop-win/Mikomai.Desktop.WinUI/Mikomai.Desktop.WinUI.csproj#L31-L45) で、WinUI Release ビルド時に `target\debug` の DLL / `mikomai-device-worker-windows-x64.exe` を取り込む構成になっている。 | Release ビルド時は Rust bindings・device-worker ともに release 成果物を参照するよう統一。 |

### P1: アーキテクチャ境界の純化・型安全性向上
| ID | 領域 | 確認済みの事実・根拠 | 対応方針 |
| --- | --- | --- | --- |
| **P1-1** | Rust 内部 ABI | UniFFI が唯一の公開 ABI なのに、[owned_bridge.rs](../crates/mikomai-app/src/owned_bridge.rs#L3-L54) → [callback_transport.rs](../crates/mikomai-app/src/callback_transport.rs#L6-L87) → [native_execution.rs](../crates/mikomai-app/src/native_execution.rs#L960-L999) で純 Rust 内部が `CString` / `extern "C" fn` / 固定バッファ / `unsafe` を経由。さらに `__MIKOMAI_DEBUG__` 等の文字列プレフィックスを [event_payload.rs](../crates/mikomai-app/src/event_payload.rs#L164-L260) で再パースしている。 | 純 Rust のトレイト・型付きチャネル（`TaskEventPayload` 直送）へ置換し、`callback_transport.rs`・`extern "C"` コールバック・`__MIKOMAI_*` 文字列マーカー・`TaskContext` タスクローカル互換層を撤去。 |
| **P1-2** | エラー型統一 | [error.rs](../crates/mikomai-app/src/error.rs#L52) に `AppError` があるが、内部の 100 以上の関数（`portable_graph.rs`, `native_execution.rs`, `transfer.rs`, `mikomai-llm-llamacpp` 等）が `Result<T, String>` のまま。 | クレート境界・主要サービスを `AppError` / ドメインエラー型へ統一し、`From<AppError> for String` 依存を段階的に廃止。 |
| **P1-3** | CLI 層整理 | [mikomai-cli/src/main.rs](../crates/mikomai-cli/src/main.rs#L278-L438) が `mikomai-app` を迂回してチャットルーティング・DB パス解決・`execute_tool` を独自実装し、`mikomai-llm-llamacpp` にも 1 行（[logging.rs](../crates/mikomai-cli/src/logging.rs#L1)）だけのため直依存。5〜10ms スリープのポーリング待機も 3 箇所重複。 | ルーティング・DB パス解決を `mikomai-app` へ一本化し、CLI は `Engine` + `EventListener` 購読のみに簡素化。`mikomai-llm-llamacpp` への直依存を除去。 |
| **P1-4** | JSON 文字列撤去 & テスト追加 | [watch_contract.rs](../crates/mikomai-bindings/src/watch_contract.rs#L233) の `params_json` がパース失敗を `.ok()` で黙殺。また `mikomai-bindings` のユニットテストが **0 件**。 | 厳密なエラー返却（または型付きレコード化）へ変更し、`mikomai-bindings` に全型ラウンドトリップ・エラーコード変換テストを追加。 |
| **P1-5** | テスト分離 | [mikomai-app/src/tests.rs](../crates/mikomai-app/src/tests.rs#L7) が `TEST_ENV_LOCK` と `std::env::set_var`（47 箇所）に依存し、CI でも `--test-threads=1` を強制されている。 | `MikomaiService` / 設定・パス解決を DI 可能にし、環境変数ミューテーションを廃止して標準並列テスト化。 |
| **P1-6** | デッドコード | `mikomai-core/src/schema/ast_validator.rs`（335 行、`#![allow(dead_code)]`）がワークスペース内から一切参照されていない。 | 削除し、`serde_yaml` を `[dev-dependencies]` へ移動。 |

### P2: 肥大化モジュールの責務分割・OS 間パリティ解消
| ID | 領域 | 確認済みの事実・根拠 | 対応方針 |
| --- | --- | --- | --- |
| **P2-1** | Rust FFI 分割 | [mikomai-bindings/src/lib.rs](../crates/mikomai-bindings/src/lib.rs) が 2,060 行の単一ファイルに全ドメイン型・変換・サービスを混載。 | `watch_contract.rs` に倣い `error.rs`, `chat.rs`, `sessions.rs`, `connections.rs`, `settings.rs`, `events.rs`, `queries.rs`, `service.rs` へ分割。 |
| **P2-2** | Rust 巨大ファイル分割 | 1,000 行超の責務混在ファイルが 9 本存在（`watch.rs` 1,690, `portable_graph.rs` 1,650, `api.rs` 1,529, `mikomai-llm-llamacpp/src/lib.rs` 1,511, `network/arp.rs` 1,271, `transfer.rs` 1,234, `agent.rs` 1,222, `native_execution.rs` 1,133, `mikomai-app/src/watch.rs` 1,065）。`portable_graph.rs` はテスト領域内に本番関数が混在。`mikomai-app/src/tests.rs` も 2,128 行。 | 各ファイルを責務ごとのサブモジュール（ディレクトリモジュール）へ分割し、`tests.rs` をドメイン別の `tests/*.rs` へ分離。 |
| **P2-3** | macOS SwiftUI 分割 & DI 化 | [DesktopWindow.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/DesktopWindow.swift) (1,134行・`@State` 20+)、[SettingsWorkspace.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/SettingsWorkspace.swift) (727行・`NSOpenPanel` 直生成)、[DesktopModel.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/DesktopModel.swift) (542行・`@Published` 40+・`didSet` 暗黙永続化)、[DesktopModel+Chat.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/DesktopModel+Chat.swift#L36-L332) (`submit` 297行)。また [DesktopService.swift](../mikomai-desktop-mac/Sources/MikomaiBindings/DesktopService.swift#L2) のグローバル `desktopService` を View から直接呼出。 | View をペイン単位へ分割、`FilePanelPresenter` を統一利用。`DesktopModel` を機能別 Store（Chat / Sessions / Connections / Settings / Tasks）へ分離し、`didSet` 暗黙保存を明示コマンド化。プロトコル経由の DI に移行し View からの直接 FFI 呼出を廃止。 |
| **P2-4** | Windows WinUI 3 分割 & パリティ | [MainViewModel.cs](../mikomai-desktop-win/Mikomai.Desktop.Core/ViewModels/MainViewModel.cs) (852行・`ObservableCollection` 17個) が God ViewModel 化。macOS 版と比べ `ResolveDispatchMode` への `Host` 欠落（[L280](../mikomai-desktop-win/Mikomai.Desktop.Core/ViewModels/MainViewModel.cs#L280)）、`HistoryLimit` 未適用（[L257](../mikomai-desktop-win/Mikomai.Desktop.Core/ViewModels/MainViewModel.cs#L257)）、タイトル切り詰め長差異（28 vs 36）、ホスト補完・送信キュー・自動モデルロード・接続テスト等のギャップが存在。 | `MainViewModel` をドメイン別 ViewModel に分割。まず既存の挙動バグ（`Host` 欠落・`HistoryLimit` 未適用）を修正し、共通化できるポリシー（パス解決・ホスト補完・履歴整形）を Rust 側へ昇格。 |

### P3: テスト基盤・Python 資産・評価・ドキュメント整備
| ID | 領域 | 確認済みの事実・根拠 | 対応方針 |
| --- | --- | --- | --- |
| **P3-1** | macOS テスト統合 | `Tests/` 配下に 13 ディレクトリあるが `Package.swift` 登録は 1 つだけ。9 本の `test-*.sh` が `sed` 連結・ハードコード SDK パス（`MacOSX26.5.sdk`）・不整合 modulemap で脆弱に動作し、4 ディレクトリが孤立。 | 可能なチェック群を `Package.swift` の SwiftPM テストターゲットへ統合し、ハードコードされた SDK/出力パスを動的解決する共通ランナー 1 本へ集約。 |
| **P3-2** | Python 資産 & バイナリ | 未使用の 15 MB バイナリ `mikomai-core/assets/bin/netmiko_wrapper-macos-arm64` が Git 追跡中。[worker.spec](../workers/device-worker/worker.spec#L10-L11) と [fake_devices.py](../workers/device-worker/tests/fake_devices.py#L101) が macOS arm64 決め打ち。[worker.py](../workers/device-worker/worker.py#L61-L218) の暗黙副作用 import と例外握りつぶし。 | 未使用バイナリを Git から削除。`worker.spec` / `fake_devices.py` をプラットフォーム自動判定化。`nwdiag_wrapper` のパッチ適用を明示関数化し、構造化エラー情報を返すよう改善。 |
| **P3-3** | 評価スクリプト | [rag_eval.py](../scripts/rag_eval.py#L13-L19) が `--limit` を無視し、日本語出力文字列を正規表現パースしている。[llm_eval.py](../scripts/llm_eval.py) が現行 `mikomai-cli chat --debug-jsonl` と未接続。 | `mikomai-cli rag-search --json` の構造化フィールドを直接参照し `--limit` を正しく反映。`llm_eval.py` を `chat --debug-jsonl` ベースに更新。 |
| **P3-4** | ドキュメント・スクリプト | [README.md](../README.md#L113-L117) 等 6 ファイルに個人絶対パス `file:///Users/kamera25/mikomai/...` が残存。`README.md` が Windows を「予定」と記載。旧 Tauri 計画書が `doc/` 直下に残存。[clean.sh](../clean.sh) に `mikomai-desktop-win/*/bin,obj` や `assets/**/__pycache__` が漏れ。[generate-bindings.sh](../scripts/generate-bindings.sh) / [test-contracts.sh](../scripts/test-contracts.sh) が macOS 決め打ち。 | 相対リンク化・現行構成への更新・旧計画の `doc/archive/` 移動。`clean.sh`・バインディング/契約スクリプトのクロスプラットフォーム対応と `/tmp` trap 掃除を追加。 |

---

## 4. 段階的実施フェーズ

> [!IMPORTANT]
> 工数は主担当 1 名による実装・テスト・レビュー対応の概算です。Phase 0 完了時に次フェーズの見積もりを再調整してください。

| フェーズ | 狙い・主な対象 | 含まれる課題 ID | 完了条件（DoD） | 概算 |
| --- | --- | --- | --- | ---: |
| **Phase 0: 安全弁と CI 基盤の固定** | 本番 `unwrap()` 除去、ロック poison 方針統一、CI テスト漏れ解消、Windows Release/Debug 混在修正、Windows 先行バグ修正、未使用 15 MB バイナリと明らかなデッドコード整理、ドキュメント個人パス修正 | P0-1, P0-2, P0-3, P0-4, P1-6, P2-4(先行バグ), P3-2(一部), P3-4(一部) | CI で Rust (`test` + `clippy`)、macOS `MikomaiDesktopCoreTests` 全件、Windows Release 一貫ビルドが緑。本番経路の危険 `unwrap()` が 0 件。 | 2〜3 人日 |
| **Phase 1: 内部 ABI とエラー・CLI 境界の純化** | Rust 内部の C-ABI ループバック (`callback_transport.rs`)・`__MIKOMAI_*` 文字列マーカー・`TaskContext` 互換層の撤去。`AppError` の主要層適用。`mikomai-cli` の `mikomai-app` 一本化と `EventListener` 化。`mikomai-bindings` のテスト追加と `params_json` 厳密化。 | P1-1, P1-2, P1-3, P1-4 | `unsafe` を伴う内部 C-ABI ループバックが消滅。CLI と GUI のチャットルーティングが同一実装を通過。`mikomai-bindings` の変換テストが追加・通過。 | 4〜6 人日 |
| **Phase 2: テスト分離と Rust 肥大化モジュールの分割** | `MikomaiService` 設定/パスの DI 化による `TEST_ENV_LOCK` 撤去と並列テスト化。`mikomai-bindings/src/lib.rs`, `watch.rs`, `portable_graph.rs`, `api.rs`, `mikomai-llm-llamacpp/src/lib.rs`, `native_execution.rs`, `transfer.rs`, `network/arp.rs`, `agent.rs`, `tests.rs` のモジュール分割。 | P1-5, P2-1, P2-2 | `cargo test --workspace` が `--test-threads=1` なしで安定通過。1,000 行超の責務混在ファイルが論理単位（おおむね 300〜500 行目安）に分割され、公開契約・保存互換を維持。 | 5〜7 人日 |
| **Phase 3: macOS SwiftUI の構造整理と DI 化** | `DesktopWindow.swift` / `SettingsWorkspace.swift` / `ConnectionsWorkspace.swift` 分割、`DesktopModel` の機能別 Store 分離と `didSet` 暗黙保存の廃止、`desktopService` の DI 化、`test-*.sh` の SwiftPM 統合。 | P2-3, P3-1 | View から直接 FFI / `NSOpenPanel` を呼ばない構造。孤立していた 4 テストを含む macOS テストが単一コマンド＋CI で再現可能。履歴選択行ルール（全幅・36pt 以上）の維持を確認。 | 4〜6 人日 |
| **Phase 4: Windows WinUI 3 の分割と OS 間パリティ解消** | `MainViewModel.cs` のドメイン別分割。データパス解決・ホスト補完・履歴整形等の共通ポリシーを Rust 側へ集約し、macOS/Windows 間の仕様差を解消。 | P2-4 | `MainViewModel.cs` の責務分離完了。チャット送信・履歴制限・ホスト補完・データパス解決の挙動が macOS / Windows 間で一致（単体テストで検証）。 | 3〜5 人日 |
| **Phase 5: Python Worker・評価基盤・ドキュメント整備** | `worker.py` / `worker.spec` / `fake_devices.py` のマルチ OS 対応とエラー診断性改善。`rag_eval.py` / `llm_eval.py` の修正。`rustfmt.toml` 整理と `cargo fmt --check` CI ゲート化。`clean.sh` / 契約スクリプト整理。 | P3-2, P3-3, P3-4 | Linux / macOS / Windows 間で Worker ビルド・テスト手順が一貫。評価スクリプトが実測可能。 | 2〜3 人日 |

**合計目安**: 20〜30 人日（まず **Phase 0 + Phase 1（6〜9 人日）** を第一マイルストーンとして完了させるのが最も費用対効果が高い）。

---

## 5. フェーズ共通の検証ゲート

各フェーズおよび各 PR の完了前に、変更領域に応じて以下を実行する。

1. **必須 CLI 検証（コード・設定変更時は例外なく実施）**:
   ```bash
   npm run --silent cli -- chat "F220のVLAN設定方法を教えて" --debug-jsonl
   ```
   - stdout 全行が有効な JSON であることを確認。
   - 内部イベント列の整合と、末尾 `core_response` の `payload.status == 0` および期待通りの `payload.text` を確認。
2. **Rust ワークスペース検証**:
   ```bash
   cargo clippy --workspace --all-targets
   cargo test --workspace
   ```
   （`cargo fmt --check` は Phase 5 の `rustfmt.toml` 整理後にゲートへ追加。）
3. **FFI バインディング・契約テスト（境界変更時）**:
   ```bash
   sh scripts/generate-bindings.sh
   sh scripts/test-contracts.sh
   ```
4. **デスクトップクライアント検証**:
   - macOS: `./mikomai-desktop-mac/test-core.sh` および統合後の UI チェック群（履歴・リスト選択行の全幅・36pt 以上クリック領域を含む）
   - Windows: `dotnet test mikomai-desktop-win/Mikomai.Desktop.Core.Tests -c Release` および WinUI Release ビルド
5. **Python Worker 検証（Worker / アセット変更時）**:
   - `workers/device-worker/tests/bundled_helpers.py` / `fake_devices.py`

---

## 6. 初回着手の推奨バックログ（クイックウィン）

1. **P0-1 / P0-2**: 本番経路の危険 `unwrap()` 除去とロック poison 処理の統一（`mikomai-core`, `mikomai-app`, `mikomai-adapters`, `mikomai-cli`）
2. **P0-3 / P0-4**: `.github/workflows/quality.yml` に `MikomaiDesktopCoreTests` 全件実行・macOS ビルド・`cargo clippy` を追加し、Windows Release ビルドの debug 成果物混入を修正
3. **P2-4（バグ先行修正）**: `MainViewModel.cs` の `ResolveDispatchMode` への `Host` 渡し漏れと `HistoryLimit` 未適用を修正
4. **P3-2 / P1-6**: 未使用の 15 MB バイナリ `netmiko_wrapper-macos-arm64` と未参照 `ast_validator.rs` の削除
5. **P3-4**: `README.md` 等に残る `file:///Users/kamera25/mikomai/...` 個人パスと古い記述の修正

---

## 7. 実施記録（Phase 0）

- **実施日**: 2026-12-21
- **基準コミット**: `adc631b`
- **状態**: Linux 上で検証可能な範囲の実装・検証を完了

### 完了項目
- **P0-1（本番 `unwrap()` 除去）**: `callback_transport.rs`（`payload_c_string` ヘルパー + NUL 拒否単体テスト追加）, `native_execution.rs`（ID 検証・静的正規表現 `OnceLock` キャッシュ・`tool_callback` の `unsafe` 明示 + `# Safety` doc 追記）, `agent_chat.rs`, `native_features.rs`, `audit.rs`, `mikomai-cli/src/main.rs`, `planner.rs`, `agent.rs`, `plotter.rs`, `device_worker.rs`, `transfer.rs`（FTP UTF-8 検証・TFTP peer 検証）, `mikomai-llm-llamacpp/src/runtime.rs`。
- **P0-2（ロック poison 方針統一）**: `crates/mikomai-app/src/sync.rs`（`lock_or_err` / `lock_recover`）を新設し、`api.rs` / `scheduling.rs` の非テスト `.lock().unwrap()` を置換。`scheduling.rs` に poison 回復テストを追加。
- **P0-3 / P0-4（CI & WinUI Release 整合）**: `.github/workflows/quality.yml` の `rust` ジョブへ `cargo clippy --workspace --all-targets` 追加、`native-contracts` へ `sh mikomai-desktop-mac/test-core.sh` 全件と `swift build` 追加、`windows-x64` の bindings / device-worker / C# 契約テストを release 成果物参照へ統一。`Mikomai.Desktop.WinUI.csproj` の device-worker 参照も release 優先＋debug フォールバックへ修正。
- **Linux CI 互換・既存エラー修正**:
  - `crates/mikomai-adapters/src/portable_watch.rs:650`: `TaskStep` の不足フィールド（`interface`, `port`, `params`）追加（`E0063` 解消）。
  - `crates/mikomai-adapters/src/transfer.rs:605`: `while multi` を `if multi { loop { ... } }` へ変更（`clippy::while_immutable_condition` 解消）。
  - `crates/mikomai-adapters/Cargo.toml` / `crates/mikomai-app/Cargo.toml` / `crates/mikomai-adapters/src/secrets.rs`: `mikomai-app` の `[dev-dependencies]` 限定で `test-memory-secrets` feature を追加（本番 Linux ビルドのエラー返却方針は維持）。
  - `crates/mikomai-app/src/tests.rs`: TFTP ループバック UDP 受信タイムアウト（L1886）および `agent_completion_returns_after_snapshot_update_and_can_run_again` の `recv_timeout`（L1613）をデバッグ SurrealDB 初回起動に合わせ 60 秒へ延長。
- **CLI / テスト終了時 SIGABRT 修正**: `crates/mikomai-app/src/service.rs` の `MikomaiService::drop` にて、Tokio ランタイム外の同期スレッドから drop された場合のみシャットダウンスレッドを `.join()` するよう修正し、`crates/mikomai-cli/src/main.rs` の `run()` で `engine.shutdown()` を呼出。
- **P2-4（Windows 先行バグ修正）**: `DesktopPolicies.cs` に `ChatHistoryPolicy` を追加し、`MainViewModel.cs` の `Settings.HistoryLimit` 適用と `ResolveDispatchMode` への `Name` + `Host` 受け渡しを修正。`CorePoliciesAndViewModelTests.cs` に単体テスト 2 件を追加。
- **P1-6 / P3-2(一部) / P3-4(一部)**: `mikomai-core/assets/bin/netmiko_wrapper-macos-arm64`（15 MB）、`mikomai-core/src/schema/ast_validator.rs`、`mikomai-core/assets/network/__pycache__/netmiko_patches.cpython-314.pyc` を削除。`serde_yaml` を `[dev-dependencies]` へ移動。`.gitignore` を `**/__pycache__/` と `*.pyc` へ拡張。旧 Tauri 計画を `doc/archive/refactoring-plan-tauri.md` へ退避し、6 ファイルの `file:///Users/kamera25/...` 絶対パスを相対リンクへ置換、`README.md` の最新化を実施。

### 検証結果
- `cargo clippy --workspace --all-targets`: **exit 0**（変更行への警告 0 件）。既存警告ベースライン（重複除く 80 件）:
  - `mikomai-core`: lib 6 / test 7 (6 dup)
  - `mikomai-llm-llamacpp`: lib 3 / test 3 (3 dup)
  - `mikomai-adapters`: lib 8 / test 8 (8 dup) ※`json` / `SERVICE` 整理により 10→8
  - `mikomai-app`: lib 9 / test 18 (8 dup)
  - `mikomai-cli`: bin 1 / test 2 (1 dup)
  - `mikomai-bindings`: lib 41 / test 41 (41 dup)
- `cargo check --workspace --bins --lib`（dev feature なし本番チェック）: **exit 0**
- Rust ワークスペーステスト（`--test-threads=1`）:
  - `mikomai-core`: **161 passed; 0 failed**
  - `mikomai-llm`: **0 passed; 0 failed**
  - `mikomai-llm-llamacpp`: **12 passed; 0 failed**
  - `mikomai-bindings`: **0 passed; 0 failed**（`uniffi_bindgen`: **0 passed; 0 failed**）
  - `mikomai-adapters`: **46 passed; 0 failed; 5 ignored**（`e5_rag_smoke`: 1 ignored）
  - `mikomai-app`: **100 passed; 0 failed; 5 ignored**（スライス 1: 61 passed / 5 ignored / exit 0、スライス 2: 39 passed / exit 0。新規 2 テストおよび `drop` / `surviving_services` テスト含む、`SIGABRT` 解消済み）
  - `mikomai-cli`: **6 passed; 0 failed**
- C# 単体テスト（`DOTNET_ROLL_FORWARD=Major dotnet test mikomai-desktop-win/Mikomai.Desktop.Core.Tests -c Release --nologo`）: **8 passed; 0 failed**
- CLI JSONL 検証（`cargo build --workspace --bin mikomai-cli --quiet && ./target/debug/mikomai-cli chat "F220のVLAN設定方法を教えて" --debug-jsonl`）: **exit 0**、stderr 空、全 7 行有効 JSON、`seq=1..7`（`cli_request` → `agent_event` ×4 → `core_stream` → `core_response`）、末尾 `core_response.payload.status == 0`、F220 VLAN 回答テキスト確認（**モデル未設定の Markdown フォールバック経路**）。
  - 注: `package.json` の `npm run cli`（`cargo run -p mikomai-cli --`）は `--workspace` と別 feature 統合になり RocksDB の長時間再ビルドを誘発したため、`cargo build --workspace --bin mikomai-cli` で生成した同一バイナリで検証。

### 未検証範囲
- macOS 環境での `swift build` / `MikomaiDesktopCoreTests` / `scripts/test-contracts.sh`（Linux VM には Swift ツールチェーンなし）
- Windows 環境での WinUI 3 XAML ビルド・Release worker パッケージング・C# 契約テスト
- 実 GGUF モデル推論および実 E5 RAG 検索（モデル未配置）
- 実機 SSH / Telnet / Serial 接続および承認後の設定変更

---

## 8. 実施記録（Phase 1）

- **実施日**: 2026-12-22
- **基準コミット**: `5a0b92f`
- **状態**: Linux 上で検証可能な範囲の実装・検証を完了（UniFFI ABI 無変更）

### 完了項目
- **P1-1（`mikomai-app` 内部 C-ABI ループバック撤去）**:
  - `crates/mikomai-adapters/src/portable_device.rs`: `CredentialedReadOnlyTransport` に `Arc<T>`（`T: ?Sized`）実装を追加し、`ReadOnlyToolRegistry::execute` の境界を `?Sized` へ緩和。
  - `crates/mikomai-app/src/native_transport.rs`（新規）: 純 Rust の `NativeReadOnlyTransport` および `execute_fast_route` を追加（`unsafe` / `CString` / 固定バッファ上限を廃止）。単体テスト 2 件追加。
  - `crates/mikomai-app/src/chat_input.rs` / `chat.rs` / `attachment_upload.rs`: `legacy_args()` と `base64` 依存、`prepare_attachments()` を削除し、`registered_devices()`・`prepare_typed_attachments_for()`・`&[ChatAttachment]` 直接受け渡しへ移行。
  - `crates/mikomai-app/src/debug_trace.rs` / `llm_runtime.rs`: `Scope` / `SINK` / `CString` / `unsafe` を撤去し、`with_listener` へ統一（macOS 向け ignored テストも更新）。
  - `crates/mikomai-app/src/agent_reporter.rs` / `agent_executor.rs` / `agent_chat.rs` / `native_execution.rs` / `api.rs` / `lib.rs`: `AgentReporter`（`ChatListener`）・`AgentExecutor`（`Arc<dyn CredentialedReadOnlyTransport>`）・純 Rust の `invoke_agent` / `run_agent_chat` へ置換し、`tool_callback` / `copy_output` / `std::ffi` と旧 re-export を撤去。`configure_logging` を `mikomai-app` から再公開。
  - 削除: `crates/mikomai-app/src/owned_bridge.rs`, `crates/mikomai-app/src/bridge.rs`, `crates/mikomai-app/src/callback_transport.rs`。
  - `crates/mikomai-app/src/tests.rs`: 対象 16 テストを `FnTransport::new` / `agent_request` / `chat_device` / `capture_listener` / 型付き `ChatAttachment::Image` の純 Rust ヘルパーへ移行（`crates/mikomai-app/src/` の `unsafe` ブロック 0 件）。
- **P1-2（`AppError` 統一）**:
  - `crates/mikomai-app/src/error.rs`: `invalid_input` / `cancelled` / `timeout` / `unknown` / `from_legacy_message` と単体テスト 2 件を追加。
  - `crates/mikomai-app/src/api.rs`: `Engine::submit` のエラー生成と分岐を `AppError::invalid_input` / `ErrorCode` マッチへ統一し、`Engine::run` の戻り値を `Result<(TaskEventKind, String), AppError>` 化（`ExecuteApproved` の `JoinError` を `AppError::unknown` で直接分類、`RerunAgentTaskDeterministic` / `RegisterTaskFromAgentHistory` を `event_payload` 直接送信へ移行）。
- **P1-3（`mikomai-cli` 依存整理・イベント駆動待機）**:
  - `crates/mikomai-cli/Cargo.toml` から `mikomai-llm-llamacpp` 直接依存を削除し、`crates/mikomai-cli/src/logging.rs` を削除して `mikomai_app::configure_logging` を使用。
  - `crates/mikomai-cli/src/main.rs`: `contract` / `wait_task`（4 箇所の `submit_and_wait`）/ `chat` の `thread::sleep` ポーリング 3 箇所を `subscribe_events`（`EventListener` + `mpsc`）によるイベント駆動待機へ置換（`crates/mikomai-cli/src/` の `thread::sleep` 0 件）。`event_wait_tests::submit_and_wait_returns_contract_result_and_propagates_failure` を追加。
- **P1-4（`mikomai-bindings` の `params_json` 厳格化・単体テスト追加）**:
  - `crates/mikomai-bindings/src/watch_contract.rs`: `TaskStep` / `WatchProgram` / `WatchCreateRequest` / `WatchUpdateRequest` / `WatchMutation` の受信変換を `TryFrom<..., Error = AppError>` 化し、不正な `params_json` を `ErrorCode::InvalidInput`（`retryable: false`）で拒否。単体テスト 3 件を追加。
  - `crates/mikomai-bindings/src/lib.rs`: `Command::MutateWatch` で `mutation.try_into()?` を呼び出し、単体テスト 5 件を追加。UniFFI 生成物（`mikomai-desktop-mac/` / `mikomai-desktop-win/` / `contracts/`）への差分は 0 件。

### 検証結果
- 静的・ABI 確認:
  - `rg -n "unsafe" crates/mikomai-app/src/`: 0 ブロック（`operations.rs:81` のエラー文言のみ）
  - `rg -n "thread::sleep" crates/mikomai-cli/src/`: 0 件
  - `git diff -- mikomai-desktop-mac/ mikomai-desktop-win/ contracts/`: 差分なし
- `cargo clippy --workspace --all-targets`: **exit 0**（変更行への警告 0 件）。重複除く警告 **80 件 → 75 件**（-5 件）:
  - `mikomai-core`: lib 6 / test 7（6 dup）
  - `mikomai-llm-llamacpp`: lib 3 / test 3（3 dup）
  - `mikomai-adapters`: lib 8 / test 8（8 dup）
  - `mikomai-app`: lib **9→6** / test **18→14**（5 dup、19→15 unique）
  - `mikomai-cli`: bin 1 / test **2→1**（1 dup、2→1 unique）
  - `mikomai-bindings`: lib 41 / test 41（41 dup）
- `cargo check --workspace --bins --lib`: **exit 0**
- Rust ワークスペーステスト（`--test-threads=1`）:
  - `mikomai-core`: **161 passed; 0 failed**
  - `mikomai-llm-llamacpp`: **12 passed; 0 failed**
  - `mikomai-llm`: **0 passed; 0 failed**
  - `mikomai-adapters`: **46 passed; 0 failed; 5 ignored**（`e5_rag_smoke`: 1 ignored）
  - `mikomai-bindings`: **8 passed; 0 failed**（新規 8 件、`uniffi-bindgen`: 0 passed; 0 failed）
  - `mikomai-cli`: **7 passed; 0 failed**（新規 1 件）
  - `mikomai-app`: **103 passed; 0 failed; 5 ignored**（スライス 1: 64 passed / 5 ignored / exit 0、スライス 2: 39 passed / exit 0。新規 `error::tests` 2 件・`native_transport::tests` 2 件含む）
- CLI JSONL 検証（`cargo build --workspace --bin mikomai-cli --quiet && ./target/debug/mikomai-cli chat "F220のVLAN設定方法を教えて" --debug-jsonl`）: **exit 0**、stderr 空、全 7 行有効 JSON、`seq=1..7`（`cli_request` → `agent_event` ×4 → `core_stream` → `core_response`）、末尾 `core_response.payload.status == 0`、`text_len=1992`（**モデル未設定の Markdown フォールバック経路**）。
  - 注: `npm run cli` は `--workspace` と別 feature 統合になり RocksDB の長時間再ビルドを誘発するため、`cargo build --workspace --bin mikomai-cli` で生成した同一バイナリで検証。

### 未検証範囲
- macOS 環境での `swift build` / `MikomaiDesktopCoreTests` / `scripts/test-contracts.sh`（Linux VM には Swift ツールチェーンなし）
- Windows 環境での WinUI 3 XAML ビルド・C# 単体／契約テスト（C# 側は Phase 1 未変更のため再実行なし）
- 実 GGUF モデル推論および実 E5 RAG 検索（モデル未配置）
- 実機 SSH / Telnet / Serial 接続および承認後の設定変更

---

## 9. 実施記録（Phase 2A）

Phase 2A として、`P1-5`（`MikomaiService` の `data_dir` 注入とテスト並列化）、`P2-1`（`mikomai-bindings` のドメイン別ファイル分割と警告解消）、および `P2-2` 第1弾（`mikomai-app` の `api/`・`tests/` 分割）を実施した。

### 完了項目
1. **P1-5: `data_dir` 注入と `TEST_ENV_LOCK` / プロセス環境変数書き換えの完全撤去**
   - [crates/mikomai-app/src/service.rs](../crates/mikomai-app/src/service.rs): `MikomaiService` に `data_dir: Option<PathBuf>` と `with_data_dir` / `data_dir()` を追加し、`MikomaiService::at(path)` が DB とデータディレクトリを分離保持するよう変更（あわせて `validate_document` を `#[cfg(test)]` より前へ移動し `clippy::items_after_test_module` を解消）。
   - [crates/mikomai-app/src/runtime_support.rs](../crates/mikomai-app/src/runtime_support.rs): `portable_app_data_dir()` が `TaskContext::current()` の `service.data_dir()` を環境変数より先に参照するよう変更。
   - [crates/mikomai-app/src/operation_proposal.rs](../crates/mikomai-app/src/operation_proposal.rs)・[crates/mikomai-app/src/api/tests.rs](../crates/mikomai-app/src/api/tests.rs)・[crates/mikomai-app/src/tests/](../crates/mikomai-app/src/tests/): `TEST_ENV_LOCK`・`restore_env`・全 `std::env::set_var` / `remove_var` 呼び出しを削除（`crates/mikomai-app/src/` 内 0 件）。
   - [.github/workflows/quality.yml](../.github/workflows/quality.yml): `rust`・`windows-x64` 両ジョブの `cargo test --workspace -- --test-threads=1` を並列実行 `cargo test --workspace` へ更新。
2. **P2-1: `mikomai-bindings` 分割（UniFFI ABI バイト完全一致維持）**
   - [crates/mikomai-bindings/src/lib.rs](../crates/mikomai-bindings/src/lib.rs)（2,320行 → 279行）を 8 ドメインファイル（`error.rs` 48行、`chat.rs` 110行、`connections.rs` 130行、`sessions.rs` 178行、`settings.rs` 177行、`events.rs` 400行、`queries.rs` 840行、`service.rs` 180行）へ分割。
   - UniFFI が `module_path!()` をチェックサムに含める仕様のため、`lib.rs` から `include!()` で読み込む構成とし、チェックイン済み Swift / C# バインディングとチェックサム含めバイト完全一致を維持。あわせて `clippy::redundant_field_names` 等を解消し、`mikomai-bindings` の clippy 警告を 0 件に削減。
3. **P2-2 第1弾: `mikomai-app` の `api/`・`tests/` 分割**
   - `crates/mikomai-app/src/api.rs`（1,596行）を削除し、[crates/mikomai-app/src/api/](../crates/mikomai-app/src/api/)（`mod.rs` 28行、`types.rs` 152行、`engine.rs` 587行、`run.rs` 444行、`context.rs` 67行、`tests.rs` 363行）へ分割。
   - `crates/mikomai-app/src/tests.rs`（1,940行）を削除し、[crates/mikomai-app/src/tests/](../crates/mikomai-app/src/tests/)（`mod.rs` 195行、`assistant_chat.rs` 256行、`agent_chat.rs` 556行、`executors.rs` 507行、`operations.rs` 370行）へ分割。

### 検証結果
- **静的検証**: `rg -n "TEST_ENV_LOCK|std::env::set_var|std::env::remove_var" crates/mikomai-app/src/` → 0 件。
- **Clippy / Check**: `cargo clippy --workspace --all-targets` exit 0（ユニーク警告箇所 **75 → 30**、`mikomai-bindings` は 0 件）、`cargo check --workspace --bins --lib` exit 0。
- **UniFFI バイト一致検証**: `target/debug/uniffi-bindgen generate --library target/debug/libmikomai_bindings.so --language swift` の出力とリポジトリ内 `MikomaiBindings.swift` / `MikomaiGeneratedFFI.h` / `module.modulemap` が **差分 0 行**。`mikomai-desktop-mac/`・`mikomai-desktop-win/`・`contracts/` 無変更。
- **並列ワークスペーステスト（`--test-threads=1` なし）**: 全 337 件合格（失敗 0、ignored 11）
  - `mikomai-core`: 161/161（2.09s）
  - `mikomai-adapters`: 46/46（5 ignored、81.18s）+ `e5_rag_smoke`（1 ignored）
  - `mikomai-llm-llamacpp`: 12/12（0.00s）
  - `mikomai-cli`: 7/7（16.34s）
  - `mikomai-bindings`: 8/8（0.00s）
  - `mikomai-app`: 103/103（5 ignored、229.44s）
- **必須 CLI 検証（`AGENTS.md`）**: `./target/debug/mikomai-cli chat "F220のVLAN設定方法を教えて" --debug-jsonl`（feature unification 回避のため `--workspace --bin mikomai-cli` でビルドしたバイナリを実行）→ exit 0、stderr 0 bytes、全 7 行が有効な JSON（`seq=1..7`、`cli_request` → `agent_event`×4 → `core_stream` → `core_response`）、`core_response.payload.status == 0`、`payload.text` は 1,992 文字（GGUF 未配置環境のため Markdown フォールバック応答）。

### 未検証範囲
- macOS 環境での `swift build` / `MikomaiDesktopCoreTests` / `scripts/test-contracts.sh`（Linux VM には Swift ツールチェーンなし）
- Windows 環境での WinUI 3 XAML ビルド・C# 単体／契約テスト（C# 側は未変更のため再実行なし）
- 実 GGUF モデル推論および実 E5 RAG 検索（モデル未配置）
- 実機 SSH / Telnet / Serial 接続および承認後の設定変更
- **Phase 2B 残課題**: 残りの 1,000 行超 Rust ファイル（`mikomai-core/src/watch.rs`, `crates/mikomai-adapters/src/portable_graph.rs`, `mikomai-core/src/network/arp.rs`, `crates/mikomai-adapters/src/transfer.rs`, `mikomai-core/src/agent.rs`, `crates/mikomai-app/src/native_execution.rs`, `crates/mikomai-app/src/watch.rs` 等）

---

## 10. 実施記録（Phase 2B）

Phase 2B として、ワークスペース内に残っていた 1,000 行超の Rust ファイル 8 本すべてを責務ごとのサブモジュールへ分割し、`P2-2` および **Phase 2 全体**を完了した。

### 完了項目（1,000 行超ファイル 8 本 → 0 本）
1. **`mikomai-core/src/watch.rs`（1,690行）→ [mikomai-core/src/watch/](../mikomai-core/src/watch/)**
   - `mod.rs`（12行）、`types.rs`（421行）、`step.rs`（424行）、`evaluation.rs`（214行）、`schedule.rs`（394行）、`tests.rs`（244行）
   - `clippy::cloned_ref_to_slice_refs` を解消（`std::slice::from_ref(&ok_step)`）。
2. **`mikomai-core/src/network/arp.rs`（1,271行）→ [mikomai-core/src/network/arp/](../mikomai-core/src/network/arp/)**
   - `mod.rs`（9行）、`canonical.rs`（397行）、`nev.rs`（371行）、`observed.rs`（134行）、`tests.rs`（374行、`include_str!("../fixtures/yamaha-show-arp.txt")` へ更新）。
3. **`mikomai-core/src/agent.rs`（1,223行）→ [mikomai-core/src/agent/](../mikomai-core/src/agent/)**
   - `mod.rs`（12行）、`inventory.rs`（265行）、`planner.rs`（365行）、`tests.rs`（599行）。
   - `clippy::needless_borrow` 3 件を解消し、`ping_statistics_target` を `pub(crate)` 再公開。
4. **`crates/mikomai-adapters/src/portable_graph.rs`（1,650行）→ [crates/mikomai-adapters/src/portable_graph/](../crates/mikomai-adapters/src/portable_graph/)**
   - `mod.rs`（198行）、`types.rs`（292行）、`documents.rs`（134行、テスト領域間に混在していた本番関数を集約）、`rag.rs`（128行）、`ingest.rs`（295行）、`query.rs`（367行）、`tests.rs`（269行）。
   - `OpenOptions` へ `.truncate(false)` を明示し clippy 警告を解消。
5. **`crates/mikomai-adapters/src/transfer.rs`（1,238行）→ [crates/mikomai-adapters/src/transfer/](../crates/mikomai-adapters/src/transfer/)**
   - `mod.rs`（152行）、`validation.rs`（220行）、`ftp.rs`（219行）、`tftp.rs`（234行）、`serial.rs`（108行）、`tests.rs`（340行）。
   - `if let Err(_)` を `.is_err()` へ簡素化し clippy 警告を解消。
6. **`crates/mikomai-llm-llamacpp/src/lib.rs`（1,511行）→ [crates/mikomai-llm-llamacpp/src/](../crates/mikomai-llm-llamacpp/src/)**
   - `lib.rs`（232行）、`policy.rs`（92行）、`context.rs`（189行）、`mtp.rs`（306行）、`inference.rs`（458行）、`ports.rs`（136行）、`tests.rs`（150行）、既存 `logging.rs`（116行）・`runtime.rs`（480行、`InferOptions` 呼び出し更新）。
   - `MtpInferConfig`・`InferOptions` 構造体導入により `clippy::too_many_arguments` 2 件を解消し、`64.max(16).min(...)` を `64.min(...)` へ整理（**`mikomai-llm-llamacpp` の clippy 警告 0 件**）。
7. **`crates/mikomai-app/src/native_execution.rs`（1,102行）→ [crates/mikomai-app/src/native_execution/](../crates/mikomai-app/src/native_execution/)**
   - `mod.rs`（369行）、`commands.rs`（208行）、`host.rs`（127行）、`approved.rs`（306行）、`tests.rs`（114行）。
   - 不要な `.trim()` を削除し clippy 警告を解消。
8. **`crates/mikomai-app/src/watch.rs`（1,065行）→ [crates/mikomai-app/src/watch/](../crates/mikomai-app/src/watch/)**
   - `mod.rs`（196行）、`execution.rs`（404行）、`mutations.rs`（114行）、`proposal.rs`（213行）、`tests.rs`（155行）。
   - 文字判定クロージャを配列パターンへ簡素化し clippy 警告を解消。

### 検証結果
- **ファイルサイズ確認**: `mikomai-core` / `crates` 配下で 1,000 行超の `.rs` ファイルは **0 本**（最大は `crates/mikomai-bindings/src/watch_contract.rs` の 887 行）。
- **Clippy / Check**: `cargo clippy --workspace --all-targets` exit 0（ユニーク警告箇所 **30 → 19**：`mikomai-core` 3 / `mikomai-llm-llamacpp` 0 / `mikomai-adapters` 6 / `mikomai-app` 9 / `mikomai-bindings` 0 / `mikomai-cli` 1）、`cargo check --workspace --bins --lib` exit 0。
- **UniFFI バイト一致検証**: `target/debug/uniffi-bindgen generate --library target/debug/libmikomai_bindings.so --language swift` の出力とリポジトリ内 `MikomaiBindings.swift` / `MikomaiGeneratedFFI.h` / `module.modulemap` が **差分 0 行**。`mikomai-desktop-mac/`・`mikomai-desktop-win/`・`contracts/` 無変更。
- **並列ワークスペーステスト（`--test-threads=1` なし）**: 全 **337 件合格 / 0 失敗**（ignored 11）
  - `mikomai-core`: 161/161（1.98s）
  - `mikomai-adapters`: 46/46（5 ignored、69.35s）+ `e5_rag_smoke`（1 ignored）
  - `mikomai-llm-llamacpp`: 12/12（0.00s）
  - `mikomai-cli`: 7/7（13.62s）
  - `mikomai-bindings`: 8/8（0.00s）
  - `mikomai-app`: 103/103（5 ignored、177.22s）
- **必須 CLI 検証（`AGENTS.md`）**: `./target/debug/mikomai-cli chat "F220のVLAN設定方法を教えて" --debug-jsonl`（feature unification 回避のため `--workspace --bin mikomai-cli` でビルドしたバイナリを実行）→ exit 0、stderr 0 bytes、全 7 行が有効な JSON（`seq=1..7`、`cli_request` → `agent_event`×4 → `core_stream` → `core_response`）、`core_response.payload.status == 0`、`payload.text` は 1,992 文字（GGUF 未配置環境のため Markdown フォールバック応答）。

### 未検証範囲・次フェーズ
- macOS 環境での `swift build` / `MikomaiDesktopCoreTests` / `scripts/test-contracts.sh`（Linux VM には Swift ツールチェーンなし）
- Windows 環境での WinUI 3 XAML ビルド・C# 単体／契約テスト（C# 側は未変更のため再実行なし）
- 実 GGUF モデル推論および実 E5 RAG 検索（モデル未配置）
- 実機 SSH / Telnet / Serial 接続および承認後の設定変更
- **残フェーズ**: Phase 3（macOS SwiftUI 分割・DI 化・テスト統合）、Phase 4（Windows WinUI 3 `MainViewModel.cs` 分割と OS 間パリティ）、Phase 5（Python Worker・評価スクリプト・`rustfmt.toml` / `clean.sh` 整備）。

---

## 11. 実施記録（Phase 3）

Phase 3 として、`P2-3`（macOS SwiftUI 分割・機能別 Store 分離・`didSet` 排除・`MikomaiServiceProtocol` DI 化・`FilePanelPresenter` 統一）および `P3-1`（macOS テストランナー統合と孤立テスト組み込み）を実施した。Rust クレート、`MikomaiBindings.swift`、`MikomaiGeneratedFFI/`、`mikomai-desktop-win/`、`contracts/` は無変更。

### 完了項目

#### 1. `MikomaiServiceProtocol` による DI 化と単体テスト
- [MikomaiService+Queries.swift](../mikomai-desktop-mac/Sources/MikomaiBindings/MikomaiService+Queries.swift): `public extension MikomaiService` → `public extension MikomaiServiceProtocol` に拡張。
- `MikomaiDesktopCore` の全 14 ラッパー（`NativeSettings`, `NativeSessions`, `NativeConnections`, `NativeAgentTasks`, `NativeWatches`, `NativeModel`, `NativeOperations`, `NativeCredentials`, `NativeDispatch`, `NativeQueries`, `InterfaceObservationPolicy`, `LocalNDPUtility`, `LocalRoutingUtility`, `NetworkUtilityPolicies`）に `service: any MikomaiServiceProtocol = desktopService` を導入。
- [DesktopModels.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/DesktopModels.swift)（重複 import 削除 + `SettingsManager.load`/`save` DI）と [OperationCoordinator.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/OperationCoordinator.swift)（68行、`init(model:service:)` DI）を更新。
- [ServiceInjectionTests.swift](../mikomai-desktop-mac/Tests/MikomaiDesktopCoreTests/ServiceInjectionTests.swift)（102行）を新規追加（`MockMikomaiService: MikomaiServiceProtocol, @unchecked Sendable` で `NativeSettings`, `NativeSessions`, `NativeConnections`, `NativeDispatch`, `taskSnapshot` を検証）。

#### 2. `FilePanelPresenter` 統一
- [FilePanelPresenter.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/FilePanelPresenter.swift)（83行）へ `openFiles` / `openFile` / `openDirectory` / `saveFile` を集約。
- `CoreDebugView.swift`、`ExecutionTerminalView.swift`、`NetworkDiagramView.swift`、`DesktopModel+Chat.swift`、`SettingsWorkspace.swift` の直接 `NSOpenPanel()` / `NSSavePanel()` 呼び出しを置換。`Sources/` 配下での直接生成は `FilePanelPresenter.swift` の 3 箇所のみ。

#### 3. 5 つの機能別 Store 抽出・`didSet` 排除・`DesktopModel` / `Chat` 整理
- すべて `@MainActor final class ...: ObservableObject`、`import Combine`、`didSet` なし、明示永続化、`MikomaiServiceProtocol` DI 構成：
  - [SessionStore.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/SessionStore.swift)（119行）— `persist()` / `flushSynchronously()` に統一し、`suppressAutoPersistSessions` / `withBatchSessionUpdate` を廃止。
  - [ConnectionStore.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/ConnectionStore.swift)（81行）— `save` / `delete` / `test` / `cancelTest`。
  - [SettingsStore.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/SettingsStore.swift)（447行）— `updateDocumentsDirectory` / `updateKnowledgeDirectory` / `updateModelPath` / `applyCachedModel` / `selectMtpModel` / `selectMmprojModel` / `HuggingFaceModelDownloader` を集約。
  - [AgentTaskStore.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/AgentTaskStore.swift)（229行）— タスク履歴・監査・再実行準備・登録キュー。
  - [WatchStore.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/WatchStore.swift)（205行）— 監視ライフサイクル・通知・タスク提案承認/却下。
- [DesktopModel.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/DesktopModel.swift)（453行）を 5 Store のコーディネータへ縮小（`Combine` で `objectWillChange` 転送、`onPersistenceError` 配線、`resumeActiveChatTask` / `resumeOperationTask` / `cancelOperationTask` 提供）。
- [DesktopModel+Chat.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/DesktopModel+Chat.swift)（517行）の `submit(_:)` を 7 つの責務別メソッドへ分解し、`desktopService` 直接参照と `withBatchSessionUpdate` を撤去。
- 旧 `DesktopModel+Connections.swift` / `DesktopModel+Settings.swift` / `DesktopModel+Watch.swift` を削除。

#### 4. SwiftUI 巨大 View の分割（`HistorySelectionRow`・`minHeight: 36`・アクセシビリティ維持）
- **`DesktopWindow.swift`（1,135行）→ 6 ファイル**
  - [DesktopWindow.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/DesktopWindow.swift)（325行、シェル・ツールバー・タイリング制御・`ConnectionEditor` シートへの `onTestConnection`/`onCancelTest` 注入）
  - [DesktopWindowHelpers.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/DesktopWindowHelpers.swift)（117行、`WindowAccessor` / `WindowTitleDragRegion` / `ToolbarHeaderSizing`）
  - [DesktopWindowSidebar.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/DesktopWindowSidebar.swift)（143行、`DesktopActivityBar` / `DesktopHistorySidebar`）
  - [DesktopChatWorkspace.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/DesktopChatWorkspace.swift)（380行、チャット表示・スクロール追従・添付ドロップ・`@` ホスト候補 `HistorySelectionRow`・`model.resumeActiveChatTask()`）
  - [DesktopRightSidePane.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/DesktopRightSidePane.swift)（168行、差分/実行/ログ/デバッグ切替・`model.resumeOperationTask()`/`cancelOperationTask()`・未使用 `lineDiff` 削除）
  - [DesktopStatusBar.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/DesktopStatusBar.swift)（65行）
- **`SettingsWorkspace.swift`（728行）→ 5 ファイル**
  - [SettingsWorkspace.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/SettingsWorkspace.swift)（151行、カテゴリ一覧 `HistorySelectionRow`・`FolderPickerRow` の `FilePanelPresenter.openDirectory` 化）
  - [SettingsChatNetworkSection.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/SettingsChatNetworkSection.swift)（142行）
  - [SettingsModelSection.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/SettingsModelSection.swift)（265行、プリセット `HistorySelectionRow`・明示 `updateModelPath` バインディング・`model.applyCachedModel()` / `model.selectMtpModel()`）
  - [SettingsVisionSection.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/SettingsVisionSection.swift)（50行、`model.selectMmprojModel()`）
  - [SettingsKnowledgeSection.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/SettingsKnowledgeSection.swift)（136行、RAG フォルダ明示更新バインディング・`SettingsNativeSection`）
- **`ConnectionsWorkspace.swift`（450行）→ 2 ファイル**
  - [ConnectionsWorkspace.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/ConnectionsWorkspace.swift)（117行、テーブル・`minHeight: 36`・ダブルクリック/コンテキストメニュー維持）
  - [ConnectionEditor.swift](../mikomai-desktop-mac/Sources/MikomaiDesktopMac/ConnectionEditor.swift)（341行、既存テスト互換のデフォルト引数付き `onCancelTest` 追加）

#### 5. 統合 macOS テストランナー（`P3-1`）
- [test-all.sh](../mikomai-desktop-mac/test-all.sh)（241行）を新規追加：SDK 解決（`MIKOMAI_MACOS_SDK` → `SDKROOT` → `xcrun` → `MacOSX26.5.sdk`）、`mktemp -d` + `trap` 掃除（`MIKOMAI_KEEP_CHECK_ARTIFACTS=1` で保持）、正規 `module.modulemap`、動的 SwiftPM 成果物・ソース列挙、`core` / `debug-terminal` / `pane-drag` / `chat-composer` / `local-routing` / `chat-window` / `chat-scroll` / `connections` / `accessibility` / `execution-queue` / `agent-task-rerun` / `network-diagram` / `interface`（opt-in） / `headless` / `all` に対応。
- 孤立していた 3 スイート（`ChatScrollChecks` / `AgentTaskRerunChecks` / `NetworkDiagramChecks`）および opt-in `InterfaceChecks` を組み込み。
- 既存 `test-{accessibility,chat-composer,chat-window,connections,debug-terminal,execution-queue,local-routing,pane-drag}.sh` の 8 本を `test-all.sh <suite> "$@"` への薄いラッパーへ整理（`MIKOMAI_WINDOW_CHECK_SOURCE` / `MIKOMAI_EXECUTION_CHECK_SOURCE` 互換維持）。
- [test-core.sh](../mikomai-desktop-mac/test-core.sh) を `SDKROOT` 対応に更新。
- [ChatWindowChecks.swift](../mikomai-desktop-mac/Tests/ChatWindowChecks/ChatWindowChecks.swift) / [AccessibilityChecks.swift](../mikomai-desktop-mac/Tests/AccessibilityChecks/AccessibilityChecks.swift) / [ChatScrollChecks.swift](../mikomai-desktop-mac/Tests/ChatScrollChecks/ChatScrollChecks.swift) の `/private/tmp/mikomai-full-check` ハードコードを `MIKOMAI_CHECK_DIR` 環境変数（既定値フォールバック付き）へ置換。

### 検証結果（Linux VM 上）
- **静的インバリアント**:
  - `NSOpenPanel(` / `NSSavePanel(` in `mikomai-desktop-mac/Sources/`: `FilePanelPresenter.swift` の 3 箇所のみ。
  - `desktopService` in `Sources/MikomaiDesktopMac/`: View / `OperationCoordinator` 本体は **0 件**（各 Store / `DesktopModel` / `OperationCoordinator` / `SettingsManager` のデフォルト引数のみ）。
  - `\bdidSet\b` in `Sources/MikomaiDesktopMac/`: Store / View は **0 件**（無変更の `AccessibleButton.swift` の 4 箇所のみ）。
  - `withBatchSessionUpdate|suppressAutoPersistSessions|isRestoringPersistence`: **0 件**。
  - `HistorySelectionRow` および `minHeight: 36`: 全箇所維持。
  - 無変更ディレクトリ（`MikomaiBindings.swift`, `MikomaiGeneratedFFI/`, `mikomai-desktop-win/`, `contracts/`, `crates/`, `mikomai-core/`）の `git diff --stat`: **空**。
  - `Sources/MikomaiDesktopMac/*.swift` 最大ファイル: `DesktopModel+Chat.swift`（517行、合計 8,609行）。
- **Swift 構文・参照静的監査（Python）**: 対象 90 ファイルで `DELIMITER_BALANCE_OK`（`{}` / `()` / `[]`・文字列補間・コメント考慮）、`IMPORT_CHECK_WARNINGS=0`、`DUPLICATE_TOP_OR_INNER_TYPES: {}`、`MISSING_MODEL_MEMBERS: []`、`PRIVATE_EXTRACTED_TYPES: []`、`MISSING_TEST_MODEL_MEMBERS: []`、`MISSING_STORE_MEMBERS: []`、`MISSING_SERVICE_PROTO_METHODS: []`。
- **シェルスクリプト構文**: `sh -n mikomai-desktop-mac/test-all.sh mikomai-desktop-mac/test-*.sh` exit 0（`SHELL_SYNTAX_OK`）。
- **Rust ワークスペース**: `cargo check --workspace --bins --lib` exit 0、`cargo clippy --workspace --all-targets` exit 0（ターゲット重複込み `warning:` 行 27 件、Rust 側無変更）。
- **必須 CLI 検証（`AGENTS.md`）**: `./target/debug/mikomai-cli chat "F220のVLAN設定方法を教えて" --debug-jsonl` → exit 0、stderr 0 bytes、全 7 行が有効な JSON（`seq=1..7`、`cli_request` → `agent_event`×4 → `core_stream` → `core_response`）、`core_response.payload.status == 0`、`payload.text` は 1,992 文字（GGUF 未配置環境のため Markdown フォールバック応答）。

### 未検証範囲・次フェーズ
- **macOS ツールチェーン必須項目（本 Linux VM には `swift` / `swiftc` 不在のため未実行）**: `swift build`、`mikomai-desktop-mac/test-all.sh core`（`ServiceInjectionTests` 含む）、`mikomai-desktop-mac/test-all.sh all`（AppKit GUI・Accessibility・PNG 出力・`AgentTaskRerunChecks`・`NetworkDiagramChecks`・`ChatScrollChecks`）、`macos-26` CI での最終確認。
- Windows 環境での WinUI 3 XAML ビルド・C# 単体／契約テスト（C# 側は未変更のため再実行なし）
- 実 GGUF モデル推論および実 E5 RAG 検索（モデル未配置）
- 実機 SSH / Telnet / Serial 接続および承認後の設定変更
- **残フェーズ**: Phase 4（Windows WinUI 3 `MainViewModel.cs` 分割と OS 間パリティ）、Phase 5（Python Worker・評価スクリプト・`rustfmt.toml` / `clean.sh` 整備）。

---

## 12. 実施記録（Phase 4）

Phase 4 として、`P2-4`（Windows WinUI 3 `MainViewModel.cs` のドメイン別 ViewModel 分割、既存 UniFFI コマンド/クエリ配線、macOS/Rust との OS 間パリティ解消）を完了した。Rust クレート、`contracts/csharp/Generated/`、`mikomai-desktop-mac/`、`mikomai-desktop-win/Mikomai.Desktop.WinUI/`（`.xaml` / `.xaml.cs`、`HistorySelectionRow` 含む）は無変更。

### 完了項目

#### 1. モデル・既定値・イベント型のパリティ整備
- [DesktopModels.cs](../mikomai-desktop-win/Mikomai.Desktop.Core/Models/DesktopModels.cs)（395行）
  - `SettingsModel.Default` を Rust `SettingsRecord::default()` / macOS `DesktopSettings` に一致化（`HistoryLimit`: 20→**5**、`Temperature`: 0.2→**0.0**、`CacheExpiryMinutes`: 30→**10**、`PromptKeepTokens`: 512→**500**）。
  - 追加レコード: `HostSuggestionItem`、`QueuedChatSubmissionItem`、`ConnectionValidationResult`、`ConnectionTestResultItem`、`DeviceLockWaitItem`、`TaskProposalItem`。
  - `TaskEventModel` 末尾に省略可能引数 `LockWait` / `TaskProposal` を追加（既存呼び出し互換維持）。

#### 2. OS 間共通ポリシー整備（`DataPathsPolicy` / `DeviceCompletionPolicy` / `ChatPolicies.cs`）
- [DesktopPolicies.cs](../mikomai-desktop-win/Mikomai.Desktop.Core/Policies/DesktopPolicies.cs)（567行）
  - `DataPathsPolicy`: `KnowledgeDirectory`、`ExpandTilde`、`ResolveDocumentsDirectory`、`ResolveKnowledgeDirectory` を追加（設定値 → 環境変数 → `nw-docs` バンドル/カレント → 既定値の順）。
  - `DeviceCompletionPolicy`: `@` / 全角 `＠` メンション抽出、全角 ASCII 正規化、`localhost`（`"このコンピュータ"`）・登録機器・`recentIps`（`"過去に投入したIPアドレス"`）候補、`SuggestHosts` / `Suggest` 互換オーバーロード、メンション置換時の末尾スペース付与、履歴ホスト抽出 `ExtractRecentHostCandidates`、`UpdateRecentHosts`（上限 10 件）を追加。
- [ChatPolicies.cs](../mikomai-desktop-win/Mikomai.Desktop.Core/Policies/ChatPolicies.cs)（155行、新規）
  - `ChatSubmissionPolicy`（タイトル切り詰め長を **28→36 文字**に統一、`DefaultSessionTitle` / `DefaultAttachmentPrompt` / `CanStop`）。
  - `ChatSubmissionQueue`（生成中・停止中の FIFO 送信キュー、空送信拒否、削除済み会話の掃除）。
  - `ChatResponseLifecycle`（停止要求後の遅延チャンク拒否、部分応答保持、`FinalText` 生成、古い `requestId` 完了の無視）。
  - `ConnectionProtocolPolicy`（`SSH` / `Telnet` / `Console` 正規化・既定ポート）。

#### 3. 既存 UniFFI コマンド/クエリ/イベントの配線
- [IMikomaiClient.cs](../mikomai-desktop-win/Mikomai.Desktop.Core/Services/IMikomaiClient.cs)（56行）および [UniFfiMikomaiClient.cs](../mikomai-desktop-win/Mikomai.Desktop.Core/Bindings/UniFfiMikomaiClient.cs)（655行）
  - `ToConnectionRecord` / `FromConnectionRecord` へ変換を集約。
  - `SubmitTestConnection`（`Command.TestConnection`）、`ValidateConnection`（`Query.ConnectionPolicy`）、`ApplyCredentialFlags`（`Query.ApplyCredentialFlags`）を実装。
  - `MapEvent` で `TaskEventPayload.LockWait` / `TaskEventPayload.TaskProposal` をマップ。

#### 4. `MainViewModel.cs`（857行）の 7 ドメイン ViewModel 分割
- [CollectionHelpers.cs](../mikomai-desktop-win/Mikomai.Desktop.Core/ViewModels/CollectionHelpers.cs)（15行）— `ReplaceAll<T>` 共通化。
- [RightPaneViewModel.cs](../mikomai-desktop-win/Mikomai.Desktop.Core/ViewModels/RightPaneViewModel.cs)（53行）— Diff / 実行 / ログ / デバッグ表示・ペイン開閉/リサイズ。
- [SessionViewModel.cs](../mikomai-desktop-win/Mikomai.Desktop.Core/ViewModels/SessionViewModel.cs)（162行）— 会話作成・選択・改名・削除・永続化。
- [SettingsViewModel.cs](../mikomai-desktop-win/Mikomai.Desktop.Core/ViewModels/SettingsViewModel.cs)（114行）— 起動時モデル自動構成、`SaveSettings`、`RecordRecentHosts`。
- [ConnectionsViewModel.cs](../mikomai-desktop-win/Mikomai.Desktop.Core/ViewModels/ConnectionsViewModel.cs)（172行）— 検証・資格情報フラグ更新・保存/削除・接続テスト開始/中止/結果反映。
- [MonitoringViewModel.cs](../mikomai-desktop-win/Mikomai.Desktop.Core/ViewModels/MonitoringViewModel.cs)（164行）— 監視スケジューラ・CRUD・未読件数 `TotalUnreadNotifications`。
- [AgentTasksViewModel.cs](../mikomai-desktop-win/Mikomai.Desktop.Core/ViewModels/AgentTasksViewModel.cs)（160行）— エージェント履歴・監査ログ・再実行履歴読込・タスク登録キュー。
- [ChatViewModel.cs](../mikomai-desktop-win/Mikomai.Desktop.Core/ViewModels/ChatViewModel.cs)（542行）— FIFO 送信キュー、キャンセル時遅延チャンク拒否、別セッション切替安全性、`recentIps` 更新、ドキュメント/ナレッジパス解決、`LockWait` / `TaskProposal` 対応、承認ゲート維持。
- [MainViewModel.cs](../mikomai-desktop-win/Mikomai.Desktop.Core/ViewModels/MainViewModel.cs)（423行）— 7 ViewModel の薄いコーディネータ（既存 WinUI / テスト公開 API および `PropertyChanged` 転送を 100% 維持）。

#### 5. 単体テスト拡充
- [TestFakes.cs](../mikomai-desktop-win/Mikomai.Desktop.Core.Tests/TestFakes.cs)（121行）— 共有 `FakeMikomaiClient` / `RecordingToast`。
- [CorePoliciesAndViewModelTests.cs](../mikomai-desktop-win/Mikomai.Desktop.Core.Tests/CorePoliciesAndViewModelTests.cs)（234行）— 既存 8 テストを維持。
- [CrossPlatformParityTests.cs](../mikomai-desktop-win/Mikomai.Desktop.Core.Tests/CrossPlatformParityTests.cs)（124行、新規 5 テスト）— 既定値、パス解決・チルダ展開、36 文字タイトル、メンション補完・全角正規化・`recentIps`、送信キュー/キャンセル意味論。
- [DomainViewModelsTests.cs](../mikomai-desktop-win/Mikomai.Desktop.Core.Tests/DomainViewModelsTests.cs)（200行、新規 7 テスト）— FIFO キュー排出/削除、停止後チャンク拒否、`recentIps`/既定パス反映、起動時モデル自動構成、接続テスト/中止/検証、`LockWait`/`TaskProposal`、`PropertyChanged` 転送。

### 検証結果
- **C# 単体テスト（実実行）**: `DOTNET_ROLL_FORWARD=Major dotnet test mikomai-desktop-win/Mikomai.Desktop.Core.Tests -c Release --nologo` → **Passed! 20 / 20（0 failed、0 skipped、295 ms）**。コンパイル警告 0 件。
- **WinUI コードビハインド参照クロスチェック（Python）**: 12 ファイル検証で `MISSING_MAIN_VIEWMODEL_MEMBERS: []`（`WINUI_CROSS_CHECK_OK`）。
- **無変更領域確認**: `git diff --stat -- crates/ mikomai-core/ contracts/ mikomai-desktop-mac/ mikomai-desktop-win/Mikomai.Desktop.WinUI/` → **空**。
- **Rust ワークスペース**: `cargo check --workspace --bins --lib` exit 0、`cargo clippy --workspace --all-targets` exit 0（Rust 側無変更）。
- **必須 CLI 検証（`AGENTS.md`）**: `./target/debug/mikomai-cli chat "F220のVLAN設定方法を教えて" --debug-jsonl` → exit 0、stderr 0 bytes、全 7 行有効 JSON（`seq=1..7`、`cli_request` → `agent_event`×4 → `core_stream` → `core_response`）、`core_response.payload.status == 0`、`TEXT_LEN=1992`（Markdown フォールバック応答）。

### 未検証範囲・次フェーズ
- **Windows 環境必須項目（本 Linux VM は WinUI 3 / Windows SDK 不在）**: `Mikomai.Desktop.WinUI.csproj` の Release ビルド、XAML コンパイル、Windows Credential Manager / Toast / `mikomai_bindings.dll` を伴う `contracts/csharp/Contracts.csproj` 契約テスト（`windows-latest` CI または Windows 実機で要確認）。
- **macOS ツールチェーン必須項目**: `mikomai-desktop-mac/test-all.sh` 一式（Phase 3 分、macOS / `macos-26` CI で要確認）。
- **残フェーズ**: Phase 5（Python Worker・評価スクリプト・`rustfmt.toml` / `clean.sh` 整備）。

## 13. 実施記録（Phase 5・全フェーズ完了サマリ）

実施日: 2026-12-25。Linux VM 環境（`rustc 1.100.1` / `rustfmt 1.11.0-stable` / `dotnet` SDK `10.0.115` + `DOTNET_ROLL_FORWARD=Major` / `Python 3.12.16`）で Phase 5（`P3-2` / `P3-3` / `P3-4`）を完了し、本計画の全フェーズ（Phase 0〜5）を実装完了しました。

### 主な変更点

#### 1. Python Worker・アセットのマルチ OS 化と明示パッチ・構造化エラー（`P3-2`）
- [nwdiag_wrapper.py](../mikomai-core/assets/network/nwdiag_wrapper.py) — 明示的・冪等な `apply_compat_patches()`（`_PATCHES_APPLIED`）へ移行し、`import` 時の副作用と握りつぶし（`except Exception: pass`）を廃止して文脈付き `RuntimeError` を送出。
- [netmiko_patches.py](../mikomai-core/assets/network/netmiko_patches.py) — `netmiko` の `import` とパッチ適用を遅延・冪等な `apply_patches()` 内へ移動し、トップレベル呼び出しを削除。
- [worker.py](../workers/device-worker/worker.py) — `platform_worker_name()`、`WorkerError(code, reason, safe_message)`、`build_error_response()`（一般例外のメッセージを伏せ、安全な `WorkerError` 診断情報のみ保持）を追加し、`apply_compat_patches()` / `apply_patches()` の明示呼び出し、`net.disconnect()` の安全な `try/except`、`finally:` での `cancelled.discard`・`req.clear()` を実装。
- [worker.spec](../workers/device-worker/worker.spec) — OS / CPU アーキテクチャ自動検出（`mikomai-device-worker-{windows|macos|linux}-{arm64|x64}`）および `MIKOMAI_WORKER_TARGET_ARCH` 対応（`"arm64"` 固定を廃止）。
- [bundled_helpers.py](../workers/device-worker/tests/bundled_helpers.py) / [fake_devices.py](../workers/device-worker/tests/fake_devices.py) — 動的バイナリ名解決、`MIKOMAI_DEVICE_WORKER` 環境変数、OS 別ライブラリパス（`DYLD_LIBRARY_PATH` / `LD_LIBRARY_PATH` / `PATH`）対応。
- [build-device-worker.sh](../scripts/build-device-worker.sh) — `MIKOMAI_WORKER_DIST_DIR` 対応と `$ROOT/venv/bin/python` 不在時の `python3` フォールバック。
- [device_worker.rs](../crates/mikomai-adapters/src/device_worker.rs) — `bundled_worker_filename_for(os, arch)`・`bundled_worker_filename()` を追加して `bundled_path()` を更新し、単体テスト `naming_tests::bundled_worker_filename_matches_platform` を追加。
- [test_worker_unit.py](../workers/device-worker/tests/test_worker_unit.py) — 標準ライブラリ `unittest` 6 件を追加。

#### 2. `rag-search` 構造化出力・評価スクリプト刷新（`P3-3`）
- [port.rs](../mikomai-core/src/port.rs) — `SearchHit` に後方互換な `#[serde(default, skip_serializing_if = "Option::is_none")] pub source: Option<String>` を追加。
- [knowledge.rs](../crates/mikomai-adapters/src/knowledge.rs) — `search_sync` で `source: Some(doc.source)` を設定し、`searches_mixed_japanese_and_ascii_terms` にアサーションを追加。
- [main.rs](../crates/mikomai-cli/src/main.rs) — `parse_rag_search_args` / `parse_rag_limit`（`--limit <N>` / `-l <N>` / `--limit=<N>`、既定 `8`、`0`・不正値・空クエリ拒否）と `rag_search_arg_tests`（2 件）を追加。
- [rag_eval.py](../scripts/rag_eval.py) — `--json rag-search --limit <limit> <query>` の構造化 `data` 配列（`source`/`path`, `score`, `title`）を直接解析する方式へ全面刷新（正規表現スクレイピングを廃止）。`--cli` / `--ingest` / `--knowledge-dir` / `--no-answer-max-score`（既定 `0.5`）対応、レポート出力親ディレクトリ自動作成。
- [llm_eval.py](../scripts/llm_eval.py) — 既定モードで `mikomai-cli chat <prompt> --debug-jsonl` を実行し、単調増加 `seq=1..N` および末尾 `kind == "core_response"` / `payload.status == 0` を検証。既存の `--runner` モードも維持。
- [test_eval_scripts.py](../scripts/tests/test_eval_scripts.py) — 標準ライブラリ `unittest` 2 件を追加。

#### 3. `clean.sh`・スクリプト整備・`rustfmt.toml`・CI ゲート・`README.md`（`P3-4`）
- [clean.sh](../clean.sh) — `mikomai-desktop-win/Mikomai.Desktop.{Core,Core.Tests,WinUI}/{bin,obj}` を追加し、`assets/` の除外を解除して `mikomai-core/assets/network/__pycache__` を掃除対象化。`/tmp` の `mikomai-test-contracts.*` / `mikomai-check.*` スクラッチ領域も追加。
- [generate-bindings.sh](../scripts/generate-bindings.sh) — OS 別共有ライブラリ名（`.dylib` / `.dll` / `.so`）、`${TMPDIR:-/tmp}/mikomai-generated.XXXXXX`、`trap 'rm -rf "$OUTPUT"' EXIT HUP INT TERM`、UTF-8 対応。
- [test-contracts.sh](../scripts/test-contracts.sh) — OS 別ライブラリパス、`--skip-build` / `MIKOMAI_SKIP_BUILD=1`、一時ディレクトリ自動掃除 `trap`（`MIKOMAI_KEEP_CONTRACT_RESULTS=1` で保持）、`DOTNET_ROLL_FORWARD="${DOTNET_ROLL_FORWARD:-Major}"`、Swift 実行は `Darwin` または `swift` 導入時のみ。
- [rustfmt.toml](../rustfmt.toml) — nightly 専用オプション（`unstable_features`, `brace_style`, `control_brace_style`）を撤去し `edition = "2021"` の安定設定へ移行。ワークスペース全体に `cargo fmt --all`（および 3 件の独立 `tests.rs` へ `rustfmt --edition 2021`）を適用。
- [quality.yml](../.github/workflows/quality.yml) — `rust` ジョブに `cargo fmt --all --check` ゲートを追加。
- [README.md](../README.md) — `## 検証とテスト` を現行の統一コマンド群（`cargo fmt --all --check` / `cargo clippy` / `cargo test --workspace` / `test-all.sh` / `dotnet test` / `test-contracts.sh` / Python `unittest` / `rag_eval.py` / `llm_eval.py`）へ更新。

### 検証結果
- **シェルスクリプト構文**: `bash -n clean.sh && sh -n scripts/generate-bindings.sh scripts/test-contracts.sh scripts/build-device-worker.sh` → `SHELL_SYNTAX_OK`（exit 0）。
- **Python 構文・単体テスト**:
  - 変更・新規 9 ファイルの `python3 -m py_compile` → `PY_COMPILE_OK`。
  - `workers/device-worker/tests` (`unittest`) → **6/6 OK（0.137s）**。
  - `scripts/tests` (`unittest`) → **2/2 OK（0.517s）**。
- **`./clean.sh --dry-run`**: exit 0（`target`、`mikomai-desktop-win/Mikomai.Desktop.{Core,Core.Tests}/{bin,obj}`、`mikomai-core/assets/network/__pycache__` を削除せず列挙）。
- **Rust フォーマット・チェック・ビルド**:
  - `cargo fmt --all --check` → exit 0（`RUSTFMT_OK`）。
  - `cargo check --workspace --bins --lib && cargo clippy --workspace --all-targets && cargo build --workspace --lib --bin mikomai-cli --bin uniffi-bindgen` → exit 0（新規警告なし）。既存警告のみ（`mikomai-adapters/src/host_network.rs` 2 件、`mikomai-app/src/llm_runtime.rs` 1 件）。
- **Rust テスト一式（計 340 passed / 0 failed / 11 ignored）**:
  - `cargo test --workspace`（初回実行 600s タイムアウトまでに完了分）: `mikomai-adapters` **47 passed / 0 failed / 5 ignored**（129.02s、`bundled_worker_filename_matches_platform`・`searches_mixed_japanese_and_ascii_terms` OK）、`e5_rag_smoke` **0 passed / 0 failed / 1 ignored**、`mikomai-app` **103 passed / 0 failed / 5 ignored**（355.56s）、`mikomai-bindings` **8 passed / 0 failed**、`uniffi-bindgen` **0 passed**。
  - 残りビルド済みバイナリ + `cargo test --workspace --doc`: `mikomai-cli` **9 passed / 0 failed**（31.25s、`rag_search_arg_tests` 2 件 OK）、`mikomai-core` **161 passed / 0 failed**（2.10s）、`mikomai-llm` **0 passed**、`mikomai-llm-llamacpp` **12 passed / 0 failed**、全 6 crate doctest **0 passed / 0 failed**。
- **UniFFI ゼロ差分・無変更領域**:
  - `uniffi-bindgen` 生成物と `MikomaiBindings.swift` / `MikomaiGeneratedFFI.h` / `module.modulemap` の差分 → `UNIFFI_ZERO_DIFF_OK`（0 行差分）。
  - `git diff --stat -- contracts/ mikomai-desktop-mac/ mikomai-desktop-win/` → **空**。
- **C# 単体テスト**: `DOTNET_ROLL_FORWARD=Major dotnet test mikomai-desktop-win/Mikomai.Desktop.Core.Tests -c Release --nologo` → **20/20 Passed（0 failed、0 skipped、439 ms）**。
- **契約テスト**:
  - `mikomai-cli contract contracts/fixtures/task-lifecycle.json` → `PASS cli contract fixture matches expected`。
  - `MIKOMAI_SKIP_BUILD=1 sh scripts/test-contracts.sh` → C# は Linux 上で `libmikomai_bindings.so` を正常ロードして [Program.cs](../contracts/csharp/Program.cs#L121) まで到達後、`OS credential provider is not implemented on this platform`（[secrets.rs](../crates/mikomai-adapters/src/secrets.rs#L121-L131) の Linux 非対応仕様）で exit 134。`contracts/csharp/Generated/` は無変更維持。
- **評価スクリプト実実行**:
  - `rag_eval.py`（`nw-docs` 対象・`limit: 5`）→ 正規表現なしで構造化 `source`/`scores` JSON を出力（`f220-vlan` pass、`no-answer` pass。`cisco-mac` はスモーク入力が `1-02_show_mac_address_table.md` を指定していたのに対し実ファイル `nw-docs/cisco/1-16_show_mac_address_table.md` が score `1.0` で 1 位取得）。
  - `llm_eval.py` → `mode: "cli_debug_jsonl"` で `1/1` pass（`status: 0`、`event_count: 7`）。
- **必須 CLI 検証（`AGENTS.md`）**: `./target/debug/mikomai-cli chat "F220のVLAN設定方法を教えて" --debug-jsonl` → exit 0、`STDERR_BYTES=0`、全 7 行有効 JSON（`seq=1..7`、`cli_request` → `agent_event`×4 → `core_stream` → `core_response`）、`CORE_STATUS=0`、`TEXT_LEN=1992`（F220/VLAN 参照応答確認済み）。
- **個人絶対パス確認**: `git grep -n "file:///Users/kamera25\|/Users/kamera25" -- ':!doc/archive/**'` → 本計画・過去監査記録の記述のみで、コード・`README.md` への残存なし。

### 全フェーズ完了サマリ（Phase 0〜5）

| フェーズ | コミット | 主な成果 | push 状態 |
| --- | --- | --- | --- |
| Phase 0 | `5a0b92f` | 本番 `unwrap()` 除去、ロック共通化（`sync.rs`）、CI / WinUI Release 整合、不要資産整理、相対リンク化、`test-memory-secrets`、終了時 `SIGABRT` 修正 | push 済み |
| Phase 1 | `3b7b885` | 内部 C-ABI ループバック撤去（`mikomai-app` の `unsafe` 0）、`AppError` 共通化、CLI のイベント待機化、`params_json` 厳格検証と `mikomai-bindings` テスト追加 | push 済み |
| Phase 2A | `65c0a78` | `MikomaiService::data_dir` 注入、`TEST_ENV_LOCK` 撤去、`mikomai-bindings` 分割、並列 `cargo test --workspace` 有効化 | push 済み |
| Phase 2B | `630fbd2` | 1,000 行超の全 8 Rust ファイルを分割（1,000 行超 `.rs` ファイル 0 件）、clippy 警告削減 | push 済み |
| Phase 3 | `557fc16` | macOS SwiftUI 分割、5 Store + `MikomaiServiceProtocol` DI、`FilePanelPresenter` 統一、`test-all.sh` 統合 | push 済み |
| Phase 4 | `98ae279` | Windows `MainViewModel.cs` 7 分割、macOS/Rust 既定値・ポリシー・型パリティ整合、C# 単体テスト 20/20 | ローカルのみ |
| Phase 5 | 本コミット | Python Worker マルチ OS / 明示パッチ / 秘密保護エラー、構造化 `rag-search` と評価スクリプト刷新、`clean.sh` / クロスプラットフォームスクリプト、`rustfmt.toml` + CI ゲート、`README.md` 更新 | ローカルのみ |

### OS 依存・未検証事項（CI / 実機で要確認）
- **macOS (`macos-26` CI / 実機)**: `swift build`、`mikomai-desktop-mac/test-all.sh` 一式（Phase 3 分）、`sh scripts/test-contracts.sh` の Swift 契約テスト、Keychain を用いる資格情報契約。
- **Windows (`windows-latest` CI / 実機)**: `Mikomai.Desktop.WinUI.csproj` Release ビルド・XAML コンパイル（Phase 4 分）、Windows Credential Manager / Toast、および `sh scripts/test-contracts.sh` の C# 契約テスト完了。
- **Python Worker バイナリ・実モデル・実機**: PyInstaller による各 OS 向けバイナリビルドと `bundled_helpers.py` / `fake_devices.py` の実バイナリ検証、実 GGUF / E5 モデルによる `e5_rag_smoke`・`llm_eval.py` 評価、実機 SSH/Telnet/Serial 接続検証。
