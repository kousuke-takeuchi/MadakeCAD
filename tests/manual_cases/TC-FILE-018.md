---
id: TC-FILE-018
title: 異常終了のあとに自動保存した内容を復元できる
objective: 保存前に終了しても、自動保存した内容が未保存の状態で開くことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/file/autosave
---
# Setup
- 設定の［自動保存の間隔:］を1分にしている
- demo-conveyor.mdkproj のコピー recover-test.mdkproj を開いている
- 「制御回路」シートでシンボル L1 を削除し、タイトルに［自動保存済み］と表示されるまで待っている
- OSの操作（タスクマネージャー、強制終了）でMadakeCADを終了している

# Test
## Step
MadakeCADを起動する
## Expect
［図面の復元］の画面に recover-test.mdkproj が表示される

## Step
recover-test.mdkproj の行をクリックし、［復元して開く］をクリックする
## Expect
L1 が削除された図面が表示され、タイトルが［未保存の変更があります］または［自動保存済み］になる

## Step
［ホーム］タブの［開く...］をクリックし、［保存しない］をクリックして recover-test.mdkproj を指定する
## Expect
L1 が表示され、プロジェクトファイルが変わっていないことを確認できる

## Step
MadakeCADを終了して、もう一度起動する
## Expect
［図面の復元］の画面に recover-test.mdkproj がもう一度表示される

## Step
recover-test.mdkproj の行をクリックし、［復元して開く］をクリックしてから保存する。MadakeCADを終了して、もう一度起動する
## Expect
［図面の復元］の画面は表示されない
