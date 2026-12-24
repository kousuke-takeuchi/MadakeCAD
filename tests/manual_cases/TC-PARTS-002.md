---
id: TC-PARTS-002
title: 一致しない検索語では部品DBの一覧が表示されない
objective: 検索結果がないときの表示を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/parts/place
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［回路図］タブをクリックし、［部品挿入］をクリックする
## Expect
［挿入する部品を選択］が表示される

## Step
検索欄に「ZZZZ」と入力する
## Expect
［部品DB (グローバルマスタ)］の一覧が表示されない
