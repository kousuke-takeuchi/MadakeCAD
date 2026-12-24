---
id: TC-PLC-001
title: PLCモジュールを部品DBから配置できる
objective: 部品DBのPLCモジュールが回路図シートに配置されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/plc/place-module
---
# Setup
- demo-empty.mdkproj を開いている
- 部品DBにサンプルの MDK-PLC-DI16-MITSUBISHI が登録されている

# Test
## Step
［回路図］タブの［部品挿入］をクリックする
## Expect
［挿入する部品を選択］の画面が表示される

## Step
検索欄に「MDK-PLC-DI16」と入力する
## Expect
［部品DB (グローバルマスタ)］の一覧に MDK-PLC-DI16-MITSUBISHI が表示される

## Step
MDK-PLC-DI16-MITSUBISHI を選択し、シートをクリックする
## Expect
参照記号 PLC1、16点のモジュールのシンボルが配置される
