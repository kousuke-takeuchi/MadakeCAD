---
id: TC-CLI-024
title: fixedに指定した線番は振り直しで変わらない
objective: renumberの--fixedに指定した線番が残ることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli-renumber
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- 画面で、数字の線番が付いた配線を1本選び、その番号を控えている

# Test
## Step
madake renumber --mode renumber --start 101 --fixed 控えた番号 を実行する
## Expect
「madake renumber」の結果が表示され、控えた番号の配線の線番は変わらない

## Step
madake undo を実行する
## Expect
線番が実行前の番号に戻る
