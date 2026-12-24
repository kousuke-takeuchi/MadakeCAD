---
id: TC-FILE-001
title: 未保存の編集がある状態で新規作成すると確認が表示される
objective: 新規作成の前に未保存の編集が失われないよう確認されることを確認する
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
「保存していない編集があります。破棄して続けますか?」と表示される

## Step
［No］（Windowsでは［いいえ］）をクリックする
## Expect
demo-conveyor.mdkproj が削除後の状態のまま表示され、タイトルに「*」が付いている

## Step
［新規］をクリックし、［Yes］（Windowsでは［はい］）をクリックする
## Expect
シートが1枚だけのプロジェクトが表示され、タイトルが「MadakeCAD - [無題.mdkproj]」になる
