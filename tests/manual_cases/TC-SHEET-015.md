---
id: TC-SHEET-015
title: 改訂の行を削除できる
objective: 削除が保存で反映されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/sheets/revisions
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートに改訂を1件保存している

# Test
## Step
［改訂欄］を開き、行の右の［この改訂を削除］をクリックする
## Expect
行がなくなる

## Step
［保存］をクリックする
## Expect
図枠の改訂欄の内容がなくなる
