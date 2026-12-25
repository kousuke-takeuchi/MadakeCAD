---
id: TC-SYM-003
title: 参照記号はシートをまたいで重複しない
objective: 全シートを通した採番を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/symbols/place
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「入出力」シートを表示している

# Test
## Step
［部品挿入］で［ランプ］を選択し、図面をクリックする
## Expect
参照記号が L3 のランプが配置される
