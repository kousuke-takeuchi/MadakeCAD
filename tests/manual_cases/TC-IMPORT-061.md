---
id: TC-IMPORT-061
title: KiCadで回転したシンボルが同じ向きで読み込まれる
objective: KiCadのライブラリのシンボルが、回転と反転を含めてKiCadでの表示と同じ向きで読み込まれることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/import/kicad
---
# Setup
- KiCadの回路図エディターで、ダイオード（Device:D）を4個配置している
- 4個のダイオードを0度、90度、180度、270度に回転し、90度のダイオードは上下にも反転している
- 抵抗器（Device:R）を1個、回転せずに配置している
- 回路図を angle.kicad_sch として保存している

# Test
## Step
MadakeCADで［読み込み/書き出し］タブの［読み込み］にある［KiCad回路図...］をクリックし、angle.kicad_sch を指定する
## Expect
4個のダイオードの向きが、KiCadでの表示と一致する。抵抗器は、KiCadと同じ縦向きで表示される
