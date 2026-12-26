---
id: TC-FILE-021
title: madake open の後の上書き保存は開いたファイルに保存される
objective: 外部から図面を入れ替えた後、前のファイルが上書きされないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/file/save-project
---
# Setup
- demo-conveyor.mdkproj のコピー first.mdkproj を画面で開いている
- demo-conveyor.mdkproj のコピー second.mdkproj がある
- `madake` コマンドを使用できる

# Test
## Step
ターミナルで madake open second.mdkproj を実行する
## Expect
タイトルが「MadakeCAD - [second.mdkproj]」になり、［保存済み］と表示される

## Step
シンボルを1つ削除し、［ホーム］タブの［保存］をクリックする
## Expect
second.mdkproj が更新され、first.mdkproj の更新日時は変わらない

## Step
ターミナルで madake open に demo-import.kicad_sch を指定して実行し、［ホーム］タブの［保存］をクリックする
## Expect
保存先を指定する画面が表示される
