---
id: TC-FILE-011
title: ［あとで確認］を選んでも自動保存が残る
objective: 何も開かずに閉じ、次の起動時にもう一度選べることを確認する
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
MadakeCADを起動し、［図面の復元］の画面で［あとで確認］をクリックする
## Expect
画面が閉じ、何も開かれない

## Step
MadakeCADを終了して、もう一度起動する
## Expect
［図面の復元］の画面に recover-test.mdkproj がもう一度表示される
