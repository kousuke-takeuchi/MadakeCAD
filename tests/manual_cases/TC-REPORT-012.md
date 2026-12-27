---
id: TC-REPORT-012
title: 図面一式を1つのPDFに書き出せる
objective: 表紙、全シート、帳票が順に1つのPDFにまとまることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/reports/pdf-book
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブをクリックし、［PDF一括］をクリックする
## Expect
［含める帳票:］の帳票のうち［負荷・電圧降下一覧］［保護機器一覧］［ハーネス表］［マークチューブデータ］［電線切断リスト］を除くすべてと、［表紙を付ける］が選択されている

## Step
［参照...］で保存先に book.pdf を指定し、［出力］をクリックする
## Expect
指定した場所に book.pdf が作成される

## Step
作成した book.pdf を開く
## Expect
1ページ目が表紙、続けて「制御回路」「入出力」「盤レイアウト」のシート、その後ろに帳票が並んでいる

## Step
表紙のシート一覧を確認する
## Expect
「制御回路」「入出力」「盤レイアウト」の3枚が並び、整え案の比較で複製したシートがある場合も一覧とページに含まれない
