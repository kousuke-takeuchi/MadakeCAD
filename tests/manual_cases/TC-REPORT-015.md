---
id: TC-REPORT-015
title: 数式とみなされる値の先頭に「'」が付く
objective: CSVの数式の無効化を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/index
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブの［端子台エディタ］をクリックし、［付属品］の［行を追加］で［型番］に「-DEMO-EP」を入力して、［適用］をクリックする
## Expect
付属品が1件追加される

## Step
［レポート］タブの［部品表 (BOM)］をクリックし、［出力形式:］で［CSV］を選択して bom-quote.csv を生成し、開く
## Expect
端子台付属品の行の型番が「'-DEMO-EP」と出力されている
