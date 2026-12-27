---
id: TC-VERIFY-031
title: 遮断容量が短絡電流より小さい保護機器を指摘する
objective: 遮断容量の確認を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/verify/protection
---
# Setup
- 新しいプロジェクトを開いている
- 直流電源（値 DC24V）、ヒューズ F1（値 10A）、ランプ PL1（値 0.1A）を直列に配線し、ランプの反対側を直流電源の−側に配線している
- F1の「遮断容量」を5 kA、直流電源の「短絡電流」を10 kAに入力して適用している

# Test
## Step
［検証］をクリックする
## Expect
「F1: 遮断容量 5kA が、電源 … の短絡電流 10kA より小さい値です」のエラーが表示される
