---
id: TC-EDIT-033
title: 複数の部品の型番と向きをまとめて変更する
objective: 複数選択のプロパティを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/properties
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
シンボルを2つと配線を1本選択する
## Expect
［プロパティ］の見出しに［3 個を選択］と表示され、［対象］が［すべて (3)］になる

## Step
［対象］で［部品 (2)］を選択する
## Expect
［型番］が表示され、値が異なる項目には「*各種*」と表示される

## Step
［型番］に「SAMPLE-1」と入力して `Enter` キーを使う
## Expect
2つのシンボルの型番が「SAMPLE-1」になる

## Step
元に戻す操作を1回行う
## Expect
2つのシンボルの型番が変更の前の値に戻る

## Step
［回転］で［180°］を選択する
## Expect
2つのシンボルが180度の向きになり、配線が追従する
