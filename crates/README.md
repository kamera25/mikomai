# Mikomai workspace crates

Mikomai はオニオンアーキテクチャを採用しており、リポジトリ直下のドメイン層 [`mikomai-core`](../mikomai-core) を中心に、外側のアダプター層・アプリケーション層・バインディング層が内向きに依存する構造をとっています。`core` は OS 固有 UI、DB、LLM 実装、外部プロセス等の I/O を参照しません。

## Crate 構成と役割

```mermaid
flowchart TD
  subgraph UI ["フロントエンド"]
    SwiftUI["macOS (SwiftUI)"]
    WinUI["Windows (WinUI 3)"]
    CLI["mikomai-cli"]
  end

  subgraph Bindings ["バインディング層"]
    MikomaiBindings["crates/mikomai-bindings<br/>(UniFFI: Swift / C#)"]
  end

  subgraph AppLayer ["アプリケーション層"]
    MikomaiApp["crates/mikomai-app<br/>(MikomaiService, API, Scheduler, Runtime)"]
  end

  subgraph Adapters ["アダプター層"]
    MikomaiAdapters["crates/mikomai-adapters<br/>(SQLite Graph/RAG, Worker, Keychain, Serial)"]
    MikomaiLlmCpp["crates/mikomai-llm-llamacpp<br/>(llama.cpp GGUF)"]
    MikomaiLlmApple["crates/mikomai-llm-apple<br/>(Apple FM / macOS only)"]
  end

  subgraph Domain ["ドメイン層・共通契約"]
    MikomaiCore["mikomai-core<br/>(Domain, Ports, Policy, Agent)"]
    MikomaiLlm["crates/mikomai-llm<br/>(LLM Contracts & Types)"]
  end

  SwiftUI --> MikomaiBindings
  WinUI --> MikomaiBindings
  MikomaiBindings --> MikomaiApp
  MikomaiBindings --> MikomaiAdapters
  MikomaiBindings --> MikomaiLlmCpp
  CLI --> MikomaiBindings
  CLI --> MikomaiApp
  CLI --> MikomaiAdapters
  CLI --> MikomaiCore
  MikomaiApp --> MikomaiCore
  MikomaiApp --> MikomaiLlm
  MikomaiAdapters --> MikomaiCore
  MikomaiAdapters -.->|optional real-llm-tests| MikomaiLlmCpp
  MikomaiAdapters -.->|macOS cfg| MikomaiLlmApple
  MikomaiLlmCpp --> MikomaiLlm
  MikomaiLlmCpp --> MikomaiCore
  MikomaiLlmApple --> MikomaiLlm
  MikomaiLlm --> MikomaiCore
```

