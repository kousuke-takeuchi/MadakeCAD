---
id: TC-VERIFY-032
title: 片方の値だけの場合は判定しないと表示する
objective: 値が足りない場合に問題なしにしないことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/verify/protection
---
# Setup
- 新しいプロジェクトを開いている
- 直流電源（値 DC24V）、ヒューズ F1（値 10A）、ランプ PL1（値 0.1A）を直列に配線し、ランプの反対側を直流電源の−側に配線している
- 直流電源の「短絡電流」だけを入力し、F1の「遮断容量」は空欄にしている

# Test
## Step
［検証］をクリックする
## Expect
「F1: 遮断容量が未入力か読み取れないため、短絡電流との比較は判定していません」が表示される
