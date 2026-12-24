---
id: TC-PANEL-012
title: 重なった部品が警告になる
objective: 重なりが検証結果に表示されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/panel/clearance-check
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「盤レイアウト」シートで F1 を K1 に重ねて配置している

# Test
## Step
［パネル］タブの［間隔チェック］をクリックする
## Expect
［検証結果］に K1 と F1 が盤面で重なっている警告が表示される
