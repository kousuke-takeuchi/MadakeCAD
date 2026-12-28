---
id: TC-EDIT-037
title: 部品と空白の右クリックメニューで操作する
objective: 右クリックメニューを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/context-menu
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
選択していないシンボルを右クリックする
## Expect
シンボルが選択され、［回転］から［プロパティ］までの操作がショートカットキーとともに表示される

## Step
［回転］をクリックする
## Expect
シンボルが90度回転する

## Step
何もない所をクリックして選択を解除し、何もない所を右クリックする
## Expect
［貼り付け］［すべて選択］［全体表示］［シートのプロパティ］が表示される

## Step
`Esc` キーを使う
## Expect
メニューが閉じる

## Step
シンボルを右クリックし、下の矢印キーで［左右反転］を選択して `Enter` キーを使う
## Expect
シンボルが左右に反転する

## Step
シンボルと配線を1つずつ選択し、選択した配線を右クリックする
## Expect
線番と接続の操作が先頭に表示され、［線番の変更］は薄い色で表示される

## Step
画面の右下の端の近くで右クリックする
## Expect
メニューの全体が画面の内側に表示される
