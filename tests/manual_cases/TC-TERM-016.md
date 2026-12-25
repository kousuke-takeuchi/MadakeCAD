---
id: TC-TERM-016
title: 端子台チェックで予備端子が情報として表示される
objective: 端子台チェックの結果が件数と指摘の一覧で表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/terminals/check-terminals
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブをクリックし、［端子台エディタ］をクリックする
## Expect
端子台エディタが開き、X1の端子1から6の行が表示される

## Step
下部の［端子台チェック］をクリックする
## Expect
「未チェック」の表示が、エラー、警告、情報の件数に変わり、エラーが0件で情報が1件以上になる

## Step
ボタンの上の一覧を確認する
## Expect
「ℹ」の印と「未接続の端子があります。」の行が表示され、詳細に「端子台 X1 の端子 5 は未結線です (予備端子)」を含む行がある
