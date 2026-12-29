# How the English manual is written

The Japanese pages in `manual/` are the source. `LC_MESSAGES/manual.po` holds the English text of every
sentence, and `tools/manual/translate.py` keeps it in step. The page structure and the URLs are the same.

## Style

- Plain technical English, American spelling, present tense. Keep "earth" (PE) and the terms in the table.
- Steps are imperative, one action per step: "Click **Save**." Results are statements: "The sheet is added."
- Short sentences. No "please", "simply", "easily", "let's", exclamation marks, em-dashes or emoji.
- Translate the meaning, not the word order. Do not add or drop facts, numbers or conditions.
- Titles of how-to pages and steps start with a verb ("Draw a wire"). Use sentence case in all headings.

## Notation

| Japanese | English |
|---|---|
| ［保存］ (screen label) | `**Save**`: the exact text of `src/locales/en.json`, in bold, without brackets |
| ［レポート］タブ | the **Reports** tab (take the label from the app) |
| ［A］＞［B］ | **A** > **B** |
| 「保存しました」 (message) | "Saved": the exact text of `en.json`, in double quotes |
| 「始動」 (value to type) | "Start", in double quotes |
| `Ctrl+S`（macOSは `Cmd+S`） | `Ctrl+S` (`Cmd+S` on macOS) |
| 未確認 | Not verified |
| 改修中 (box title) | Being reworked |
| 結果 / 前提 / 手順 / 項目 / 注意 | Result / Before you start / Steps / Fields / Warning |

- Keep Markdown exactly: links, `{doc}` and `{download}` roles, code spans, reference symbols (K1, PB2).
  For ``{doc}`title </path>` `` translate the title only; leave ``{doc}`/path` `` as it is.
- Never leave ［］「」、。 or full-width digits in the English text, except in a quoted Japanese text.
- Verification findings, simulation notes, report headings and drawing labels follow the display language. The `madake`
  command prints English with `--lang en`. Quote the English text of the code.
- The app shows some texts only in Japanese (errors of rejected commands and report requests, DXF notes, some API texts
  and agent messages). Write the English meaning first and the Japanese text in parentheses once, without code marks
  around it, exactly as the app shows it. Do not claim an English text that the app does not have.
- The sample drawings have English copies. Take their words from `manual/samples/en/strings.json`.
- File names, commands, options, JSON keys and CSV headings are not translated.

## Terms

| Japanese | English |
|---|---|
| 図面 / 回路図 / シート | drawing / schematic / sheet |
| 図枠 / 表題欄 / 改訂欄 | drawing frame / title block / revision block |
| 部品 / 機器、デバイス | part / device |
| 型番 | part number |
| 参照記号 | reference designation |
| 配線 / 電線 / 線番 / 線色 / 線径 | wire (drawn line) / wire / wire number / wire color / wire size |
| 端子 / 端子台 / 渡り、ジャンパ | terminal / terminal block (keep "terminal strip" only where `en.json` says it) / jumper |
| 予備端子 / 付属品 | spare terminal / accessory |
| ネット / ネットラベル / 電位 | net / net label / potential |
| 電磁接触器 / サーマルリレー / 遮断器 | contactor / thermal overload relay / circuit breaker |
| 押しボタン / 表示灯 / 非常停止 | push button / lamp / emergency stop |
| a接点 / b接点 / c接点 | NO contact / NC contact / changeover contact |
| 自己保持 / 限時動作 / 瞬時接点 | self-holding / on-delay / instantaneous contact |
| 直入れ始動 / 正逆転 / スターデルタ | direct-on-line starting / reversing / star-delta |
| 制御盤 / 盤レイアウト / 盤筐体 | control panel / panel layout / enclosure |
| 帳票 / 部品表 / 電線リスト / 端子台チャート | report / bill of materials / wire list / terminal chart |
| 検証 / 間隔の検証 | verification / clearance check |
| 計算ケース / 動作点 | case / operating point |
| 整え案の比較 | tidy variants |
| 電源の印 / 接地の印 | power mark / earth mark |
| 線番の確定 / 配線の確定 | issued / finish |
| 反転 | flip (code keeps `mirror_x`, `mirror_y`) |
| 端末処理 / 接点構成 / 電線品番表 | end treatment (label: **Termination rules**) / contact configuration / wire part table |
| 区間ケーブル / 許容電流 / 仕様書 | segment cable / ampacity / datasheet |
| I/O図面 / PLC I/O割付表 | I/O sheet / assignment table (ribbon button: **PLC I/O table**) |
| 下書き | draft |
| 見本ファイル | sample file |
