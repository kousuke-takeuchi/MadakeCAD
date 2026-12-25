---
id: TC-SHEET-012
title: 同梱の図枠をコピーしてユーザーの図枠を保存できる
objective: 別のidで保存され、一覧に表示されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/sheets/frame-editor
---
# Setup
- demo-conveyor.mdkproj を開いている
- id が demo-frame の図枠がない

# Test
## Step
図枠テンプレートの画面で［JIS A3 横］を選択し、［編集…］をクリックする
## Expect
図枠エディタが開く

## Step
［文字］を選択して表題欄の中をクリックし、［保存］をクリックする
## Expect
［id (ファイル名)］と［名前］の欄が表示される

## Step
［id (ファイル名)］に demo-frame、［名前］に「デモ図枠」を入力して［保存］をクリックし、図枠エディタを閉じる
## Expect
図枠の一覧に「デモ図枠」が［ユーザー］として表示される
