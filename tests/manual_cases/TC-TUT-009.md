---
id: TC-TUT-009
title: PLCの入出力回路を作成できる
objective: PLC入出力のチュートリアルの手順と見本を確認する
priority: medium
platforms: [macos, windows, linux]
howto: tutorials/plc-io
---
# Setup
- MadakeCADを起動し、何も編集していない
- ページの2つのCSVをダウンロードしている

# Test
## Step
ページの手順1から4を操作する
## Expect
「PLC PLC1」と「PLC PLC2」のシートが追加され、各段にアドレスと信号名の見出しが表示される

## Step
ページの手順5と6を操作し、線番を付けて検証する
## Expect
エラーが表示されず、警告は未接続のピン2件と電源から到達できません4件になる

## Step
ページの手順8で割付表を開く
## Expect
使う段の［接続先］に、接続した機器が表示される。［PLC I/Oレポート］で［帳票の生成］の画面が表示され、指定した場所にファイルが作成される

## Step
ページのリンクから見本ファイルをダウンロードし、［開く...］で開く
## Expect
完成した図面が表示される
