# MIKOMAI
**Model-driven Intent Kernel for Orchestrating Multi-vendor Autonomous Infrastructure**



<p align="center">
  <img src="doc/app-icon.png" alt="Mikomai App Icon" width="128" />
</p>

<p align="center">
  <img src="doc/mikomai.jpeg" alt="Mikomai Desktop Screenshot" width="760" />
</p>

### LLM-Native Intent Kernel for Network Operating Systems

Mikomaiは、ネットワーク機器の操作をより直感的に、かつ安全に行うための Network Intent Kernel (LLMハーネス) です。

## 主な特徴
ネットワークエンジニアが日々のルーティンワークを、より直感的に、かつ安全に行えるようにすることを支援することを目指しています。

- エージェントによる自律的なネットワーク調査や操作
- ping/traceroute/telnet/ssh/シリアル接続などのコマンドを自動で実行し、収集した情報を整理する
- 複雑なネットワーク構成図を自動的に生成・表示する
- 不要なテレメトリや学習規約は一切実装無し。AIを活用できます。

これらをフロンティアモデル/SOTAのLLMではなく、**軽量なローカルLLM(Google Gemma 4 E4B や Apple Foundation Models など)を活用し、高速、かつ安心に作業できる**ことを目指して、開発しています。

---

## システムアーキテクチャ

UI 以外のロジックはすべて Rust で共有し、UniFFI 経由でネイティブ UI（macOS: SwiftUI / Windows: WinUI 3）および CLI から利用します。詳細な設計正本は [`doc/architecture.md`](doc/architecture.md)、再構築チェックリストは [`doc/rebuild-progress.md`](doc/rebuild-progress.md) を参照してください。

```mermaid
flowchart TD
  subgraph UI ["フロントエンド"]
    SwiftUI["macOS アプリ (SwiftUI)"]
    WinUI["Windows アプリ (WinUI 3)"]
    CLI["mikomai-cli<br/>(合成ルート)"]
  end

  subgraph Bindings ["バインディング / 合成ルート層"]
    UniFFI["crates/mikomai-bindings<br/>(UniFFI: Swift / C#)"]
  end

  subgraph CoreLayer ["コア・アプリケーション層 (Rust)"]
    App["crates/mikomai-app<br/>(MikomaiService, 型付き API/TaskOutcome, Scheduler, Lock)"]
    Core["mikomai-core<br/>(ドメイン, 承認ゲート, エージェント, ui_policy, Ports, SNMP)"]
    Vendors["crates/mikomai-vendors<br/>(宣言的マルチベンダードライバ)"]
    Topology["crates/mikomai-topology<br/>(純 Rust トポロジレイアウト・SVG 生成)"]
    Store["crates/mikomai-store<br/>(SQLite WAL + FTS5 + 正規化 v3)"]
    LLMContract["crates/mikomai-llm<br/>(InferencePort / LocalModelBackend 契約)"]
    RagIngest["crates/mikomai-rag-ingest<br/>(文書抽出・OpenConfig IR)"]
  end

  subgraph Adapters ["インフラ・アダプター層 (Rust / Python)"]
    AdaptersCrate["crates/mikomai-adapters<br/>(Graph/RAG, OsSecretPort, SqliteStorePort, UdpSnmpTransport, シリアル)"]
    LlamaBackend["crates/mikomai-llm-llamacpp<br/>(llama.cpp: Metal / Vulkan / CPU)"]
    AppleBackend["crates/mikomai-llm-apple<br/>(Apple Foundation Models)"]
    Worker["Python Netmiko Worker<br/>(SSH / Telnet / Serial TTL SessionPool, 設定変換)"]
  end

  SwiftUI --> UniFFI
  WinUI --> UniFFI
  UniFFI --> App
  UniFFI --> LlamaBackend
  CLI --> App
  CLI --> LlamaBackend
  CLI --> AdaptersCrate
  CLI --> Core
  CLI --> RagIngest
  App --> Core
  App --> LLMContract
  App --> Vendors
  App --> Topology
  App --> AdaptersCrate
  App -.->|default-features = false| RagIngest
  AdaptersCrate --> Core
  AdaptersCrate --> Vendors
  AdaptersCrate --> Store
  AdaptersCrate -.->|macOS| AppleBackend
  AdaptersCrate --> Worker
  LlamaBackend --> LLMContract
  AppleBackend --> LLMContract
  LLMContract --> Core
  Topology --> Core
```

---

## 主な特徴

