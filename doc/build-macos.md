# macOS アプリ ビルド・起動手順

Mikomai の macOS デスクトップアプリ（SwiftUI + Rust UniFFI + Python device-worker）をローカル環境でビルド・起動する手順です。

## 1. 前提ツール

| ツール | バージョン / 要件 | 用途 |
| --- | --- | --- |
| **Rust** | `1.100.1`（[`rust-toolchain.toml`](../rust-toolchain.toml) で固定） | `mikomai-bindings` / `mikomai-rag-ingest` などのビルド |
| **macOS SDK / Swift** | Xcode または Command Line Tools | SwiftUI アプリのビルド（`MacOSX26.5.sdk` があれば優先使用） |
| **Python** | `3.12`（3.10 以上必須） | `mikomai-device-worker`（PyInstaller + `netmiko==4.8.0`）のビルド |
| **CMake** | 最新安定版（Homebrew） | `llama-cpp-sys-2`（ローカル LLM バックエンド）のビルド |

> **注意**: macOS 標準の `/usr/bin/python3`（3.9.6）では `netmiko==4.8.0` がインストールできません。Homebrew で `python@3.12` を導入してください。

### Homebrew での依存ツール導入

```bash
brew install python@3.12 cmake
```

## 2. Python 仮想環境（`venv/`）の構築

リポジトリルートで `venv/` を作成し、[`workers/device-worker/requirements-build.txt`](../workers/device-worker/requirements-build.txt) をインストールします。`venv/` は `.gitignore` 対象です。

```bash
/opt/homebrew/bin/python3.12 -m venv venv
venv/bin/pip install -r workers/device-worker/requirements-build.txt
```

`scripts/build-device-worker.sh` は `$ROOT/venv/bin/python` が存在すれば自動でそれを使用します。

## 3. 開発ビルド & 起動

リポジトリルートで以下を実行します。

```bash
./mikomai-desktop-mac/run.sh
```

内部では次の順に処理が走ります。

1. `scripts/build-device-worker.sh` で `mikomai-device-worker-macos-arm64` を `target/<profile>/` にビルド（PyInstaller）
2. `cargo build -p mikomai-bindings` で共有 Rust ライブラリ（`libmikomai_bindings.dylib`）をビルド
3. `swift build` で SwiftUI アプリ `Mikomai` をビルド
4. `swift run ... Mikomai` でアプリを起動（`MIKOMAI_DOCS_DIR`、`MIKOMAI_DEVICE_WORKER`、`MIKOMAI_ASSETS_DIR`、`DYLD_LIBRARY_PATH` を自動設定）

デバッグビルドで起動したい場合:

```bash
MIKOMAI_BUILD_PROFILE=debug ./mikomai-desktop-mac/run.sh
```

## 4. 配布用 `.app` バンドルのビルド

```bash
./mikomai-desktop-mac/build-app.sh
```

出力先: `mikomai-desktop-mac/dist/Mikomai.app`

このスクリプトでは `mikomai-rag-ingest` もビルドされ、`.app/Contents/Resources/` および `.app/Contents/Frameworks/` に同梱されます。

## 5. 主な環境変数

| 変数 | 既定値 | 説明 |
| --- | --- | --- |
| `MIKOMAI_BUILD_PROFILE` | `run.sh`: `dev-release` / `build-app.sh`: `release` | `debug`、`dev-release`（並列・インクリメンタル最適化）、または `release`（ThinLTO・strip） |
| `MIKOMAI_BUILD_PYTHON` | `venv/bin/python`（無ければ `python3`） | device-worker ビルドに使う Python 実行ファイル |
| `MIKOMAI_DEV_PYTHON_WORKER` | `0` | `1` にすると `run.sh` で PyInstaller をスキップし `worker.py` を直接起動 |
| `MIKOMAI_FORCE_WORKER_BUILD` | `0` | `1` にするとスタンプ一致時でも device-worker を強制リビルド |
| `MIKOMAI_WORKER_CLEAN` | `0` | `1` にすると PyInstaller に `--clean` を付与 |
| `MIKOMAI_VERIFY_CODESIGN` | `0`（ad-hoc 署名時） | `1` にすると ad-hoc 署名でも `codesign --verify --deep --strict` を実行 |
| `MIKOMAI_MACOS_SDK` | `MacOSX26.5.sdk` または `xcrun --sdk macosx` | Swift ビルドで使用する macOS SDK パス |
| `MIKOMAI_SWIFT_SCRATCH_PATH` | `target/swift-build` | SwiftPM ビルド成果物キャッシュ先（永続） |
| `MIKOMAI_CLANG_MODULE_CACHE` | `target/clang-module-cache` | Clang モジュールキャッシュ先（永続） |
| `MIKOMAI_SWIFTPM_MODULE_CACHE` | `target/swiftpm-module-cache` | SwiftPM モジュールキャッシュ先（永続） |
| `MIKOMAI_CODESIGN_IDENTITY` | `-`（ad-hoc 署名） | `build-app.sh` でのコード署名 ID |
| `MIKOMAI_PROVISIONING_PROFILE` | 未指定 | 署名付きビルド時に埋め込むプロビジョニングプロファイル |

## 6. トラブルシューティング

### `No module named PyInstaller`
`venv/` が未作成、または `requirements-build.txt` が未インストールです。セクション 2 の手順を実行してください。

### `No matching distribution found for netmiko==4.8.0`
Python 3.9 など古い Python で `pip install` しています。`/opt/homebrew/bin/python3.12` で `venv/` を作り直してください。

### `failed to execute command: No such file or directory (os error 2) / is cmake not installed?`
`llama-cpp-sys-2` のビルドに必要な `cmake` が見つかりません。`brew install cmake` を実行してください。

## 7. クリーンアップ

```bash
# 削除対象と容量の確認のみ
./clean.sh -n

# ビルド生成物・一時キャッシュの削除
./clean.sh

# venv や node_modules を含むディープクリーン
./clean.sh -d
```
