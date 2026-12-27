---
id: TC-CLI-037
title: ネットの電位を指定して一覧を表示する
objective: ネットラベルに指定した電位が一覧に表示され、解除と元に戻す操作ができることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: reference/cli-commands
---
# Setup
- MadakeCADを起動し、新しいプロジェクトを開いている
- madake コマンドをインストールしている
- 電線を1本引き、その端にネットラベル「V5」を付けている

# Test
## Step
madake potentials --json を実行し、V5 の labels の sheet_id と entity_id を確認する
## Expect
V5 の種類は unknown である

## Step
madake potential-set <sheet_id> <entity_id> --kind dc --volts 5 を実行し、続けて madake potentials を実行する
## Expect
V5 が「直流」「5 V」「指定」と表示される

## Step
madake potential-set <sheet_id> <entity_id> --clear を実行し、続けて madake undo を実行してから madake potentials を実行する
## Expect
V5 が「直流」「5 V」と表示される
