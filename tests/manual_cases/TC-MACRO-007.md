---
id: TC-MACRO-007
title: マクロを反転して配置する
objective: 配置中の X キーと Y キーを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/macros/insert
---
# Setup
- demo-conveyor.mdkproj を開いている
- マクロ「自己保持回路」が保存されている
- 「制御回路」シートを表示している

# Test
## Step
［部品挿入］の［マクロ］タブで「自己保持回路」を選択し、［配置 (R=回転 / Tab=バリアント)］をクリックする
## Expect
仮表示がカーソルに付き、ステータスバーに「X / Y: 反転」を含む案内が表示される

## Step
`X` キーを使い、何もない所をクリックする
## Expect
左右に反転した回路が配置される

## Step
`X` キーを使ってから `Y` キーを使い、別の位置をクリックする
## Expect
上下に反転した回路が配置される
