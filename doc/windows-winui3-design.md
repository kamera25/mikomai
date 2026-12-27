# Mikomai Windows（WinUI 3）設計仕様書

## 1. 概要とスコープ

[architecture.md](architecture.md)（旧 [greenfield_redesign.md](archive/greenfield_redesign.md)）の **Stage 7（Windows x64 Rust基盤・ワーカー・CI）** と **Stage 8（WinUI 3 アプリ）** を対象に、Windows x64 向けのネイティブデスクトップアプリケーションを設計・実装する。

- 対象プラットフォーム: **Windows x64 (`x86_64-pc-windows-msvc`)** のみ（ARM64 / 32bit は対象外）
- 実装順序: Stage 7（Rust 基盤・CI）→ Stage 8（`mikomai-desktop-win/`）
- 検証方針: macOS 環境でクロスチェック可能な範囲（Rust ビルド/テスト、CLI、`Mikomai.Desktop.Core` の `dotnet test`）をローカル検証し、Windows 固有ビルド（`x86_64-pc-windows-msvc`・Vulkan・`worker.exe`・WinUI 3 XAML）は GitHub Actions（`windows-latest`）と手元の Windows PC で検証する

## 2. 確定した設計方針

| 項目 | 決定 |
| --- | --- |
| ディレクトリ構成 | `mikomai-desktop-mac/` と並べて **`mikomai-desktop-win/`** に配置 |
| ソリューション構成 | `Mikomai.Desktop.Core`（`net9.0`）・`Mikomai.Desktop.Core.Tests`（`net9.0`）・`Mikomai.Desktop.WinUI`（`net9.0-windows10.0.19041.0`） |
| MVVM・バインディング | `CommunityToolkit.Mvvm` を採用。`contracts/csharp/Generated/mikomai_bindings.cs` を直接参照 |
| パッケージ・配布形態 | **Unpackaged**（`WindowsPackageType=None`、Self-contained x64）。インストーラ（Inno Setup / MSIX）は後段で整備 |
| 初回機能範囲 | **macOS 版とフル機能パリティ**（チャット・Agent 進捗・承認ゲート・右ペイン4タブ: `Diff` / `実行` / `ログ` / `デバッグ`・接続管理・Watch 監視・NW 図 SVG・画像添付・設定） |
| UI/UX | 情報構造（3ペイン構成・右ペイン4タブ・各ワークスペース）は macOS 版と統一。見た目・Mica 素材・キーボード操作・UI Automation は **Windows 11 Fluent 2 ネイティブ** に最適化 |
| 履歴・リスト選択行 | [AGENTS.md](../AGENTS.md) 準拠: 文字やアイコンだけでなく行の全幅＋上下余白をクリック可能にし、最小行高 36pt（`MinHeight="36"`）を確保 |
| 描画方式 | Markdown 本文はネイティブ WinUI コントロール（Markdig AST → `RichTextBlock` / コードブロック等）。NW 図 SVG はスクリプト・外部通信を無効化した **WebView2** で表示（macOS `WKWebView` と統一） |
| 通知・ライフサイクル | ウィンドウを閉じたらアプリ終了。起動中の Watch 監視／タスク完了のみ `AppNotificationManager`（Windows トースト通知）で通知（システムトレイ常駐なし） |
| LLM 推論バックエンド | `mikomai-llm-llamacpp` にオプショナル `vulkan` feature を追加。Windows リリース / CI では Vulkan 有効でビルドし、初期化失敗時は CPU 推論へ自動フォールバック |
| `SecretsPort` | `keyring` クレートの Windows ネイティブストア（Credential Manager）を有効化 |
| `HostNetworkPort` | `windows` クレート（IP Helper API: `GetIpNetTable2` / `GetIpForwardTable2`）でネイティブ実装 |
| データ・キャッシュ保存先 | 運用データ（SQLite WAL・設定・アーティファクト）: `%APPDATA%\Mikomai\`、大容量モデルキャッシュ: `%LOCALAPPDATA%\Mikomai\models\` |

## 3. ディレクトリ構成

```text
mikomai-desktop-win/
├── Mikomai.Desktop.Win.sln
├── Mikomai.Desktop.Core/                # net9.0 (クロスプラットフォーム・単体テスト可能)
│   ├── Mikomai.Desktop.Core.csproj
│   ├── Bindings/                        # mikomai_bindings.cs ラッパー・Query/Event 変換
│   ├── Models/                          # UI 表示モデル・DTO 変換
│   ├── Policies/                        # 履歴・承認・送信キュー・スクロール・パス検証
│   ├── Markdown/                        # Markdig AST ベースの構造化ブロック変換
│   └── ViewModels/                      # CommunityToolkit.Mvvm ViewModel 層
├── Mikomai.Desktop.Core.Tests/          # net9.0 (xUnit)
│   └── Mikomai.Desktop.Core.Tests.csproj
└── Mikomai.Desktop.WinUI/               # net9.0-windows10.0.19041.0 (WinUI 3, Unpackaged)
    ├── Mikomai.Desktop.WinUI.csproj
    ├── App.xaml / App.xaml.cs
    ├── MainWindow.xaml / MainWindow.xaml.cs
    ├── Controls/                        # HistorySelectionRow, MarkdownView, DiagramSvgView, RightPane
    ├── Views/                           # Chat, AgentTasks, Connections, Monitoring, Settings, Debug/Logs/Execution/Diff
    └── Services/                        # FilePicker, ToastNotification, Clipboard, Dispatcher
