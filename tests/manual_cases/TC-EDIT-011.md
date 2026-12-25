---
id: TC-EDIT-011
title: トラックパッドのスクロールで表示位置が移動する
objective: トラックパッドとホイールの違いを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/zoom-pan
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- トラックパッドを使える端末である

# Test
## Step
図面上で2本指でスクロールする
## Expect
表示位置が移動し、［ズーム］の値は変わらない

## Step
`Space` キーを使いながら図面をドラッグする
## Expect
表示位置が移動する
