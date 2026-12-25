---
id: TC-FILE-012
title: 自動保存した内容を破棄できる
objective: 確認のあとに自動保存が削除されることを確認する
priority: medium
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
MadakeCADを起動し、［図面の復元］の画面で［自動保存した内容を破棄］をクリックする
## Expect
削除の確認が表示される

## Step
確認の画面で、破棄を実行する
## Expect
行が削除され、ほかに行がなければ画面が閉じる

## Step
MadakeCADを終了して、もう一度起動する
## Expect
［図面の復元］の画面は表示されない
