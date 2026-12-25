---
id: TC-SIM-016
title: コマンドラインで機器を操作して計算できる
objective: madake sim の --operate で操作した機器が表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/simulation/command-line
---
# Setup
- demo-empty.mdkproj を開いている
- ［回路図］タブの［部品挿入］から部品を配置する。部品を回転する場合は、配置する前に R キーを押す
- ［直流電源］、［押しボタン(a接点)］（PB1）、［リレーコイル］（K1）、［リレー接点(a接点)］、［ランプ］（L1）を1つずつ配置している
- リレー接点の［参照記号］を「K1」にし、ランプの［型番/値］を「24V 5W」にしている（どちらも［適用］をクリックする）
- 配線で2つの回路を接続している。回路1は、直流電源、PB1、K1 のコイル、直流電源の順の輪。回路2は、直流電源、K1 の接点、L1、直流電源の順の輪。配線は、ほかの部品のピンを通らないように引く
- ngspice がインストールされている
- アプリを起動したまま、madake コマンドを実行できる

# Test
## Step
ターミナルで madake sim --operate PB1 を実行する
## Expect
「操作した機器: K1, PB1 (コイルによる動作: K1)」が表示され、「部品電流:」の L1 が 0.208 A になる

## Step
ターミナルで madake sim を実行する
## Expect
「部品電流:」の L1 が 0.000 A になり、「操作した機器:」は表示されない
