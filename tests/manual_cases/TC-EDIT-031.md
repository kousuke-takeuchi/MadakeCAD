---
id: TC-EDIT-031
title: 元に戻せる回数が200回である
objective: 201回編集したあと、元に戻せるのが新しい200回分だけであることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/undo-redo
---
# Setup
- demo-conveyor.mdkproj を開いた直後で、まだ何も編集していない
- 「制御回路」シートを表示している
- PB1 を選択している

# Test
## Step
右矢印キーを201回、1回ずつ使う
## Expect
PB1 が1回につき2.5 mm右へ移動する

## Step
［元に戻す］を200回クリックする
## Expect
PB1 が、開いた直後の位置から2.5 mm右の位置に戻り、［元に戻す］がクリックできなくなる

## Step
［やり直し］を200回クリックする
## Expect
PB1 が、201回移動したあとの位置に戻る
