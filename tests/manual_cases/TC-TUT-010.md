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
エラーが表示されず、警告はページに記載の5件になる。「制御電源」のシートの1L1と1L3が、「主回路」のシートのCB1の2次側と同じ線番になる

## Step
ページの手順7を操作する
## Expect
盤の部品にバルーン番号が付き、凡例表が表示される。DINレールの線は、部品の外形の中に表示されない

## Step
ページの手順8でPDF一括を出力する
## Expect
表紙、6枚のシート、帳票が1つのPDFに出力される

## Step
ページの手順9を操作する
## Expect
表示灯の点灯がページの記載のとおりに変わる。K1が動作している間は、M1に3.80 Aの電流が流れる

## Step
ページのリンクから見本ファイルをダウンロードし、［開く...］で開く
## Expect
完成した図面が表示される
