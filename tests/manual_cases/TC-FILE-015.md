---
id: TC-FILE-015
title: 自動保存をオフにすると復元の対象にならない
objective: ［自動保存する］をオフにすると書き込まないことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/file/autosave
---
# Setup
- 設定の［自動保存の間隔:］を1分にして、［自動保存する］をオフにしている
- demo-conveyor.mdkproj のコピー autosave-off.mdkproj を開いている

# Test
## Step
「制御回路」シートでシンボルを1つ削除し、2分待つ
## Expect
タイトルは［未保存の変更があります］のままになる

## Step
OSの操作でMadakeCADを終了して、もう一度起動する
## Expect
［図面の復元］の画面は表示されない
