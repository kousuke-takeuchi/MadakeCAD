---
id: TC-CLI-013
title: simで直流の計算結果が表示される
objective: 電圧と電流の計算結果が表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli-sim
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- ngspice をインストールしている

# Test
## Step
madake sim を実行する
## Expect
「DC動作点」に続けてネット電圧と部品電流が表示される

## Step
madake sim --case 存在しないケース を実行する
## Expect
「計算ケース「存在しないケース」がありません」と登録済みのケース名が表示される
