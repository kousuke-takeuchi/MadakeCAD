---
id: TC-EDIT-039
title: 文字を配置してダブルクリックで変更できる
objective: 文字の配置、取り消し、変更を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/text
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
［文字］をクリックし、図面をクリックして「運転準備回路」と入力し、`Enter` キーを押す
## Expect
文字が配置され、［文字］の状態が続く

## Step
別の位置をクリックし、文字を入力してから `Esc` キーを押す
## Expect
2つ目の文字は配置されない

## Step
もう一度 `Esc` キーを押し、配置した文字をダブルクリックして内容を変更し、`Enter` キーを押す
## Expect
文字の内容が変わる

## Step
［文字］をクリックし、図面をクリックして「試運転」と入力した状態で、`Ctrl+N`（macOSは `Cmd+N`）を押す
## Expect
「試運転」が図面に配置され、未保存の変更の確認が表示される
