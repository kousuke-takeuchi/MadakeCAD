---
id: TC-EDIT-036
title: 窓ズームで範囲を拡大する
objective: 窓ズームを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/zoom-pan
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［表示］タブの［窓ズーム］をクリックする
## Expect
［窓ズーム］が選択された状態になり、ステータスバーに操作の案内が表示される

## Step
拡大する範囲をドラッグする
## Expect
破線の枠が表示され、ボタンを離すと枠の範囲が画面いっぱいになる

## Step
［窓ズーム］をクリックして `Esc` キーを使う
## Expect
窓ズームが取り消され、表示は変わらない

## Step
［窓ズーム］をクリックしてドラッグし、ボタンを離す前に `Esc` キーを使ってからボタンを離す
## Expect
窓ズームが取り消され、表示は変わらない
