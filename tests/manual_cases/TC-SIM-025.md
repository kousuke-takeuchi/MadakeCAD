---
id: TC-SIM-025
title: 読み取れない電源電圧ではシミュレーションしない
objective: 電源の値が読み取れないとき、原因を表示して計算しないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/simulation/run
---
# Setup
- demo-empty.mdkproj を開いている
- ［回路図］タブの［部品挿入］で、［直流電源］と［ランプ］を1つずつ配置し、2本の電線で回路にしている
- 直流電源の［型番/値］を「FA-2015」にしている
- ngspice がインストールされている

# Test
## Step
［回路図］タブをクリックし、［シミュレーション］をクリックする
## Expect
帯に「計算できませんでした」と表示され、メッセージに「回路を計算できません」と直流電源の参照記号が含まれる。電圧と電流の値は表示されない
