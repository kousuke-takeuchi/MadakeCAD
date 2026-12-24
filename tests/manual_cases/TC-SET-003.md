---
id: TC-SET-003
title: 言語の変更はキャンセルで元に戻らない
objective: 言語が選択した時点で保存されることを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/settings/general-settings
---
# Setup
- 表示言語が日本語である
- 設定の［一般］を表示している

# Test
## Step
［表示言語:］で［English］を選択する
## Expect
画面の表示が英語になる

## Step
Cancel をクリックし、歯車ボタンをクリックして General をクリックする
## Expect
Display language: が English のままである
