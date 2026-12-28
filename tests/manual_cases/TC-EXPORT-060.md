---
id: TC-EXPORT-060
title: 回転したシンボルがKiCadで配線に接続される
objective: 回転と反転をしたシンボルが、KiCadでも図面と同じ向きで配線に接続されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/export/kicad
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- KiCadがインストールされている

# Test
## Step
［読み込み/書き出し］タブの［KiCad回路図...］をクリックし、保存先に demo-angle.kicad_sch を指定して保存する
## Expect
指定した場所に demo-angle.kicad_sch が作成される

## Step
作成した demo-angle.kicad_sch をKiCadで開き、縦向きの電池 BT1 を確認する
## Expect
MadakeCADの図面と同じく「+」が上側に表示され、上下のピンが配線の端に接続されている。BT1 の文字は横書きで、シンボルの左に表示される

## Step
KiCadで電動機 M1 を確認する
## Expect
2本のピンが、端子台 X1 の端子3と端子4からの配線の端に接続されている