```

## 4. Stage 7: Rust Windows 基盤の変更対象

1. **資格情報 (`SecretsPort`)**: `crates/mikomai-adapters/Cargo.toml` に `[target.'cfg(target_os = "windows")'.dependencies]` で `keyring`（`windows-native-keyring-store`）を追加し、`src/secrets.rs` の対象 OS 条件を `any(target_os = "macos", target_os = "windows")` に拡大。
2. **ホストネットワーク (`HostNetworkPort`)**: `crates/mikomai-adapters/Cargo.toml` に `[target.'cfg(target_os = "windows")'.dependencies]` で `windows` クレートを追加し、`src/host_network.rs` に `GetIpNetTable2` / `GetIpForwardTable2` を実装（出力形式は既存のパース処理・診断ログと整合）。
3. **OS 別パス解決**: `e5_embedder.rs`、`crates/mikomai-app/src/{runtime_support,operations,settings}.rs`、`crates/mikomai-cli/src/main.rs` のハードコードされた `MikomaiDesktopMac` パスを OS 分岐ヘルパーに統一。
   - macOS: `~/Library/Application Support/MikomaiDesktopMac/`（後方互換維持）
   - Windows: 運用データ `%APPDATA%\Mikomai\`、モデルキャッシュ `%LOCALAPPDATA%\Mikomai\models\`
4. **非 Unix 分岐の整合確認**: `portable_graph.rs`、`transfer.rs`、`attachment_upload.rs`、`service.rs` の `#[cfg(unix)]` / `#[cfg(not(unix))]` を確認し、Windows でのコンパイル・挙動差を解消。
5. **Vulkan 推論と CPU フォールバック**: `crates/mikomai-llm-llamacpp/Cargo.toml` に `vulkan = ["llama-cpp-2/vulkan"]` feature を追加し、`src/lib.rs` で GPU 初期化失敗時に CPU（`n_gpu_layers = 0`）へ自動切替＋現在バックエンド情報を返却・ログ出力。
6. **ワーカー & CI**: `scripts/build-device-worker.ps1` を追加し、`.github/workflows/quality.yml` に `windows-latest` ジョブ（Rust テスト・Vulkan ビルド・C# 契約試験・`worker.exe` 生成・WinUI 3 ビルド）を追加。

## 5. Stage 8: セキュリティと UI 品質要件

- **WebView2 SVG 表示**: `AreDevToolsEnabled = false`、JavaScript 無効（`IsScriptEnabled = false`）、外部ナビゲーション／外部リソース要求を遮断し、`data:image/svg+xml` またはサンドボックス HTML の `<img src="data:...">` として描画。
- **機密情報保護**: パスワード / Enable パスワードは Rust の `keyring`（Windows Credential Manager）にのみ保存し、C# 側では一時入力バッファ以外で保持・ログ出力しない。
- **承認ゲート**: 変更操作（設定投入・コンソール送信・ファイル転送）は必ず `OperationPlan` の明示的ユーザー承認後にのみ送信。
- **アクセシビリティ**: Tab / Shift+Tab 移動、Esc キャンセル、F2 会話タイトル変更、Tab 機器名補完、`AutomationProperties.Name` 設定、履歴選択行の 36pt 以上全幅クリック領域を確保。

## 6. 検証計画

- **macOS ローカル**:
  - `cargo check --workspace` / `cargo test`
  - `dotnet test mikomai-desktop-win/Mikomai.Desktop.Core.Tests`
  - `npm run --silent cli -- chat "F220のVLAN設定方法を教えて" --debug-jsonl`
- **GitHub Actions (`windows-latest`)**:
  - `cargo test --workspace`（Windows プラットフォーム実装含む）
  - `cargo build -p mikomai-bindings --features ...` / Vulkan ビルド検証
  - `contracts/csharp` 契約テスト
  - `scripts/build-device-worker.ps1`（PyInstaller `.exe` 生成）
  - `dotnet build mikomai-desktop-win/Mikomai.Desktop.WinUI -c Release -r win-x64`
- **Windows 実機**:
  - 起動・Mica 表示・チャット / RAG / 承認フロー / 右ペイン4タブ / 接続 / Watch / WebView2 SVG / トースト通知 / Vulkan→CPU フォールバックの確認
