---
id: TC-FILE-013
title: 読み込めない自動保存は復元できない
objective: 壊れた復元用ファイルが選べないことを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/file/autosave
---
# Setup
- 設定の［自動保存の間隔:］を1分にしている
- demo-conveyor.mdkproj のコピー recover-test.mdkproj を開いている
- 「制御回路」シートでシンボル L1 を削除し、タイトルに［自動保存済み］と表示されるまで待っている
- OSの操作（タスクマネージャー、強制終了）でMadakeCADを終了している
- アプリのデータフォルダの `autosave` フォルダにある `.mdkproj` ファイルを、テキストエディタで開いて中身を `broken` だけにしている

# Test
## Step
MadakeCADを起動する
## Expect
［図面の復元］の画面の行に［読み込めません］と表示され、チェックボックスと［復元して開く］が操作できない
