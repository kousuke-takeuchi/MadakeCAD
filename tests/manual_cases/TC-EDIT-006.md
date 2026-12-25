---
id: TC-EDIT-006
title: 画面を開いている間は図面の要素が削除されない
objective: ダイアログを開いた状態のキー操作を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/select-move-delete
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- L1 を選択している

# Test
## Step
［回路図］タブの［部品挿入］をクリックし、入力欄の外をクリックしてから `Delete` キーを使う
## Expect
L1 は削除されない

## Step
`Esc` キーを使う
## Expect
部品を選択する画面が閉じる

## Step
`Delete` キーを使う
## Expect
L1 が削除される
