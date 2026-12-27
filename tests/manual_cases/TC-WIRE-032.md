---
id: TC-WIRE-032
title: From-To電線リストに長さと端末処理が出力される
objective: 接続に記録した長さと端末処理が、電線リストのCSVに出力されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/reports/wire-list
---
# Setup
- demo-empty.mdkproj を開いている
- ［端子台 4極］を2つ配置し、端子1どうしを接続して、［接続順の編集］で長さ 0.42 と［From の端末処理］の［棒端子］を記録している

# Test
## Step
［レポート］タブの［From-To電線リスト］をクリックし、［CSV］で書き出す
## Expect
CSVの［長さm］が 0.42、右端に［From端末処理］［To端末処理］の列があり、From側に棒端子が出力される
