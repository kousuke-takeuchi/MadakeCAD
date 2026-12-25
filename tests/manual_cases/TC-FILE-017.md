---
id: TC-FILE-017
title: 起動中のもう1つのMadakeCADの自動保存は復元の対象にならない
objective: 2つ同時に起動しても、編集中の図面が異常終了の残りとして表示されないことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/file/autosave
---
# Setup
- 設定の［自動保存の間隔:］を1分にしている
- ほかに残っている自動保存がない
- 1つ目のMadakeCADで demo-conveyor.mdkproj のコピー two-apps.mdkproj を開き、シンボルを1つ削除して、タイトルに［自動保存済み］と表示されるまで待っている

# Test
## Step
1つ目を起動したまま、2つ目のMadakeCADを起動する（macOSではターミナルの `open -n` を使う）
## Expect
2つ目のMadakeCADに［図面の復元］の画面は表示されない

## Step
2つ目のMadakeCADを終了し、1つ目のMadakeCADをOSの操作（タスクマネージャー、強制終了）で終了してから、MadakeCADを起動する
## Expect
［図面の復元］の画面に two-apps.mdkproj が表示される
