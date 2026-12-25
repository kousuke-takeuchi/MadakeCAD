---
id: TC-FILE-001
title: 未保存の変更がある状態で新規作成すると確認が表示される
objective: 新規作成の前に未保存の変更が失われないよう確認されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/file/new-project
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートでシンボルを1つ削除し、保存していない

# Test
## Step
［ホーム］タブの［新規］をクリックする
## Expect
［未保存の変更］の画面が表示される。［保存］［保存しない］［キャンセル］の3つのボタンがある

## Step
［キャンセル］をクリックする
## Expect
demo-conveyor.mdkproj が削除後の状態のまま表示され、タイトルに［未保存の変更があります］と表示される

## Step
［新規］をクリックし、［保存しない］をクリックする
## Expect
シートが1枚だけのプロジェクトが表示され、タイトルが「MadakeCAD - [無題.mdkproj]」になる
