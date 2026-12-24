---
id: TC-IMPORT-006
title: CLIでKiCad回路図を読み込むと件数が表示される
objective: madake open でKiCad回路図が読み込まれ、結果が端末に表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/import/kicad
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- 端末で madakecad-demo フォルダの絶対パスを確認している

# Test
## Step
端末で「madake open （madakecad-demo の絶対パス）/demo-import.kicad_sch」を実行する
## Expect
「KiCad回路図を読み込みました:」で始まる行と、「シンボル 2 /」で始まる行が表示される