| 機能 | 内容 |
| --- | --- |
| **日本語対話 & ハイブリッド RAG 検索** | SQLite WAL + FTS5 (BM25) + RRF ハイブリッド検索（ベクトル検索は任意拡張）。フロントマターや内部抽出指示を除外し、ベンダー単位で高精度な根拠付き回答を提供。 |
| **自律エージェント診断** | Ping、経路・ARP テーブル調査、機器設定取得、SNMPv2c/v3 (RustCrypto) 監視、パケット解析などを自動で複数ステップ実行し、障害原因を究明。 |
| **安全な変更承認ゲート** | 設定投入やファイル転送などの変更操作は、SHA-256 ハッシュ・有効期限付きの変更計画（`OperationPlan`）を作成。型付きエラー（`CoreError` / `StoreError` / `AdapterError` / `AppError`）とユーザー承認なしには 1 バイトも送信しません。 |
| **ローカル推論 (GGUF / Apple FM)** | `mikomai-llm::LocalModelBackend` 契約を通じて合成ルート（`mikomai-bindings` / `mikomai-cli`）から llama.cpp（GGUF、Metal / Vulkan / CPU）および Apple Foundation Models を注入。画像対応モデル（Gemma 4 mmproj）によるトポロジ図解析もサポート。 |
| **ネイティブ構成図生成** | 純 Rust の `mikomai-topology` が `nwdiag` DSL / ネットワーク情報から直接レイアウトし、日本語対応 SVG 構成図を高速生成（Python / `nwdiag` 非依存）。 |
| **マルチベンダー拡張基盤** | `mikomai-vendors` の宣言的ドライバにより、Cisco IOS / Juniper Junos / Yamaha RTX / Furukawa FITELnet / NEC UNIVERGE IX / Arista EOS を一元管理。 |
| **機密情報の保護** | ログインパスワードや Enable パスワード、SNMP 認証情報は OS Keychain / Credential Manager に暗号化保存。メモリ上ではゼロ消去付き型付き構造体（`DeviceSecrets` / `SnmpSecrets`）で扱い、LLM プロンプトやログへの流出を自動遮断。 |

### コア・アーキテクチャの強み

ベンダーや機器固有の実装差分を吸収し、安全性・透明性の高いネットワーク自動化を実現するための核となるアプローチです。

- **共通状態モデル（Canonical State Model）による抽象化**  
  ベンダーや機器ごとの CLI・データ構造の差異を統一モデルへ抽象化。  
  状態取得、構成変更、差分検出（Diff）、実行結果の検証を一貫したインターフェースで提供します。

- **決定論的制御 × 軽量ローカルLLM のハイブリッド**  
  自然言語の柔軟な意図理解には軽量ローカル LLM を用い、機器の操作や状態遷移は決定論的な制御ロジックが担当。  
  限られたローカル計算資源でも、透明性・安全性・拡張性かつ高速で動作する自動化基盤を実現します。

- **完全ローカル環境でプライバシーを確保**  
  外部クラウドに依存せず、Mac (Metal) / Windows (Vulkan / CPU) 上で完全に自己完結。  
  構成情報や認証情報が外部へ漏洩しない安全な実行環境を提供します。

上記のアーキテクチャにより、**ネットワークエンジニアのルーティンワークの8割を、いつもの2割の労力で。** をモットーに、開発しています。

---

## ディレクトリ構成

| ディレクトリ | 役割 | README |
| --- | --- | --- |
| [`mikomai-core/`](mikomai-core/) | OS・UI・I/O 非依存の純粋ドメイン層（承認ゲート、`ui_policy`、Ports、`CoreError`、トランスポート注入可能な RustCrypto SNMP） | [詳細](mikomai-core/README.md) |
| [`crates/mikomai-store/`](crates/mikomai-store/) | SQLite WAL + FTS5 + 正規化 v3 スキーマ・マイグレーション・`StoreError` 基盤 | - |
| [`crates/mikomai-llm/`](crates/mikomai-llm/) | `InferencePort` / `LocalModelBackend` 共通契約（推論バックエンド注入用） | - |
| [`crates/mikomai-vendors/`](crates/mikomai-vendors/) | 宣言的マルチベンダードライバ・CLI コマンド・SNMP ヒント抽出 | - |
| [`crates/mikomai-topology/`](crates/mikomai-topology/) | 純 Rust ネットワーク構成図パーサ・レイアウト・SVG レンダラー | - |
| [`crates/mikomai-rag-ingest/`](crates/mikomai-rag-ingest/) | ドキュメント抽出・チャンク・OpenConfig IR（lib は純粋、bin は optional `store` feature） | - |
| [`crates/`](crates/) | アプリケーション（`mikomai-app`）、アダプター（`mikomai-adapters`）、UniFFI、CLI、LLM 実装 | [詳細](crates/README.md) |
| [`doc/architecture.md`](doc/architecture.md) | 唯一の設計正本（レイヤー・公開 API・排他制御・品質ゲート） | [詳細](doc/architecture.md) |
| [`doc/rebuild-progress.md`](doc/rebuild-progress.md) | 再構築の進捗チェックリスト（旧記録は [`doc/archive/`](doc/archive/)） | [詳細](doc/rebuild-progress.md) |
| [`mikomai-desktop-mac/`](mikomai-desktop-mac/) | macOS 向け SwiftUI デスクトップアプリケーション | [詳細](mikomai-desktop-mac/README.md) |
| [`mikomai-desktop-win/`](mikomai-desktop-win/) | Windows 向け WinUI 3 デスクトップアプリケーション | [詳細](mikomai-desktop-win/README.md) |
| [`workers/device-worker/`](workers/device-worker/) | TTL セッションプール付き SSH / Telnet / Serial・設定変換の Python ワーカー | - |
| [`contracts/`](contracts/) | Rust / Swift / C# 間の UniFFI 契約テストと生成 C# バインディング | - |
| [`mikomai-core/assets/`](mikomai-core/assets/) | 設定変換テンプレート等の Python アセット | [詳細](mikomai-core/assets/README.md) |
| [`nw-docs/`](nw-docs/) | ネットワーク機器の技術資料（Markdown / テキスト） | - |

