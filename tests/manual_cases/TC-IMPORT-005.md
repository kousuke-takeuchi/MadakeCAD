---
id: TC-IMPORT-005
title: DXFでないファイルは読み込まれない
objective: 内容がDXFでないファイルが拒否されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/import/dxf
---
# Setup
- demo-conveyor.mdkproj を開いている
- テキストエディターで、内容が「test」のファイル broken.dxf を作成している

# Test
## Step
［読み込み/書き出し］タブの［DXF (ACADE/EPLAN)...］をクリックし、broken.dxf を指定する
## Expect
ステータスバーに「OPEN」で始まるメッセージが表示され、demo-conveyor.mdkproj が表示されたままになる
