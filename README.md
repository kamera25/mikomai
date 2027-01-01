# MIKOMAI
**Model-driven Intent Kernel for Orchestrating Multi-vendor Autonomous Infrastructure**

<p align="center">
  <img src="doc/app-icon.png" alt="Mikomai App Icon" width="128" />
</p>

<p align="center">
  <img src="doc/mikomai.jpeg" alt="Mikomai Desktop Screenshot" width="760" />
</p>

## 概要

Mikomai は、ネットワーク機器の調査・操作を直感的かつ安全に行うための **Network Intent Kernel（LLM ハーネス）** です。
軽量なローカル LLM（Google Gemma 4 E4B や Apple Foundation Models など）と決定論的な制御を組み合わせ、不要なテレメトリなしで完全にローカル環境で動作します。

> **ネットワークエンジニアのルーティンワークの 8 割を、いつもの 2 割の労力で。**

## 設計思想

- **決定論的制御 × 軽量ローカル LLM**: 自然言語の意図理解は LLM が担い、機器操作・状態遷移・承認チェックは決定論的なロジックが担当します。
- **承認なしに変更しない**: 設定変更やファイル転送などの変更操作は、変更計画の作成とユーザー承認を経ない限り実行しません。
- **完全ローカル・プライバシー重視**: 外部クラウドに依存せず、構成情報や認証情報を外部へ送信しません。資格情報は OS の Keychain / Credential Manager に保存します。
- **共通モデルによるマルチベンダー対応**: ベンダーごとの CLI・データ構造の差分を共通モデルで吸収し、Cisco IOS / Juniper Junos / Yamaha RTX / Furukawa FITELnet / NEC UNIVERGE IX / Arista EOS を一貫したインターフェースで扱います。

## 主な機能

- 技術資料に基づく日本語対話（ハイブリッド RAG 検索）
- 自律エージェントによるネットワーク調査（Ping / TCP プローブ / 経路・ARP/NDP / 設定取得 / SNMP 監視）
- 観測結果の Fact グラフ管理と、根拠（Fact / RAG）の参照表示
- ネットワーク構成図・ポート収容図（SVG）の自動生成
- macOS（SwiftUI）・Windows（WinUI 3）デスクトップアプリおよび CLI

## 使い方

### 必要な環境

- **Rust**: 1.100.1（`rust-toolchain.toml` で固定）
- **macOS**: Xcode または Command Line Tools
- **Node.js**: `npm`（CLI ラッパー用）

### macOS デスクトップアプリ

```bash
# 開発起動
./mikomai-desktop-mac/run.sh

# 配布用 .app バンドルの作成
./mikomai-desktop-mac/build-app.sh
```

### CLI

```bash
# ヘルプ
npm run cli -- --help

# 質問（技術ドキュメントに基づく回答）
npm run cli -- chat "FITELnet F220 の VLAN 設定方法を教えて"

# 技術資料の検索
npm run cli -- rag-search "VLAN"

# 技術資料の取り込み
npm run cli -- rag-ingest nw-docs

# 直近チャットタスクへのフィードバック記録
npm run cli -- chat --bad
```

### Keyring が利用できない環境

`MIKOMAI_DISABLE_KEYRING=1`（または設定の `disableKeyring`）を有効にすると、`.env` から資格情報を読み込みます。

### テストとクリーンアップ

```bash
# Rust のチェック・テスト
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# ビルド生成物・一時キャッシュの削除（-n でプレビュー、-y で確認スキップ）
./clean.sh -n
```

## ドキュメント

アーキテクチャの詳細、設計方針、開発手順は `doc/` 配下を参照してください。

- [アーキテクチャ設計（正本）](doc/architecture.md)
- [エージェント設計](doc/agent-architecture.md)
- [再構築の進捗チェックリスト](doc/rebuild-progress.md)
- [macOS ビルド手順](doc/build-macos.md) / [Windows 設計](doc/windows-winui3-design.md)
- [CLI ガイド](doc/mikomai-cli.md)

## ライセンス

本プロジェクトは [LICENSE.md](LICENSE.md) に基づき公開されています。
