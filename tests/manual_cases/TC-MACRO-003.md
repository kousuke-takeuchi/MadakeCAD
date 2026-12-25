---
id: TC-MACRO-003
title: 登録済みのバリアントは確認してから上書きする
objective: 登録済みのキーを選択して保存すると確認の画面が表示されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/macros/variants
---
# Setup
- demo-conveyor.mdkproj を開いている
- マクロ「自己保持回路」が保存されている
- 「制御回路」シートで回路の一部を選択している

# Test
## Step
［回路図］タブの［マクロとして保存］をクリックし、［名前］に「自己保持」と入力して候補の「自己保持回路」をクリックする
## Expect
［バリアント］に「A ✓」と「B 新規」が表示される

## Step
［バリアント］の「A ✓」をクリックし、［バリアントAとして保存］をクリックする
## Expect
「バリアントAを上書きしますか?」の確認の画面が表示される

## Step
確認の画面の［キャンセル］をクリックする
## Expect
確認の画面が閉じ、保存の画面に戻る
