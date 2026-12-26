---
id: TC-CLI-019
title: renumberは採番済みの番号を変更せず、シートをまたぐネットに番号を振る
objective: appendでは既存の線番が残り、2枚のシートにつながる P24 と N24 にだけ番号が付くことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli-renumber
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている

# Test
## Step
madake renumber を実行する
## Expect
「線番を採番しました」で始まる行が表示される。P24 と N24 の配線に、両方のシートで同じ番号（P24 と N24 は別の番号）が付き、実行前からある線番は変わらない

## Step
もう一度 madake renumber を実行する
## Expect
「線番の変更はありません」で始まる行が表示される
