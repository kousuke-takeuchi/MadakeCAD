---
id: TC-FILE-006
title: 読み取り専用のファイルは上書きされない
objective: 読み取り専用のファイルへの保存が失敗し、内容が変わらないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/file/save-project
---
# Setup
- demo-conveyor.mdkproj のコピー readonly-test.mdkproj を作成し、OSの操作で読み取り専用にしている
- readonly-test.mdkproj を開いている

# Test
## Step
「制御回路」シートでシンボルを1つ削除し、［ホーム］タブの［保存］をクリックする
## Expect
タイトルの「*」の表示が残り、ステータスバーに「SAVE」で始まるメッセージが表示される

## Step
［ホーム］タブの［開く...］をクリックする
## Expect
「保存していない編集があります。破棄して続けますか?」と表示される

## Step
［Yes］（Windowsでは［はい］）をクリックし、readonly-test.mdkproj を指定する
## Expect
削除したシンボルが表示される
