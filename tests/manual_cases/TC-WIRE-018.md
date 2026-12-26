---
id: TC-WIRE-018
title: 線番のあるネットを分割すると検証でエラーになる
objective: 分割したネットの線番が残り、検証に表示されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/wire-numbers
---
# Setup
- demo-empty.mdkproj を開いている
- 端と端がつながる3本の配線を引き、線番を 10 にしている

# Test
## Step
中央の配線を削除する
## Expect
残った2本の配線の両方に、線番 10 が表示される

## Step
［回路図］タブの［検証］をクリックする
## Expect
「線番 10 を持つ配線が、別々の2つのネットに分かれています」のエラーが表示される

## Step
`Ctrl+Z`（macOSは `Cmd+Z`）を使い、［検証］をクリックする
## Expect
線番 10 のエラーは表示されない
