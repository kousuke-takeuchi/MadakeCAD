---
id: TC-SHEET-062
title: 配線の途中のコネクタの接点は選択できない理由を表示する
objective: コネクタの接点の理由の表示を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/sheets/draft-sheet
---
# Setup
- 配線の途中に「コネクタ接点(配線の途中)」を配置し、参照記号を J7 にした図面を保存している
- 新しいプロジェクトを開いている

# Test
## Step
［機能シートの下書き...］を開き、［参照...］で保存した図面を指定する
## Expect
左の表に J7 と接点の数が表示される
## Step
左の表の J7 をクリックする
## Expect
「J7 は、配線の途中に描かれたコネクタの接点のため、載せられません。接点の両側の接続は保たれます。」と表示され、列に追加できない
