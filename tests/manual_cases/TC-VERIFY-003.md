---
id: TC-VERIFY-003
title: 検証結果の行から対象へ移動できる
objective: 行のクリックでシートが切り替わり対象が選択されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/verify/read-results
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- 「制御回路」シートの L1 を削除している

# Test
## Step
［回路図］タブをクリックし、［検証］をクリックする
## Expect
画面下部に［検証結果］が表示される

## Step
「入出力」シートに切り替える
## Expect
「入出力」シートが表示される

## Step
erc.dangling_wire の行を1つクリックする
## Expect
「制御回路」シートに切り替わり、対象の電線が選択されて、図面の中央に表示される
