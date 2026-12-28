---
id: TC-TUT-007
title: タイマとフリッカの回路を作成できる
objective: タイマのチュートリアルの手順と見本を確認する
priority: medium
platforms: [macos, windows, linux]
howto: tutorials/timer-flicker
---
# Setup
- MadakeCADを起動し、何も編集していない
- ngspiceがインストールされている

# Test
## Step
ページの手順1から4を操作する
## Expect
同じ参照記号のタイマのコイルと接点が同じ機器になり、接点表が表示される。説明の文字が2か所に表示される

## Step
線番を付けて検証する
## Expect
エラーと警告が表示されない

## Step
ページの手順6でSW1とK1の接点を操作する
## Expect
経過前はL1とL3、経過後はL1とL2に電流が流れる

## Step
ページのリンクから見本ファイルをダウンロードし、［開く...］で開く
## Expect
説明の文字がある完成した図面が表示される
