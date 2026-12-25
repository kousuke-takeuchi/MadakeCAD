---
id: TC-EDIT-020
title: 貼り付ける回路を反転する
objective: 貼り付け前の反転を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/copy-paste
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- PB1 と接続している配線を選択している

# Test
## Step
`Ctrl+C`（macOSは `Cmd+C`）、`Ctrl+V`（macOSは `Cmd+V`）の順に使う
## Expect
貼り付ける回路の仮表示がカーソルに付く

## Step
`X` キーを使い、何もない所をクリックする
## Expect
左右に反転した回路が配置される

## Step
`X` キーをもう一度使い、別の位置をクリックする
## Expect
反転していない回路が配置される
