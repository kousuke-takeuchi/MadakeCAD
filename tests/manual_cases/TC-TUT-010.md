---
id: TC-TUT-010
title: コンベヤ制御盤の図面一式を作成できる
objective: 総合例のチュートリアルの手順と見本を確認する
priority: medium
platforms: [macos, windows, linux]
howto: tutorials/conveyor-panel
---
# Setup
- MadakeCADを起動し、何も編集していない
- ngspiceがインストールされている
- ページの2つのCSVをダウンロードしている

# Test
## Step
ページの手順1から6を操作する
## Expect
エラーが表示されず、警告はページに記載の5件になる

## Step
ページの手順7を操作する
## Expect
盤の部品にバルーン番号が付き、凡例表が表示される

## Step
ページの手順8でPDF一括を出力する
## Expect
表紙、6枚のシート、帳票が1つのPDFに出力される

## Step
ページの手順9を操作する
## Expect
表示灯の点灯がページの記載のとおりに変わる

## Step
ページのリンクから見本ファイルをダウンロードし、［開く...］で開く
## Expect
完成した図面が表示される
