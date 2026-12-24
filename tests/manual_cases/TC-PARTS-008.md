---
id: TC-PARTS-008
title: 電線品番表を登録できる
objective: madake exec で電線品番表が登録されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/parts/register
---
# Setup
- アプリを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドを実行できる
- madakecad-demo フォルダに demo-wire-parts.json があり、内容は [{"type":"set_wire_parts","wire_parts":[{"part_no":"SAMPLE0001","color":"red","sq":0.75}]}] である

# Test
## Step
madakecad-demo フォルダで madake exec demo-wire-parts.json を実行する
## Expect
「1 件のコマンドを実行しました」で始まる行が表示される

## Step
madake project を実行する
## Expect
「電線品番: 1 件」と SAMPLE0001 が表示される
