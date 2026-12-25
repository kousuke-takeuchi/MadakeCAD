# マクロを削除する

不要になったマクロのファイルを削除します。

:::{admonition} 前提
:class: prereq
1. 削除するマクロの名前が分かっていること。
:::

:::{div} flow
- マクロのフォルダを開く
- 対象のファイルを確認
- ファイルを削除
:::

アプリには、マクロを削除する画面がありません。ファイル管理アプリで、マクロのファイルを削除します。
フォルダを開けない場合は、ステータスバーにフォルダの場所が表示されます。

## 手順

:::{div} steps
1. ［管理］タブの［マクロのフォルダ］をクリックします。OSのファイル管理アプリでフォルダが開きます。
2. `.json` ファイルをテキストエディタで開き、`name_ja` の値で対象のマクロを確認します。
3. 対象の `.json` ファイルを削除します。
4. アプリで［部品挿入］の画面をもう一度開き、一覧に表示されないことを確認します。
:::

:::{warning}
削除したファイルは、アプリの［元に戻す］では復元できません。1つのファイルに全てのバリアントが保存されています。
:::

## マクロの保存場所

::::{tab-set}
:sync-group: platform

:::{tab-item} macOS
:sync: macos
`~/MadakeCAD/macros`
:::

:::{tab-item} Windows
:sync: windows
`%USERPROFILE%\MadakeCAD\macros`
:::

:::{tab-item} Linux
:sync: linux
`~/MadakeCAD/macros`
:::
::::

環境変数 `MADAKE_USER_MACROS_PATH` を設定している場合は、そのフォルダが保存場所になります。挿入済みの回路は、ファイルを削除しても図面に残ります。

## テストケース

```{testcase-links} TC-MACRO-006 TC-MACRO-007
```
