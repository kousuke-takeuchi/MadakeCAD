---
id: TC-FILE-019
title: 未保存の状態でCmd+Qを押すと確認が表示される
objective: macOSのメニューとショートカットによる終了で未保存の編集が黙って失われないことを確認する
priority: high
platforms: [macos]
howto: how-to/file/save-project
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートでシンボルを1つ削除し、保存していない

# Test
## Step
`Cmd+Q` を押す
## Expect
「未保存の変更」の確認が表示され、「demo-conveyor.mdkproj」への変更を保存するかどうかを尋ねられる

## Step
［キャンセル］をクリックする
## Expect
アプリは終了せず、編集内容が表示されたままになる

## Step
メニューバーの［MadakeCAD］→［Quit MadakeCAD］を選択する
## Expect
同じ確認が表示される

## Step
［保存しない］をクリックする
## Expect
アプリが終了する。もう一度起動して demo-conveyor.mdkproj を開くと、削除したシンボルが残っている
