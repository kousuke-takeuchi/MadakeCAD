---
id: TC-MACRO-005
title: 壊れたマクロファイルは理由が表示される
objective: 読み込めないファイルがあっても他のマクロを使えることを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/macros/insert
---
# Setup
- demo-conveyor.mdkproj を開いている
- マクロ「自己保持回路」が保存されている
- MadakeCAD/macros フォルダに、内容が「abc」の broken.json を保存している

# Test
## Step
［回路図］タブの［部品挿入］をクリックし、［マクロ］タブを選択する
## Expect
「自己保持回路」が表示され、「マクロを読み込めません:」で始まる行に broken.json が表示される
