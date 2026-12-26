---
id: TC-IMPORT-010
title: 尺度のある盤レイアウトシートのDXFは実寸で読み込まれる
objective: 書き出したDXFを読み込むと、尺度のない回路図シートになり、大きさの警告が表示されることを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/import/dxf
---
# Setup
- 盤レイアウトシート (A3 横、尺度 1:5) を表示している
- demo-note.json の内容は [{"type":"add_entity","sheet_id":"<シートID>","entity":{"kind":"text","id":"7d7f6a52-0c1e-4b8e-9a57-2f1f0b3c4d5e","at":{"x":1050,"y":740},"text":"NOTE","height":3,"rotation":0}}] で、<シートID> は madake project で確認した盤レイアウトシートのIDである
- madake exec demo-note.json を実行し、［読み込み/書き出し］タブの［DXF］で demo-panel.dxf に書き出している
- プロジェクトを保存している

# Test
## Step
［読み込み/書き出し］タブの［DXF (ACADE/EPLAN)...］をクリックし、demo-panel.dxf を指定する
## Expect
警告の通知に「図面の外形 2100×1485 mm がA0を超えるため」で始まる文が表示され、A0の回路図シートに注記「NOTE」が表示される

## Step
ステータスバーを確認する
## Expect
［尺度 1:5］のボタンは表示されない
