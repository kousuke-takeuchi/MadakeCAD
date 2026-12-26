---
id: TC-FILE-020
title: 元に戻して保存時と同じ内容になると［保存済み］に戻る
objective: 内容が保存した内容と同じになると、未保存の表示と確認が出ないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/file/save-project
---
# Setup
- demo-conveyor.mdkproj のコピー undo-test.mdkproj を開いている

# Test
## Step
「制御回路」シートでシンボルを1つ削除する
## Expect
タイトルに［未保存の変更があります］または［自動保存済み］と表示される

## Step
［元に戻す］を1回クリックする
## Expect
少し待つと、タイトルに［保存済み］と表示される

## Step
ウィンドウを閉じる
## Expect
［未保存の変更］の画面が表示されずに、アプリが終了する
