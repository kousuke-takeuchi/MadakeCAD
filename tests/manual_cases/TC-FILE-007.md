---
id: TC-FILE-007
title: 未保存の状態でウィンドウを閉じると確認が表示される
objective: ウィンドウを閉じる操作で未保存の編集が黙って失われないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/file/save-project
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートでシンボルを1つ削除し、保存していない

# Test
## Step
ウィンドウの閉じるボタンをクリックする
## Expect
［未保存の変更］の画面に「「demo-conveyor.mdkproj」への変更を保存しますか。」と表示される

## Step
［キャンセル］をクリックする
## Expect
ウィンドウは閉じず、編集内容が表示されたままになる
