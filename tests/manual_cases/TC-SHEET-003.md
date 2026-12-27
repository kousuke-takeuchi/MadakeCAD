---
id: TC-SHEET-003
title: 最後のシートは削除できない
objective: 1枚だけのシートが削除されないことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/sheets/add-delete-sheet
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
シートのタブの×をクリックする
## Expect
確認の画面は表示されず、ステータスバーに「最後のシートは削除できません。」と表示される
