---
id: TC-TERM-023
title: 電線の欄の色名が表示言語に合う
objective: 端子台エディタの電線の欄が表示言語の色名になり、帳票の色名も表示言語に合うことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/terminals/open-editor
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- X1 の端子につながる配線の1本を選択し、プロパティの［色］を「赤 (red)」に設定している
- ［表示言語］が日本語である

# Test
## Step
［レポート］タブをクリックし、［端子台エディタ］をクリックする
## Expect
その配線の端子の［電線］に「赤」で始まる表記が表示される

## Step
エディタを閉じ、［表示言語］を English に変更してから、端子台エディタを開く
## Expect
同じ端子の電線の欄に「red」で始まる表記が表示される

## Step
端子台チャートをCSVで出力する
## Expect
CSVの見出しが英語になり、電線の列には「Red」と表示される
