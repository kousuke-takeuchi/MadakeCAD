---
id: TC-TERM-018
title: ジャンパで接続した端子の配線に同じ線番が付く
objective: ジャンパが線番の自動採番に反映されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/terminals/jumpers
---
# Setup
- demo-empty.mdkproj を開いている
- 端子台(3極) TB1 と抵抗器 R1、R2 を配置している
- R1 を TB1 の端子1に、R2 を TB1 の端子2に、それぞれ配線でつないでいる
- 線番は付けていない

# Test
## Step
［レポート］タブの［端子台エディタ］をクリックし、端子1の行、端子2の行の順にクリックして、［ジャンパ生成］をクリックし、［作成］をクリックする
## Expect
端子1、2の［ジャンパ］列に「1-2 バー」が表示される

## Step
端子台エディタを閉じ、［回路図］タブの［線番］をクリックして、［すべて］を選択し、［採番］をクリックする
## Expect
2本の配線に同じ線番が表示される
