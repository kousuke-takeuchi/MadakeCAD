---
id: TC-SET-011
title: 表示言語を変更すると、検証の指摘が同じ言語に切り替わる
objective: 出ている検証結果が、図面を編集せずに表示言語に合わせて切り替わることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/settings/language
---
# Setup
- 表示言語が日本語の状態で、見本ファイル 04-motor-starter.mdkproj を開いている
- 検証を実行し、結果の一覧を表示している

# Test
## Step
設定の画面の［一般］で［表示言語:］を English に変更し、［OK］をクリックする
## Expect
結果の一覧の指摘と計算の前提が英語で表示される。図面の未保存の表示は変わらない

## Step
Display language: を 日本語 に戻し、OK をクリックする
## Expect
結果の一覧の指摘と計算の前提が日本語で表示される
