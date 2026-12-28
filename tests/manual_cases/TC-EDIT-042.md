---
id: TC-EDIT-042
title: ドラッグ中に文字の位置が変わらない
objective: シンボルの移動中に、図面の文字の位置が次々に変わらないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/text-positions
---
# Setup
- demo-conveyor.mdkproj を開いた直後で、まだ何も編集していない
- 「制御回路」シートを表示している

# Test
## Step
BT1 を、マウスのボタンを押したまま右へ20 mmほどドラッグする（ボタンは離さない）
## Expect
図面の文字の位置は変わらない。半透明の BT1 の左に、参照記号と型番が一緒に表示される

## Step
マウスのボタンを離す
## Expect
BT1 が移動し、文字の位置が1回だけ更新される。参照記号と型番は、配線に重ならない場所に表示される

## Step
`Ctrl+Z`（macOSは `Cmd+Z`）を押す
## Expect
BT1 と文字が、移動する前の位置に戻る
