---
id: TC-CLI-015
title: arrangeで部品を並べ直して元に戻せる
objective: 並べ直しが1回の編集になることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/cli-arrange
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている

# Test
## Step
madake arrange を実行する
## Expect
「単位を動かしました」を含む結果が表示される

## Step
madake undo を実行する
## Expect
部品と配線が実行前の位置に戻る（動かした数が0の場合は確認を省略する）
