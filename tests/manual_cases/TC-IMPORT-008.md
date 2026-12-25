---
id: TC-IMPORT-008
title: Shift_JISのDXF図面を読み込める
objective: Shift_JISで保存したDXFの日本語が、文字化けせずに読み込まれることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/import/dxf
---
# Setup
- demo-empty.mdkproj を開いている
- demo-import.dxf の文字を「制御盤」に変更し、文字コードShift_JISで demo-import-sjis.dxf として保存している

# Test
## Step
［読み込み/書き出し］タブの［DXF (ACADE/EPLAN)...］をクリックし、demo-import-sjis.dxf を指定する
## Expect
配線が表示され、注記「制御盤」が文字化けせずに表示される
