---
id: TC-WIRE-027
title: 線番の書式の誤りと警告
objective: 除外する番号と要素の誤り、同じ線番になる警告の表示を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/wire-numbers
---
# Setup
- demo-empty.mdkproj を開いている
- ［線番の書式］の画面を開いている

# Test
## Step
［除外する番号］に「90-」と入力する
## Expect
「例の形式で入力してください。」が表示され、［保存］をクリックできない

## Step
［除外する番号］を空欄にし、［連番］の要素の［×］をクリックする
## Expect
「「連番」を追加してください。」と「書式を確認してください。」が表示される

## Step
［追加］をクリックして［連番］を選択し、［番号を最初に戻す］と［重複を許可しない］を［シートごと］にする
## Expect
「シートが違うと、同じ線番になります。」で始まる警告が表示され、［保存］をクリックできる
