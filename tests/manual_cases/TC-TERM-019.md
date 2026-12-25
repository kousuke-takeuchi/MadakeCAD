---
id: TC-TERM-019
title: 線番が異なる配線をジャンパで接続すると検証で警告になる
objective: ジャンパで接続したネットの線番の食い違いが検証に表示されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/terminals/jumpers
---
# Setup
- demo-empty.mdkproj を開いている
- 端子台(3極) TB1 と抵抗器 R1、R2 を配置している
- R1 を TB1 の端子1に、R2 を TB1 の端子2に、それぞれ配線でつないでいる
- 2本の配線の線番を、［プロパティ］で 1 と 2 にしている

# Test
## Step
［回路図］タブの［検証］をクリックする
## Expect
「1つのネットに異なる線番があります」の行は表示されない

## Step
［レポート］タブの［端子台エディタ］で端子1と端子2にジャンパを掛けて閉じ、［回路図］タブの［検証］をクリックする
## Expect
「1つのネットに異なる線番があります: 1, 2」の警告が表示される
