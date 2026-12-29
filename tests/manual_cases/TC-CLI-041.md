---
id: TC-CLI-041
title: --lang enを指定すると、madakeコマンドの表示が英語になる
objective: --lang en で結果、エラー、使い方が英語になり、指定しないと日本語のままであることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている

# Test
## Step
ターミナルで madake --lang en status を実行する
## Expect
Connection、Project、Sheets などの項目名が英語で表示される。プロジェクト名とシート名は、図面の名前のまま表示される

## Step
madake verify --lang en を実行する
## Expect
指摘の内容と Electrical check: の行が英語で表示される

## Step
madake --lang en export bom bom.csv --terminal TB1 を実行する
## Expect
Invalid options: で始まる英語のエラーが表示され、終了コードは1になる

## Step
madake --lang en export --help を実行する
## Expect
使い方と各オプションの説明が英語で表示される

## Step
madake verify --lang en --json を実行する
## Expect
madake verify --json と同じJSONが表示される。指摘の内容は日本語のまま表示される

## Step
madake --lang en export wire-list wires.csv を実行し、作成されたファイルを開く
## Expect
見出しの行が Sheet、From、To で始まり、標準の線色の名前が英語で書き出される

## Step
madake status を実行する
## Expect
項目名が日本語で表示される
