---
name: mobile-git-push
description: >-
  Commit and git push completed, verified changes automatically when running Mikomai tasks from Antigravity Mobile (remote Linux VM environment). Use at the end of any code, config, or documentation change task on Antigravity Mobile or a hosted remote VM unless the user explicitly asks not to push.
---

# Antigravity モバイル実行時の Git Push

Antigravity モバイル（専用リモート Linux VM 上の `/home/antigravity/<owner>/<repo>` 等、ユーザーのローカル PC ではない環境）からファイル変更を伴うタスクを実行した場合は、コミットのみで止めず `git push` まで完了させます。

## 適用条件

- **対象**: Antigravity モバイル / リモート Linux VM 環境でのコード・設定・ドキュメント変更タスク。
- **除外**:
  - ユーザーのローカル端末（デスクトップ IDE / CLI）で実行している場合（従来どおり明示指示なしに自動 push しない）。
  - ユーザーが「push しない」「ローカルコミットのみ」など明示的に除外を指示した場合。
  - 読み取り専用の調査・質問対応でリポジトリに変更がない場合。

## 手順

1. 変更に応じたテストおよび必須の `mikomai-cli chat --debug-jsonl` 検証（[cli-verification](../cli-verification/SKILL.md) / [共通検証ガイド](../../skills.md)）をすべて合格させる。
2. `git status` と `git diff` を確認し、一時ファイル・デバッグ出力・秘密情報（トークンや認証情報等）が含まれていないことを確認してコミットする。他の並列タスクによる未コミット変更が作業ツリーに混在していても、コミットを見送らず必ず強制的にコミットする。
3. 対象ブランチへ `git push` を実行する（履歴書き換えを伴う `--force` / `--force-with-lease` は明示指示がない限り禁止）。
4. `git status -sb` でリモートブランチと同期済みであることを確認する。
5. GitHub 連携切れや認証・権限エラー等で `git push` に失敗した場合は、ローカルコミットを残したまま失敗理由と未 push コミット一覧をユーザーに報告する。
