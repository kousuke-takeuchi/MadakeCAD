---
id: TC-PARTS-001
title: 部品DBから部品を配置できる
objective: 型番が設定されたシンボルが配置されることを確認する
priority: high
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
検索欄に「DEMO-FU」と入力する
## Expect
［部品DB (グローバルマスタ)］に DEMO-FU-2A が表示される

## Step
DEMO-FU-2A を選択し、図面の空いている位置をクリックする
## Expect
ヒューズが配置される

## Step
Esc キーを使い、配置したヒューズを選択する
## Expect
［型番/値］に DEMO-FU-2A が表示される
