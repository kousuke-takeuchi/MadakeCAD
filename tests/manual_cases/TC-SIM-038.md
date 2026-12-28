---
id: TC-SIM-038
title: 長さのない電線がある負荷は未評価になる
objective: 判定できない負荷の理由を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/simulation/voltage-drop
---
# Setup
- demo-empty.mdkproj を開いている
- 直流電源（DC24V）とランプ L1（値「24V 24W」）を2本の電線で回路にしている
- 2本の電線の［長さ m］を 30、線径を 0.75 sq にしている
- ngspice がインストールされている

# Test
## Step
1本の電線の［長さ m］を空にし、もう1本を 1 にする。［シミュレーション］を実行し、［電圧降下］をクリックする
## Expect
L1 の行に「未評価: 電線の長さがありません。」が表示され、負荷の電圧、電圧降下、割合は「なし」になる。見出しに「未評価 1」が表示される
