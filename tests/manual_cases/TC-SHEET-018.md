---
id: TC-SHEET-018
title: 画面でシート名を変更できる
objective: その場の入力欄で名前を変更でき、空と重複は確定できないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/sheets/organize-sheets
---
# Setup
- demo-conveyor.mdkproj を開いている

# Test
## Step
［プロジェクト マネージャー］の「制御回路」の行を右クリックし、［名前の変更］を選択する
## Expect
行に入力欄が表示され、名前が選択されている

## Step
「入出力」と入力して `Enter` キーを押す
## Expect
「同じ名前のシートがあります。」と表示され、確定されない

## Step
入力欄を空にする
## Expect
「シート名を入力してください。」と表示される

## Step
前後に空白を付けて「主回路」と入力し、`Enter` キーを押す
## Expect
行とタブに、空白のない「主回路」と表示される

## Step
「主回路」のタブをクリックする。`F2` キーを押し、別の名前を入力して `Esc` キーを押す
## Expect
名前は「主回路」のまま

## Step
［元に戻す］をクリックする
## Expect
名前が「制御回路」に戻る
