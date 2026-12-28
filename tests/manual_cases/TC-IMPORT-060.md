---
id: TC-IMPORT-060
title: 書き出したKiCad回路図を読み込むと向きが元に戻る
objective: MadakeCADから書き出したKiCad回路図を読み込んだときに、シンボルの回転と反転が保たれることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/import/kicad
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［読み込み/書き出し］タブの［書き出し］にある［KiCad回路図...］をクリックし、保存先に demo-angle.kicad_sch を指定して保存する
## Expect
指定した場所に demo-angle.kicad_sch が作成される

## Step
［読み込み］の［KiCad回路図...］をクリックし、demo-angle.kicad_sch を指定する
## Expect
BT1 と M1 が、書き出す前と同じ向きで表示され、ピンが配線に接続されている
