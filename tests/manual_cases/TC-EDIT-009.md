---
id: TC-EDIT-009
title: 拡大率の上限と下限がある
objective: 拡大、縮小を続けた場合の動作を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/editing/zoom-pan
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
`+` キーを、倍率が変わらなくなるまで使う
## Expect
［ズーム］の表示が5000%で止まり、図面の操作を続けられる

## Step
`-` キーを、倍率が変わらなくなるまで使う
## Expect
［ズーム］の表示が1%で止まる

## Step
`F` キーを使う
## Expect
用紙全体が表示される
