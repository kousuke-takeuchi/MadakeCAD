---
id: TC-EDIT-019
title: 図形を回転、反転する
objective: 作図した図形の向きを変更できることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/shapes
---
# Setup
- demo-empty.mdkproj を開いている
- 横長の矩形を1つ作図し、選択の状態にしている

# Test
## Step
矩形の辺をクリックし、`R` キーを使う
## Expect
矩形が90度回転し、縦長になる

## Step
［折れ線］でL字形を作図し、`Esc` キーを2回使ってから選択して `X` キーを使う
## Expect
L字形が左右に反転する
