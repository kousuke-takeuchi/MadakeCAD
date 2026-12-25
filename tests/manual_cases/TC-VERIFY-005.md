---
id: TC-VERIFY-005
title: コマンドラインから検証できる
objective: madake verify の出力形式を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/verify/run
---
# Setup
- アプリを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドを実行できる

# Test
## Step
ターミナルで madake verify を実行する
## Expect
「検証結果: エラー 0 / 警告」で始まる行と指摘の一覧が表示される。最後の行に「電気検証: 」で始まる行が表示される。「未評価の項目が … 件あります。」と表示される場合、「問題は見つかりませんでした。」は表示されない
