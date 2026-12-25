---
id: TC-PLC-010
title: シートを削除すると「続き」のシート番号が更新される
objective: 分割して生成したI/O図面の「続き」の番号が、現在のシート番号になることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/plc/generate-drawing
---
# Setup
- demo-empty.mdkproj を開いている
- 1枚目のシートに MDK-PLC-DI16-MITSUBISHI（参照記号 PLC1）を配置している
- 空のシートを1枚追加している

# Test
## Step
［レポート］タブの［I/O図面を生成］をクリックし、［ラング間隔(mm)］に「20」と入力して、［同居し、必要ならモジュールを分割］を選択し、［生成］をクリックする
## Expect
「PLC PLC1 (1/2)」と「PLC PLC1 (2/2)」の2枚が3枚目と4枚目に追加され、「続き → /4」と「← /3 から」が表示される

## Step
割付表を閉じ、空の2枚目のシートを削除する
## Expect
「PLC PLC1 (1/2)」の文字が「続き → /3」、「PLC PLC1 (2/2)」の文字が「← /2 から」になる

## Step
`Ctrl+Z`（macOSは `Cmd+Z`）を1回押す
## Expect
削除したシートが2枚目に戻り、文字が「続き → /4」と「← /3 から」に戻る。エラーは表示されない
