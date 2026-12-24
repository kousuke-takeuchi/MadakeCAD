---
id: TC-PANEL-002
title: 盤の外形とDINレールとダクトを描ける
objective: ドラッグで盤の図形が作図されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/panel/draw-enclosure
---
# Setup
- demo-empty.mdkproj を開いている
- 盤レイアウトシートを追加して表示している

# Test
## Step
［パネル］タブの［盤筐体］をクリックし、用紙の上でドラッグする
## Expect
盤の外形と内側の取付板が描かれる

## Step
［DINレール］をクリックし、外形の中を水平にドラッグする
## Expect
DINレールが描かれる

## Step
［ダクト］をクリックし、外形の中でドラッグする
## Expect
斜線の入ったダクトが描かれる
