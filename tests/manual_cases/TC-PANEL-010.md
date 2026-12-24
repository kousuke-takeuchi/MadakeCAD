---
id: TC-PANEL-010
title: 凡例表を配置すると番号と部品の対応が表示される
objective: 凡例表に配置済みの部品が並ぶことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/panel/balloon
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「盤レイアウト」シートで K1 と F1 を配置し、バルーン採番を実行している

# Test
## Step
［パネル］タブの［凡例表］をクリックし、用紙の空いた位置をクリックする
## Expect
No、参照記号、型番の見出しと、K1 と F1 の行を持つ表が表示される
