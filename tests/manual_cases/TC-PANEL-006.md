---
id: TC-PANEL-006
title: 部品を左揃えにできる
objective: 最初に選択した部品を基準に揃うことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/panel/align
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「盤レイアウト」シートで K1 と F1 をレールに乗らない別々の位置に配置している

# Test
## Step
K1 をクリックし、Shift キーを使って F1 をクリックして［整列］をクリックする
## Expect
見出しに選択2個と基準 K1 が表示される

## Step
［左揃え］をクリックする
## Expect
F1 の左端が K1 の左端に揃い、K1 は移動しない
