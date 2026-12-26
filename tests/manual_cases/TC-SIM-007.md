---
id: TC-SIM-007
title: 計算ケースを作成して名前を変更できる
objective: ケースの作成と名前の変更を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/simulation/study-cases
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- ngspice がインストールされている
- 計算ケース「通常運転」が保存されている

# Test
## Step
［回路図］タブをクリックし、［シミュレーション］をクリックする
## Expect
［シミュレーション (DC動作点)］が表示される

## Step
［新しいケース］をクリックする
## Expect
見出しの［ケース 1］が選択された状態になる

## Step
［ケースの名前を変える］をクリックし、「試験」と入力して Enter キーで確定する
## Expect
見出しのケース名のボタンに「試験」が表示される

## Step
［ケースの名前を変える］をクリックし、「通常運転」と入力して Enter キーで確定する
## Expect
［その名前は使えません (空か、ほかのケースと同じ)］が表示される
