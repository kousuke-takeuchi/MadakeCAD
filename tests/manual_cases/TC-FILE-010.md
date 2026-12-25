---
id: TC-FILE-010
title: 確認の画面の［保存］で保存してから操作が続く
objective: 保存を選択すると変更が保存されてから新規作成されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/file/save-project
---
# Setup
- demo-conveyor.mdkproj のコピー confirm-save.mdkproj を開いている
- 「制御回路」シートでシンボル L1 を削除し、保存していない

# Test
## Step
［ホーム］タブの［新規］をクリックし、確認の画面で［保存］をクリックする
## Expect
新しいプロジェクトが表示される

## Step
confirm-save.mdkproj を開く
## Expect
L1 は表示されず、タイトルに［保存済み］と表示される
