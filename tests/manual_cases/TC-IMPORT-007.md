---
id: TC-IMPORT-007
title: 未保存の編集がある状態で読み込むと確認が表示される
objective: 読み込みの前に未保存の編集が失われないよう確認されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/import/dxf
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートでシンボルを1つ削除し、保存していない

# Test
## Step
［読み込み/書き出し］タブの［DXF (ACADE/EPLAN)...］をクリックする
## Expect
「保存していない編集があります。破棄して続けますか?」と表示される

## Step
［No］（Windowsでは［いいえ］）をクリックする
## Expect
ファイルを選択する画面は表示されず、demo-conveyor.mdkproj が表示されたままになる
