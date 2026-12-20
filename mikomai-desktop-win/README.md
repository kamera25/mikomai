# Mikomai for Windows (WinUI 3)

Windows x64 向けのネイティブ WinUI 3 デスクトップアプリケーションです。設計仕様は [doc/windows-winui3-design.md](../doc/windows-winui3-design.md) を参照してください。

## 構成

- `Mikomai.Desktop.Core/` (`net9.0`): `contracts/csharp/Generated/mikomai_bindings.cs` ラッパー、MVVM ViewModel、Markdown AST 解析、SVG サンドボックスポリシー、UI 共通ポリシー
- `Mikomai.Desktop.Core.Tests/` (`net9.0`): macOS / Linux / Windows 共通で実行できる単体テスト（xUnit）
- `Mikomai.Desktop.WinUI/` (`net9.0-windows10.0.19041.0`): WinUI 3（Unpackaged / Self-contained x64 / Fluent 2 / Mica / WebView2）

## ビルドとテスト

### Core 単体テスト（macOS / Linux / Windows）
```bash
dotnet test mikomai-desktop-win/Mikomai.Desktop.Core.Tests
```

### Windows x64 フルビルド（Windows 環境）
```powershell
cargo build -p mikomai-bindings --release --features vulkan
pwsh scripts/build-device-worker.ps1
dotnet build mikomai-desktop-win/Mikomai.Desktop.WinUI/Mikomai.Desktop.WinUI.csproj -c Release -r win-x64 -p:Platform=x64
```
