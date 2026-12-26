---
id: TC-EXPORT-008
title: 尺度のある盤レイアウトシートの注記をKiCadに書き出せる
objective: 注記が用紙上の位置に書き出されることを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/export/kicad
---
# Setup
- 盤レイアウトシート (A3 横、尺度 1:5) を表示している
- demo-note.json の内容は [{"type":"add_entity","sheet_id":"<シートID>","entity":{"kind":"text","id":"7d7f6a52-0c1e-4b8e-9a57-2f1f0b3c4d5e","at":{"x":1050,"y":740},"text":"NOTE","height":3,"rotation":0}}] で、<シートID> は madake project で確認した盤レイアウトシートのIDである
- madake exec demo-note.json を実行し、用紙の中央付近に「NOTE」が表示されている

# Test
## Step
［読み込み/書き出し］タブの［KiCad回路図...］をクリックし、保存先に demo-panel.kicad_sch を指定して保存する
## Expect
指定した場所に demo-panel.kicad_sch が作成される

## Step
作成した demo-panel.kicad_sch をKiCadで開く
## Expect
A3のページの中央付近に「NOTE」が表示される