---

## クイックスタート

### 1. 開発環境の準備
- **Rust**: 1.100.1 (stable、`rust-toolchain.toml` で固定)
- **macOS SDK & Swift Toolchain**: Xcode または Command Line Tools
- **Node.js**: npm (CLI 呼び出し用ラッパー)

#### 主要ミドルウェア・依存バージョン
| コンポーネント | バージョン | 備考 |
| --- | --- | --- |
| **SQLite** (`rusqlite`) | `0.44` (`bundled`) | WAL モード + FTS5 + ベクトル検索（ブローカー不要・マルチプロセス対応） |
| **UniFFI** (`uniffi` / `uniffi-bindgen-cs`) | `0.32.2` / `v0.12.1+v0.32.2` | C# バインディング対応の最新安定版 |
| **RustCrypto** (`aes`, `hmac`, `md-5`, `sha1`, `sha2`) | `0.8` / `0.12` / `0.10` | SNMPv3 USM 監査済み暗号プリミティブ |
| **llama.cpp** (`llama-cpp-2` / `llama-cpp-sys-2`) | `0.1.161` | ローカル GGUF 推論（`mtmd` 有効） |
| **ONNX Runtime** (任意: `--features onnx-embedding`) | `ort 2.0.0-rc.15` | 既定ビルドからは分離済み |
| **Keyring** (`keyring`) | `4.2.0` | macOS Keychain（`apple-native-keyring-store`）/ Windows Credential Manager |
| **Netmiko / PyInstaller / Jinja2** | `4.8.0` / `6.22.3` / `3.1.6` | `workers/device-worker/requirements-build.txt`（`nwdiag`/`fonttools` 撤去済み） |
| **swift-testing** | `6.2.x` | macOS 26.5 CLT 互換維持のため固定 |

### 2. macOS デスクトップアプリの起動
リポジトリルートで実行します：
```bash
./mikomai-desktop-mac/run.sh
```

配布用 `.app` バンドルを生成する場合：
```bash
./mikomai-desktop-mac/build-app.sh
```

### 3. CLI の利用
CLI は Rust ワークスペースから直接実行可能です：
```bash
# ヘルプの表示
npm run cli -- --help

# チャット応答（技術ドキュメントに基づく回答）
npm run cli -- chat "FITELnet F220 の VLAN 設定方法を教えて"

# 技術資料のベクトル検索
npm run cli -- rag-search "VLAN"

# ドキュメントの新規取り込み
npm run cli -- rag-ingest nw-docs
```

---

## 検証とテスト

```bash
# Rust フォーマット・Lint・テスト（並列）
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 負債メトリクスの ratchet チェック（任意で --check-deps）
python3 scripts/ratchet_check.py

# macOS SwiftUI デスクトップアプリの統合テスト
./mikomai-desktop-mac/test-all.sh core

# Windows WinUI Core 単体テスト
dotnet test mikomai-desktop-win/Mikomai.Desktop.Core.Tests -c Release

# クロス言語契約テスト（CLI / C#、macOS では Swift も実行）
sh scripts/test-contracts.sh

# Python Worker / 評価スクリプト単体テスト
python3 -m unittest discover -s workers/device-worker/tests -p 'test_*.py' -v
python3 -m unittest discover -s scripts/tests -p 'test_*.py' -v

# RAG / LLM 評価（mikomai-cli 連携）
python3 scripts/rag_eval.py --cases eval/rag_cases.json --limit 5 --ingest nw-docs
python3 scripts/llm_eval.py --cases eval/llm_cases.json

# CLI 動作検証（デバッグ JSONL 出力）
npm run --silent cli -- chat "F220のVLAN設定方法を教えて" --debug-jsonl
```

---

## キャッシュとクリーンアップ

ビルド生成物や一時キャッシュを整理するには `clean.sh` を使用します：

```bash
./clean.sh
```

- `-n`: 削除対象と推定容量のプレビュー表示（削除は実行しません）。
- `-y`: 確認プロンプトをスキップして即時削除。
- `-d`: `node_modules`、`venv`、`.fastembed_cache` を含むディープクリーンアップ。

---

## ライセンス

本プロジェクトは [LICENSE.md](LICENSE.md) に基づき公開されています。
