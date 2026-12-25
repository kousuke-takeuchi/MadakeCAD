---
id: TC-EDIT-010
title: 拡大率と表示位置がシートごとに保持される
objective: シートを切り替えた場合の表示を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/zoom-pan
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
「制御回路」シートを拡大して表示位置を移動し、「入出力」シートを初めて表示する
## Expect
「入出力」シートは用紙全体が表示される

## Step
「制御回路」シートに切り替える
## Expect
切り替える前の拡大率と表示位置で表示される
