---
id: TC-FILE-011
title: ［あとで確認］を選んでも自動保存が残る
objective: 何も開かずに閉じたあと、同じファイルを編集して保存しても、次の起動時に元の自動保存を選べることを確認する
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
recover-test.mdkproj を開き、「制御回路」シートに部品を1つ配置して、タイトルに［自動保存済み］と表示されるまで待つ
## Expect
L1 が残っている図面に、部品が1つ追加されている

## Step
保存してからMadakeCADを終了し、もう一度起動する
## Expect
［図面の復元］の画面に recover-test.mdkproj が1行だけ表示され、［自動保存の日時］が最初の自動保存の時刻と同じである

## Step
recover-test.mdkproj の行をクリックし、［復元して開く］をクリックする
## Expect
L1 が削除された図面が表示される
