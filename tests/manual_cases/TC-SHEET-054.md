---
id: TC-SHEET-054
title: 読み込めない元の図は理由を表示する
objective: 元の図の誤りの表示を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/sheets/draft-sheet
---
# Setup
- demo-empty.mdkproj を保存したファイルを開いている
- 中身が壊れた broken.mdkproj がある

# Test
## Step
［機能シートの下書き...］を開き、［プロジェクトファイル］に存在しないファイルの場所を入力して `Tab` キーを押す
## Expect
「ファイルが見つかりません。」と表示され、［下書きを作成］を選択できない
## Step
［プロジェクトファイル］に broken.mdkproj の場所を入力して `Tab` キーを押す
## Expect
「プロジェクトファイルとして読み込めません。」と表示される
## Step
［プロジェクトファイル］に開いている図面のファイルの場所を入力して `Tab` キーを押す
## Expect
「開いている図面は、元の図に指定できません。」と表示される
