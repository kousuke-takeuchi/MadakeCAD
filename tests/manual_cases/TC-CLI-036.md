---
id: TC-CLI-036
title: 線番の状態を変更し、手動を除いて振り直す
objective: 確定と手動の線番が残り、自動の線番だけが振り直されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/cli-renumber
---
# Setup
- MadakeCADを起動し、demo-empty.mdkproj を開いている
- madake コマンドをインストールしている
- 離れた配線を3本引いている
- madake renumber を実行し、3本に自動の線番 1、2、3 を付けている

# Test
## Step
madake wire-number-state issued 2 を実行し、続けて madake wire-numbers を実行する
## Expect
状態を確定にしたことが表示され、一覧の線番 2 が「確定」、1 と 3 が「自動」になる

## Step
線番 3 の配線の［プロパティ］で［線番］を 30 に変更して［適用］をクリックし、madake renumber --mode except-manual --start 101 を実行する
## Expect
線番 1 は 101 になり、確定の 2 と手動の 30 は変わらない。「変更した既存の線番 1 件: 1 -> 101」と表示される

## Step
madake undo を実行する
## Expect
線番が 1、2、30 に戻る
