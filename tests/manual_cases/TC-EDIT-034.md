---
id: TC-EDIT-034
title: 複数の配線の線色と線径をまとめて変更する
objective: 配線の複数選択を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/properties
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
線色か線径が異なる配線を2本選択する
## Expect
見出しに［配線 2 本］と表示され、異なる項目には「*各種*」と表示される

## Step
［線色］で別の色を選択する
## Expect
2本の配線の線色が選択した色になる

## Step
元に戻す操作を1回行う
## Expect
2本の配線が変更の前の色に戻る

## Step
［線径］で別の値を選択する
## Expect
2本の配線の線径が選択した値になる
