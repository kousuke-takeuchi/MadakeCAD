---
id: TC-EXPORT-007
title: つながっていない配線の同じ線番がそれぞれ書き出される
objective: つながっていない2本の配線に同じ線番がある場合に、それぞれの配線に線番が出力されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/export/svg
---
# Setup
- demo-conveyor.mdkproj を開き、「制御回路」シートを表示している
- 図面の空いている場所に、つながっていない配線を2本引き、どちらも線番を「900」に変更している

# Test
## Step
［読み込み/書き出し］タブの［SVG...］をクリックし、保存先に demo.svg を指定して保存する
## Expect
指定した場所に demo.svg が作成される

## Step
作成した demo.svg を開く
## Expect
2本の配線の両方の近くに、線番「900」が表示される

## Step
［DXF］をクリックし、保存先に demo.dxf を指定して保存する
## Expect
指定した場所に demo.dxf が作成される

## Step
作成した demo.dxf を開く
## Expect
2本の配線の両方の近くに、線番「900」が表示される
