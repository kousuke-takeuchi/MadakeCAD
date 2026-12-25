---
id: TC-SET-004
title: 設定の画面の分類は［一般］と［エージェント］である
objective: 設定項目のある分類だけが表示されることを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/settings/general-settings
---
# Setup
- 表示言語が日本語である
- 設定の画面を開いている

# Test
## Step
左側の分類の一覧を確認する
## Expect
［一般］と［エージェント］の2つだけが表示される

## Step
左側の［一般］をクリックする
## Expect
［表示言語:］と［アップデート］が表示される
