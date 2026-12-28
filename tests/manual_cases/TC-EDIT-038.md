---
id: TC-EDIT-038
title: 配線の作図中の右クリックメニューで操作する
objective: 作図中のメニューを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/context-menu
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
`W` キーを使い、何もない所を2回クリックしてから右クリックする
## Expect
［確定］［1 点戻す］［キャンセル］が表示される

## Step
`Esc` キーを1回使い、もう一度右クリックする
## Expect
メニューだけが閉じて作図中の配線が残り、もう一度メニューが表示される

## Step
［1 点戻す］をクリックする
## Expect
最後の点が取り消される

## Step
もう一度点を追加して右クリックし、［確定］をクリックする
## Expect
配線が追加される

## Step
点を1つ追加して右クリックし、［キャンセル］をクリックする
## Expect
作図中の配線が取り消される
