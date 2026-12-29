---
id: TC-SET-012
title: 表示言語が英語のとき、帳票と図枠の見出しが英語で出力される
objective: 帳票の見出し、同梱の図枠の見出し、線色の名前が表示言語に合うことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/settings/language
---
# Setup
- 見本ファイル 04-motor-starter.mdkproj を開いている
- ［表示言語:］で English を選択している

# Test
## Step
図面の表題欄と配線の注記を確認する
## Expect
表題欄の見出しが Drawing no.、Title、Scale、Designed で表示される。利用者が入力した名称は変わらない

## Step
Reports タブから From-To wire list をCSVで出力する
## Expect
CSVの見出し行と標準の線色の名前が英語で出力される

## Step
同じ帳票をPDFで出力する
## Expect
帳票名、表の見出し、表題欄の Project と Report が英語で出力される。列見出しは省略されない
