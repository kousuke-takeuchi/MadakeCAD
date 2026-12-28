---
id: TC-SHEET-052
title: 表題欄のダブルクリックでシートのプロパティを開く
objective: 図面からの入口と未選択時の表示を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/sheets/sheet-properties
---
# Setup
- demo-empty.mdkproj を開いている
- 選択ツールを使っている

# Test
## Step
図面の右下の表題欄の、何もない場所をダブルクリックする
## Expect
［シートのプロパティ: シート名］の画面が表示される
## Step
［キャンセル］をクリックし、図面の何もない場所をクリックする
## Expect
右のパネルに、シート名と図番が表示される
