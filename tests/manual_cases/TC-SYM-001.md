---
id: TC-SYM-001
title: 回転、反転してから配置する
objective: 配置中の R、X、Y キーを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/symbols/place
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
［回路図］タブの［部品挿入］をクリックし、［ランプ］を選択する
## Expect
ステータスバーに「シンボル「ランプ」を配置します。位置をクリックしてください (R: 回転、X / Y: 反転、Esc: 解除)」が表示される

## Step
`R` キー、`X` キーの順に使う
## Expect
仮表示が回転し、左右に反転する

## Step
図面をクリックする
## Expect
仮表示と同じ向きでランプが配置される

## Step
`Esc` キーを使う
## Expect
配置が終了し、ステータスバーが基本の案内に戻る
