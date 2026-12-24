---
id: TC-TERM-015
title: 付属品が部品表に出力される
objective: 追加した付属品が部品表の数量行になることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/terminals/accessories
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブをクリックし、［端子台エディタ］をクリックする
## Expect
端子台エディターが開き、X1の端子1から6の行が表示される

## Step
［付属品］をクリックし、［行を追加］をクリックして、［種別］に［エンドプレート］、［型番］に「DEMO-EP」を指定し、［適用］をクリックする
## Expect
ステータスバーに付属品を1件に更新したことが表示される

## Step
［レポート］タブの［部品表 (BOM)］でCSVを書き出して開く
## Expect
型番 DEMO-EP、シンボル 端子台付属品、数量 1 の行が出力されている
