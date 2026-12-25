---
id: TC-SYM-005
title: 盤レイアウトのシートでは部品を挿入できない
objective: 使えないシートでの動作を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/symbols/place
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「盤レイアウト」シートを表示している

# Test
## Step
［回路図］タブの［部品挿入］をクリックする
## Expect
部品を選択する画面は開かず、ステータスバーに「盤レイアウトシートでは回路図のツール (配線・部品挿入など) は使えません。」が表示される
