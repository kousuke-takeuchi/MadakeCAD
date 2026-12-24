---
id: TC-PANEL-009
title: 読み順にアイテム番号が振られる
objective: 左の部品から順に番号が付くことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/panel/balloon
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「盤レイアウト」シートで、同じレール上の左に K1、右に F1 を配置し、ほかの部品は配置していない

# Test
## Step
［パネル］タブの［バルーン採番］をクリックする
## Expect
K1 に 1、F1 に 2 のバルーンが表示される
