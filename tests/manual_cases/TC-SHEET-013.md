---
id: TC-SHEET-013
title: 図枠エディタは未保存の変更を確認する
objective: 閉じる前に確認が表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/sheets/frame-editor
---
# Setup
- demo-conveyor.mdkproj を開いている
- 図枠テンプレートの画面で［JIS A3 横］を［編集…］で開いている

# Test
## Step
［文字］を選択して表題欄の中をクリックし、［キャンセル］をクリックする
## Expect
「未保存の変更があります。破棄して閉じますか?」と表示される

## Step
［編集を続ける］をクリックする
## Expect
追加した文字が残っている

## Step
［キャンセル］をクリックし、［破棄して閉じる］をクリックする
## Expect
図枠エディタが閉じる
