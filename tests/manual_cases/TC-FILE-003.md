---
id: TC-FILE-003
title: 名前を付けて保存すると別のファイルが作成される
objective: 名前を付けて保存で新しいファイルが作成され、保存先が切り替わることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/file/save-project
---
# Setup
- demo-conveyor.mdkproj を開いている
- madakecad-demo フォルダに demo-copy.mdkproj がない

# Test
## Step
「制御回路」シートでシンボルを1つ削除する
## Expect
タイトルに［未保存の変更があります］と表示される

## Step
［ホーム］タブの［名前を付けて保存...］をクリックし、demo-copy.mdkproj を指定して保存する
## Expect
demo-copy.mdkproj が作成され、タイトルが「MadakeCAD - [demo-copy.mdkproj]」になる

## Step
demo-conveyor.mdkproj を再度開く
## Expect
削除したシンボルが表示される
