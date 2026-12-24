---
id: TC-PANEL-001
title: 盤レイアウトシートを追加できる
objective: シートを追加すると盤の操作に切り替わることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/panel/add-sheet
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
シートのタブの右にある［シートを追加］をクリックする
## Expect
［回路図］と［盤レイアウト］が表示される

## Step
［盤レイアウト］をクリックする
## Expect
「Panel1」シートが追加され、［パネル］タブと［未配置部品］が表示される
