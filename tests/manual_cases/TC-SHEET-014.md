---
id: TC-SHEET-014
title: 改訂を追加できる
objective: 記号と日付が自動で入力され、図枠に反映されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/sheets/revisions
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートに改訂がない状態で表示している

# Test
## Step
［プロジェクト］タブの［改訂欄］をクリックし、［+ 改訂を追加］をクリックする
## Expect
記号に A、日付に当日が入力される

## Step
［内容］に「端子台を追加」、［承認］に「担当者」を入力して［保存］をクリックする
## Expect
図枠の改訂欄に内容が表示され、図番の欄に Rev A と表示される

## Step
［元に戻す］をクリックする
## Expect
追加した改訂が表示されなくなる