| Crate | パス | 役割と責務 |
| --- | --- | --- |
| [`mikomai-core`](../mikomai-core) | `mikomai-core/` | ドメインロジック、ポリシー、自律エージェント、ポート定義（`InferencePort`、`SearchPort`、`ReporterPort` 等）。I/O や具象インフラに依存しない。 |
| [`mikomai-llm`](mikomai-llm/) | `crates/mikomai-llm/` | LLM 推論契約の共通インターフェース。core の `InferencePort`、`StreamingInferencePort`、`VisionPort`、`InferenceCapabilities`、`ModelAvailability` などを再公開。 |
| [`mikomai-llm-llamacpp`](mikomai-llm-llamacpp/) | `crates/mikomai-llm-llamacpp/` | `llama.cpp`（GGUF）による推論バックエンド。マルチスレッド、Metal / Vulkan / CPU 推論、ストリーミング、Vision、推論キャンセル制御を担当。 |
| [`mikomai-llm-apple`](mikomai-llm-apple/) | `crates/mikomai-llm-apple/` | macOS 専用 Apple Foundation Models（`/usr/bin/fm` CLI）推論バックエンド。非 macOS の `--workspace` ビルドを阻害しないよう workspace member から除外（`exclude`）され、macOS target 依存でのみビルド。 |
| [`mikomai-store`](mikomai-store/) | `crates/mikomai-store/` | SQLite WAL + FTS5 + ベクトル検索基盤・マイグレーション。 |
| [`mikomai-vendors`](mikomai-vendors/) | `crates/mikomai-vendors/` | 宣言的マルチベンダードライバ・CLI コマンド・SNMP ヒント抽出。 |
| [`mikomai-topology`](mikomai-topology/) | `crates/mikomai-topology/` | 純 Rust ネットワーク構成図パーサ・レイアウト・SVG レンダラー。 |
| [`mikomai-adapters`](mikomai-adapters/) | `crates/mikomai-adapters/` | インフラストラクチャアダプター。SQLite WAL（`mikomai-store`）による永続化・グラフDB、FTS5 / RRF ハイブリッド RAG（ベクトル埋め込みは `mikomai-llm-llamacpp` の EmbeddingGemma 2 GGUF を注入）、Python Netmiko ワーカー連携、OS 資格情報（`keyring`）、シリアルポート制御、監査ログ、ルーター状態正規化など。 |
| [`mikomai-app`](mikomai-app/) | `crates/mikomai-app/` | アプリケーションオーケストレーション。`MikomaiService` がアプリ全体の状態（セッション、タスク、承認計画、排他制御等）と単一 Tokio Runtime を所有。`api` モジュール（`Command` / `Query` / `TaskEvent` / `Snapshot`）および所有型ブリッジを提供。 |
| [`mikomai-bindings`](mikomai-bindings/) | `crates/mikomai-bindings/` | UniFFI によるネイティブ UI 向けバインディング。旧手書き C ABI（`mikomai-ffi`）を置き換え、1 つの定義から Swift / C# 向けの型安全な FFI コードを生成（`uniffi-bindgen` / `uniffi-bindgen-cs`）。 |
| [`mikomai-cli`](mikomai-cli/) | `crates/mikomai-cli/` | コマンドラインツール。`chat`、`serve` などのサブコマンドを提供。`mikomai-app` や `mikomai-adapters` に直接依存し、`--debug-jsonl` による詳細トレース出力に対応。 |

---

## LLM 推論バックエンド境界

LLM バックエンドは `mikomai-llm`（core の `InferencePort`）を実装することでプラガブルに切り替え可能です。

- `capabilities()`: テキスト生成、構造化出力、tool calling、トークン制限（入力／出力制限）を返します。
- `availability()`: コンパイル時ではなく実行時の状態を返します（GGUF ファイルのロード状況や、Apple FM の `fm available` 状態）。

### Apple Foundation Models の利用例
macOS アプリケーション側で選択可能です（CLI や既定の構成は llama.cpp を標準利用）:

```rust,ignore
use mikomai_llm::InferencePort;
use mikomai_adapters::apple::AppleInference;

let backend = AppleInference::default();
let capabilities = backend.capabilities();
let availability = backend.availability();
let answer = backend.complete("短く挨拶してください").await?;
```

- `/usr/bin/fm`（`available`, `count-tokens --quiet`, `respond --no-stream`）を使用。
- CLI 不在やモデル準備未完了時は実行時に unavailable を返し、同意画面の表示やインストールは自動実行しません。
- プロンプトは標準入力経由で渡され、シェル展開の影響を受けません。
- トークン予算（入力上限 3072、応答用余裕 1024）を保守的に管理します。

---

## ビルドと検証

### ワークスペース全体の整合性チェック
```bash
cargo check --workspace
```

### 主要クレートの単体テスト
```bash
cargo test -p mikomai-core -p mikomai-app -p mikomai-adapters -p mikomai-bindings -p mikomai-cli
```

### Apple バックエンドの個別検証（macOS のみ）
```bash
cargo test --manifest-path crates/mikomai-llm-apple/Cargo.toml --target-dir target
cargo run --manifest-path crates/mikomai-llm-apple/Cargo.toml --target-dir target --example smoke
```

### CLI 動作検証（必須検証ステップ）
```bash
npm run --silent cli -- chat "F220のVLAN設定方法を教えて" --debug-jsonl
```
