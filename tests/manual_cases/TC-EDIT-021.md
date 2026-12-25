---
id: TC-EDIT-021
title: 貼り付ける回路を回転する
objective: 貼り付け前の回転を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/copy-paste
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- PB1 をコピーしている

# Test
## Step
`Ctrl+V`（macOSは `Cmd+V`）を使い、`R` キーを使ってからクリックする
## Expect
90度回転した押しボタンが、参照記号 PB5 で配置される

## Step
`Esc` キーを使う
## Expect
貼り付けが終了し、選択の状態になる
