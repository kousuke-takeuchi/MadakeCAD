---
id: TC-PARTS-011
title: 電線品番表がほかの操作で変更されたときに警告する
objective: 開いている間の変更を確認なしで上書きせず、別のプロジェクトを開くと画面が閉じることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/parts/wire-parts
---
# Setup
- アプリを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドを実行できる
- madakecad-demo フォルダに demo-wire-parts.json があり、内容は [{"type":"set_wire_parts","wire_parts":[{"part_no":"SAMPLE0001","color":"red","sq":0.75}]}] である
- 電線品番表に SAMPLE0001 の行が無い

# Test
## Step
［回路図］タブの［電線品番表...］をクリックし、［行を追加］で線色「黒」、線径「1.25」、電線品番「SAMPLE0002」の行を追加する
## Expect
追加した行が表示される

## Step
画面を開いたまま、madakecad-demo フォルダで madake exec demo-wire-parts.json を実行し、アプリに戻って［保存］をクリックする
## Expect
画面は閉じず、「電線品番表がほかの操作で変更されました。もう一度「保存」を押すと、表示中の内容で置き換えます。」と表示される

## Step
もう一度［保存］をクリックし、［電線品番表...］をクリックする
## Expect
SAMPLE0002 の行が表示され、SAMPLE0001 の行は表示されない

## Step
画面を開いたまま、madake open で別のプロジェクトを開く
## Expect
［電線品番表］の画面が閉じ、開いたプロジェクトの図面が表示される
