# AI Agent Instructions for Mikomai (Antigravity & Codex)

本プロジェクト（Mikomai）におけるコーディングアシスタント（Antigravity、Codex 等）向けのガイドラインです。

## 作業完了時の必須検証ステップ
コードの変更、追加、バグ修正等の作業を行った際、および新機能・応答確認時は、タスク完了前に必ず `mikomai-cli` の `chat --debug-jsonl` コマンドを実行して動作検証を行ってください。通常テキスト出力や `--json` だけで代用してはいけません。

詳細な手順やプロンプト例は [.agents/skills.md](.agents/skills.md) に記載されています。

### 基本コマンド
```bash
npm run --silent cli -- chat "F220のVLAN設定方法を教えて" --debug-jsonl
```
stdout の全行をJSONとして解析し、内部処理と最後の `core_response` の `payload.status == 0`、期待通りの `payload.text` を確認してください。詳細なstderrログが必要な場合は `--debug` または `-d` を追加できます。

## 履歴・リスト選択行のクリック領域
履歴やリストの選択行は、文字やアイコンだけでなく行の全幅と上下の余白を含む領域をクリック可能にしてください。Button の label 内で全幅 frame、padding、`.contentShape(Rectangle())` を指定し、行高は最低 36pt を確保します。同種の選択行では既存の `HistorySelectionRow` を再利用してください。

## 作業完了時の必須コミット
ファイル変更を伴うタスクは、検証合格後に必ず `git commit` まで実施してください。他の並列処理による未コミット変更が作業ツリーに混在していても、コミットを見送ったり確認待ちにしたりせず、必ず強制コミットで完了させてください（秘密情報・実環境の IPv4/IPv6/MAC アドレス・不要な一時ファイルは除外）。詳細は [.agents/skills.md](.agents/skills.md) を参照してください。

## テスト・ドキュメントの実アドレス禁止
テストコード、フィクスチャ、ドキュメント、例示では実環境の IPv4/IPv6/MAC アドレス（EUI-64 含む）を使用せず、必ず RFC 規定のドキュメント用アドレス（IPv4: RFC 5737 `192.0.2.0/24` / `198.51.100.0/24` / `203.0.113.0/24`、IPv6: RFC 3849 `2001:db8::/32`、MAC: RFC 7042 `00:00:5e:00:53:00`–`00:00:5e:00:53:ff`）へマスクしてください。詳細は [.agents/skills.md](.agents/skills.md) を参照してください。

## Antigravity モバイル実行時の Git Push
Antigravity モバイル（専用リモート Linux VM 上の `/home/antigravity/<owner>/<repo>` 等）からファイル変更を伴うタスクを実行した場合は、上記の必須検証合格後、ユーザーから明示的な除外指示がない限りコミットおよび対象ブランチへの `git push` まで完了させてください（`--force` / `--force-with-lease` は明示指示がない限り禁止。ローカル端末実行時は明示指示なしに自動 push しません）。手順は [.agents/skills/mobile-git-push/SKILL.md](.agents/skills/mobile-git-push/SKILL.md) および [.agents/skills.md](.agents/skills.md) を参照してください。
