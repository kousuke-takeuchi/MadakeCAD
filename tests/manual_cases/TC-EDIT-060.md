---
id: TC-EDIT-060
title: 間隔の狭い三相の配線で配線注記が隣の配線に重ならない
objective: 1文字の線番と配線注記が並ぶ縦の配線で、中央の配線注記が隣の配線に重ならない場所に表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/text-positions
---
# Setup
- 縦の配線を3本、5 mm間隔、長さ17.5 mmで作図している
- 3本の配線の線番を左から「1」「2」「3」、線色を黒、線径を5.5に設定している

# Test
## Step
中央の配線の配線注記「5.5sq 黒」を確認する
## Expect
配線に沿った向きで、中央の配線のすぐ横に表示される。左右の配線に重ならない

## Step
中央の配線の線番「2」を確認する
## Expect
中央の配線のすぐ左に表示され、配線注記と重ならない
