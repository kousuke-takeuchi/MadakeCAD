---
id: TC-PARTS-007
title: 該当する部品がないときの表示を確認できる
objective: 検索結果がないときの出力を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/parts/search
---
# Setup
- アプリを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドを実行できる

# Test
## Step
ターミナルで madake parts ZZZZ を実行する
## Expect
「該当する部品がありません。」が表示される
