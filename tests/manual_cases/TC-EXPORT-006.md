---
id: TC-EXPORT-006
title: ジャンパでつながった配線の線番が両方とも書き出される
objective: 端子台のジャンパでつながった配線に異なる線番がある場合に、両方の線番が出力されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/export/svg
---
# Setup
- demo-conveyor.mdkproj を開き、「制御回路」シートを表示している
- 端子台 X1 の端子1と端子2（ジャンパあり）のそれぞれに配線を接続し、線番を「5」と「6」に変更している

# Test
## Step
［読み込み/書き出し］タブの［SVG...］をクリックし、保存先に demo.svg を指定して保存する
## Expect
指定した場所に demo.svg が作成される

## Step
作成した demo.svg を開く
## Expect
線番「5」と「6」が、それぞれの配線の近くに表示される
