---
id: TC-VERIFY-030
title: 保護機器の定格より細い電線を指摘する
objective: 電線の許容電流と保護機器の定格の比較を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/verify/protection
---
# Setup
- 新しいプロジェクトを開いている
- 直流電源（値 DC24V）、ヒューズ F1（値 10A）、ランプ PL1（値 0.1A）を直列に配線し、ランプの反対側を直流電源の−側に配線している
- F1より下流の電線の太さを0.5sqにしている

# Test
## Step
［回路図］タブの［検証］をクリックする
## Expect
「F1 の定格電流 10A が、電線 0.5sqの許容電流 5A を超えています」の警告が表示され、行をクリックすると電線が表示される
