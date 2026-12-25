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
タイトルは［未保存の変更があります］のままで、「保存できませんでした」の通知に［名前を付けて保存...］が表示される

## Step
［ホーム］タブの［開く...］をクリックする
## Expect
［未保存の変更］の画面が表示される

## Step
［保存しない］をクリックし、readonly-test.mdkproj を指定する
## Expect
削除したシンボルが表示される
