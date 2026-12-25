# ファイル形式

MadakeCADが読み書きするファイルの一覧です。

## 図面とプロジェクト

| 拡張子、ファイル名 | 読み書き | 操作する場所 |
|---|---|---|
| `.mdkproj` | 読み込み、書き出し | ［ホーム］タブの［開く...］、［保存］、［名前を付けて保存...］。CLIの `madake open`、`madake save` |
| `.mdkproj.bak`（バックアップファイル） | 書き出し | 上書き保存のときに自動で作成します。 |
| `autosave` フォルダの `.mdkproj` と `.meta.json` | 読み込み、書き出し | 自動保存が復元用に作成します。 |
| `.chat.json` | 読み込み、書き出し | プロジェクトの保存と読み込みに合わせて、エージェントとの会話を保存します。 |
| `.kicad_sch` | 読み込み、書き出し | ［読み込み/書き出し］タブの［KiCad回路図...］。CLIの `madake open`、`madake export kicad` |
| `.dxf` | 読み込み、書き出し | ［読み込み/書き出し］タブの［DXF (ACADE/EPLAN)...］と［DXF］。CLIの `madake open`、`madake export dxf` |
| `.svg` | 書き出し | ［読み込み/書き出し］タブの［SVG...］。CLIの `madake export svg` |
| `.pdf` | 書き出し | ［読み込み/書き出し］タブの［PDF...］。［レポート］タブの［PDF一括］と帳票の画面。CLIの `madake export` |

## 帳票とCSV

| 拡張子 | 読み書き | 操作する場所 |
|---|---|---|
| `.csv`（帳票） | 書き出し | ［読み込み/書き出し］タブの［部品表 CSV...］、［電線リスト CSV...］。［レポート］タブの帳票の画面。CLIの `madake export` |
| `.pdf`（帳票） | 書き出し | ［レポート］タブの帳票の画面。CLIの `madake export` |
| `.csv`（PLC I/O割付表） | 読み込み | PLC I/Oの画面の［CSV読み込み…］ |

## AIエージェントの添付ファイル

| 拡張子 | 読み書き | 操作する場所 |
|---|---|---|
| `.png`、`.jpg`、`.jpeg`、`.gif`、`.webp`、`.pdf`、`.xlsx`、`.csv` | 読み込み | エージェントへの指示に添付します。図面への読み込みではありません。 |

## アプリが使用するファイル

| 場所 | 内容 |
|---|---|
| ホームフォルダの `.madakecad/settings.json` | アプリの設定 |
| ホームフォルダの `MadakeCAD/symbols/` | ユーザーシンボル（`.json`） |
| ホームフォルダの `MadakeCAD/templates/` | ユーザーの回路テンプレート（`.json`） |
| ホームフォルダの `MadakeCAD/templates/frames/` | ユーザーの図枠テンプレート（`.json`） |
| ホームフォルダの `MadakeCAD/macros/` | マクロ（`.json`） |
| OSのアプリデータフォルダの `MadakeCAD/parts.sqlite` | 部品データベース |

## 対応していない形式

`.dwg`、EPLANのプロジェクト形式（`.elk`、`.zw1`）は読み書きできません。DXFを使ってください。
