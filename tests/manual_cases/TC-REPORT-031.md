---
id: TC-REPORT-031
title: 2つの図で描いたケーブルは一覧で1行になる
objective: ケーブル一覧と部品表の数え方を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/cable-list
---
# Setup
- TC-WIRE-038 の準備と同じ方法で、参照記号が W1 のケーブルの図を2つ作っている

# Test
## Step
［ケーブル一覧］をCSVで書き出す
## Expect
W1の行は1行で、［使用芯］は2つの図の芯の合計になる
