---
id: TC-FILE-014
title: 1つ前の保存（.bak）から復元できる
objective: ［バックアップから復元...］で1つ前の内容を開き、ファイルが変わらないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/file/restore-backup
---
# Setup
- demo-conveyor.mdkproj のコピー backup-ui.mdkproj を開いている
- 「制御回路」シートでシンボル L1 を削除して保存している

# Test
## Step
［ホーム］タブの［バックアップから復元...］をクリックする
## Expect
［バックアップから復元 - backup-ui.mdkproj］の画面に［現在のファイル］と［1 つ前の保存 (.bak)］が表示される

## Step
［1 つ前の保存 (.bak)］を選択し、［復元して開く］をクリックする
## Expect
L1 がある図面が表示され、タイトルが［未保存の変更があります］になる

## Step
［ホーム］タブの［開く...］をクリックし、［保存しない］をクリックして backup-ui.mdkproj を指定する
## Expect
L1 がない図面が表示される
