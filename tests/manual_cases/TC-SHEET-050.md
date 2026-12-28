---
id: TC-SHEET-050
title: シートのプロパティで表題欄を変更して元に戻す
objective: 適用が1回の操作になることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/sheets/sheet-properties
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
［プロジェクト］タブの［シートのプロパティ］をクリックし、［品名］に「試験盤」、［製図］に「試験」と入力して、［適用］をクリックする
## Expect
画面を閉じずに、図面の表題欄に入力した内容が表示される
## Step
［キャンセル］をクリックし、［元に戻す］を1回クリックする
## Expect
［品名］と［製図］の両方が変更前の表示に戻る
