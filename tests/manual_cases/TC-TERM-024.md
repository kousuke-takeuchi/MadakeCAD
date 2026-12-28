---
id: TC-TERM-024
title: 2つのシンボルで描いた端子台を1つの端子台として編集できる
objective: 端子の範囲を分けたシンボルが1つの端子台になり、シンボルをまたぐジャンパを指定できることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/terminals/split-strip
---
# Setup
- demo-empty.mdkproj を開いている
- 端子台(4極) TB1 を配置している
- madake コマンドをインストールしている
- 説明書の split-strip.json を作成し、sheet_id を TB1 のシートのIDにしている

# Test
## Step
madake exec split-strip.json を実行する
## Expect
「1 件のコマンドを実行しました」と表示され、2つ目の TB1 が図面に追加される

## Step
［レポート］タブの［端子台エディタ］をクリックし、TB1 を表示する
## Expect
端子1から8が1つのチャートに表示される

## Step
端子4の行、端子5の行の順にクリックし、［ジャンパ生成］をクリックし、［作成］をクリックする
## Expect
端子4、5の［ジャンパ］列に「4-5 バー」が表示される
