---
id: TC-EDIT-044
title: 改行のある文字を、改行を残して変更できる
objective: DXFから読み込んだ複数行の文字の変更を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/text
---
# Setup
- 改行のある文字を含むDXFを読み込んでいる

# Test
## Step
［選択］の状態で、改行のある文字をダブルクリックする
## Expect
複数行の入力欄に、改行のある内容が表示される

## Step
1行目の文字を変更し、`Enter` キーを押す
## Expect
1行目の内容だけが変わる。文字を選択すると、［プロパティ］の［文字］に改行が残っている

## Step
元に戻すを1回実行する
## Expect
文字が変更前の内容に戻る
