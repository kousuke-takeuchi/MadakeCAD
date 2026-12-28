---
id: TC-PANEL-017
title: DINレールに載せた部品の記号と型番にレールの線が重ならない
objective: 作図領域と書き出した図面で、部品がレールを隠すことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/panel/place-parts
---
# Setup
- 見本「10-conveyor-panel.mdkproj」を開き、「盤レイアウト」のシートを表示している

# Test
## Step
作図領域で、CB1とK1の外形の中を確認する
## Expect
レールの線は外形の左右で途切れ、参照記号と型番に重ならない

## Step
シートをPDFで書き出し、同じ部品を確認する
## Expect
作図領域と同じく、レールの線は参照記号と型番に重ならない

## Step
シートをDXFで書き出し、DXFを表示できるソフトウェアで同じ部品を確認する
## Expect
レールの線は、部品の外形の中に表示されない
