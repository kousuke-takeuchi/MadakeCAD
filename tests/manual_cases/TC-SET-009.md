---
id: TC-SET-009
title: 初回の起動ではOSの言語で表示される
objective: 表示言語を選択していない状態で、OSの言語が使われることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/settings/language
---
# Setup
- OSの表示言語が日本語である
- MadakeCADを終了し、ホームフォルダの `.madakecad/settings.json` を別の場所に移動している

# Test
## Step
MadakeCADを起動する
## Expect
リボンに［ホーム］タブが表示され、画面が日本語で表示される

## Step
画面右上の歯車ボタンをクリックし、［一般］をクリックする
## Expect
［表示言語:］に［日本語］が表示される
