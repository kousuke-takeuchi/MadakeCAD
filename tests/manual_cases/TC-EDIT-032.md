---
id: TC-EDIT-032
title: 配線と重なる文字が空いている場所に表示される
objective: 参照記号、型番、配線注記が配線と接続点に重ならないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/text-positions
---
# Setup
- demo-conveyor.mdkproj を開いた直後で、まだ何も編集していない
- 「制御回路」シートを表示している

# Test
## Step
左側にある電源 BT1 を拡大表示する
## Expect
BT1 と 24 V が、シンボルの左に2行で表示される。縦の配線は、どちらの文字にも重ならない

## Step
PB2 の左右にある配線の、配線の下の「0.75sq 赤」を確認する
## Expect
文字が、接続点と下へ伸びる配線に重ならずに表示される

## Step
［読み込み/書き出し］タブから、シートをPDFに書き出して開く
## Expect
BT1、24 V、「0.75sq 赤」が、画面と同じ位置に出力されている
