---
id: TC-FILE-005
title: バックアップは1つ前の保存内容に入れ替わる
objective: バックアップが直前の保存内容だけを保持することを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/file/restore-backup
---
# Setup
- demo-conveyor.mdkproj のコピー backup-test.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
シンボル L1 を削除して保存する
## Expect
タイトルの「*」が消える

## Step
シンボル F1 を削除して保存する
## Expect
タイトルの「*」が消える

## Step
backup-test.mdkproj.bak をコピーして restore.mdkproj に名前を変更し、開く
## Expect
F1 は表示され、L1 は表示されない
