---
id: TC-EDIT-007
title: ホイールで拡大し、F キーで全体を表示する
objective: 拡大と全体表示を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/zoom-pan
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
図面上でマウスホイールを上に1段回す
## Expect
マウスポインターの位置を中心に拡大し、ステータスバーの［ズーム］の値が大きくなる

## Step
`F` キーを使う
## Expect
用紙全体が表示される

## Step
`+` キーを使う
## Expect
拡大する

## Step
`Home` キーを使う
## Expect
用紙全体が表示される
