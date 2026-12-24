---
id: TC-IMPORT-003
title: DXF図面を読み込める
objective: WIRESレイヤの線分が配線として読み込まれることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/import/dxf
---
# Setup
- demo-empty.mdkproj を開いている
- madakecad-demo フォルダに demo-import.dxf がある

# Test
## Step
［読み込み/書き出し］タブの［DXF (ACADE/EPLAN)...］をクリックし、demo-import.dxf を指定する
## Expect
配線と文字が表示され、タイトルが「MadakeCAD - [demo-import.mdkproj*]」になる

## Step
リボンを確認する
## Expect
［配線レイヤ］は表示されない
