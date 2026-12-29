# 詳細仕様設計書

**English (canonical): [13-specification.md](13-specification.md)** | ← [ロードマップ](12-roadmap.ja.md)

> **テストスイートから自動生成 — 手で編集しないこと。**
> 以下の各項目は自動テストで常に検証されている(灰色はテストID)。
> テスト変更後は `python3 scripts/gen_spec.py` で再生成する。

本書はMadakeCADの「生きた仕様書」である:
ここに載っている挙動は、テスト実行のたびに証明される。


全6領域・**8036仕様項目**。


## コアドメイン (madake-core)


### ac_calc_tests

- 交流の電源がないプロジェクトでは、何も計算しません。 <sub>`a_dc_project_is_left_alone`</sub>
- 単相2線式の電圧降下は 35.6×長さ×電流÷(1000×太さ) で、上限の内側なら指摘しません。 <sub>`single_phase_drop_within_the_limit`</sub>
- 電圧降下がプロジェクトの上限を超えると指摘します。 <sub>`single_phase_drop_over_the_limit`</sub>
- 三相3線式の電圧降下は 30.8×長さ×線電流÷(1000×太さ) を線間電圧と比べます。 <sub>`three_phase_drop_and_motor_current`</sub>
- 消費電力からの電流は、単相が P÷(V×力率)、三相が P÷(√3×V×力率) です。 <sub>`current_from_power_and_power_factor`</sub>
- 電流も電力もない負荷と、力率のない電力だけの負荷は、判定しません。 <sub>`missing_current_or_power_factor_is_not_judged`</sub>
- 定格電力だけの電動機は、出力と効率が分からないため判定しません。 <sub>`a_motor_with_power_only_is_not_judged`</sub>
- 電線の長さがなければ電圧降下は判定せず、電流の比較は行います。 <sub>`no_length_leaves_the_drop_unjudged`</sub>
- 2つの経路で給電される負荷は判定しません。 <sub>`two_paths_are_not_judged`</sub>
- 共用する電線の電流は、三相の相ごとに足し合わせます。 <sub>`single_phase_loads_add_per_phase`</sub>
- 許容電流 (低減係数を掛けた値) を超える電線は指摘します。 <sub>`ampacity_is_compared_with_the_sum`</sub>
- ヒューズ・遮断器・接点の定格を超える電流は指摘し、定格がなければ判定しません。 <sub>`fuse_and_contact_ratings`</sub>
- 図面の状態で計算するとき、開いた接点の先の負荷は判定しません。 <sub>`a_load_behind_an_open_contact_is_not_judged`</sub>
- 変圧器の一次電流は、二次の負荷の電流を電圧の比で換算した値です。 <sub>`a_transformer_reflects_to_the_primary`</sub>
- データのない変圧器の先の負荷は、変圧器の名前を付けて判定しません。 <sub>`a_transformer_without_data_is_not_judged`</sub>
- 整流器と、電圧を読み取れない電源は、名前を付けて判定していないことを知らせます。 <sub>`unknown_consumers_and_sources_are_named`</sub>
- 2つの相の負荷が中性線を共用すると、その負荷の電圧降下は判定しません。 <sub>`a_shared_neutral_is_not_judged`</sub>
- プロジェクトの検証は、回路計算プログラムなしで交流の電圧降下を指摘し、計算の前提を示します。 <sub>`the_verification_reports_the_ac_drop`</sub>
- 交流だけのプロジェクトのシミュレーションは、ngspiceなしで電流、電線の負荷率、電圧降下を返します。 <sub>`the_simulation_returns_the_ac_results`</sub>
- 変圧器の一次側のヒューズの定格が、負荷の電流と定格容量の電流の間なら、合格にも超過にもせず、判定していないと示します。 <sub>`a_fuse_below_the_rated_current_of_a_light_transformer_is_not_judged`</sub>
- 二次側の負荷が定格容量を超えると、VAの値を示して指摘します。 <sub>`an_overloaded_transformer_is_reported`</sub>
- 変圧器の一次側が開いた接点の先にあれば、二次側の負荷に電流の値は付きません。 <sub>`a_transformer_behind_an_open_contact_feeds_nothing`</sub>
- 変圧器が2段つながるとき、1段目の一次電圧が回路と違えば、2段目の先の負荷も判定しません。 <sub>`a_wrong_primary_voltage_reaches_the_second_transformer`</sub>
- 複数の相の負荷で使う中性線の遮断器は、大きさの合計では比べず、判定していないと示します。 <sub>`a_neutral_breaker_is_not_charged_with_the_sum`</sub>
- 正転と逆転の電磁接触器は同時に閉じないものとして計算し、電動機と、同じ電源のほかの負荷を判定します。 <sub>`a_reversing_circuit_is_calculated_one_contactor_at_a_time`</sub>
- 図面で相どうしがつながっていれば、電流を示さず、そのことを理由にします。 <sub>`a_drawn_short_between_phases_is_the_reason`</sub>
- 切り替え接点の両側の負荷を判定し、共通の電線には大きいほうの電流だけが流れます。 <sub>`both_sides_of_a_changeover_are_judged`</sub>
- 電流の分からない負荷が1つあれば、ほかの負荷の電圧降下は値として示しません。 <sub>`a_drop_from_an_incomplete_sum_is_not_shown`</sub>
- コネクタの相手側の負荷は合計に入らないので、その電源の電流が足りないことを示します。 <sub>`a_connector_leaves_the_sum_incomplete`</sub>
- 定格電圧は、範囲が回路の電圧を含むとき、並べた値の1つが同じとき、値が同じときに合うとみなします。 <sub>`rated_voltages_may_be_ranges_or_lists`</sub>
- 定格電流のある負荷の定格電圧が回路と違えば、電流は定格電流で計算し、電圧が違うことを知らせます。 <sub>`a_rated_current_on_another_voltage_is_told`</sub>
- 消費電力の欄のVAと、1を超える力率は、それぞれの理由で判定しません。 <sub>`volt_amperes_and_a_power_factor_above_one_are_refused`</sub>
- 計算できた交流の負荷がなければ、検証もシミュレーションも「計算済み」にしません。 <sub>`a_supply_that_cannot_be_read_is_never_called_calculated`</sub>
- 消費電力から計算した負荷に、電流が未入力という指摘は出しません。 <sub>`a_load_judged_by_power_is_not_called_excluded`</sub>
- 入力が交流の電源装置について、直流の回路で計算した出力の結果は、部品の表に残ります。 <sub>`the_dc_result_of_a_converter_is_kept`</sub>
- 低減した許容電流は、計算の端数なしで表示します。 <sub>`a_reduced_ampacity_has_no_tail`</sub>
- ネットラベルでつながる別のシートの負荷も、電源の電線の電流に合計します。 <sub>`a_load_on_another_sheet_is_added`</sub>
- 並列の2本の電線は判定せず、電流を2倍にも半分にもしません。 <sub>`parallel_wires_are_not_judged`</sub>
- 電源、正転・逆転の接触器、負荷のある48枚のプロジェクトの計算時間を表示します (手動で実行する計測用です)。 <sub>`the_time_to_calculate_48_sheets_is_printed`</sub>
- 直流と交流のある図面で、交流の回路にある定格のないヒューズの指摘は1件だけです。 <sub>`an_ac_fuse_without_a_rating_is_reported_once`</sub>
- ケーブルの芯は、1本ずつその芯の太さの許容電流と比べ、ケーブルと芯の名前を示して指摘します。 <sub>`each_core_is_compared_by_its_own_size`</sub>
- ケーブルの電圧降下は、芯ごとの太さで計算します。 <sub>`the_drop_uses_the_size_of_each_core`</sub>
- 交流のコイルの限時動作タイマは、限時接点を経過前の状態で計算して知らせます。タイマを操作すると切り替えます。 <sub>`an_alternating_on_delay_timer_waits_to_be_operated`</sub>
- 交流の電磁接触器のコイルに付けた限時動作の接点 (タイマブロックなど) も、設定時間の経過前の状態で計算したことを知らせます。 <sub>`an_on_delay_contact_on_an_alternating_contactor_is_named`</sub>
- 交流の電源につながる6端子の電動機は、理由を付けて未判定にします。最初の2端子の負荷にはしません。 <sub>`a_six_terminal_motor_is_not_judged`</sub>

### autosave

- 内訳は、すべてのシートを合わせたシート数・配置した部品数・配線数になる。 <sub>`summary_counts_sheets_parts_and_wires`</sub>
- 自動保存の付帯情報には、書いたアプリの版が残る。 <sub>`the_autosave_information_records_the_application_version`</sub>
- 自動保存は図面を復元用のフォルダに残し、プロジェクトファイルは書き換えない。 <sub>`autosave_does_not_touch_the_project_file`</sub>
- 起動中に同じ図面をもう一度自動保存すると、件数は増えず新しい内容に置き換わる。 <sub>`a_newer_autosave_replaces_the_older_one`</sub>
- 前回の起動で残った自動保存は、同じファイルをもう一度自動保存しても、内容が変わらずに残る。 <sub>`a_leftover_of_an_earlier_run_is_not_overwritten`</sub>
- 一度も保存していない図面は、起動ごと、図面の入れ替えごとに別の項目になり、最後に保存した情報は持たない。 <sub>`an_unsaved_drawing_is_kept_per_run_and_drawing`</sub>
- 画面が図面の変化に追いついていない間は自動保存せず、入れ替わった図面は別の図面として扱う。 <sub>`a_window_that_is_behind_gets_no_snapshot`</sub>
- 起動中のほかのMadakeCADの自動保存は一覧と選択肢に出さず、そのアプリが終わると出す。 <sub>`autosaves_of_a_running_app_are_hidden_until_it_ends`</sub>
- 以前に終わったアプリの起動中の印は片付け、起動中のアプリの印は残す。 <sub>`old_markers_are_cleaned_up`</sub>
- 元のファイルが無くなっていても一覧に残り、内容を読み込める。 <sub>`a_missing_original_file_does_not_hide_the_entry`</sub>
- 壊れた復元用ファイルは「読み込めない」項目として並び、読み込むとエラーになる。 <sub>`a_broken_recovery_file_is_listed_as_unreadable`</sub>
- 付帯情報が無くなった項目も、元のファイルが分からない図面として一覧に残る。 <sub>`a_missing_information_file_keeps_the_entry`</sub>
- 破棄すると一覧から消え、もう一度破棄してもエラーにならない。 <sub>`discard_removes_the_entry`</sub>
- 復元用のフォルダの外を指すidは受け付けない。 <sub>`an_id_outside_the_folder_is_rejected`</sub>
- 復元用のフォルダがまだ無いときは、一覧は空になる。 <sub>`no_folder_means_no_entries`</sub>
- ファイルの復元の選択肢は、現在のファイル・1つ前の保存・自動保存で、それぞれ読み込める。 <sub>`backup_choices_are_current_previous_and_autosave`</sub>
- 1つのファイルの自動保存がいくつも残っているときは、復元の選択肢にいちばん新しいものだけを出す。 <sub>`the_newest_autosave_of_a_file_is_offered`</sub>
- 一度だけ保存したファイルには、1つ前の保存も自動保存も並ばない。 <sub>`a_file_saved_once_has_only_the_current_choice`</sub>
- 壊れた1つ前の保存は「読み込めない」選択肢として並ぶ。 <sub>`a_broken_previous_save_is_marked_unreadable`</sub>

### block

- ブロックの書き出し名は描かれた形(ピンと絵)だけで決まる。表の空白は無関係、名前・ピン・コネクタ・大きさの違いは別名になり、見本は`block`のまま。 <sub>`block_export_id_follows_the_drawn_shape_only`</sub>
- 1つのブロックの書き出し名を文字どおりに固定する。形の鍵や直列化が変わると (前に書いたファイルのブロックが読めなくなるので) ここで失敗する。 <sub>`block_export_id_is_stable_for_a_known_shape`</sub>
- ブロックシンボルは名前付きピンを箱の左右に5mmピッチ・2.5mmグリッド上で中央揃えに並べ、ピンはそれぞれ外向きになる。 <sub>`block_pins_sit_on_both_sides_five_millimetres_apart`</sub>
- ピン番号は外形の外側(リードの脇)に、ピン名は外形の内側に描かれる。 <sub>`pin_numbers_are_drawn_outside_and_pin_names_inside`</sub>
- 外形はピン数とピン名の長さに応じて自動で大きくなり、寸法は必ず5mm刻みになる。 <sub>`auto_size_grows_with_pin_count_and_name_length`</sub>
- ピン表がまったく無いブロックも、最小サイズの空の箱として有効に作られる。 <sub>`a_block_without_a_pin_table_is_an_empty_box`</sub>
- 上辺・下辺のピンは左から右へ並び、文字を縦向きに描けないので番号・名前は箱の内側に置かれる。 <sub>`top_and_bottom_pins_run_left_to_right`</sub>
- 外形寸法を明示しても5mm刻みへ切り上げられ、外形はグリッド上に載ったままになる。 <sub>`an_explicit_size_is_rounded_up_to_the_grid`</sub>
- 同じ辺に同じピン番号が2つある、またはピン番号が空のブロックは、黙って描かれずにエラーになる。 <sub>`duplicate_or_empty_pin_numbers_are_rejected`</sub>
- 同じピン番号を左と右に1回ずつ、または上と下に1回ずつ置ける。辺ごとにピンが1本ずつできる。 <sub>`a_pin_number_may_be_on_two_opposite_sides`</sub>
- 同じ辺に2回、隣り合う辺に1回ずつ、または3回置いた同じピン番号は、これまでどおり断られる。 <sub>`a_pin_number_on_the_same_side_neighbouring_sides_or_three_times_is_refused`</sub>
- 貫通ピンは両側で同じ名前にする (前後の空白は無視)。名前が両方空なら同じとみなす。 <sub>`both_sides_of_a_feedthrough_pin_need_the_same_name`</sub>
- 貫通ピンは、どちらの辺にも接点やコネクタの絵を付けられない。 <sub>`a_feedthrough_pin_cannot_have_contacts_or_a_connector`</sub>
- 2.5mm間隔で番号を内側に書くブロックでも貫通ピンの組を置け、4本のピンはすべて2.5mmのグリッドに乗る。 <sub>`a_fine_block_with_numbers_inside_accepts_feedthrough_pins`</sub>
- 番号を内側に描くとき、同じ高さで向かい合う貫通ピンの組は、番号を左右の辺の中央に1つだけ描くので、幅5mmの箱に収まる。 <sub>`an_inside_feedthrough_pair_draws_its_number_once_at_the_centre`</sub>
- 番号を内側に描く上下の貫通ピンの組は、番号を上下の辺の中央に1つだけ、ピンと同じ列の位置に描く。 <sub>`an_inside_top_bottom_pair_draws_its_number_once_at_the_vertical_centre`</sub>
- 番号を内側に描くとき、貫通ピンの番号を1つにまとめるのは、その線と交わる辺にピンが無いときだけ。あるときは各ピンが自分の番号を描き、番号どうしは同じ場所に重ならない。 <sub>`an_inside_feedthrough_pair_keeps_both_numbers_when_a_crossing_side_has_pins`</sub>
- 番号を外側に描くときは、貫通ピンも今までどおり各辺のリードの上に番号を描く: 2組で4つ。 <sub>`an_outside_feedthrough_pair_draws_a_number_on_each_side`</sub>
- ピンが収まらない寸法は拒否され、JSONとして壊れたピン表や知らない辺名も同じく拒否される。 <sub>`a_size_too_small_or_a_malformed_pin_table_is_rejected`</sub>
- ブロックのピン数には上限があり、桁違いのピン表ははっきりエラーになる。 <sub>`too_many_pins_are_rejected`</sub>
- 属性スロット(参照記号・型番・機能・定格)は箱の中央に縦に積まれる。 <sub>`attribute_slots_stack_at_the_centre_of_the_box`</sub>
- ブロックを回転・ミラーしてもピンは本体と一緒に動くだけで、番号は付け替わらない。 <sub>`rotating_or_mirroring_keeps_the_pin_numbers`</sub>
- ブロックのピンは接点を並べて持てる。接点は前後の空白を落とした順にピン定義へ届き、接点の無いピンは空のまま。 <sub>`contacts_are_trimmed`</sub>
- 空の接点・1本のピンで重なる接点・1つだけの接点 (導体1本は普通のピン)・32を超える接点は、ピン番号入りの文で断る。 <sub>`bad_contacts_are_refused`</sub>
- ピンは自分のコネクタの形を書ける (接点と一緒でもよい)。null は書かなかったのと同じ。知らない種類は壊れた JSON として断る。 <sub>`a_connector_kind_is_read_and_an_unknown_one_is_refused`</sub>
- コネクタの名前 (connector_ref) は空ではいけない・端子台か JST のコネクタが要る・ほかの種類には付けられない。断る文にはピン番号が入る。 <sub>`a_bad_connector_ref_is_refused`</sub>
- 1つのコネクタの名前を別々の2つのコネクタに使うことはできない (2つの辺に分かれる・別のピンで途切れる・種類が違う)。 <sub>`a_connector_ref_used_by_two_groups_is_refused`</sub>
- 名前の無いコネクタはどこで繰り返してもよく、名前のあるコネクタは隣り合う数本のピンにまたがってよい。 <sub>`unnamed_connectors_may_repeat`</sub>
- 全種類のコネクタを全辺に置いた例と AOGU のハブ・アンプは、TS 側も突き合わせる golden ファイルのとおりに描かれる (MADAKE_UPDATE_GOLDEN=1 で書き直す)。 <sub>`connector_blocks_match_the_shared_golden_file`</sub>
- コネクタのあるピンは外形から5mm外まで伸びる: リードは絵の外端から始まり、番号はリードの上で絵の0.25mm外、名前は3mm内側から書く。同じブロックの普通のピンは今までどおり。 <sub>`a_connector_pin_reaches_five_millimetres_out`</sub>
- 上辺・下辺では、コネクタのあるピンの番号は外形の外 (絵より先のリードの右) へ出て、名前は普通のピンと同じく内側に残る。 <sub>`top_and_bottom_connector_numbers_sit_beside_the_lead`</sub>
- コネクタの無いブロックは外形の長方形1つのまま。コネクタのあるブロックは、絵が辺と交わる所だけを空けた線分で外形を描く。 <sub>`the_outline_has_gaps_exactly_at_the_pictures`</sub>
- 外形の自動寸法は、コネクタのある辺ごとに1.5mm広がる (その辺のピン名は1.5mmではなく3mm内側から書くため)。 <sub>`the_outline_makes_room_for_connector_bodies`</sub>
- まとまりの名前は空いた所に書く: 2〜3本のまとまりは中ほどのピンの間、1本だけならピン名の後ろ、上辺は7mm内側。JST はシリーズを書き、名前の無い端子台は何も書かない。 <sub>`group_labels_sit_in_the_free_places`</sub>
- 外形の自動寸法はまとまりの名前の場所も取る: ピン名より広い名前で箱が広がり、まとまりの名前を書く上辺は箱の内側に10mmを取る。 <sub>`the_outline_makes_room_for_group_names`</sub>
- Task 5〜6 の挙動の回帰テスト (最初から通る): 全種類のコネクタ・普通のピン・1〜4文字のピン番号・ピン名・まとまりの名前を並べても、文字同士は重ならず、文字が絵・リード・外形に重ならない (AOGU のハブとアンプも含む)。 <sub>`connector_texts_never_overlap`</sub>
- 左右の両方にまとまりの名前があるときは、同じ行に並ぶ2つの名前が文字の間隔を空けて収まる幅になる (ブロック 44 の 20 x 20 mm では名前が重なっていた)。 <sub>`group_names_on_both_sides_keep_the_text_gap`</sub>
- まとまりの名前が片側だけの箱、または名前がもう収まっている箱は、指定された大きさのまま。 <sub>`one_sided_group_names_keep_the_given_size`</sub>
- 参照記号・型番は、ブロックが描くもの (リードの先・ピン番号の文字の箱全体 (回転しても)・コネクタの絵・まとまりの名前) の上、機能ラベルは下に置く。 <sub>`captions_clear_everything_the_pins_draw`</sub>
- 外形が自動で上辺にピンの無いブロックの参照記号・型番は今までと同じ位置 (外形の上端+いつもの間隔) のまま。 <sub>`captions_of_an_auto_sized_block_without_top_pins_do_not_move`</sub>
- 最小の高さを指定したブロックは、最初の左右のピン番号が外形の上端から 0.5 mm はみ出すので、上辺にピンが無くても参照記号・型番はその番号を避けて 0.5 mm 上がる。 <sub>`captions_of_a_minimum_height_block_clear_the_side_pin_numbers`</sub>
- 上辺と左辺に1本ずつピンのあるブロックは、手で書いた表のとおりに角へ置く (描かれた上辺が上辺か左辺のときだけ角)。 <sub>`corner_placement_follows_the_rotation_table`</sub>
- 外形の左上の角の外に描かれたもの (手で足した文字) があると、角の参照記号・型番はその上まで上がる。 <sub>`corner_captions_rise_above_a_drawing_at_the_corner`</sub>
- 描かれた上辺にピンのあるブロックは、参照記号・型番を外形の左上の角 (左辺の 1.0 mm 左・文字の箱の下端が上辺の 1.0 mm 以上上) に右揃えで置き、ブロックが描くものと重ならない。それ以外のブロックは今までの中央揃え。 <sub>`captions_of_a_block_with_top_pins_sit_at_the_top_left_corner`</sub>
- 幅も高さも2.5mmの奇数倍で上辺にピンのある2.5mm間隔のブロックでは、左上の角の参照記号・型番は、グリッドへずらして描いた外形の左辺の1.0mm左・上辺の位置から始まる。 <sub>`corner_captions_of_a_fine_block_follow_the_shifted_outline`</sub>
- 上辺にピンが無く幅も高さも2.5mmの奇数倍の2.5mm間隔のブロックでは、参照記号・型番は配置点ではなく、回転・ミラーの後の描かれた外形の中央にそろう。5mm間隔のブロックは配置点ちょうどのまま。 <sub>`centred_captions_of_a_fine_block_follow_the_shifted_outline`</sub>
- 読めないブロックの取り込みの警告は、読めない値がピン表だけでなく間隔や番号の位置のこともあるので、ブロックの属性全体のこととして書き、見本の箱にしたことを伝える。 <sub>`the_unreadable_block_warning_names_the_attributes`</sub>
- 参照記号・型番が動くのはブロックだけ。普通のシンボルは今まで通り外形の上に中央揃え。 <sub>`captions_of_a_plain_symbol_keep_the_centred_anchor`</sub>
- 間隔と番号の属性が無いブロックは、これまでどおり5mm間隔・番号は外側のブロックになる。 <sub>`a_block_without_the_new_attributes_is_coarse_with_numbers_outside`</sub>
- block_pitch は "5" と "2.5" だけ、block_numbers は "outside" と "inside" だけを受け付ける。それ以外は属性名を含むメッセージで断る。 <sub>`unknown_pitch_and_number_values_are_refused`</sub>
- 2.5mm間隔のブロックでは、ピンがn本の辺は (n + 1) × 2.5mm (最小5mm) 必要。それより小さい block_size は断り、必要な大きさをメッセージに出す。 <sub>`a_fine_block_size_must_hold_its_pins`</sub>
- 2.5mmの倍数でない2.5mm間隔の block_size は、先に切り上げてから確かめる: 左に3本で5×6mmは5×7.5mmになり、5×10mm要るので断る。 <sub>`a_fine_block_size_is_rounded_before_it_is_checked`</sub>
- 番号を内側に描くブロックを広げたあと、左右の番号の間は、どの長さの番号でも、どちらの間隔でも1.0mm以上空く。 <sub>`widened_inside_numbers_keep_a_gap_between_left_and_right`</sub>
- 2.5mm間隔のブロックの block_size は次の2.5mmへ切り上げる。5mm間隔のブロックはこれまでどおり5mmへ切り上げる。 <sub>`block_size_is_rounded_up_to_the_step_of_the_pitch`</sub>
- 2.5mm間隔のブロックは、コネクタの絵を持つピンを断り、そのピン番号を示す。 <sub>`a_fine_block_refuses_connector_pictures`</sub>
- 番号を内側に描くブロックは、5mm間隔でも、コネクタの絵を持つピンを断り、そのピン番号を示す。 <sub>`a_block_with_numbers_inside_refuses_connector_pictures`</sub>
- block_size が無い2.5mm間隔・番号内側のブロックは、ピンが許す最小の大きさになる: 1本なら5×5mm、左に2本なら5×7.5mm。 <sub>`a_fine_block_sizes_itself_to_its_pins`</sub>
- 2.5mm間隔のブロックの外形とピンは設計の表のとおりになる: 高さが2.5mmの奇数倍なら外形が1.25mm下へ寄り、グリッドから外れるピンの列は1.25mm下へ寄る。 <sub>`a_fine_block_shifts_its_outline_and_rows_onto_the_grid`</sub>
- 2.5mm間隔のブロックのピンと外形の辺は、5〜20mmのどの大きさ・収まるどのピン数・四辺のどれでも、向かい合う辺のピン数が違っても、2.5mmグリッドに乗り、どのピンも辺の両端から2.5mm以上離れる。 <sub>`every_fine_block_is_on_the_grid`</sub>
- 番号を内側に描くブロックでは、左右のピンの番号は外形の内側の辺のそばに、ピンと同じ高さで描かれ、ピン名は描かれない。 <sub>`numbers_inside_are_drawn_inside_and_names_are_not_drawn`</sub>
- 幅5mmのブロックの両側に長い番号を内側へ描くと、番号が収まる幅まで広がり、ピンはグリッドに乗ったままになる。 <sub>`a_narrow_block_with_numbers_inside_is_widened`</sub>
- 番号の内側表示は5mm間隔のブロックでも使え、ピンの位置は変わらない。 <sub>`numbers_inside_work_on_a_coarse_block_without_moving_pins`</sub>
- 同じピンを持つ2.5mm間隔と5mm間隔のブロックは書き出し名が違い、見本のブロックの名前は "block" のまま。 <sub>`fine_and_coarse_blocks_get_different_export_ids`</sub>
- 2.5mm間隔のブロックと番号内側のブロックは、TS 側も突き合わせる golden ファイルのとおりに描かれる (MADAKE_UPDATE_GOLDEN=1 で書き直す)。 <sub>`fine_blocks_match_the_shared_golden_file`</sub>
- block_caption は "above" と "inside" だけを受け付ける。属性の無いブロックは、これまでどおり上に書く。 <sub>`block_caption_accepts_only_above_and_inside`</sub>
- block_caption はブロック自身の絵を変えない: 外形・ピン・番号は属性の有無で同じ。 <sub>`block_caption_does_not_change_the_drawn_block`</sub>
- ブロックの参照記号の置き場所は、書き出したファイルを読み戻しても残る: 取り込みは block_caption をピン表と一緒に保つ。 <sub>`imported_block_attrs_keep_the_caption_place`</sub>
- 上辺にピンがあって左右の貫通ピンの番号をまとめないとき、箱は左右2つの番号が収まる幅になる: 4文字の番号なら、貫通でない同じ形のブロックと同じ幅になる。 <sub>`an_unmerged_feedthrough_pair_gets_room_for_both_numbers`</sub>
- block_leads が "none" のブロックは、ピンを外形の辺の上に置き、リード線を描かない。配線は箱へ直接つながる。外形と番号はリード線ありと同じ。 <sub>`a_leadless_block_puts_its_pins_on_the_outline`</sub>
- block_leads は "lead" と "none" だけを受け付ける。"none" は番号を内側に描くブロックでなければ断る (外側の番号はリード線の上に書くため)。 <sub>`block_leads_accepts_lead_and_none_and_needs_numbers_inside`</sub>
- 番号の無いピンは名前を鍵にする (get_pins・ネットリスト・connect_pins はその鍵を使う)。箱の外には何も書かず、名前は内側に書く。 <sub>`a_pin_without_a_number_is_keyed_by_its_name`</sub>
- ピンがすべて番号無しのブロックも成り立つ: ピンはどれも名前が鍵で、番号の文字は1つも描かれない。 <sub>`a_block_of_only_unnumbered_pins_is_valid`</sub>
- 番号が無く名前が同じ2本のピンは断る。無番号ピンの名前が別のピンの番号と同じ場合も断る。番号も名前も無いピンは、これまでどおり断る。 <sub>`unnumbered_pins_need_unique_names`</sub>
- 番号の無いピンの名前はブロック全体で一意でなければならない: 同じ名前の番号付きのピンがあれば (どの辺でも、どちらが先でも) 断る。番号付きのピンどうしは今までどおり同じ名前でよい。 <sub>`an_unnumbered_pin_may_not_share_its_name_with_a_numbered_pin`</sub>
- 番号を内側に描くブロックでは、無番号のピンは番号の位置に名前を書く (名前がそのピンの唯一の名札だから)。 <sub>`an_unnumbered_pin_shows_its_name_when_numbers_are_inside`</sub>
- すき間の行は、その辺のピンの位置をその数だけ空ける: 前後のピンはその行数だけ離れ、すき間自体はピンにならない。 <sub>`a_gap_row_leaves_pin_positions_empty`</sub>
- 箱はすき間の行も含めて大きくなる: すき間のあるブロックは、同じピンですき間の無いものより背が高い。 <sub>`a_gap_row_counts_toward_the_height_of_the_box`</sub>
- すき間をはさんでも、ピンはそのブロックの間隔のグリッドに乗る (5mm間隔でも2.5mm間隔でも)。 <sub>`pins_around_a_gap_stay_on_the_pitch_grid`</sub>
- すき間は1〜20行で、1つの項目の中に他のものを混ぜない。ブロック全体の行数にも上限がある。 <sub>`a_gap_row_is_one_to_twenty_and_stands_alone`</sub>
- 見出しの行はその辺の1行を使い、箱の内側のその行に太字で書く (左辺では左寄せ)。ピンにはならない。 <sub>`a_caption_row_prints_bold_text_on_its_row_without_a_pin`</sub>
- 右辺の見出しは右寄せ。上辺では、その列の名前の行に書く。空の見出しは断る。 <sub>`captions_align_to_their_side_and_must_not_be_blank`</sub>
- 見出しとすき間はピンに数えない: ピンの上限はピンだけが対象で、見出しの幅は向かい側の名前とぶつからないよう確保される。 <sub>`captions_and_gaps_are_not_pins_but_their_width_is_kept`</sub>
- block_pin_text はピン名・見出し・番号の文字の高さを決める。箱は名前が向かい側にぶつからないよう広がり、既定は今までの2mm。 <sub>`block_pin_text_scales_the_texts_and_widens_the_box`</sub>
- block_pin_text は1.5〜5.0mmだけを受け付け、それ以外は属性名を含むメッセージで断る。 <sub>`block_pin_text_accepts_only_one_and_a_half_to_five_millimetres`</sub>
- 外形を手で決めたブロックでも文字の大きさは効く: 名前がぶつかる手動の幅は広がり、属性を使わないブロックは変わらない。 <sub>`block_pin_text_widens_a_manual_width_only_when_set`</sub>
- 太字は描かれた形の一部: 見出しの行があるとブロックの書き出し名が変わり、太字でない従来の形の名前は変わらない。 <sub>`a_caption_row_changes_the_export_name_of_the_shape`</sub>
- KiCad や DXF から読み戻したブロックも、block_pin_text をピン表と一緒に保つ。 <sub>`importing_a_block_keeps_block_pin_text`</sub>

### cable

- ケーブルを置くと、定義線が横切った配線が始点に近い順に芯1・2・3として割り当たり、芯の色は配線の線色になる。undo一発でケーブルが消える。 <sub>`placing_a_cable_assigns_the_crossed_wires_as_cores_in_order`</sub>
- 芯数を指定せずに置いたケーブルは、横切った配線の本数を芯数にする。定義線が届かない配線は入らない。 <sub>`a_cable_without_a_core_count_takes_the_number_of_crossed_wires`</sub>
- ケーブルの注記は参照記号・型番・芯数×線径・長さの順に並ぶ。 <sub>`the_cable_label_reads_designator_part_cores_gauge_and_length`</sub>
- ケーブルの芯数より多い配線を割り当てるとERCのErrorになり、そのケーブルを指す。 <sub>`more_assigned_wires_than_cores_is_an_erc_error`</sub>
- 部品表ではケーブルを型番ごとに数え、全部に長さがあれば合計の長さ、1本でも無ければ本数にする。型番の無いケーブルは載せない。 <sub>`the_bom_counts_cables_per_part_number`</sub>
- 印刷される図面には、ケーブルの定義線と、シールドがあればシールドの楕円、注記が描かれる。 <sub>`the_printed_sheet_draws_the_definition_line_shield_and_label`</sub>
- シールドのない定義線ケーブルは、画面と同じく、印刷される図面に楕円を描かない。 <sub>`the_printed_sheet_of_an_unshielded_cable_has_no_ellipse`</sub>
- 定義線が2点でない・芯数が0のケーブルは拒否される。芯の配線がシートに無い (先に消された) だけなら受け付けてERCに任せる (ケーブルの削除の取り消しが失敗しないように)。 <sub>`a_malformed_cable_is_refused`</sub>
- 芯の配線が消えた定義線ケーブルでも、ネットリスト・ERC・ケーブル一覧・電線リスト・部品表・印刷図面は落ちずに作れる。名前も変えられ、ケーブルを消してから2回元に戻すとケーブルも配線も戻る。 <sub>`a_definition_cable_whose_wire_is_gone_still_works`</sub>
- 区間ケーブルは、端の無い芯・同じ配線やピンの使い回し・配線の端が部品を指す/ピンの端が配線を指す芯・定義線用の欄を使った芯・2点未満の区間があれば断る。芯の行き先を持つ定義線ケーブルも断る。行き先の配線・部品・ピンがシートに無いだけなら受け付ける (ERCが知らせる)。 <sub>`a_run_cable_is_checked_when_placed`</sub>
- 区間ケーブルの芯2本が同じ呼び名 (前後の空白を除いて) なら置くときに断り、重なった呼び名を示す。 <sub>`a_run_cable_with_duplicate_core_names_is_refused`</sub>
- 分岐の配線を1本消し、別の編集でケーブルを消してから2回元に戻すと、ケーブルも配線も戻り、やり直すとまた消える。 <sub>`deleting_a_breakout_wire_then_the_cable_can_be_undone`</sub>
- 区間ケーブルが着く部品を消し、別の編集でケーブルを消してから2回元に戻すと両方が戻り、やり直すとまた消える。 <sub>`deleting_the_landing_part_then_the_cable_can_be_undone`</sub>
- 分岐の配線が消えた区間ケーブルも更新 (名前の変更) ができ、ERCは行き先の無い芯を知らせ続ける。 <sub>`a_run_cable_whose_wire_is_gone_can_be_updated`</sub>
- 区間ケーブルを分岐の配線と着く先の部品と一緒に消してから元に戻すと全部が戻り、やり直すとまた消える (ケーブルは指す相手の後に戻す)。 <sub>`deleting_a_run_cable_with_its_wires_can_be_undone`</sub>
- 1本線の区間で描いたLTEハーネスはERCを通る: 短絡も、未接続のプラグのピンも、宙ぶらりんの分岐の配線も、ケーブルの指摘も出ない。 <sub>`the_lte_harness_passes_erc`</sub>
- 1本のケーブルの芯2本が同じネットにあるとERCのエラーになり、ケーブルと両方の芯を示す (区間ケーブルでも定義線ケーブルでも)。 <sub>`two_cores_in_one_net_is_a_short`</sub>
- 区間ケーブルの芯が指す配線や部品が消えているとERCのエラーになり、その芯を示す。 <sub>`a_core_whose_target_is_gone_is_unassigned`</sub>
- 芯が着く部品から1本線の端が離れていると警告になり、部品に触れていれば警告しない。 <sub>`a_run_end_away_from_its_part_is_warned`</sub>
- 区間ケーブルの芯の配線の分岐側の端は宙ぶらりんにならない (ケーブルが無ければ宙ぶらりん)。 <sub>`breakout_ends_are_not_dangling`</sub>
- 芯数より多い芯を持つ区間ケーブルは、定義線ケーブルと同じ芯数超過のエラーになる。 <sub>`a_run_cable_with_too_many_cores_overflows`</sub>
- 両端とも未割当の区間ケーブルの芯は「行き先なし」で報告し、浮いたネットや短絡など別の指摘を重ねない。 <sub>`a_core_with_both_ends_unassigned_is_only_unassigned`</sub>
- ケーブル一覧は1本線のケーブルの両端の機器 (分岐の配線が行く基板、1本線が着くプラグ) を示し、両端のある芯を使用芯と数える。 <sub>`the_cable_list_shows_the_ends_of_a_run_cable`</sub>
- 印刷される図面は、1本線のケーブルを太い線と斜線、着いたプラグのピンを横切る棒、分岐の配線への扇と芯の呼び名、注記で描く。 <sub>`the_printed_sheet_draws_a_run_cable`</sub>
- 1本のポートのピンには、接点が違えば芯を何本でも着けられる。同じ接点に芯2本は断る。 <sub>`cores_on_one_port_pin_need_different_contacts`</sub>
- 接点の無い芯の端は「contact」キーを書かないので、ポートの無いファイルは変わらない。 <sub>`a_pin_end_without_contact_has_no_contact_key`</sub>
- 配置比較用の複製シートにあるケーブルは、ケーブル一覧にも部品表にも重ねて数えられない。 <sub>`a_layout_copy_does_not_double_the_cables`</sub>
- ケーブルの記号は数の順に並ぶので、ケーブル一覧でも部品表でも W2 が W10 より先になる。 <sub>`cable_references_are_listed_in_numeric_order`</sub>
- 端子台の渡りだけでつながる2つの端子に芯が1本ずつ着いていても、短絡とは報告されない。 <sub>`cores_joined_only_by_a_terminal_jumper_are_not_a_short`</sub>
- 端子台に渡りがあっても、配線で直結された2本の芯は短絡として報告される。 <sub>`cores_joined_by_a_wire_are_a_short_even_with_a_jumper`</sub>

### cable_cross

- 2枚のシートのUSBポートをつなぐ芯は、指定した接点か、芯の名前と同じ接点どうしをつなぎます。 <sub>`port_contacts_join_one_by_one_across_sheets`</sub>
- ほかのシートのポートで接点が決まらない芯は、理由を付けて指摘し、何ともつなぎません。 <sub>`an_undecided_contact_on_another_sheet_is_reported`</sub>
- 線番では、芯の両側のポートをそれぞれ1本の導体として扱います。 <sub>`numbering_joins_whole_ports`</sub>

### cable_run

- LTEハーネスを計画すると、基板のピンから10mm先の分岐点まで芯ごとに1本ずつ配線を引き、そこからプラグまで1本線を通し、芯をピン順にピンへ対応させる。結果は4ネットになる。 <sub>`plans_the_lte_harness`</sub>
- 全長1本線で結ぶ2つのコネクタ (3.5mm AUX) は、ピン列の間に1本線が通り、配線は無い。 <sub>`plans_a_single_line_between_two_connectors`</sub>
- ピンは番号でも名前でも指定でき、ピンの数が芯の数と違う端は、その端と両方の数を示して断る。 <sub>`pins_by_name_and_a_count_mismatch`</sub>
- 同じ呼び名 (前後の空白を除いて) の芯が2本あるケーブルの計画は断り、重なった呼び名を示す。 <sub>`duplicate_core_names_are_refused`</sub>
- 貫通端子台に着く1本線は、芯を端子番号1つずつに対応させ、ふだんは左の接続点、「#2」を付ければ右の接続点に着く。 <sub>`a_single_line_on_a_through_terminal_block`</sub>
- ピンより後ろに置いた分岐点や、芯の配線の端が別の配線に乗る分岐点は、breakout_at をずらすよう伝えて断る。 <sub>`a_bad_breakout_is_refused`</sub>
- 片側にlabelsを指定すると、芯ごとに区間から真っ直ぐ10mm離れる分岐の配線を引いてその名前のネットラベルで終え、芯の端はその配線になる。同じラベルのある別シートとは、プロジェクトのネットリストで芯ごとに繋がる。 <sub>`breakout_wires_end_at_net_labels`</sub>
- labelsを1本線と一緒に指定、ラベルの数が芯と違う、pinsと同時に指定、breakout_atが無い、はそれぞれ日本語の理由で断る。 <sub>`bad_label_sides_are_refused`</sub>
- 分岐の配線は線径も線色も持たず (線色は芯が持つ)、配線注記が付かない。電線リストには芯の線色が出る。 <sub>`breakout_wires_carry_no_note`</sub>
- 分岐の配線が縦に出てラベルが横に並ぶときは、芯の間隔が最も長いラベルの幅に余白を足した値まで広がり、ラベルどうしが重ならない。区間の向きは最初の経由点に従う。 <sub>`side_by_side_labels_do_not_overlap_and_via_sets_the_direction`</sub>
- 同じ名前 (前後の空白を除いて) のラベルが片側に2つあるときは、重なった名前を示して断る。 <sub>`duplicate_label_names_are_refused`</sub>
- 片側をポートのピン1本に着けられる。接点と同じ名前の芯は名前で対応し、1本線はそのピンで終わり (横棒なし)、ネットリストは芯ごとに1ネットになる。 <sub>`a_side_lands_on_one_port_pin_by_contact_name`</sub>
- 「<ポートのラベル>.<接点>」という名前の分岐のラベルは、芯をポートのネットのその接点に繋ぐ。labels 側のケーブルで、シートの別の場所に描いたポートへ ERC の指摘なしに給電できる。 <sub>`breakout_labels_named_like_port_contacts_join_them`</sub>
- 芯の名前がどれも接点でなく数が同じなら並び順で対応する。名前の一部だけの一致・数の違い・ポートへの style multi は、接点を並べて断る。 <sub>`port_landing_by_order_and_refusals`</sub>

### caption

- caption_layout の無い (または空の) シンボルには置き場所の指定が無い: 参照記号と型番はこれまでの場所のまま。 <sub>`no_attribute_means_no_layout`</sub>
- 行の指定は、配置点からのずれ・文字サイズ・寄せ・非表示を持つ。省いたものは既定になる (ずれ0、いつもの大きさ、中央寄せ、表示)。 <sub>`a_line_reads_offset_size_alignment_and_hide`</sub>
- 壊れた JSON・知らないキー・0.5〜20mm の外の文字サイズ・数でないずれは断り、メッセージに属性名を出す。 <sub>`bad_layouts_are_refused`</sub>

### Commandエンジン (undo/redo)

- 図面の写しを取っても中身は複製されず、編集がなければ何度取っても同じデータです。 <sub>`a_snapshot_shares_the_drawing`</sub>
- 写しの内容は、その後の編集・元に戻す・やり直し・図面の入れ替えで変わりません。 <sub>`a_snapshot_keeps_its_content`</sub>
- 写しを持つものがなくなると、編集は図面を複製せずその場で書き換えます。 <sub>`an_edit_without_a_snapshot_copies_nothing`</sub>
- まとめた編集が失敗しても、図面と前に取った写しはそのままです。 <sub>`a_failed_batch_keeps_the_drawing_and_the_snapshot`</sub>
- 追加したシートの表題欄は、回路図でも盤レイアウトでも、プロジェクトの会社名と共通の図番で始まる。シートごとの欄は空のままで、元に戻す1回でシートごと消える。 <sub>`a_new_sheet_starts_with_the_project_wide_title_block_values`</sub>
- シートごとに図番が違うときは、追加したシートの図番は空になる。整えの案が同じ図番を持っていても、共通の図番とは数えない。 <sub>`a_new_sheet_does_not_repeat_a_sheet_specific_drawing_number`</sub>
- ライブラリに無いシンボルidは、描かれない幽霊エンティティとして保存されるのではなく拒否され、図面は何も変わらない。 <sub>`an_unknown_symbol_id_is_refused_and_changes_nothing`</sub>
- 極数可変シンボルを範囲外の極数 (0極や上限超え) で頼むと、使える範囲を書いたメッセージで拒否される。 <sub>`a_pole_count_outside_the_range_is_refused`</sub>
- ふつうの配置はこれまでどおり通る: 同梱シンボル・範囲内の極数可変シンボル・属性で形が決まるブロック。 <sub>`valid_symbol_ids_are_still_accepted`</sub>
- 既にある部品を知らないシンボルidへ変更するのも拒否されるので、図面の部品は常に描ける。 <sub>`changing_a_symbol_to_an_unknown_id_is_refused`</sub>
- ピン表が壊れている(同じ辺で番号が重複した)ブロックは追加時に拒否され、図面は何も変わらない。 <sub>`a_block_with_a_broken_pin_table_is_refused_and_changes_nothing`</sub>
- 正しいブロックを壊れた内容へ編集するのも拒否されるので、図面上のブロックは常に描けるピン表を持つ。 <sub>`editing_a_block_into_a_broken_one_is_refused`</sub>
- コネクタの表が誤っているブロック (USB の口にコネクタの名前、または空の名前) は、追加でも編集でも理由付きで拒否される。 <sub>`a_block_with_a_bad_connector_table_is_refused`</sub>
- 知らないピン間隔 ("3") のブロックは、追加でも、既にあるブロックをその値へ編集しても断られ、図面はまったく変わらない。 <sub>`a_block_with_an_unknown_pitch_is_refused_and_changes_nothing`</sub>
- エンジンで0・90・180・270度、そのままとミラーで置いた2.5mm間隔のブロックは、ピンを2.5mmグリッド上に報告し、その点から引いてラベルを付けた配線は、各ピンを回していない同じブロックの同じピンへつなぐ: ピンごとに2ピンのネットが1つでき、未接続のピンは無い。 <sub>`a_turned_fine_block_reports_grid_pins_that_wires_connect_to`</sub>
- 図面が知らない色名 (打ち間違いや生の色コード) を付けた注記は、黙って黒で描かれるのではなく拒否される。 <sub>`a_note_with_an_unknown_colour_is_refused`</sub>
- 図面の色トークンを使った注記 (色を指定しない注記も) は受け付けられる。 <sub>`a_note_with_a_known_colour_token_is_accepted`</sub>
- 既にある注記を知らない色へ変える更新も拒否され、注記は元の色のままになる。 <sub>`recolouring_a_note_to_an_unknown_colour_is_refused`</sub>
- シート上に存在しないIDへ引き出し線を向けた注記は、いつまでも描かれない引き出し線を持ったまま保存されるのではなく拒否される。 <sub>`a_note_with_an_unknown_leader_target_is_refused`</sub>
- 注記はシート上の他のエンティティへ引き出し先を設定でき、引き出し先を外す更新 (Noneへ戻す) も他の更新と同じくundoできる。 <sub>`a_note_can_target_an_existing_entity_and_the_leader_can_be_cleared`</sub>
- エンティティの追加はundoで消え、redoで復活する。 <sub>`add_undo_redo_entity`</sub>
- 移動でエンティティの座標が動き、undoで元の位置に正確に戻る。 <sub>`move_and_undo_restores_position`</sub>
- 複数エンティティの一括削除は1回のundoで全て復元される。 <sub>`delete_multiple_and_undo`</sub>
- シートは追加・削除でき、削除のundoは元のid・位置のままシートを復元する。 <sub>`sheet_add_remove_undo`</sub>
- 先頭のシートを末尾へ移すと、間のシートが1つずつ前に詰まる。 <sub>`move_sheet_forward`</sub>
- 末尾のシートを先頭へ移すと、ほかのシートが1つずつ後ろへずれる。 <sub>`move_sheet_backward`</sub>
- シート数を超える位置を指定すると末尾に移る。 <sub>`move_sheet_past_the_end_goes_last`</sub>
- 今と同じ位置への移動は何も変えず、元に戻す履歴も増えない。 <sub>`move_sheet_to_the_same_place_adds_no_history`</sub>
- 存在しないシートの移動は拒否される。 <sub>`move_an_unknown_sheet_is_refused`</sub>
- シートの移動を元に戻すと、移動前の並び順になる。 <sub>`undo_restores_the_sheet_order`</sub>
- 元に戻した移動をやり直すと、移動後の並び順にもう一度なる。 <sub>`redo_repeats_the_sheet_move`</sub>
- シートを移動しても、中の要素とどのシートのidも変わらない。 <sub>`move_sheet_leaves_contents_and_ids_untouched`</sub>
- シート移動のコマンドは、シートidと位置を持つ素のJSON (move_sheet) で送れる。 <sub>`move_sheet_is_plain_json`</sub>
- シートを複製すると、コピーは元のすぐ後ろに、別の新しいシートとして入る。 <sub>`duplicate_sheet_is_inserted_after_the_source`</sub>
- コピーには元と同じ数の要素が入り、どの要素も元とは別のidになる。 <sub>`duplicated_entities_get_new_ids`</sub>
- コピーの引き出し線つき注記は、元ではなくコピーされた要素を指す。 <sub>`duplicated_note_leader_points_at_the_copy`</sub>
- 名前を指定しないとコピーは「元の名前 (2)」になり、次の複製は空いている次の番号になる。 <sub>`duplicate_sheet_default_names_count_up`</sub>
- 名前を指定して複製すると、コピーはその名前になる。 <sub>`duplicate_sheet_uses_the_given_name`</sub>
- コピーの機器の参照記号はプロジェクトの最大番号の続きになり、同じ記号のコイルと接点はコピーでも同じ記号のままになる。 <sub>`duplicated_reference_designators_do_not_repeat`</sub>
- コピーの線番は空になる (改めて採番できる)。 <sub>`duplicated_wire_numbers_are_cleared`</sub>
- 元のシートにだけ2か所あるネットラベルは、コピーでは別の名前になり、2つの回路がつながらない。 <sub>`duplicated_internal_net_labels_are_renamed`</sub>
- ほかのシートにもあるネットラベルは、コピーでも名前が変わらず、同じネットのままになる。 <sub>`duplicated_shared_net_labels_keep_their_name`</sub>
- 同じシートの電源の印と同じ名前のネットラベルは、コピーでも名前が変わらず、コピーした部品はコピーした電源につながったままになる。 <sub>`duplicated_labels_stay_on_the_copied_power_rail`</sub>
- ラベルでつないだ2つのポートの1つの接点に「名前.接点」のラベルで部品をつないでいるとき、コピーではどのラベルも同じ新しい名前になり、部品はコピーしたポートにつながったままになる。 <sub>`duplicated_port_labels_and_their_contact_label_are_renamed_together`</sub>
- ラベルが1つだけのポートの同じ接点に2つの部品をつないでいるとき、コピーではポートのラベルと2つの接点のラベルが一緒に変わる。 <sub>`duplicated_contact_labels_follow_the_label_of_their_port`</sub>
- シートを複製しても、元のシートは何も変わらない。 <sub>`duplicate_sheet_leaves_the_source_unchanged`</sub>
- シートの複製を元に戻すと、コピーが消える。 <sub>`undo_removes_the_duplicated_sheet`</sub>
- 複製をやり直すと、シートも要素も同じidのまま、同じコピーが戻る。 <sub>`redo_brings_back_the_same_duplicated_sheet`</sub>
- 盤レイアウトシートも複製でき、盤の部品は同じ参照記号を指したままになる。 <sub>`duplicated_panel_sheet_keeps_footprint_references`</sub>
- FreeCADとの対応付けは元の部品だけに残り、コピーには付かない。 <sub>`duplicate_sheet_does_not_copy_mech_links`</sub>
- 存在しないシートの複製は拒否される。 <sub>`duplicate_an_unknown_sheet_is_refused`</sub>
- シート複製のコマンドは、シートidを持つ素のJSON (duplicate_sheet) で送れ、名前は省略できる。 <sub>`duplicate_sheet_is_plain_json`</sub>
- 種別を指定しないシート追加は通常の回路図シートになり、盤レイアウトシートは種別を指定して追加する(どちらもundoで消える)。 <sub>`add_sheet_defaults_to_schematic_and_can_add_a_panel_sheet`</sub>
- 盤シートが無かった頃に書かれたシート追加コマンド(種別の欄が無い)もそのまま動き、回路図シートを追加する。 <sub>`a_sheet_add_command_without_a_kind_still_adds_a_schematic_sheet`</sub>
- 盤エンティティ4種(盤外形・DINレール・ダクト・フットプリント)は通常のエンティティ用コマンドで追加・移動・削除でき、どの操作もundoで戻せる。 <sub>`panel_entities_are_added_moved_and_deleted_with_undo`</sub>
- フットプリントの編集(参照記号・型番・回転)は丸ごと置換で、undoで編集前に戻る。 <sub>`a_footprint_can_be_edited_and_undone`</sub>
- CommandはJSONに往復変換でき、どのクライアントからも送信できる。 <sub>`command_json_roundtrip`</sub>
- UpdateEntityはエンティティを丸ごと置換し、undoで置換前の状態に戻る。 <sub>`update_entity_undo_restores_previous_version`</sub>
- SetTitleBlockはシートの表題欄を更新し、undoで以前の内容に戻る。 <sub>`set_title_block_is_undoable`</sub>
- 名前に大文字を含む自由な欄を持つ表題欄の設定は拒否され、何も変わらない。 <sub>`set_title_block_refuses_a_bad_field_name`</sub>
- SetRevisionsは改訂欄の行を置き換え、undoで以前のリストに戻る。 <sub>`set_revisions_is_undoable`</sub>
- シートの注記文字高はコマンドで設定し、undoで以前の高さに戻る。 <sub>`set_sheet_annotation_text_is_undoable`</sub>
- 注記文字高をnullで消すと、シートは既定の2.0mmに戻る。 <sub>`clearing_the_annotation_text_height_restores_the_default`</sub>
- 1.0〜3.5mmの範囲を外れた注記文字高は理由付きで拒否され、シートは書き換わらない。 <sub>`an_out_of_range_annotation_text_height_is_rejected`</sub>
- 注記文字高のコマンドは素のJSONで表現でき、AIやCLIから送れる。 <sub>`set_sheet_annotation_text_is_plain_json`</sub>
- SetPlcSheetOptionsはPLC I/O図面の生成設定をプロジェクトに保存し、undoで保存前の状態に戻る。 <sub>`set_plc_sheet_options_saves_the_settings_and_undo_restores_them`</sub>
- SetPlcAssignmentsはプロジェクトのPLC I/O割付表を丸ごと置き換え、undoで以前の表に戻る。 <sub>`set_plc_assignments_is_undoable`</sub>
- SetFrameTemplateはプロジェクト全体の図枠テンプレートを1回の編集で差し替え、undoで元の図枠へ戻る(最初の差し替えをundoすると未指定=既定の図枠へ戻る)。 <sub>`set_frame_template_is_undoable`</sub>
- 同梱のストロークフォントを選ぶとプロジェクトに設定され、パッチで知らされる。undoでシステムの書体へ戻る。 <sub>`set_text_font_and_undo`</sub>
- 同梱していないフォントのidは拒否され、何も変わらない。 <sub>`set_text_font_refuses_an_unknown_id`</sub>
- SetFrameTemplateは知らないidも受け付ける(図面は既定の図枠で描かれ続けるので、他所で作ったプロジェクトも開ける)。 <sub>`set_frame_template_accepts_an_unknown_id`</sub>
- ハーネス境界は通常のエンティティ用コマンドで追加・改名・削除でき、どの操作もundoで戻せる。 <sub>`harness_add_rename_delete_are_undoable`</sub>
- ハーネス境界を移動すると4隅すべてが動き、undoで元の位置に正確に戻る。 <sub>`harness_move_and_undo_restores_every_corner`</sub>
- ハーネス境界は kind="harness" としてJSONに往復変換でき、どのクライアントからも送れる。 <sub>`harness_command_json_roundtrip_uses_the_harness_kind`</sub>
- 4種類すべての図形が通常のエンティティ用コマンドで追加・編集・削除でき、どの操作もundoで戻せる。 <sub>`shape_add_edit_delete_are_undoable_for_every_kind`</sub>
- 図形を移動すると全ての頂点が動き、undoで元の位置に正確に戻る。 <sub>`shape_move_and_undo_restores_every_point`</sub>
- 色トークンではなく生の色コードを入れた図形は拒否され、図面は何も変わらない。 <sub>`a_shape_with_a_raw_colour_code_is_refused`</sub>
- 印刷できないほど細い線幅・グリッドを潰すほど太い線幅の図形は拒否される。 <sub>`a_shape_with_an_unprintable_stroke_width_is_refused`</sub>
- 頂点の数が合っていない矩形は拒否されるので、描きかけの図形が図面へ入ることはない。 <sub>`a_shape_with_the_wrong_number_of_points_is_refused`</sub>
- 図形は kind="shape" としてJSONに往復変換でき、どのクライアントからも送れる。 <sub>`shape_command_json_roundtrip_uses_the_shape_kind`</sub>
- execute/undo/redoのたびにドキュメントrevisionが増加し、クライアントは古いpatchを破棄できる。 <sub>`revision_increases_monotonically`</sub>
- 存在しないシートへのCommandはエラーになり、何も変更されない。 <sub>`unknown_sheet_is_rejected`</sub>
- 履歴が空のときのundoはエラーではなくNoneを返す。 <sub>`undo_on_empty_history_returns_none`</sub>
- 引き出し先がもう図面に無くても、消した注記はundoで元の内容のまま戻る。 <sub>`undo_restores_a_note_whose_leader_target_is_gone`</sub>
- どの編集も履歴が空になるまで元に戻せて、すべてやり直すと同じ図面になる。 <sub>`the_whole_history_can_be_undone_and_redone`</sub>
- 取り消したシートの追加をやり直すと同じシートが戻り、そのシートに描いた内容も続けてやり直せる。 <sub>`redoing_an_added_sheet_brings_back_the_same_sheet`</sub>
- 削除を元に戻してからやり直すと、同じ要素がもう一度削除される。 <sub>`redo_removes_the_same_entities_again`</sub>
- undoやredoをしたあとの新しい編集も検査され、存在しない要素を指す注記は拒否される。 <sub>`edits_after_undo_and_redo_are_still_checked`</sub>
- 適用できないundoは図面を何も変えずに専用のエラーを返し、その編集とそれより古い編集を履歴から外す。先に元に戻した内容はやり直せる。 <sub>`a_failed_undo_drops_the_history_and_keeps_the_redo_history`</sub>
- 元に戻す操作が失敗して履歴が外れたあと、それより前のAIのターンを戻そうとすると断られ、後のAIの編集には触れない。 <sub>`a_failed_undo_does_not_let_an_older_turn_reach_newer_edits`</sub>
- 元に戻す操作が失敗して履歴が外れたあと、前のAIのターンの編集は残っていると数えるが、取り消しは断られる。先に取り消したターンは取り消し済みのまま、後のターンは取り消せる。 <sub>`a_failed_undo_keeps_track_of_which_turns_are_left`</sub>
- 失敗した編集の一部を取り消せない場合も、プログラムは止まらない。残りを取り消し、履歴を外し、画面が図面を読み直せるように版の番号を進める。 <sub>`a_rollback_that_fails_does_not_stop_the_program`</sub>
- 断る編集を取り消せない場合は、プログラムを止めずに、その編集を認めて履歴に残す。 <sub>`a_refused_edit_that_cannot_be_taken_back_is_kept`</sub>
- 開いたファイルの表題欄に、新しい編集では使えない名前の欄があっても、表題欄の変更は元に戻せて、その欄も戻る。 <sub>`undo_restores_a_title_block_field_with_a_name_that_is_not_allowed`</sub>
- 開いたファイルの注記の文字高や線の太さが範囲の外でも、それらの変更は元に戻せて、元の値に戻る。 <sub>`undo_restores_out_of_range_sheet_sizes`</sub>
- 開いたファイルの書体がアプリに入っていないものでも、書体の変更は元に戻せて、元の指定に戻る。 <sub>`undo_restores_a_text_font_that_is_not_included`</sub>
- 開いたファイルの計算ケースの名前が空だったり重なっていたりしても、ケースの変更と削除は元に戻せて、名前は元のとおりに戻る。 <sub>`undo_restores_simulation_cases_with_blank_or_repeated_names`</sub>
- すでにプロジェクトにあるシートは、もう一度差し込むことはできない。 <sub>`restoring_a_sheet_that_already_exists_is_refused`</sub>
- シートに無い要素だけを移動する操作は編集に数えず、元に戻した内容はそのままやり直せる。 <sub>`moving_nothing_adds_no_history`</sub>
- 1枚のシートだけに線番を振るときも、ほかのシートで使っている番号は使わない。 <sub>`numbering_one_sheet_skips_numbers_used_on_other_sheets`</sub>
- 1枚のシートの番号を振り直すときも、ほかのシートの番号は飛ばす。 <sub>`renumbering_one_sheet_from_scratch_skips_numbers_on_other_sheets`</sub>
- 整えバリアントの複製は元のシートと同じ回路なので、元のシートや複製の1枚の番号を振り直すとき、互いの番号は飛ばさない。関係の無いシートの番号は飛ばす。 <sub>`renumbering_one_sheet_ignores_its_tidy_variant_copies`</sub>
- プロジェクト全体の番号を振り直すと、最初の番号から振り直す。 <sub>`renumbering_the_whole_project_starts_from_the_first_number`</sub>
- 大きな図面で編集・undo・redo・バッチ1回にかかる時間を測る (手動で実行し、時間を表示する)。 <sub>`timing_of_history_operations_on_a_large_drawing`</sub>
- undo後に新しい編集をするとredo履歴は消える(一般的なエディタと同じ挙動)。 <sub>`new_edit_after_undo_clears_redo`</sub>
- 存在しないエンティティの更新は失敗し、その要素がシートへ紛れ込むこともない。 <sub>`updating_a_missing_entity_fails_without_inserting_it`</sub>
- 履歴の各エントリは編集の由来(誰の編集か)を記録し、通常のexecute()はユーザー編集として扱う。 <sub>`execute_as_records_the_edit_origin`</sub>
- 区間の巻き戻しはその中のエージェント編集だけを戻し、間に挟まったユーザー編集はそのまま残す。 <sub>`revert_range_rolls_back_agent_edits_and_keeps_user_edits`</sub>
- 巻き戻しも通常の編集として履歴に乗るため、undoすればエージェントの編集が戻ってくる。 <sub>`revert_range_is_itself_undoable`</sub>
- エージェントの編集を現在の図面へ逆適用できない場合(対象をユーザーが消した等)、巻き戻し全体を拒否し何も変更しない。 <sub>`revert_range_refuses_conflicting_reverts_without_partial_changes`</sub>
- エージェントが要素を消し、続けてその要素を指す注記を消したターンも巻き戻せて、両方が元のとおりに戻る。 <sub>`revert_range_restores_a_note_deleted_after_its_leader_target`</sub>
- エージェントが置いたケーブルを巻き戻しても、利用者があとから同じ参照記号で置いたケーブルが使っている機器は残る。 <sub>`reverting_a_cable_keeps_a_device_another_cable_uses`</sub>
- エージェントがFreeCADに対応付けた要素をユーザーが先に消していても、そのターンは巻き戻せる。対応付けはすでに無く、残りの編集が元に戻る。 <sub>`revert_range_accepts_a_mech_link_that_is_already_gone`</sub>
- 戻す内容がすでにすべて無くなっているターンの巻き戻しは、図面を変えず、undoの段も増やさない。 <sub>`revert_range_with_nothing_left_to_revert_adds_no_history`</sub>
- エージェントがPLCの「続き」の文字やモジュールを変更・削除し、そのあと利用者がシートを削除した場合でも、ターンを巻き戻すと「続き」はいまのシート番号になり、画面にも届く。巻き戻しは元に戻すことも、やり直すこともできる。 <sub>`reverting_an_edit_of_a_continuation_note_writes_the_current_sheet_number`</sub>
- シートの削除を含む一括編集が途中で失敗すると、シートと一緒にPLCの「続き」の番号も元に戻る。 <sub>`a_failed_batch_puts_the_continuation_number_back`</sub>
- バッチとしてまとめて実行したコマンド列は履歴1件になり、undo一発で全部消え、redo一発で全部戻る。 <sub>`execute_batch_is_undone_in_one_step`</sub>
- バッチ内の1つでも失敗したらバッチ全体を拒否し、図面は変わらず履歴にも残らない。 <sub>`execute_batch_refuses_everything_when_one_command_fails`</sub>
- 空のバッチは何も変えない(履歴も増えず、ドキュメントrevisionも進まない)。 <sub>`empty_batch_changes_nothing`</sub>
- その由来の編集が1件も無い区間の巻き戻しは、図面に触れず「戻すものが無い」と報告する。 <sub>`revert_range_without_matching_edits_changes_nothing`</sub>
- 盤の採番は、そのシートのフットプリント全てに読み順のアイテム番号を振る。 <sub>`renumbering_a_panel_numbers_every_footprint`</sub>
- 採番のundoは元のアイテム番号を戻す(番号が無かった部品は番号の無い状態へ戻る)。 <sub>`undoing_the_numbering_restores_the_previous_numbers`</sub>
- 同じ盤をもう一度採番しても図面は何も変わらない(すでに読み順どおりの番号が入っているため)。 <sub>`numbering_an_already_numbered_panel_changes_nothing`</sub>
- 採番コマンドは素のJSONで表現できるので、AIやCLIから送れる。 <sub>`the_panel_numbering_command_is_plain_json`</sub>
- 存在しないシートの採番は、黙って何もせずに断られる。 <sub>`numbering_an_unknown_sheet_is_refused`</sub>
- 8極の端子台を開始番号から採番すると、全ピンの新しい番号がピン順に書き込まれる。 <sub>`renumbering_writes_every_terminal_number_from_the_start_value`</sub>
- 多段端子台の採番は各極の段記号を保ったまま極番号だけを変えるので、同じ極の全段が同じ新番号を共有する。 <sub>`renumbering_a_multilevel_block_keeps_the_level_letters`</sub>
- 接頭辞と1より大きい増分はどちらも効く: 増分が極番号を進め、接頭辞は全ラベルの前に付く。 <sub>`renumbering_applies_the_step_and_prefix`</sub>
- 採番は同じコマンド内でジャンパの指定も新しい番号へ書き換えるので、ジャンパは実際に繋ぐ端子を指したままになる。 <sub>`renumbering_rewrites_the_jumpers_to_the_new_labels`</sub>
- 採番はピングループの範囲の両端も新しい番号へ書き換える。範囲は端子番号で指しているため。 <sub>`renumbering_rewrites_pin_group_ranges_too`</sub>
- 採番したあとでもピングループの括弧は図面に描かれ続け、図面検証も無指摘のままになる: 保存された範囲はその端子台の表示番号と突き合わせられるため。 <sub>`a_pin_group_bracket_still_draws_after_renumbering_the_terminals`</sub>
- 多段端子台で1段ぶんの端子を指すピングループの範囲も、段記号が保たれるので採番後に括弧を描き続ける。 <sub>`a_multilevel_pin_group_bracket_survives_a_renumbering`</sub>
- 読めないジャンパの項目 (や端子台に無い端子を指す項目) は採番をそのまま通り抜けるので、図面検証はそれを指し続け、undoで属性は1バイトも変わらず戻る。 <sub>`a_broken_jumper_item_survives_a_renumbering_and_comes_back_unchanged_on_undo`</sub>
- 旧番号と新番号が重なる場合でも、undoは読めないジャンパの項目を1バイトも変えずに元へ戻す。 <sub>`undoing_a_renumbering_restores_an_unreadable_item_when_old_and_new_labels_overlap`</sub>
- 採番のundoはピングループの指定を空白ごと1バイトも変えずに戻す: 書き換えは認識できた端子番号のトークンだけを置き換えるため。 <sub>`undoing_a_renumbering_restores_the_pin_group_spec_byte_for_byte`</sub>
- 3端子にまたがるジャンパの連鎖は増分2の採番にも追従する: 各リンクの両端が新しい番号になり、連鎖のままになる。 <sub>`a_jumper_chain_follows_a_renumbering_with_a_step`</sub>
- 端子台ではないシンボルの採番は拒否される: 端子番号の上書きはそのシンボルのピン番号テキストを図面上で書き換えてしまうため。 <sub>`renumbering_a_symbol_that_is_not_a_terminal_block_is_refused`</sub>
- 端子番号は前後の空白を落として保存されるので、コマンドが検証した値とチャートが読み戻す値が必ず一致する。 <sub>`terminal_numbers_are_stored_without_their_surrounding_spaces`</sub>
- 前後の空白しか違わない2つのラベルは重複として拒否される: 保存されると同じ端子番号になってしまうため。 <sub>`terminal_numbers_that_are_duplicates_once_trimmed_are_refused`</sub>
- カンマを含む端子番号は拒否される: カンマは保存形の区切り記号なので、読み戻すと端子の個数そのものが変わってしまうため。 <sub>`a_terminal_number_containing_a_comma_is_refused`</sub>
- 採番のundoは直前の端子番号を正確に戻す: 直前に直接指定していればそれが戻り、既定値から採番していれば上書き無しの状態へ戻る。 <sub>`undoing_a_renumbering_restores_the_previous_numbers`</sub>
- 明示的な上書きの値がたまたま既定のラベルと同じでも、採番のundoはそのキーを復元する: キーがあった事実は「上書き無し」として消されない (Task 3 ルーリング3a)。 <sub>`undoing_a_renumbering_restores_an_override_that_matches_the_default_value`</sub>
- ピン数と個数が合わない番号列の指定は拒否され、図面は変わらない。 <sub>`a_terminal_number_count_mismatch_is_refused_without_changing_the_drawing`</sub>
- 番号列に重複したラベルがあると、図面を変えずに拒否される。 <sub>`duplicate_terminal_numbers_are_refused`</sub>
- 番号列に空要素があると、図面を変えずに拒否される。 <sub>`an_empty_terminal_number_is_refused`</sub>
- 直接指定のあとに番号を`None`にすると、シンボルの既定番号へ戻る (`terminal_numbers`属性自体が消える)。 <sub>`setting_numbers_to_none_returns_to_the_defaults`</sub>
- シートに無いentity idの採番は、黙って何もせずに断られる。 <sub>`renumbering_an_unknown_entity_is_refused`</sub>
- 採番コマンドは既定の開始番号・増分を持つ素のJSONで表現できるので、AIやCLIからentity idだけでも送れる。 <sub>`the_terminal_renumbering_command_is_plain_json`</sub>
- 4極の単段端子台を2段化すると、symbol_idが書き換わり、terminal_numbers属性は未設定のまま (明示的な上書きが無かったため)。 <sub>`setting_levels_turns_a_single_level_block_into_two_levels`</sub>
- 段数を増やしたあとの解除 (直接levels=1を指定しても) は、単段のsymbol_idそのものに戻る (`_1l`という別名にはならない)。 <sub>`setting_levels_back_to_one_restores_the_plain_single_level_id`</sub>
- 段を増やすと、明示的なterminal_numbers上書きが極→段の順で段記号付きのラベルへ展開される (計画の例と同じ "11,12,…" → "11a,11b,12a,12b,…")。 <sub>`increasing_levels_expands_an_explicit_terminal_numbers_override`</sub>
- 段記号の無い単段のジャンパ指定は、2段化すると段aへ移る (既存の結線指定が黙って消えない)。 <sub>`increasing_levels_moves_a_levelless_jumper_to_level_a`</sub>
- 消える段のピンに配線が繋がったままだと、段を減らす操作は拒否され、図面は一切変わらない。 <sub>`decreasing_levels_is_refused_when_a_wire_is_connected_to_a_vanishing_level`</sub>
- 消える段の端子を指すジャンパが残っていると、段を減らす操作は拒否される。 <sub>`decreasing_levels_is_refused_when_a_jumper_names_a_vanishing_level`</sub>
- 消える段の端子を範囲に含むピングループが残っていると、段を減らす操作は拒否される。 <sub>`decreasing_levels_is_refused_when_a_pin_group_spans_a_vanishing_level`</sub>
- 消える段の端子を指す付属品指定が残っていると、段を減らす操作は拒否される (spec §1.1 付属品の書式。専用コマンドが入る前から検証する)。 <sub>`decreasing_levels_is_refused_when_an_accessory_names_a_vanishing_level`</sub>
- 消える段に何も参照が残っていなければ、段を減らす操作は成功し、symbol_idと端子番号の上書きの両方から消える段のラベルが落ちる。 <sub>`decreasing_levels_succeeds_and_drops_the_vanishing_levels_labels`</sub>
- 段数を変えても段aの端子の用紙上の座標は1mmも動かない (端子台の回転・反転にかかわらず) ので、その端子に描かれていたものは動かさずに済む。 <sub>`a_level_change_keeps_level_a_terminals_at_the_same_sheet_coordinates`</sub>
- 単段の端子台の端子1に引いてあった配線は、2段化したあとも電気的に同じ端子 (名前は`1a`になる) に繋がったままで、新しくできた段の端子へ繋ぎ変わったりしない。 <sub>`a_wire_on_terminal_one_stays_on_level_a_after_adding_a_level`</sub>
- 消える段のピンに載っているのがネットラベルだけ (配線は1本も無い) のときも、ネットリストと同じ座標一致の規則で段を減らす操作は拒否される。 <sub>`decreasing_levels_is_refused_when_a_net_label_sits_on_a_vanishing_pin`</sub>
- 3段から2段へ減らす操作は、段cの端子を指すジャンパが残っている間は拒否され、外せば通る (そのとき落ちるのは段cのラベルだけで、残ったジャンパはそのまま)。 <sub>`decreasing_three_levels_to_two_is_refused_only_while_level_c_is_referenced`</sub>
- 段を増やすと、付属品指定の端子番号もジャンパと同じように書き換わる (端子1に付けた付属品は`1a`へ追従する)。種別と型番は1バイトも変わらない。 <sub>`increasing_levels_rewrites_accessory_terminal_labels`</sub>
- `terminal_numbers`キーがあるのに値が無効 (個数がピン数と合わない) なとき、その値は段数変更でも書き換わらず、undoで1バイトも変わらず戻る (コマンドは自分で戻せないキーを消さない)。 <sub>`a_present_but_invalid_terminal_numbers_value_survives_a_level_change`</sub>
- 段数変更で土台の取り違えにより重複が起きる指定 (一方の極の段aラベルは段aの記号で終わって剥がされ、もう一方の極の段aラベルはもともと記号を持たず剥がされない、その結果同じ土台になる指定) は、何も書き込む前に拒否される (重複したラベルを持つterminal_numbersを黙って保存しない)。 <sub>`a_level_change_that_would_produce_duplicate_labels_is_refused_without_writing_anything`</sub>
- 段数変更のundoは、変更前のsymbol_idと配置座標を**1回のundoでそろって**戻すので、端子は元の座標へ帰る。 <sub>`undoing_a_level_change_restores_the_symbol_id_and_the_position_together`</sub>
- 1〜3の範囲外の段数指定は、図面を変えずに拒否される。 <sub>`setting_levels_outside_one_to_three_is_refused`</sub>
- 端子台以外のシンボルの段数変更は拒否される (RenumberTerminals/SetTerminalNumbersと同じ門)。 <sub>`setting_levels_on_a_symbol_that_is_not_a_terminal_block_is_refused`</sub>
- `_1l`という段数1の別名で綴ったsymbol_idは配置時に拒否される: 単段端子台のsymbol_idの綴りは1通りだけが有効。 <sub>`a_one_level_alias_symbol_id_is_refused_when_placed`</sub>
- 端子台の極数を増やしても (予備の挿入がそうする)、既存ピンの用紙上の座標は動かない — インスタンスが逆向きにずれて打ち消すため — ので、繋がっていた配線は外れない。 <sub>`inserting_a_spare_terminal_keeps_every_existing_pins_coordinates`</sub>
- 指定した端子の後ろに予備を挿入すると、繰り下がった番号列が書き込まれ、動いたラベルを使っていたジャンパ指定も書き換わるので、ジャンパは同じ物理的な端子の組を指したままになる。 <sub>`inserting_a_spare_after_a_terminal_renumbers_labels_and_follows_the_jumper`</sub>
- 端子番号を振り直した後も、付属品は同じ端子の前に残り、内外を入れ替えた端子は入れ替わったままになる。 <sub>`renumbering_terminals_keeps_accessories_and_swaps_on_the_same_terminals`</sub>
- 端子番号を並べ替えて直接指定すると、付属品と内外スワップは元の端子について移る。 <sub>`setting_terminal_numbers_moves_accessories_and_swaps_with_their_terminals`</sub>
- 端子番号の振り直しは1回のundoで、番号・付属品・内外スワップがそのまま元に戻る (端子台に無い番号を指していた項目も含む)。 <sub>`undo_of_a_terminal_renumbering_restores_accessories_and_swaps_exactly`</sub>
- 予備端子を挿入して番号が繰り下がっても、内外を入れ替えた端子は新しい番号で入れ替わったままになり、付属品も同じ端子に残る。1回のundoで元に戻る。 <sub>`inserting_spares_keeps_swaps_and_accessories_on_the_same_terminals`</sub>
- 段を増やしても、内外を入れ替えた端子は1段目で入れ替わったままになり、1回のundoで元に戻る。 <sub>`adding_a_level_keeps_a_swapped_terminal_swapped`</sub>
- エージェントが振り直した端子番号を巻き戻しても、その後に利用者が動かした端子台の位置はそのまま残る。 <sub>`reverting_a_terminal_renumbering_keeps_a_later_move`</sub>
- エージェントの振り直しの後に利用者が付けたジャンパは、振り直しを巻き戻しても同じ端子に残る。 <sub>`reverting_a_terminal_renumbering_keeps_a_later_jumper_on_its_terminals`</sub>
- エージェントの振り直しの後に利用者が端子を増やしていると、振り直しの巻き戻しは拒否され、図面は変わらない。 <sub>`reverting_a_renumbering_is_refused_after_terminals_were_added`</sub>
- 端子番号の変更を元に戻すコマンドはJSONで書いて読み直せる。元の端子台に無かった属性は、戻した後も無いままになる。 <sub>`the_terminal_restore_command_is_plain_json`</sub>
- 消える段の端子に内外の入れ替えが残っていると、段を減らす操作は拒否される。 <sub>`decreasing_levels_is_refused_when_a_swap_names_a_vanishing_level`</sub>
- 段数の変更を元に戻すと、内外の入れ替え・ジャンパ・付属品が、端子台に無い番号を指していた項目も含めてそのまま戻る。 <sub>`undoing_a_level_change_restores_unknown_labels_exactly`</sub>
- エージェントの段数変更を巻き戻しても、後から動かした端子台の位置は残る。消える段に利用者が配線をつないでいる間は、巻き戻しは拒否される。 <sub>`reverting_a_level_change_keeps_later_edits`</sub>
- 線番の無い配線に確定の印だけが付いていた図面でも、線番の変更は元に戻せる。 <sub>`a_number_edit_on_a_wire_with_a_stray_mark_can_be_undone`</sub>
- 1つのコマンドで同じ配線の線番を2回変えても、1回のundoでコマンドの前の線番に戻る。 <sub>`undo_restores_the_first_number_when_a_wire_is_listed_twice`</sub>
- シートを複製すると、線番と一緒に確定の印も外れる。 <sub>`duplicated_wires_lose_their_fixed_marks`</sub>
- 線番の無い配線は、追加や変更で確定の印を指定しても印が付かない。 <sub>`a_wire_without_a_number_never_keeps_a_fixed_mark`</sub>
- 0個の指定は、図面を変えずに拒否される。 <sub>`inserting_zero_spares_is_refused_without_touching_the_drawing`</sub>
- 端子台に無い端子番号を挿入位置に指定すると拒否される。 <sub>`inserting_after_an_unknown_terminal_is_refused`</sub>
- 動的シンボルの極数上限を超える挿入は拒否される。 <sub>`inserting_past_the_pole_cap_is_refused`</sub>
- 端子台以外のシンボルへの予備挿入は拒否される (他の端子台系コマンドと同じ門)。 <sub>`inserting_a_spare_on_a_symbol_that_is_not_a_terminal_block_is_refused`</sub>
- 挿入した予備をundoすると、symbol_id・端子番号・位置がまとめて1回で元に戻る。 <sub>`undoing_an_inserted_spare_restores_symbol_id_numbers_and_position_together`</sub>
- 多段端子台への予備挿入は、1極につき段数ぶんの端子が増える (2段なら"9a","9b")。 <sub>`inserting_a_spare_on_a_multilevel_block_adds_one_terminal_per_level`</sub>
- `after`を省略した挿入コマンドのJSON (MCP/Link API/CLIが送れる最小形) は、末尾挿入として通る。 <sub>`the_insert_spare_terminals_command_accepts_after_omitted`</sub>
- 予備を入れた端子台へもう1つ予備を挿入する操作は、末尾でもどの端子の後ろでも通る。挿入位置を物理的なピン順ではなくチャートに出る順で数えるため。 <sub>`inserting_a_second_spare_into_the_same_block_succeeds`</sub>
- 接頭辞を付けて採番した端子台への予備挿入は、どのラベルも接頭辞を保ったまま通り、パニックしない (接頭辞付きのラベルは素の極番号として読めず、以前は番号の計算が桁溢れしていた)。 <sub>`inserting_a_spare_into_a_prefixed_block_keeps_the_prefix`</sub>
- 「予備を空き番号のまま残す」扱いは、予備を空き番号に入れ、後ろの端子の番号 (とそれを指すジャンパ) を一切変えない。 <sub>`inserting_a_spare_without_renumbering_leaves_the_following_numbers_alone`</sub>
- 「空き番号のまま残す」扱いで予備の番号が既に使われている挿入は、図面を変えずに拒否される。 <sub>`inserting_a_spare_without_renumbering_is_refused_when_the_number_is_taken`</sub>
- 予備を挿入しても既存の端子の用紙上の座標は1mmも動かない (端子台の回転・反転にかかわらず) ので、その端子に描かれていたものは動かさずに済む。 <sub>`inserting_a_spare_keeps_pin_coordinates_at_every_rotation_and_mirroring`</sub>
- シートの用紙サイズ・向きを変えても (G15)、既存のエンティティは元の座標のまま動かず、消えもしない。 <sub>`changing_sheet_paper_keeps_entity_coordinates`</sub>
- 用紙サイズの変更をundoすると、サイズと向きの両方が元へ戻る。 <sub>`undoing_a_paper_change_restores_size_and_orientation`</sub>
- 用紙を変えてもシート独自のゾーン分割はそのまま: 独自の分割数を持つシートはその分割を保つ。 <sub>`changing_paper_keeps_the_sheets_own_zone_division`</sub>
- 用紙変更をundoするとシートは元どおりになるので、そこで求めたクロスリファレンスのゾーン住所も変更前と同じゾーンを指す。 <sub>`undoing_a_paper_change_restores_the_zone_addresses`</sub>
- 存在しないシートの用紙変更は断られる。 <sub>`changing_paper_on_an_unknown_sheet_is_refused`</sub>
- `set_project_meta`はプロジェクト名と番号を1コマンドで設定し、その欄を省略すれば全シートの表題欄には触れない。 <sub>`set_project_meta_sets_name_and_number`</sub>
- `set_project_meta`は表題欄の欄(会社名・図番・表題)をプロジェクトの全シートへ1つのundo可能なコマンドで書き込む。 <sub>`set_project_meta_writes_title_block_to_every_sheet`</sub>
- `set_project_meta`のundoは、各シートがそれぞれ異なる元の値を持っていた場合でも、シートごとの元の表題欄を正しく復元する(共通の1値には戻さない)。 <sub>`undoing_set_project_meta_restores_each_sheets_own_title_block`</sub>
- 図番を変えると、同じ図番を使っていたシートはすべて新しい図番になる。 <sub>`a_shared_drawing_number_changes_on_every_sheet`</sub>
- シートが1枚だけのプロジェクトは、必ず新しい図番になる。 <sub>`a_single_sheet_takes_the_new_drawing_number`</sub>
- 独自の図番を付けたシートは、共通の図番を変えてもそのまま残る。 <sub>`a_sheet_with_its_own_drawing_number_keeps_it`</sub>
- 図番が空のシートには新しい図番が入る。 <sub>`sheets_without_a_drawing_number_receive_it`</sub>
- 図番がシートごとにすべて違うときは、図番が空のシートだけが変わる。 <sub>`with_all_different_drawing_numbers_only_empty_sheets_change`</sub>
- 2種類の図番が同じ枚数のときは、前のシートの図番を共通の図番とみなす。 <sub>`a_tie_between_drawing_numbers_follows_the_earlier_sheet`</sub>
- 図番の変更を元に戻すと、空だったシートも含めてすべて元の図番に戻る。 <sub>`undo_restores_the_drawing_numbers`</sub>
- どのシートもすでに同じ値の場合、表題欄の設定は編集に数えない。 <sub>`setting_the_same_title_block_values_adds_no_history`</sub>
- プロジェクト番号のコマンドは素のJSONで表現できるので、AI・CLI・Link APIのどこからでも送れる。 <sub>`set_project_meta_command_is_plain_json`</sub>
- 番号が無かったプロジェクトに初めて番号を付けてundoすると、空の番号ではなく「番号なし」に戻る。 <sub>`undoing_the_first_project_number_restores_the_unset_state`</sub>
- プロジェクト番号にnullを送ると未設定へ戻る(間違って付けた番号を消す手段)。 <sub>`a_null_project_number_clears_it`</sub>
- 消したプロジェクト番号をundoすると、元の番号がそのまま戻る。 <sub>`undoing_a_cleared_project_number_brings_it_back`</sub>
- コマンドからプロジェクト番号の欄を省くと、ほかの欄を変えても既にある番号はそのまま残る。 <sub>`omitting_the_project_number_leaves_it_untouched`</sub>
- FreeCAD対応付けを登録すると配線のid (部品はデバイスのid) をキーに保存され、再登録で置き換わり、解除で消える。各操作はundoで直前の一覧に戻る。 <sub>`mech_links_are_upserted_removed_and_undone`</sub>
- 要素を削除するとそのFreeCAD対応付けも解除され、ほかの要素の対応付けは残る。 <sub>`deleting_an_entity_removes_its_mech_link`</sub>
- 削除を元に戻すと要素とFreeCAD対応付けの両方が戻り、やり直すと両方がまた消える。 <sub>`undo_and_redo_of_a_delete_carry_the_mech_link`</sub>
- 要素の削除、対応付けの解除、対応付けの更新を元に戻すと、FreeCAD対応付けは一覧のどこにあったものでも元の並び順に戻る。 <sub>`undo_keeps_the_order_of_mech_links`</sub>
- FreeCAD対応付けは、素のJSON (restore_mech_link) で一覧の指定した位置へ戻せる。末尾を超える位置は末尾になり、undoで取り除かれる。 <sub>`restore_mech_link_inserts_at_the_given_place`</sub>
- すでに対応付けのある要素へFreeCAD対応付けを戻す操作は拒否され、今の対応付けが残る。 <sub>`restore_mech_link_refuses_an_object_that_is_already_linked`</sub>
- シートを削除するとその上の要素のFreeCAD対応付けも解除され、元に戻すとシートと対応付けが戻る。 <sub>`removing_a_sheet_removes_its_mech_links_and_undo_restores_them`</sub>
- 計測した電線長の書き戻しは、各配線の長さを設定して出所を「FreeCAD計測」にする1回の編集になる。何も変わらない書き戻しはundoの段を作らない。 <sub>`wire_lengths_write_back_with_their_source`</sub>
- シートに無い配線が混ざった書き戻しは何も変えない。同じ一括分の他の配線も元のままで、undoの段もできない。 <sub>`wire_lengths_write_back_is_all_or_nothing`</sub>
- シートの配線の描き方を設定すると、線の太さと「配線注記を描かない」が保存され、元に戻すと両方とも前の値に戻る。 <sub>`set_sheet_wire_style_stores_weight_and_hidden_notes_and_undoes`</sub>
- 0.18〜1.0mm の外の太さや数でない太さは断り、シートは変わらない。 <sub>`set_sheet_wire_style_refuses_a_weight_out_of_range`</sub>
- 配線の描き方を設定していないシートは、2つの設定を書き出さない。ファイルはこの設定ができる前と同じ形になる。 <sub>`an_unset_wire_style_is_not_written_to_the_file`</sub>
- block_caption が "above" でも "inside" でもないブロックは断り、図面は変わらない。 <sub>`a_block_with_an_unknown_caption_place_is_refused`</sub>
- シートの配線の描き方は、シンボルの外形の太さと鮮やかな配線の色も保存し、元に戻すと4つの値がすべて前に戻る。 <sub>`set_sheet_wire_style_stores_outline_weight_and_vivid_colours`</sub>
- 線ごとの太さが0.18〜2.0mmの外の配線は断る。破線で太さ2.0mmの配線は受け付け、2つの設定を保つ。 <sub>`a_wire_keeps_its_dash_and_weight_and_refuses_a_bad_weight`</sub>
- ペンの太さ付きの書体は0.1〜1.0mmなら受け付け、範囲の外は断る。ペンの太さはプロジェクトに保存され、元に戻すと消える。 <sub>`set_text_font_takes_a_pen_width_in_range`</sub>
- caption_layout を読めないシンボルは断り、図面は変わらない。読めるものは、ブロックに限らずどのシンボルでも受け付ける。 <sub>`a_symbol_with_a_bad_caption_layout_is_refused`</sub>
- 0.3〜3 の外の字間は、書体でも注記でも断る。範囲内の値は保存される。 <sub>`letter_spacing_is_checked_on_the_font_and_on_notes`</sub>
- シートの配線の描き方は「線番を描かない」も保存し、元に戻すと前の値に戻る。 <sub>`set_sheet_wire_style_stores_hidden_wire_numbers`</sub>
- 0.3〜3 の外の横の伸縮率は、書体でも注記でも断る。範囲内の値は保存される。 <sub>`text_stretch_is_checked_on_the_font_and_on_notes`</sub>
- SetSimCase は新しい計算ケースをプロジェクトに保存し、undo で消える。 <sub>`set_sim_case_adds_a_case_and_undo_removes_it`</sub>
- 既にあるケースの id で SetSimCase すると、その場で置き換わり、undo で元のケースに戻る。 <sub>`set_sim_case_replaces_a_case_and_undo_restores_it`</sub>
- 名前が空のケースと、ほかのケースと同じ名前のケースは断られ、何も変わらない。 <sub>`set_sim_case_refuses_empty_and_duplicate_names`</sub>
- RemoveSimCase はケースを消し、undo で同じ位置に戻す。 <sub>`remove_sim_case_and_undo_restores_the_position`</sub>
- シートのタグの行き先の書き方を設定すると保存され、シートの情報が配信され、元に戻すと前の書き方に戻る。 <sub>`set_sheet_xref_style_stores_the_style_and_undoes`</sub>
- 存在しないシートにタグの行き先の書き方を設定すると断られる。 <sub>`set_sheet_xref_style_refuses_an_unknown_sheet`</sub>
- SetSheetFrameTemplateは1枚のシートに自分の図枠テンプレートを持たせる。プロジェクトの図枠と他のシートは変わらず、undoでシートはプロジェクトの図枠へ戻る。 <sub>`set_sheet_frame_template_is_undoable`</sub>
- 空または空白だけの図枠名は「シート自身の図枠なし」として扱い、シートはプロジェクトの図枠で描かれる。 <sub>`a_blank_sheet_frame_template_means_the_project_frame`</sub>
- コマンドはJSONの snake_case の書き方名を受け取り、知らない名前は断る。 <sub>`set_sheet_xref_style_reads_json_style_names`</sub>
- サイズと尺度は1つのコマンドで変わり、patchに新しいシートが載り、undo1回で両方戻る。 <sub>`size_and_scale_change_as_one_step`</sub>
- 尺度を指定しない用紙変更は、シートの尺度を保つ。 <sub>`a_paper_change_without_a_scale_keeps_it`</sub>
- 1・2・5・10・20以外の尺度は断られ、何も変わらない。 <sub>`an_unlisted_scale_is_refused`</sub>
- 回路図シートには尺度を設定できない。 <sub>`a_schematic_sheet_takes_no_scale`</sub>
- 盤レイアウトシートを複製すると尺度も引き継ぐ。 <sub>`duplicating_a_sheet_keeps_its_scale`</sub>
- idを指定せずにシートを追加すると、エンジンが決めたidが編集の履歴に残る。 <sub>`an_added_sheet_is_recorded_with_its_id`</sub>
- idを指定してシートを追加でき、同じ一括編集の続きのコマンドでそのシートに描ける。使われているidは断る。 <sub>`a_sheet_can_be_added_with_a_chosen_id`</sub>
- 新しい端子が現れる位置に先に配線があっても、端子台の段を増やした操作は元に戻せて、やり直せる。 <sub>`adding_a_level_next_to_a_wire_can_be_undone`</sub>
- 開いたファイルのシートの図枠名が空文字でも、図枠の変更は元に戻せて、空文字のまま戻る。 <sub>`undo_restores_a_blank_sheet_frame_name`</sub>
- エージェントのターンを戻すと、利用者がそのあと消した要素を指す注記が戻ってしまう場合は、巻き戻しを断り何も変えない。 <sub>`a_revert_that_would_leave_a_leader_without_its_target_is_refused`</sub>
- 巻き戻しの前から引き出し先が無かった注記は、巻き戻しを断る理由にしない。 <sub>`a_revert_accepts_a_leader_that_had_already_lost_its_target`</sub>
- グリッドから外れた要素を動かして元に戻すと、どれだけ遠くへ動かしても、座標は元の値にぴったり戻る。 <sub>`undoing_a_move_restores_the_exact_coordinates`</sub>
- 移動を戻す内部用のコマンドを外部から通常の編集として送っても、要素が動くだけで、中身は書き換わらない。 <sub>`the_move_restoring_command_cannot_replace_contents_from_outside`</sub>
- グリッドから外れた端子台の段数を変えて元に戻すと、端子台は元の位置にぴったり戻る。 <sub>`undoing_a_level_change_restores_the_exact_position`</sub>
- エージェントの移動を巻き戻すと、同じ距離だけ戻る。利用者がそのあと変えた色や、そのあとの移動は残る。 <sub>`reverting_a_move_keeps_later_edits_of_the_same_part`</sub>
- 1回の編集で同じ配線や盤の部品を2回指定しても、元に戻すと編集前の値に戻る。 <sub>`an_edit_that_names_one_object_twice_undoes_to_the_first_value`</sub>
- エージェントが削除した計算ケースと同じ名前のケースを利用者がそのあと作っていたら、削除の巻き戻しは断り、何も変えない。 <sub>`a_revert_that_would_repeat_a_study_case_name_is_refused`</sub>
- 外部から送られたシートのidがUUIDでないときと、すべて0のUUIDのときは断り、シートを追加しない。 <sub>`a_malformed_sheet_id_is_refused`</sub>
- 自動で作った多数の編集 (1つずつ・まとめて・元に戻す・やり直す・巻き戻す) のあいだ、patchだけを当てた写しは、図面も機器表も元と同じになる。 <sub>`patches_alone_keep_a_copy_of_the_drawing_and_its_devices_in_step`</sub>
- 自動で作った多数の編集の並び (一部はエージェントの編集として巻き戻す) のあいだ、参照記号のあるシンボルは同じタグの機器を指し続け、部品の無い空の機器は残らない。 <sub>`generated_edit_series_with_reverts_keep_the_device_table_consistent`</sub>
- 自動で作った多数の編集の並びで、undoは毎回その編集の前の図面を、redoは後の図面を、idまで同じに戻す。最初まで戻して最後まで進められる。 <sub>`generated_edit_series_undo_to_the_start_and_redo_to_the_end`</sub>
- 自動で作った多数のまとめた編集を最後のコマンドで失敗させても、図面は編集の前と同じになる (写しから戻す場合も、コマンドを取り消して戻す場合も)。 <sub>`generated_batches_that_fail_leave_the_drawing_as_before`</sub>
- 自動で作った多数の図面で、まとめた編集がどの位置でどの理由で失敗しても、元に戻す操作が途中で失敗しても、1つの編集が断られても、図面は前とまったく同じになる。 <sub>`any_failure_leaves_a_generated_drawing_as_before`</sub>

### conn

- 配置比較用の複製シートは実シートに含まれず、残りのシートのシート番号は変わらない。 <sub>`real_sheets_skip_layout_comparison_copies`</sub>
- 端子番号を振り直した端子台の端子は、新しい端子番号で表記される。 <sub>`a_renumbered_terminal_is_written_with_its_new_number`</sub>
- 振り直しの無い端子台とその他のシンボルは、シンボルのピン番号のまま表記される。 <sub>`pins_without_an_override_keep_their_number`</sub>
- 極番号を持つプラグ・ソケットは、ピン番号の代わりに極番号で表記される。 <sub>`a_plug_with_a_pole_number_is_written_with_the_pole`</sub>
- シート上の端子は「参照記号:端子」で表記され、振り直した端子番号が使われる。見つからないシンボルはピン番号のままになる。 <sub>`pin_ref_joins_reference_and_label`</sub>

### connection_tests

- 1本の配線でつながる2つの端子は接続1件になり、その配線の線色・線径・長さを持つ。 <sub>`two_terminals_give_one_connection_with_the_wire_data`</sub>
- T字でつながる3端子は接続2件になる。まっすぐの配線の先を先につなぎ、分岐はその後ろにつなぐ。 <sub>`a_t_junction_chains_the_trunk_and_then_the_branch`</sub>
- 1つのネットのn端子は接続n-1件になり、どの端子もどれかの接続に載る。 <sub>`n_terminals_give_n_minus_one_connections`</sub>
- 別のシートの端子は同じラベルで1つの接続になり、両方のシートの配線がその接続の配線になる。 <sub>`a_label_joins_terminals_across_sheets`</sub>
- ピンに置いたラベルだけでつながる端子も接続になる。描いた配線は無い。 <sub>`labels_on_pins_alone_make_a_connection_without_a_wire`</sub>
- 端子台の端子の左右は別の端点で、接続の表はそこを通り抜けてつながない。 <sub>`a_strip_terminal_splits_the_net_into_its_two_sides`</sub>
- 端子台の端子を通り抜ける1本の配線は、左右それぞれの接続2件になり、端子の中の部分は配線に数えない。 <sub>`a_wire_through_a_strip_terminal_is_one_connection_per_side`</sub>
- 端子台の渡りは配線ではない別の種類の接続で、2つの端子の配線を1つにつなげない。 <sub>`a_jumper_is_a_connection_but_not_a_wire`</sub>
- 重ねて置いた端子どうしは、配線の無い直接の接続になる。 <sub>`stacked_pins_are_a_direct_connection`</sub>
- すでにつながっている2端子の間の2本目の配線は、接続に載らない配線として残る (消えない)。 <sub>`a_second_wire_between_the_same_terminals_stays_listed`</sub>
- 端子1つにしか届かない配線は、接続に載らない配線になり、その端子と端のラベル名を持つ。 <sub>`a_wire_to_a_lone_label_is_open`</sub>
- 1つの接続の配線で線色や線径が違うときは、すべて残る (帳票に並べて書き、検証が知らせる)。 <sub>`mixed_colours_and_sizes_on_the_way_are_all_kept`</sub>
- ピン番号が同じ2つのリレー接点は別の端子として数え、どれも消えない。 <sub>`relay_contacts_with_the_same_pin_number_are_not_merged`</sub>
- 2枚のシートに描いた同じPLCの端子は、1つの端子として数える。 <sub>`the_same_terminal_drawn_twice_is_one_end`</sub>
- ピンからピンへ直接着くケーブルの芯は、その芯の接続1件になり、芯の色とケーブル名を持つ。 <sub>`a_cable_core_from_pin_to_pin_is_a_connection`</sub>
- ケーブルの芯に記録した長さは、長さをケーブルが持つので、分岐の配線には加えない。 <sub>`a_length_recorded_for_a_core_is_not_given_to_its_breakout_wires`</sub>
- 端が配線に分かれた芯は、端子から端子への接続1件になり、分岐の配線もその接続に含まれる。 <sub>`a_core_with_breakout_wires_is_one_connection`</sub>
- 片端が未設定の芯は、端子1つを持つ接続に載らない芯として残る。 <sub>`a_core_with_one_end_is_open`</sub>
- 「ポートのラベル.接点」と書いたラベルは、別のシートのポートのその接点につながる。 <sub>`a_dotted_label_reaches_the_contact_of_a_port`</sub>
- プロジェクトのネットで他の端子と一緒の端子は必ず接続に載り、接続が2つのネットをまたぐことはない。 <sub>`the_table_agrees_with_the_project_netlist`</sub>
- 部品4,800・配線38,000の図面で接続の表を作る時間を測る (手で実行する: `--release` と `--ignored`)。 <sub>`measure_the_table_of_a_large_drawing`</sub>
- 1つの接続の配線で線色や線径が違うと、検証が両端の端子の名前を挙げて警告する。 <sub>`the_check_reports_mixed_wires_on_one_connection`</sub>
- 太い配線から細い配線を分岐した場合、分岐の接続の線色と線径は、細い配線のものだけになる。 <sub>`a_thin_tap_off_a_thick_wire_keeps_its_own_colour_and_size`</sub>
- 幹の配線が分かれ道で別の色に変わる場合は、幹の接続に両方の色が残り、描いた色が帳票から消えることはない。 <sub>`a_colour_change_at_a_branch_point_is_not_lost`</sub>
- 読み順で最初の端子が細い分岐の側にあり、太い配線が他の2端子の間を通る場合は、それぞれの接続が自分の線径だけを持ち、知らせは出ない。 <sub>`a_tap_that_comes_first_does_not_take_the_thick_wire`</sub>
- 同じ線色を日本語と英語で書いた配線は、線色の食い違いに数えない。 <sub>`one_colour_written_in_two_languages_is_not_a_conflict`</sub>
- ケーブルの芯の端は2つなので、分岐の配線の先が2つの端子に分かれていても、芯の接続は1件だけで、もう1件はその2つの端子をつなぐ。 <sub>`a_core_is_never_on_two_connections`</sub>
- ラベルより描いた配線を先にたどるので、シートの端子は同じシートの中でつながり、次のシートへ渡る接続は1件だけになる。 <sub>`a_label_to_another_sheet_comes_after_the_drawn_wires`</sub>
- すでに接続に使われている配線は、その余った端から別の配線が宙に伸びていても、もう一度は出ない。 <sub>`a_wire_on_a_connection_is_not_listed_as_open_too`</sub>
- 別の配線の途中から出て、どこにも着かない配線は、つながっている一番近い端子の名前が付き、図面で探せる。 <sub>`a_dangling_branch_names_the_nearest_terminal`</sub>
- かみ合うプラグとソケットは別のネットのままで、表は極ごとに、配線ではない内部の接続で2つを結ぶ。 <sub>`mated_connectors_are_linked_pole_by_pole`</sub>
- 部品や配線の内部のidがすべて変わっても、接続の組み合わせと配線の割り当ては変わらない。 <sub>`the_table_does_not_depend_on_internal_ids`</sub>
- 端子に着く配線は1本の接続になり、線番・電線の仕様・反対側の接続先が分かる。 <sub>`a_wire_ending_on_the_pin_leads_to_its_other_end`</sub>
- 配線の途中にある端子は、その配線の両方の端につながる。 <sub>`a_pin_in_the_middle_of_a_wire_leads_to_both_ends`</sub>
- 端子に直接着くケーブルの芯は、配線が描かれていなくても、芯の反対側への接続になる。 <sub>`a_cable_core_landing_on_the_pin_leads_to_its_other_end`</sub>
- 芯の反対側が配線に分かれている場合は、その配線の先が接続先になり、その配線の線番が使われる。 <sub>`a_core_with_a_breakout_wire_takes_its_destination_and_number_from_the_wire`</sub>
- 接続点が2つある端子では、芯は端が指定する方の接続点でだけ見つかる。 <sub>`a_core_is_found_only_at_its_own_connection_point`</sub>
- 端子の片側を通ってもう片側で終わる配線は、来た側だけに載り、その端子自身は接続先に出ない。 <sub>`a_terminal_is_never_its_own_destination`</sub>
- ケーブルの芯から分かれた配線が着く端子では、芯の反対側が接続先になり、芯とケーブルの名前も分かる。 <sub>`a_breakout_wire_leads_through_the_core_to_its_other_end`</sub>
- 芯の両側が配線に分かれている場合は、もう片方の配線の先の端子が接続先になる。 <sub>`a_core_with_wires_at_both_ends_leads_from_terminal_to_terminal`</sub>
- 同じ位置に重ねた2つの端子は、配線が無くても互いの接続先になる。線番・線色・線径は無い。 <sub>`a_pin_stacked_on_another_pin_leads_to_that_pin`</sub>
- 近くにあっても同じ位置にない端子どうしは、接続先にならない。 <sub>`a_pin_next_to_another_pin_is_not_connected`</sub>
- 配線と他の部品の端子の両方が重なっている端子は、配線の反対側と、重なった端子の両方につながる。 <sub>`a_stacked_pin_with_a_wire_leads_to_both`</sub>
- 同じ端子を同じ位置に2回描いても、その端子自身は接続先に出ない。 <sub>`a_terminal_drawn_twice_on_one_point_is_not_its_own_destination`</sub>
- 接地の印に直接重ねた端子は、印のネット名が接続先になる。 <sub>`a_pin_on_a_ground_mark_leads_to_its_net_name`</sub>
- 配線が無くラベルだけでつながる端子台の端子は、端子台チャートで予備にならず、別のシートの端子が相手として出る。 <sub>`a_strip_terminal_joined_only_by_a_label_is_not_spare`</sub>
- 多くのランダムな図で、どのネットの接続もそのネットの端子をちょうど1本の木でつなぎ、描いた配線はすべてどこかに出る。 <sub>`every_net_of_random_drawings_is_spanned_exactly_once`</sub>
- 端子台、渡り、接地の印、ラベル、2種類のケーブルがあるランダムな図でも、接続の表でつながる端子は図面のネットとちょうど一致し、輪はなく、どの線色も芯も必ず出る。 <sub>`random_drawings_with_strips_and_cables_match_the_nets`</sub>
- 内部のidがすべて変わっても、図面を保存して開き直しても、関係のない部品を足したり動かしたりしても、電線リストは変わらない。 <sub>`the_wire_list_of_random_drawings_is_stable`</sub>
- 接続の一覧の行の順は、渡りを含めて、内部のidに左右されない。 <sub>`the_connection_list_order_does_not_depend_on_ids`</sub>
- 渡りの接続は、内部のidに関係なく、表の端子の順に並ぶ。 <sub>`jumpers_follow_the_order_of_their_terminals`</sub>
- 接続がなくなった保存データは、端子の番号の順に並べて一覧にする (R2はR10より前)。 <sub>`orphaned_data_is_listed_in_the_natural_order_of_its_terminals`</sub>
- 端子の表記が同じ (参照記号が空か重複の) 保存データは、内部のidに関係なく、シートと位置の順に並べる。 <sub>`orphaned_data_with_equal_names_is_listed_by_position`</sub>

### connector

- コネクタの種類はどれも snake_case の名前 (usb_a_f … jst_xh_f) で読め、まとめて描くのは端子台と JST だけで、シリーズ名を持つのは JST だけ。 <sub>`every_connector_kind_has_its_json_name`</sub>
- 同じ種類で同じ名前 (どちらも名前なしを含む) の端子台・JST のピンが続けば1つのコネクタになり、名前・種類が違うか間に別のピンがあれば別のコネクタになる。USB などはいつも1本で1つ。 <sub>`consecutive_pins_with_the_same_kind_and_name_form_one_connector`</sub>
- JST のコネクタには名前とシリーズ (「J3 PH」、名前が無ければ「XH」だけ)、端子台には名前を書き、名前の無い端子台と USB の口には何も書かない。 <sub>`group_labels_name_the_connector_and_its_series`</sub>
- 左辺では、どのコネクタの絵も仕様の図そのものになる: メスは辺にまたがる白い口、オスは内側の枠と外へ出る黒い差し込み、端子台と JST の本体はピンをまたいで1つ。 <sub>`every_picture_matches_the_spec_on_the_left_side`</sub>
- 辺ごとの絵の座標は右辺の座標を時計回りに回したもので、ローカルの点はその辺の向きに写り、弧は時計回りの振れ幅を保つ。 <sub>`side_frames_are_turns_of_the_right_side_frame`</sub>
- どの辺でも、絵は決まった枠 (辺の内側1.5mmから外側2.5mm、辺に沿って両端のピンから2mm) の外へ出ない。 <sub>`every_picture_stays_inside_its_envelope`</sub>
- USB-C メスの口は、どの辺でも、ブロックをどう回転・ミラーしても閉じた角丸の穴のまま: 弧の端は口の直線の端に合い、弧は外へふくらむ。 <sub>`the_usb_c_opening_stays_closed_at_every_rotation_and_mirror`</sub>

### contact_short

- 正転と逆転の接触器は、どちらか一方を開いた2つの状態に分けます。 <sub>`one_pair_gives_two_states`</sub>
- 1つだけしか閉じてはいけない3つの接触器は、1つずつ閉じた3つの状態に分けます。 <sub>`three_exclusive_contactors_give_three_states`</sub>
- 互いに関係のない5組の正転・逆転は6つの状態で足り、どの接触器もどれかの状態で閉じています。 <sub>`independent_pairs_do_not_multiply`</sub>
- 手で操作するスイッチが手前に2つあっても閉じたままにし、どの接触器もどれかの状態で閉じています。 <sub>`pairs_behind_switches_split_only_by_their_contactors`</sub>
- 参照記号は番号の順に選ぶので、K10 より先に K2 を開きます。 <sub>`references_are_taken_in_number_order`</sub>
- 状態の数が上限の16に達すると、閉じた状態を計算しない接触器を挙げます。 <sub>`contactors_beyond_the_limit_are_listed`</sub>
- 1つの機器が閉じるだけで起きる短絡と、接点を通らない短絡は、分けません。 <sub>`a_short_through_one_device_is_not_split`</sub>
- 2つの機器を通る短絡が別にあっても、1つの機器だけで起きる短絡を見つけ、分けません。 <sub>`a_one_device_short_is_found_among_others`</sub>
- 別々の機器のb接点は何も動いていないとき同時に閉じているので、それらを通る短絡は分けません。 <sub>`a_short_at_rest_is_not_split`</sub>
- 1つの機器のa接点とb接点は同時に閉じないので、その機器を開いた状態だけになります。 <sub>`a_make_and_break_pair_of_one_device_is_opened`</sub>
- 参照記号のない接点は区別できないので、その短絡は分けられないものとして返します。 <sub>`contacts_without_a_reference_are_undecided`</sub>
- 図面の短絡がある電源と別の電源は、それぞれ分けて調べます。 <sub>`supplies_are_examined_one_by_one`</sub>
- 配線と閉じた接点でつながる節点だけを、つながっていると判定します。 <sub>`connected_follows_wires_and_contacts`</sub>

### derived

- 図面の範囲の中では、接続の表とプロジェクトのネットリストは1回だけ作られ、あとは使い回される。 <sub>`tables_are_built_once_for_the_scoped_drawing`</sub>
- 範囲の中でも、別の図面の表は毎回作り直し、覚えた表を返さない。 <sub>`another_drawing_never_gets_the_remembered_tables`</sub>
- 線番のプロパティと採番の画面が使うネットは、何度問い合わせても、1つの版の図面で1回だけ調べる。 <sub>`the_nets_of_the_wire_number_screens_are_built_once`</sub>
- 範囲の外や、パニックで終わった範囲の後では、毎回その場で表を作る。 <sub>`nothing_is_remembered_outside_a_scope`</sub>
- 接続の表と図面全体のネットリストは、範囲の中でも外でも同じ内容になる。 <sub>`scoped_results_match_unscoped_ones`</sub>

### device_function_tests

- 接点構成のあるリレーは、接点ごとに別の端子番号 (13-14、23-24、31-32) になります。 <sub>`each_contact_takes_its_own_terminals`</sub>
- 接点の追加・移動・削除をしても、ほかの接点の番号は変わらず、元に戻すと元の番号になります。 <sub>`other_contacts_keep_their_numbers`</sub>
- 部品の接点の数を超えた接点には番号を作らず、シンボルのピン番号のままにして指摘します。 <sub>`a_contact_beyond_the_part_gets_no_number`</sub>
- 接点構成も部品の端子の定義も無いリレーは、これまでと同じピン番号のままです。 <sub>`a_relay_without_a_template_is_unchanged`</sub>
- 接点を描いたあとで接点構成を入れると、接点表に出ていた番号がそのまま端子番号になります。 <sub>`a_configuration_added_later_keeps_the_contact_map_numbers`</sub>
- 機能の無いファイルを開くと読み順の番号が入り、もう一度開いても変わりません。 <sub>`loading_a_file_without_functions_keeps_the_reading_order`</sub>
- c接点の極は、a接点として描くと共通とa側の端子、c接点として描くと3端子を使います。 <sub>`a_changeover_pole_serves_make_and_changeover_contacts`</sub>
- 貼り付けた接点は次の空いた極になり、元の接点の番号は変わりません。 <sub>`a_pasted_contact_takes_the_next_free_pole`</sub>
- 接点の参照記号をほかのリレーに変えると移った先の極になり、端子の定義が無いリレーでは番号が無くなります。 <sub>`a_contact_moved_to_another_relay_takes_a_pole_there`</sub>
- 機器と機能の項目を落として送り返す利用側の編集でも、端子番号は変わりません。 <sub>`a_client_that_drops_the_link_keeps_the_terminals`</sub>
- 整え案のシートの接点は元と同じ番号になり、極を使いません。 <sub>`a_comparison_sheet_uses_no_pole`</sub>
- 部品の端子の定義にある番号は、電磁接触器の主接点も含めてそのまま使います。 <sub>`part_terminals_are_used_as_written`</sub>
- 読み取れない端子の定義は使わずに指摘します。 <sub>`an_unreadable_part_template_is_reported`</sub>
- 手で指定した端子番号は自動の番号より優先し、元に戻すと自動の番号に戻ります。 <sub>`manual_functions_replace_derived_ones_and_undo`</sub>
- 使っている機能を取り除く指定や、鍵の重なる指定は断ります。 <sub>`a_function_list_that_drops_a_used_function_is_refused`</sub>
- 接点は空いた極へ移せます。ほかの接点が使っている極は、空けるまで断ります。 <sub>`a_contact_moves_to_a_free_pole`</sub>
- 電線リストは接点ごとの端子番号で端を書き、ネットは変わりません。 <sub>`the_wire_list_prints_the_terminals`</sub>
- ピンは端子番号で指定でき、同じリレーの接点を区別できる。 <sub>`a_pin_is_found_by_its_terminal_number`</sub>
- 複数の接点に当たる古いピン指定は、代わりに指定する端子番号を挙げて断る。 <sub>`an_ambiguous_old_pin_key_names_the_terminals`</sub>
- ほかのプログラムへ渡すネットの一覧は、シンボルのピン番号に端子番号を添える。ネットのまとまりは変わらない。 <sub>`the_netlist_names_the_terminals`</sub>
- 未接続のピンの指摘は、帳票に出る端子番号を挙げる。 <sub>`the_unconnected_pin_finding_names_the_terminals`</sub>
- 空の機能の一覧を指定すると、部品から作る一覧に戻る。 <sub>`an_empty_function_list_returns_to_the_derived_one`</sub>
- デバイスの一覧は、帳票と同じ端子番号で機能を表示する。部品独自のコイル端子も同じ。 <sub>`the_device_list_shows_the_terminals_of_the_reports`</sub>
- コイルを削除して貼り直しても、図面のどの順に並んでいても、接点の端子番号は元のままです。 <sub>`contacts_keep_their_terminals_while_the_coil_is_away`</sub>
- どの編集のあとも、元に戻してやり直しても、保存して開き直しても、端子番号は同じです。 <sub>`undo_redo_and_reopening_give_the_same_terminals`</sub>
- 以前の図面の端子番号は、接点の位置で決まり、内部のidには左右されません。 <sub>`the_terminals_do_not_depend_on_ids`</sub>
- 用紙の左の外に描いた接点も、接点表と同じ順に数えます。 <sub>`contacts_at_negative_positions_follow_the_contact_table_order`</sub>
- a接点をb接点に変えるとb接点の端子になり、a接点に戻すと元の番号になります。 <sub>`a_contact_changed_to_another_kind_takes_a_pole_of_that_kind`</sub>
- 接点構成を増やしても使用中の番号は変わりません。減らすと、超えた接点だけが番号を失います。 <sub>`changing_the_configuration_keeps_the_numbers_that_still_exist`</sub>
- 接点構成を超えた接点があっても、収まっている接点の番号は接点表に出ていた番号のままです。 <sub>`an_overflow_does_not_shift_the_other_contacts`</sub>
- c接点は、a接点やb接点がc接点の極を借りるより先に極を取ります。 <sub>`changeover_contacts_come_before_borrowed_poles`</sub>
- c接点の極をa接点やb接点として描くと、その極の共通端子を印字します。 <sub>`a_borrowed_changeover_pole_prints_its_own_common_terminal`</sub>
- a接点が借りていたc接点の極は、a接点を削除するとc接点に使えます。 <sub>`a_borrowed_pole_returns_to_a_changeover_pole`</sub>
- 部品を変えると、接点は新しい部品の同じ順番の極に移ります。 <sub>`changing_the_part_keeps_the_order_of_the_poles`</sub>
- 同じ端子を2回書いた端子の定義は使いません。2つの接点が同じ番号になることはありません。 <sub>`repeated_terminals_are_refused`</sub>
- 検証は、接点構成から作った端子番号を使うリレーを挙げます。部品の端子の定義があるリレーは挙げません。 <sub>`generated_terminals_are_reported`</sub>
- シートを複製すると別のリレーになり、元の接点の端子番号は変わりません。 <sub>`a_duplicated_sheet_has_its_own_poles`</sub>
- 整え案を採用しても破棄しても、図面の端子番号は変わりません。 <sub>`adopting_or_discarding_a_comparison_sheet_keeps_the_terminals`</sub>
- 同じ参照記号のリレーが2台になっても、接点表の端子は図面のピンの番号と一致します。 <sub>`the_contact_table_agrees_with_the_pins_when_a_reference_is_shared`</sub>
- ある接点のシンボルのピン番号が、別のシンボルの実際の端子番号でもあるときは断り、使える指定を挙げます。 <sub>`a_pin_that_is_also_a_real_terminal_is_refused`</sub>
- シンボルのピン番号と実際の端子番号が入れ替わっているときは、黙って選ばずに指定し直しを求めます。 <sub>`swapped_terminals_ask_for_a_choice`</sub>
- ネットの一覧とピンの一覧は、シンボルのピン番号と違うときだけ端子番号を添えます。 <sub>`a_terminal_equal_to_the_pin_is_not_repeated`</sub>
- c接点の極に置いたa接点は、極を増やしても同じ極のままです。 <sub>`a_make_contact_on_a_changeover_pole_keeps_it`</sub>
- 以前の図面を開いても、接点表の端子はどの組み合わせでも元のままです。接点構成を超えた接点だけが番号を失います。 <sub>`an_old_drawing_keeps_its_contact_table`</sub>
- 検証、配線、シミュレーションのメッセージは、シンボルのピン番号ではなく、図面に印字した端子番号で書きます。 <sub>`messages_name_the_printed_terminal`</sub>
- ポートにつないだ接点の警告も、印字した端子番号で書きます。 <sub>`the_port_warning_names_the_printed_terminal`</sub>

### electrical_tests

- 接頭語と単位を付けた数値は、項目の基本の単位の値として読み取ります。 <sub>`input_with_prefix_and_unit_is_read`</sub>
- 「3P 20A」のように数が複数ある文字は、推測せずに形式のエラーにします。 <sub>`input_with_several_numbers_is_refused`</sub>
- 別の量の単位を付けた値は、単位のエラーにします。 <sub>`input_with_another_unit_is_refused`</sub>
- 負の値、100%を超える割合、小数の極数は、範囲のエラーにします。 <sub>`input_out_of_range_is_refused`</sub>
- 値は、単位と m・k の接頭語を付けて表示します。 <sub>`values_are_shown_with_their_unit`</sub>
- 入力した値は単位を換算して機器に保存し、元に戻すと消えます。 <sub>`an_entered_value_is_stored_on_the_device_and_undone`</sub>
- 読み取れない入力は、何も変えずにエラーにします。 <sub>`an_unreadable_entry_changes_nothing`</sub>
- 値を入力すると、同じ項目の以前の属性は取り除き (属性が入力を隠さないように)、元に戻すと両方戻ります。 <sub>`an_entry_replaces_the_older_attribute`</sub>
- 入力した値を消すと、部品DBの値に戻ります。 <sub>`removing_an_entry_returns_to_the_part_value`</sub>
- Link API・MCP・CLI が書いた属性は、入力値と部品DBの値より優先します。 <sub>`an_attribute_is_stronger_than_the_stored_values`</sub>
- 消費電力と電圧だけの直流の負荷は、割り算した電流で計算します。 <sub>`a_dc_load_current_comes_from_power_and_voltage`</sub>
- 交流の負荷は、交流を計算しないため消費電力から電流を作りません。 <sub>`an_ac_load_current_is_not_derived`</sub>
- 参照記号を変えて複製した部品には、元の部品で入力した値を引き継ぎます。 <sub>`a_copy_keeps_the_entered_values`</sub>
- 電気の設定はコマンドで保存し、範囲外は断り、元に戻せます。 <sub>`electrical_settings_are_stored_and_undone`</sub>
- 既定の設定は、図面のファイルに書きません。 <sub>`default_settings_are_not_saved`</sub>
- 画面には値の出所を示し、部品DBと違う値を入力したときは部品DBの値も示します。 <sub>`the_view_names_the_source_of_each_value`</sub>
- 読み取れない以前の値は文字のまま示し、項目は未設定にします。 <sub>`the_view_keeps_an_unreadable_old_value`</sub>
- 読み取れない下書きには、適用の前に理由を示します。 <sub>`the_view_reports_a_bad_draft`</sub>
- 端子台と、参照記号のない部品には、電気特性を表示しません。 <sub>`parts_without_an_electrical_role_have_no_view`</sub>
- 同じ役割の部品を複数選ぶと、違う値は「複数の値」になり、役割が違うと表示しません。 <sub>`several_parts_share_one_view`</sub>
- 以前の図面を開くと、読み取れる定格の属性は機器へ移し、読み取れないものは残して、確認する値を知らせます。 <sub>`migration_moves_readable_values_and_lists_the_rest`</sub>
- 旧形式の図面を変換したとき、読み方が変わった値は「変更」、読み取れない値は「要確認」として知らせる。 <sub>`the_conversion_list_separates_changes_from_values_to_check`</sub>
- 誤って同じ参照記号を付けた2つの部品は別の機器のままで、それぞれの値を移します。 <sub>`migration_keeps_each_duplicate_value`</sub>
- 交流の電圧の属性は、交流の印が失われないように移しません。 <sub>`migration_keeps_an_ac_voltage_as_text`</sub>
- 意味の変わる変換をした図面は、保存すると古いファイルの写しを残します。 <sub>`saving_a_migrated_drawing_keeps_the_old_file`</sub>
- 前の版の部品DBは、写しを残して定格の列を足し、以前の列から型付きの定格を読み取ります。 <sub>`an_older_parts_database_reads_typed_ratings`</sub>
- コピーやマクロに登録した部品は、入力した値を持って行くので、貼り付けても値を失いません。 <sub>`a_macro_carries_the_entered_values`</sub>
- 形式37の図面ファイルは、読み取れる定格を機器へ移し、残りを確認の対象として知らせて開きます。 <sub>`a_format_37_file_is_migrated`</sub>
- 電源の種類のような選択肢に数は入力できず、空の文字も保存しません。 <sub>`a_choice_refuses_a_number_and_text_must_not_be_empty`</sub>
- 小数や桁区切りのコンマ、単位を共有する値、電流の「%」は断り、全角の数字は読み取ります。 <sub>`input_is_never_partly_read`</sub>
- 属性に書いた動作電圧は、画面の表示と計算で同じ値になります。 <sub>`the_panel_and_the_calculation_read_the_same_pickup`</sub>
- 値の欄の「24V 5W」は電圧と電力として表示し、電圧を入力するとその電力と合わせて計算します。 <sub>`the_power_in_the_value_field_is_shown_and_used`</sub>
- 抵抗器の値の欄の抵抗値は、「Ω」を省いても表示します。 <sub>`the_resistance_comes_from_the_value_field`</sub>
- 値の欄の型番は、読み取れなかった以前の値としては表示しません。 <sub>`a_part_number_is_not_an_old_value`</sub>
- 選択した部品で値が違うときは、最初の部品の値を表示しません。 <sub>`a_mixed_value_shows_no_text`</sub>
- 接点を残してコイルの参照記号だけを変えても入力した値は残り、元に戻すと図面は完全に元どおりになります。 <sub>`a_renamed_coil_keeps_its_entered_values`</sub>
- シートを複製しても、部品に入力した値は残ります。 <sub>`a_duplicated_sheet_keeps_the_entered_values`</sub>
- 複製が持って行く値は、%、Hz、桁の多い値も含めて、同じ値に戻ります。 <sub>`carried_values_are_read_back_exactly`</sub>
- 以前の図面を開くと、定格電流が部品DBの値か入力した値かを区別できず、「入力」の値として残すことを知らせます。 <sub>`migration_says_when_the_source_is_unknown`</sub>
- 以前の版が直流として計算していた交流の電源は、図面を開いたときに知らせます。 <sub>`migration_lists_ac_supplies`</sub>
- 読み取れない値は件数にかかわらず全部知らせ、保存して開き直すと何も知らせません。 <sub>`migration_lists_every_unreadable_value_once`</sub>
- 読み取れない定格を持つ部品の登録は断って何も変えず、読み取れる文字は数として登録します。 <sub>`registering_a_part_checks_its_ratings`</sub>
- 部品DBの負荷の交流の電圧は、直流の電圧として電流の計算に使いません。 <sub>`an_ac_part_voltage_gives_no_dc_current`</sub>
- 部品から写した定格に読み取れない項目があっても、ほかの項目は使います。 <sub>`one_bad_part_rating_does_not_hide_the_others`</sub>
- 既にある機器の参照記号に変えたコイルは、その機器の値を上書きせず、ない項目だけを足します。 <sub>`joining_a_device_does_not_overwrite_its_values`</sub>
- 電気の設定の画面が読む値は、検証が使う許容電流の表と、既定の設定と同じになる。 <sub>`the_reference_values_come_from_the_tables_in_use`</sub>

### english_text_tests

- 英語の指摘は、つながっていない端が1つなら "1 end"、2つなら "2 ends" と書きます。 <sub>`loose_wire_ends_are_counted_in_singular_and_plural`</sub>
- 英語のケーブルの芯の指摘は、1本なら "Core ... is"、複数なら "Cores ... are" と書きます。 <sub>`cable_cores_are_named_in_singular_and_plural`</sub>
- 接続順を使えない理由の英語は、端子が1つか複数かに合った動詞で書きます。 <sub>`order_reasons_agree_with_the_number_of_terminals`</sub>
- 英語の文章は、"Electrical ratings"、"power mark"、"color" など、英語の画面と同じ用語を使います。 <sub>`english_messages_use_the_words_of_the_screen`</sub>

### 図枠テンプレート (プロットフレーム)

- ロゴが隣のPNGを指すテンプレートは、画像がdata URIとして読み込まれた状態で一覧に出る。 <sub>`a_logo_png_next_to_the_template_is_loaded`</sub>
- ロゴが無い・大きすぎる・知らない種類のときも、テンプレートは画像無しで一覧に出る。 <sub>`an_unusable_logo_leaves_the_template_listed_without_an_image`</sub>
- JPEGのロゴはimage/jpegの種類で読み込まれる。 <sub>`a_jpeg_logo_is_loaded_with_the_jpeg_type`</sub>
- 拡張子が大文字のロゴ画像 (LOGO.PNG) も受け付ける。 <sub>`an_upper_case_logo_extension_is_accepted`</sub>
- テンプレートの保存では、読み込んだ画像も同梱フラグもファイルへ書かない。 <sub>`saving_does_not_write_the_loaded_image`</sub>
- 表題欄の自由な欄は、テンプレートが`{field.名前}`でバインドした場所に印字される。設定の無い名前は何も出ない。 <sub>`free_fields_resolve_through_field_binds`</sub>
- 同梱の図枠テンプレートは「JIS A3 横」「JIS A4 縦」の2種がこの順で並び、英語名と日本語名を持ち、どちらも定義として正しい。 <sub>`the_two_bundled_frame_templates_are_listed_in_both_languages`</sub>
- リソースのディレクトリが無い環境でも、ビルドへ埋め込んだ同梱図枠が使える。 <sub>`frame_templates_are_available_without_the_resource_directory`</sub>
- jis-a3テンプレートは現行のJIS図枠をそのまま表す: マージン10mm、ゾーンは4×6で列が数字・行が英字、表題欄は右下基準の120×32mm。 <sub>`the_jis_a3_template_describes_the_current_jis_frame`</sub>
- jis-a4-portraitテンプレートは210×297の図枠で、表題欄のセル構成はjis-a3と同じまま幅だけ110mmへ詰めてあり、改訂欄の列幅の合計も表題欄の幅と一致する。 <sub>`the_a4_portrait_template_narrows_the_same_title_block`</sub>
- 説明書きのバインドはすべて値になる: プロジェクト名・シート番号/総数・シート名・最新改訂・表題欄の全欄・{date}/{scale}/{designer}/{approver}の別名。 <sub>`every_documented_bind_resolves_to_its_value`</sub>
- {rev.latest}は保存されたRev欄ではなく、最新の改訂行の記号に追従する。 <sub>`the_latest_revision_bind_follows_the_revision_table`</sub>
- 知らないバインドはエラーではなく空文字になる(テンプレートに書き間違いがあっても図面は出せる)。 <sub>`an_unknown_bind_becomes_an_empty_string`</sub>
- バインドの無い文字はそのまま出て、閉じ括弧の無い「{」は行の残りを飲み込まずそのまま残る。 <sub>`plain_text_and_unclosed_braces_are_left_alone`</sub>
- シート単体では「1枚中1枚目・プロジェクト名は空」として解決され、プロジェクトの中では実際の位置が入る。 <sub>`a_lone_sheet_is_bound_as_sheet_one_of_one`</sub>
- プロジェクトの外 (シート単体) ではプロジェクト番号のバインドは名前として知られているが、読み取り元のプロジェクトが無いので空になる。 <sub>`the_project_number_bind_is_empty_outside_a_project`</sub>
- プロジェクトの中ではプロジェクト番号のバインドが`Project::no` (G16) を読む。`set_project_meta`コマンドが書き込む欄と同じ。 <sub>`the_project_number_bind_reads_the_project_number`</sub>
- 固定文字のセルは中括弧も含めてそのまま出し、バインドのセルだけが値へ置き換わる。 <sub>`a_fixed_text_cell_is_printed_verbatim`</sub>
- セルに text と bind を両方書いた(またはどちらも書かなかった)テンプレートは、セル番号を添えて拒否される。 <sub>`a_cell_must_have_either_text_or_bind`</sub>
- 改訂欄の列はJISの4列で、幅の合計が表題欄の幅と一致していなければならない(ずれた表は表題欄と揃わない)。 <sub>`the_revision_columns_must_add_up_to_the_title_block_width`</sub>
- ゾーンが0列・0行、マージンが負、表題欄の高さが0といった定義は拒否される。 <sub>`degenerate_frame_definitions_are_rejected`</sub>
- 同じバインドを2つのセルに書くことも、表題欄の外にセルを置くことも許される(会社名は表題欄の左外に出す)。 <sub>`duplicate_binds_and_cells_outside_the_block_are_allowed`</sub>
- ユーザーが`~/MadakeCAD/templates/frames`へ置いた図枠は同梱の後に並び、同梱と同じidを使えば差し替えられる。 <sub>`user_frame_templates_are_listed_after_the_bundled_ones`</sub>
- JSONとして壊れた図枠ファイルや、読めても定義が不正な図枠ファイルは、パスと理由を添えて報告され、他の図枠はそのまま使える。 <sub>`a_broken_frame_template_file_is_reported_with_its_path`</sub>
- 図枠を指定していないときも、誰も知らないidのときも、同梱のjis-a3へフォールバックするので図面は必ず出せる。 <sub>`an_unknown_frame_template_id_falls_back_to_jis_a3`</sub>
- 自分の図枠テンプレートを持つシートはそれで描かれ、持たないシートはプロジェクトの図枠に従う。シートの図枠が誰も知らない名前なら既定の図枠になる。 <sub>`a_sheet_frame_template_overrides_the_projects`</sub>
- 図枠テンプレートは用紙に依存しない定義で、シートの用紙にそのまま描かれる(図枠を替えても用紙サイズは変わらない)。 <sub>`a_frame_template_does_not_change_the_paper_size`</sub>
- ゾーンの目盛文字はテンプレートが決める: 数字は1,2,3…、英字はA,B,C…でZの次はAへ戻る。 <sub>`zone_labels_follow_the_configured_style`</sub>
- 図枠エディタはユーザー図枠をユーザーの置き場へ{id}.jsonとして保存し、一覧にはその編集内容がユーザー図枠として並ぶ。 <sub>`the_frame_editor_saves_a_user_frame_that_lists_back`</sub>
- 同梱の図枠と同じidでの保存は拒否して何も書かない(別名で保存させる)。 <sub>`saving_over_a_bundled_frame_id_is_refused`</sub>
- 壊れた図枠(改訂欄の列幅の合計が表題欄の幅と違う)や、ファイル名にできないidは拒否して何も書かない。 <sub>`an_invalid_frame_or_id_is_not_saved`</sub>
- 新しい項目の無いテンプレートは今までどおりの値を返す(4辺同じ余白、細い罫線、書いたとおりの文字サイズ、従来の改訂欄4列)。 <sub>`a_template_without_the_new_items_keeps_todays_values`</sub>
- 辺ごとの余白を指定すると外枠と表題欄の隅がそれに従い、1値の余白は無視される。 <sub>`margins_per_side_move_the_frame_and_the_title_block`</sub>
- 文字サイズが大文字高さの指定なら、3.6mmは5mmのフォントで描く。 <sub>`capital_height_sizes_are_converted_to_font_sizes`</sub>
- 新しい項目は省略できるキーである。追加前のテンプレートファイルはそのまま読め、使っていないテンプレートを保存しても新しいキーは書かれない。 <sub>`old_template_files_load_and_unused_items_are_not_written`</sub>
- 新しい項目を全て使うテンプレートは、書いて読み直しても変わらない。 <sub>`a_template_with_every_new_item_round_trips`</sub>
- 壊れた値は、項目名を示すメッセージで拒否される。 <sub>`invalid_new_items_are_refused_by_name`</sub>
- 有限の数でない値、多すぎる列、幅の無い列、記号や改訂欄の不正な形は、項目名つきで拒否される。 <sub>`more_invalid_items_are_refused_by_name`</sub>
- 記号と改訂欄の形も省略できる。既定は裁断マークが4mm内側・腕15mm、三角は行高の0.8倍の正三角形で、全ての項目を使うテンプレートは書いて読み直しても変わらない。 <sub>`mark_and_revision_styles_default_and_round_trip`</sub>
- 表題欄のシート総数は配置比較用の複製シートを数えず、複製シート自身でも番号が総数を超えない。 <sub>`the_sheet_total_bind_ignores_layout_comparison_copies`</sub>
- 表題欄の尺度は、盤レイアウトシートではシートの尺度、回路図シートでは入力した文字になる。 <sub>`the_scale_of_a_panel_sheet_fills_the_title_block`</sub>

### 座標・ジオメトリ

- snapped()は座標を最も近いグリッドピッチ(既定2.5mm)へ丸め、すべてがピングリッドに乗る。 <sub>`snapped_rounds_to_grid_pitch`</sub>
- translated()は平行移動したコピーを返し、元の点を変更しない。 <sub>`translated_shifts_without_mutation`</sub>
- distance_to()はユークリッド距離である(3-4-5の直角三角形で5になる)。 <sub>`distance_is_euclidean`</sub>
- シンボル内の弧はシンボルと一緒に回るので、電磁接触器の半円はどの回転角でも可動接点の側を向き続け、ミラーでは描画方向を保ったまま左右が入れ替わる。 <sub>`arc_angles_follow_symbol_rotation_and_mirror`</sub>

### ハーネス境界

- ワイヤは、その全ての点が囲みの内側にあるときだけハーネスに所属する。 <sub>`a_fully_enclosed_wire_belongs_to_the_harness`</sub>
- 境界線上に乗っているワイヤも内側として扱う (境界線そのものはハーネスに含まれる)。 <sub>`a_wire_on_the_boundary_line_still_belongs`</sub>
- 囲みに一部だけ入っているワイヤはハーネスに所属しない。 <sub>`a_partly_overlapping_wire_does_not_belong`</sub>
- 囲みの外に描かれたワイヤはハーネスに所属しない。 <sub>`a_wire_outside_the_boundary_does_not_belong`</sub>
- ワイヤの所属ハーネスを引くと名前が返り、どこにも属さないワイヤでは空文字になる。 <sub>`harness_name_lookup_is_empty_for_unassigned_wires`</sub>
- 囲みが入れ子になっているときは、そのワイヤを囲む最も小さいハーネスに所属する。 <sub>`a_nested_harness_wins_over_the_outer_one`</sub>
- ハーネスの「含む電線」本数は、その囲みが今いくつのワイヤを囲んでいるかを表す。 <sub>`wire_count_reports_the_enclosed_wires`</sub>
- 新しいハーネスの名前は、何も無いシートではW1、既にあるときはその次の番号になる。 <sub>`the_next_harness_name_continues_the_w_series`</sub>
- 新しいハーネスの名前には、同じシートのケーブルが使っている番号を使わない。 <sub>`the_next_harness_name_skips_cable_references`</sub>
- 新しいハーネスの名前には、ほかのシートのハーネスやケーブルが使っている番号を使わない。 <sub>`the_next_harness_name_is_free_in_the_whole_project`</sub>
- 矩形ドラッグはどの向きに引いても同じ4隅の頂点になる。 <sub>`rect_points_normalize_the_drag_direction`</sub>

### history

- 元に戻せるのは新しい200回分の編集だけで、いちばん古い編集は残らない。戻した200回分はすべてやり直せる。 <sub>`only_the_newest_edits_can_be_undone`</sub>
- まとめて実行した複数のコマンドは、上限の数え方では1回の編集になる。 <sub>`a_batch_counts_as_one_edit`</sub>
- 古い編集を捨てたあとも、編集1回ごとに深さは1増える。AIのターンは自分の編集の範囲を指し続ける。 <sub>`the_depth_keeps_counting_past_the_limit`</sub>
- 古い編集を捨てたあとのAIのターンも、そのターンの分だけをまとめて元に戻せる。 <sub>`a_later_agent_turn_can_still_be_reverted`</sub>
- AIのターンの古い編集が捨てられていたら、残りだけを戻すことはせず、図面を変えずに断る。 <sub>`a_turn_with_dropped_edits_is_refused`</sub>
- 捨てられたのが手作業の編集だけなら、残っているAIの編集は元に戻せる。 <sub>`dropped_user_edits_do_not_block_a_revert`</sub>
- 別の図面を開くと、履歴と深さは0から数え直す。 <sub>`a_replaced_project_starts_from_zero`</sub>
- AIのターンを［元に戻す］で戻したあと、チャットからそのターンを取り消しても、後のAIの編集は変わらない。 <sub>`reverting_an_undone_turn_keeps_newer_agent_edits`</sub>
- AIのターンの後半だけを［元に戻す］で戻していた場合、そのターンを取り消すと残りだけが戻り、後のAIの編集は残る。 <sub>`reverting_a_partly_undone_turn_takes_back_only_what_is_left`</sub>
- ［元に戻す］のあと［やり直し］で戻したAIのターンは、チャットからも取り消せる。 <sub>`a_redone_turn_can_still_be_reverted`</sub>
- AIのターンで残っている編集の数は、元に戻すと減り、やり直すと増える。手作業の編集と、後の編集は数えない。 <sub>`the_edits_left_of_a_turn_follow_undo_and_redo`</sub>
- 一方のターンで取り消した編集は、期間の重なるターンの取り消しでは飛ばす。最初の取り消しを元に戻すと、また対象になる。 <sub>`an_edit_is_reverted_only_once`</sub>
- 後の編集で図面がもう元の内容になっていれば、ターンを取り消しても図面は変わらず、取り消し済みになる。その編集を元に戻すと、また対象になる。 <sub>`a_revert_without_any_change_still_settles_the_turn`</sub>
- 200回の上限で履歴から外れた編集も、図面に残っている編集として数える。そのターンの取り消しは断られる。 <sub>`dropped_edits_still_count_as_left`</sub>
- 取り消したターンは、その編集が200回の上限で履歴から外れても、続いて取り消しの操作が外れても、取り消し済みのまま変わらない。 <sub>`a_reverted_turn_stays_reverted_past_the_limit`</sub>
- ターンの途中で別の図面を開くと、そのターンに残るのは、開いたあとの編集だけになる。 <sub>`a_turn_keeps_only_the_edits_made_after_the_drawing_was_replaced`</sub>

### プロジェクトファイルI/O (.mdkproj)

- 図面のハッシュは保存で書く文字列のハッシュと同じになり、保存した直後の図面は変更なしと分かる。 <sub>`the_hash_of_a_drawing_matches_the_saved_text`</sub>
- 形式2から現行までのすべての版が、形式の変更の表に順に1つずつ説明付きで載っている。 <sub>`every_format_version_has_one_migration_step`</sub>
- 古いファイルを開くと、その版より後の変換が、まずファイルの中身に、次に読み込んだ図面に順に行われる。置き場の無かった値と、開いたファイルの版も分かる。 <sub>`an_older_file_runs_the_raw_part_and_then_the_typed_part`</sub>
- 増分0など使えない線番の書式が書かれたファイルは、書式を既定に戻して知らせます。付いている線番はそのままで、採番も終わります。 <sub>`a_file_with_an_unusable_wire_number_format_opens_with_the_default`</sub>
- 使えない線番の書式の知らせは、英語で求めると、どの理由でも全文が英語になります。 <sub>`the_reason_for_resetting_the_number_format_is_in_english`</sub>
- すでに現行の版のファイルには変換を行わず、知らせる内容も無い。 <sub>`a_current_file_runs_no_step`</sub>
- 変換に失敗したら、途中まで変換した図面を返さず、エラーにして開かない。 <sub>`a_failing_step_refuses_to_open_the_file`</sub>
- アプリより新しい形式のファイルは、両方の版番号を示して断る。 <sub>`a_newer_file_is_refused_before_its_contents_are_read`</sub>
- 意味の変わる変換をしたあと最初の保存では、古いファイルを版番号の付いた名前で残し、その後の保存はその写しに触れない。 <sub>`the_first_save_after_a_meaning_changing_step_keeps_the_old_version`</sub>
- 意味の変わらない変換のあとの保存では、版番号の付いた写しを作らない。 <sub>`a_step_that_keeps_the_meaning_makes_no_versioned_backup`</sub>
- 古い版の写しを作れないときは保存を断り、古いファイルはそのまま残る。 <sub>`a_versioned_backup_that_cannot_be_written_refuses_the_save`</sub>
- ファイルの中身を変換する段を通して読んでも、そのまま読んだときと同じ図面になる。座標は最後の桁まで変わらない。 <sub>`reading_through_the_raw_part_keeps_every_digit`</sub>
- 同じ項目が2回書かれたファイル (統合に失敗したものなど) は、片方だけを黙って残さず、開かずにエラーにする。 <sub>`a_file_with_an_item_written_twice_is_refused`</sub>
- 形式の版が無いファイルと、版が整数でないファイルは、開かずにエラーにする。 <sub>`a_file_without_a_usable_version_is_refused`</sub>
- 置き換えるファイルの版は先頭だけを読んで分かり、項目の順が違うファイルでも正しく分かる。 <sub>`the_version_of_the_file_on_disk_is_read_from_its_head`</sub>
- 同じ名前の写しが別の図面のものなら、その写しには触れず、番号を足した名前で古いファイルを残す。 <sub>`a_versioned_backup_of_another_drawing_is_not_mistaken_for_this_one`</sub>
- プロジェクトでないファイルや新しい形式のファイルへの上書きでは、版番号付きの写しは作らず、元の内容は通常の.bakに残る。 <sub>`overwriting_a_file_without_an_older_version_keeps_only_the_usual_backup`</sub>
- 読み取り専用の古いファイルへの保存は断られ、フォルダに写しも残らない。 <sub>`a_refused_save_over_a_read_only_old_file_leaves_no_copy`</sub>
- リンクを通して保存すると、古い版の写しは実体のファイルの隣に残り、リンクはリンクのまま残る。 <sub>`a_versioned_backup_through_a_link_is_kept_next_to_the_real_file`</sub>
- 形式19のプロジェクトファイルはこのビルドで開け、現行の形式になる。改訂や表題欄のデータは失われない。 <sub>`a_version_19_project_migrates_to_the_current_version`</sub>
- .mdkprojへ保存して読み直したプロジェクトは、全エンティティを含めて同一である。 <sub>`project_file_roundtrip`</sub>
- 画面に表示する古いファイルの写しの名前は、最初の保存で実際に作る名前と同じになる。同じ名前の写しがある場合も同じ。 <sub>`the_planned_copy_name_is_the_one_the_first_save_creates`</sub>
- 意味の変わらない変換では写しを作らないので、写しの名前も表示しない。 <sub>`no_copy_is_planned_for_a_conversion_that_keeps_the_meaning`</sub>
- ほかのシートの線番を線番の無い配線にも印字するようになったことは、「変更」の知らせになる。 <sub>`borrowed_wire_numbers_are_reported_as_a_change`</sub>
- 既にあるファイルへ保存すると、1つ前の内容が隣に .bak ファイルとして残る。 <sub>`saving_over_a_file_keeps_the_previous_content_as_a_backup`</sub>
- 2段階の保存 (先にファイルの文字列を作り、後で書き込む) は通常の保存と同じファイルを書き、1つ前の内容を .bak ファイルとして残す。 <sub>`saving_prepared_text_writes_the_same_file_as_a_normal_save`</sub>
- 2段階の保存で作った文字列はその時点の写しで、作った後の編集は保存したファイルに入らない。 <sub>`prepared_text_does_not_follow_later_edits`</sub>
- 残すバックアップは1つだけで、3回目の保存では2回目の内容に入れ替わる。 <sub>`only_the_latest_previous_content_is_kept_as_a_backup`</sub>
- 新しいファイルへの最初の保存ではバックアップを作らず、フォルダにほかのファイルも残さない。 <sub>`the_first_save_makes_no_backup_and_leaves_no_temporary_file`</sub>
- 最後まで終えられなかった保存は、元のファイルをそのまま残し、書きかけのファイルも隣に残さない。 <sub>`a_save_that_fails_leaves_the_existing_file_untouched`</sub>
- 読み取り専用の図面は置き換えない。保存は断られ、ファイルもフォルダの中身も元のまま残る。 <sub>`a_read_only_file_is_not_replaced`</sub>
- バックアップを書けないとき、エラーはバックアップのファイル名を挙げ、別の名前での保存を案内する。 <sub>`a_backup_that_cannot_be_written_is_named_in_the_error`</sub>
- シンボリックリンクを通して保存すると、リンクの先のファイルが置き換わり、リンクは残る。 <sub>`saving_through_a_link_replaces_the_file_it_points_to`</sub>
- 保存したファイルは、保存する前のファイルのアクセス権を引き継ぐ。 <sub>`a_saved_file_keeps_its_access_rights`</sub>
- ディスクへ流す操作に対応していない保存先でも保存は断らない。空き容量の不足は断る理由になる。 <sub>`only_an_unsupported_flush_is_ignored`</sub>
- 存在しないフォルダへの保存は、何も作らずにエラーで断る。 <sub>`saving_into_a_missing_folder_is_refused`</sub>
- 保存された.mdkprojはformat_version付きの整形JSONで、gitの差分が読みやすい。 <sub>`saved_file_is_pretty_json_with_format_version`</sub>
- 存在しないファイルの読み込みはパニックせずエラーを返す。 <sub>`loading_missing_file_is_an_error`</sub>
- PLC割付表が無かった頃の古いプロジェクトファイルもそのまま開ける (割付表は空になり、現行のファイル形式へ更新される)。 <sub>`an_old_project_file_opens_with_an_empty_plc_assignment_table`</sub>
- 図枠テンプレートが無かった頃のプロジェクトファイルは図枠未指定で開き、従来どおり既定のJIS A3図枠で描かれる。 <sub>`an_old_project_file_opens_with_the_default_frame_template`</sub>
- 盤レイアウトが無かった頃のプロジェクトファイルは全シートが回路図シートとして開き、現行のファイル形式へ更新される。 <sub>`an_old_project_file_opens_with_schematic_sheets`</sub>
- 図形が無かった頃のプロジェクトファイルはそのままの姿で開き (シートに図形は無い)、現行のファイル形式へ更新される。 <sub>`an_old_project_file_opens_without_any_shapes`</sub>
- 図形が導入された版のプロジェクトファイルは、図形を保ったまま今でも開く (当時描いた図面の見た目が変わらない)。 <sub>`a_project_file_from_the_version_that_introduced_shapes_keeps_them`</sub>
- 注記の引き出し線が無かった頃のプロジェクトファイルは、全ての注記の引き出し先が未設定として開く (どの注記も引き出し線を描かない)。現行のファイル形式へ更新される。 <sub>`an_old_project_file_opens_with_no_leader_targets`</sub>
- シートに描いた図形は、種類・頂点・見た目を保ったまま保存して読み直せる。 <sub>`a_shape_survives_a_save_and_reload`</sub>
- 盤レイアウトシートと、その上の盤エンティティは保存して読み直しても変わらない。 <sub>`a_panel_sheet_survives_a_save_and_reload`</sub>
- テキスト装飾が無かった頃のプロジェクトファイルは、全ての注記が装飾なし (左揃え・既定色・太字でない) で開き、現行のファイル形式へ更新される。 <sub>`an_old_project_file_opens_with_unstyled_notes`</sub>
- ブロックの番号なしのピン・すき間と見出しの行・文字の大きさはファイル形式29で加わったので、形式28のファイルは現行の形式へ上がる。 <sub>`block_pin_rows_arrived_in_version_twenty_nine`</sub>
- 線番の固定の印はファイル形式33で加わった。古い形式のファイルは固定の印がない状態で開く。固定の印は保存して開き直しても残り、印の無い配線は前と同じ内容で保存される。 <sub>`the_fixed_wire_number_mark_survives_save_and_load`</sub>
- ファイルを開くと、線番の無い配線に付いた固定の印は外れる。線番のある配線の印は残る。 <sub>`loading_clears_a_fixed_mark_without_a_number`</sub>
- 形式28のファイルは現行の形式として開き、ブロックは前と同じに描かれる。番号なしのピン・すき間と見出しの行・文字の大きさを持つブロックは、保存して開き直しても同じ絵になる。 <sub>`block_rows_and_text_size_survive_save_and_load`</sub>
- 電源の印とコネクタ接点を使うプロジェクトは、保存して読み直しても変わらない。この記号のためにファイル形式は変わらない (シンボルの定義はプロジェクトではなくライブラリにあるため)。 <sub>`drawing_aid_symbols_need_no_new_file_format`</sub>
- 版 27 のファイルは版 28 として開き、シートはゾーン住所の書き方になる。書き方は保存して開き直しても残り、既定の書き方はファイルに書かれない。 <sub>`xref_style_loads_from_old_files_and_round_trips`</sub>
- 版 29 のファイルはこのビルドで開け、相互参照の書き方は変わらない。相互参照を出さない設定のシートは、保存して開き直しても設定が残る。 <sub>`hidden_cross_references_round_trip`</sub>
- 版 30 のファイルは現行の版として開き、どのシートもプロジェクトの図枠に従う。シート自身の図枠テンプレートは保存して開き直しても残り、持たないシートは何も書かない。 <sub>`a_sheet_frame_template_round_trips`</sub>
- 形式23のプロジェクトファイルはこのビルドで開け、現行の形式になる。シートの配線は既定の太さで、配線注記も出たままになる。 <sub>`a_version_23_file_opens_as_the_current_version`</sub>
- 形式22のプロジェクトファイルはこのビルドで開け、現行の形式になる。ブロックの属性とピンはそのまま残る。 <sub>`a_version_22_file_opens_as_the_current_version`</sub>
- 形式21のプロジェクトファイルはこのビルドで開け、現行の形式になる。ブロックの属性と5mm間隔のピンはそのまま残る。 <sub>`a_version_21_file_opens_as_the_current_version`</sub>
- ストロークフォントを持つプロジェクトはファイルを往復でき、持たないプロジェクトはtext_fontのキーを書かない。 <sub>`text_font_round_trips_and_is_omitted_when_unset`</sub>
- ポートの無い形式17のファイルは、現行版へ上がる以外そのまま開ける。 <sub>`a_version_17_file_loads_unchanged`</sub>
- 1本線の区間を持つケーブルは種類「run_cable」で保存され、読み直すと区間と芯の端が戻る。そのファイルに種類「cable」のエンティティは無い。 <sub>`a_run_cable_is_saved_as_run_cable_and_round_trips`</sub>
- 区間が空の「run_cable」(ファイルを手で直したときなど) は普通の定義線ケーブルとして開き、書き戻すと種類「cable」になる。 <sub>`a_run_cable_without_a_run_opens_as_a_plain_cable`</sub>
- 新しいMadakeCADで保存されたファイル (形式の版が大きい) は、一部が欠けたまま開くのではなく、両方の版を示す理由付きで断られる。 <sub>`a_file_from_a_newer_app_is_refused`</sub>
- 定義線・芯線割当・シールド・長さを持つケーブルは、保存して読み直しても変わらない。 <sub>`a_cable_round_trips_through_a_saved_file`</sub>
- PLC図面の生成設定を保存できなかった頃 (format_version 13) のファイルは、保存なしの状態で開く。 <sub>`a_version_13_file_opens_without_saved_plc_settings`</sub>
- 整えバリアントが無かった頃のプロジェクトファイルは、全シートが印のない普通のシートとして開き、現行のファイル形式へ更新される。 <sub>`an_old_project_file_opens_with_no_variant_marks`</sub>
- 電線品番凡例ブロックが無かった頃のプロジェクトファイルは凡例ブロックの無い状態で開き、現行のファイル形式へ更新される。 <sub>`an_old_project_file_opens_without_any_wire_legends`</sub>
- シートに置いた電線品番凡例ブロックは、置き場所を保ったまま保存して読み直せる。 <sub>`a_wire_legend_survives_a_save_and_reload`</sub>
- プロジェクト番号が無かった頃のプロジェクトファイルはプロジェクト番号が未設定として開き、表題欄バインド`{project.no}`はこれまでどおり空欄のままになる。現行のファイル形式へ更新される。 <sub>`an_old_project_file_opens_with_no_project_number`</sub>
- 注記文字高が無かった頃の図面は既定の2.0mmで開くので、注記の見た目はこれまでと変わらない。 <sub>`an_old_project_file_opens_with_the_default_annotation_text_height`</sub>
- シートに設定した注記文字高はファイルへ保存され、読み直しても残っている。 <sub>`the_annotation_text_height_survives_a_save_and_reload`</sub>
- アイテム番号が無かった頃の盤図面はバルーンの無い状態で開く。フットプリントの位置はそのままで、番号はいつでも振り直せる。 <sub>`an_old_panel_file_opens_without_item_numbers`</sub>
- プロジェクトに選んだ図枠テンプレートはファイルへ保存され、読み直しても残っている。 <sub>`the_frame_template_survives_a_save_and_reload`</sub>
- 形式2のファイル(FreeCAD対応付けが無く、配線に長さの出所が無い)は、対応付けが空で全ての配線の長さが手入力扱いとして開ける。 <sub>`a_format_2_file_opens_with_empty_mech_links_and_manual_lengths`</sub>
- 形式3のファイル(FreeCAD対応付けに配置が無い)は配置なしの対応付けとして開け、配置付きの対応付けは保存→読み込みで保たれる。 <sub>`a_format_3_file_opens_with_unplaced_links_and_placements_round_trip`</sub>
- クラウド側のビルドが書いたファイル(独自の形式4。FreeCAD対応付けとFreeCAD計測の電線長を含む)は、それらの内容を保ったまま開き、統合後の現行形式で書き直される。 <sub>`a_cloud_format_4_file_keeps_its_mech_links_and_length_source`</sub>
- ポートの接点を持つブロックは種類「port_block」で保存され、読み直すと接点付きのシンボルに戻る。同じプロジェクトを IPC・MCP で送るときは「symbol」のまま。 <sub>`a_port_block_is_saved_as_port_block`</sub>
- ポートの接点の無いプロジェクトは、serde がそのまま書いたものと1バイトも違わない (キーの並びも変わらない)。普通のブロックは「symbol」のまま。 <sub>`a_project_without_ports_is_written_unchanged`</sub>
- 接点の無い「port_block」(手で直したファイル) は普通のシンボルとして開く。 <sub>`a_port_block_without_contacts_opens_as_a_symbol`</sub>
- 接点をすべて消したブロックは種類「symbol」で保存されるので、古いビルドでもまたそのファイルを開ける。 <sub>`a_block_whose_contacts_were_removed_is_saved_as_symbol_again`</sub>
- 回帰テスト (最初から通る): ポートのブロックを含む形式18のファイルは、現行版へ上がる以外そのまま開ける。 <sub>`a_version_18_file_loads_unchanged`</sub>
- 接点が無くコネクタだけを持つブロックも種類「port_block」で保存され、読み直すとコネクタ付きで戻り、IPC・MCP の JSON は「symbol」のまま。コネクタを消せばまた「symbol」で保存される。 <sub>`a_block_with_connectors_is_saved_as_port_block`</sub>
- 形式24のプロジェクトファイルはこのビルドで開け、現行の形式になる。配線は実線・シートの太さのまま、外形の太さも変わらず、書体のペンの太さは未設定になる。 <sub>`a_version_24_file_opens_as_the_current_version`</sub>
- 版 26 のプロジェクトは計算ケースなしの版 27 として開き、計算ケースは保存して開き直しても残る。 <sub>`sim_cases_load_from_old_files_and_round_trip`</sub>
- 形式31のプロジェクトファイルは、計算ケースに操作する機器がなく、空の一覧を持つ現行の形式として開きます。操作する機器は形式32で加わりました。 <sub>`a_version_31_study_case_loads_without_operated_devices`</sub>
- 計算ケースの操作する機器は、保存して開き直しても残ります。 <sub>`operated_devices_of_a_study_case_round_trip`</sub>
- 盤レイアウトの尺度が無かった頃のファイルは、全てのシートが1:1で開く。 <sub>`a_project_without_a_scale_opens_at_one_to_one`</sub>

### lang

- タグ "ja" だけが日本語で、ほかの表示の言語は英語になる。 <sub>`only_ja_is_japanese`</sub>
- 文章は英語を指定しなければ日本語で出力し、英語を持たない文章は変えない。 <sub>`localize_picks_the_language`</sub>

### leader

- 対象の真上にある注記から引く引き出し線は、注記の下辺の中点から始まり、対象の上辺のいちばん近い点で終わる。 <sub>`a_leader_above_its_target_runs_from_the_bottom_edge_to_the_top`</sub>
- 対象の真横にある注記から引く引き出し線は、注記の近いほうの縦辺から対象の外接矩形まで水平に伸びる。 <sub>`a_leader_beside_its_target_runs_horizontally`</sub>
- leader_forは注記の移動に追従する: 位置を変えて求め直すとモデルを書き換えずに違うジオメトリが返る。 <sub>`leader_for_recomputes_after_the_note_moves`</sub>
- leader_forはleader_to未設定ならNoneを返す。普通の注記は引き出し線を描かない。 <sub>`leader_for_is_none_without_a_leader_target`</sub>
- シンボルを指す引き出し線は、図面に描かれている外形ちょうどで止まる: 配置基準点は必ず外形の内側に入り、シンボルの中の文字は文字の箱ではなく基準点1点として数える。 <sub>`a_leader_targets_exactly_the_outline_the_drawing_shows`</sub>
- ピングループ括弧の付いたシンボルを指す引き出し線は、シンボル本体ではなく括弧の脇のキャプションの外側で止まる。括弧もキャプションもそのシンボルと一緒に描かれるので、その上に重ねて終わると読みにくいため。 <sub>`a_leader_stops_outside_a_symbols_pin_group_caption`</sub>
- entity_boundsはシンボルの外形をその定義から求めるので、引き出し線はシンボルも対象にできる。 <sub>`entity_bounds_resolves_a_symbol_instance`</sub>
- 90・180・270度回した注記の箱は、文字と一緒に基準点を中心に回る。選択も引き出し線も描かれた文字に合う。回していない注記の箱は変わらない。 <sub>`the_box_of_a_turned_note_turns_about_its_anchor`</sub>

### 回路マクロ

- マクロの保存では全座標が基準点からの相対座標になり、基準点は選択範囲の左下に最も近いピンになる。 <sub>`saving_a_macro_uses_the_bottom_left_pin_as_the_base_point`</sub>
- 選択範囲にシンボルのピンが1つも無いときは、基準点はバウンディングボックスの左下角になる。 <sub>`the_base_point_falls_back_to_the_bounding_box_corner_without_pins`</sub>
- マクロの保存では線番は捨てられ(図面ごとに振り直すため)、ネットラベルは回路の一部としてそのまま残る。 <sub>`saving_a_macro_drops_wire_numbers_but_keeps_net_labels`</sub>
- 選択が空のマクロ保存は拒否され、そのシートに無いエンティティidは黙って飛ばさずエラーになる。 <sub>`saving_a_macro_refuses_an_empty_or_unknown_selection`</sub>
- idを指定せずに保存したマクロは名前から安定したidが作られる(保存ダイアログは名前だけ聞けばよい)。 <sub>`a_macro_without_an_id_derives_one_from_its_name`</sub>
- 日本語の部分だけが違う名前のマクロは、別のidと別のファイルになる(片方の保存でもう片方が上書きされない)。 <sub>`macros_with_different_japanese_names_do_not_share_a_file`</sub>
- ファイル名に使えない文字はマクロのファイル名で置き換えられる(「A/B: 1」のような名前でもマクロのフォルダの外へ出ない)。 <sub>`a_macro_file_name_never_leaves_the_folder`</sub>
- マクロを挿入すると、基準点がちょうど指定した位置(カーソル位置)へ来る。 <sub>`inserting_a_macro_lands_the_base_point_on_the_cursor`</sub>
- 回転を指定して挿入すると、回路全体が挿入点を中心に回り、各シンボルの向きも一緒に回る。 <sub>`inserting_a_macro_rotated_turns_the_whole_circuit`</sub>
- マクロの挿入では参照記号が図面で使用済みの最大値の次から振り直され、マクロ内の関係は保たれる(K1/K2は別のリレーのまま、コイルとその接点は同じ記号を共有し続ける)。 <sub>`inserting_a_macro_renumbers_references_after_the_existing_ones`</sub>
- 手書きのマクロファイルに線番が残っていても挿入時に消される(線番は挿入先の図面のものだから)。 <sub>`wire_numbers_in_a_macro_file_are_cleared_on_insert`</sub>
- マクロは左右や上下に反転して挿入でき (回転の前に反転)、部品と配線はつながったままになる。 <sub>`inserting_a_macro_mirrored_keeps_the_circuit_wired`</sub>
- マクロは代替バリアントを持てる。既定のcommandsがバリアント「A」で、他のキーを指定するとそのバリアントの回路が入る。 <sub>`a_variant_can_be_chosen_when_inserting`</sub>
- 知らないバリアントキーはキーを添えたエラーで拒否され、図面は変わらない。 <sub>`an_unknown_variant_key_is_refused`</sub>
- マクロの挿入は1回の編集なので、undo一発で回路全体が消え、redo一発で戻ってくる。 <sub>`inserting_a_macro_is_undone_in_one_step`</sub>
- 回路をマクロとして保存し基準点の位置へ挿入し直すと、図面がそのまま再現される(ピン・配線・接続点・ラベルが同じ座標に来る)。 <sub>`a_saved_macro_reproduces_the_drawing_when_inserted_back`</sub>
- モータ回路のマクロは別シートへ2回挿入でき、2つのコピーが参照記号を取り合うことはなく、図面は検証でエラー0・ERC警告0のまま通る。 <sub>`a_macro_inserted_twice_keeps_references_unique_and_passes_verification`</sub>
- マクロはユーザーのマクロフォルダへ書き出され、そこから一覧される。マクロとして読めないファイルはパスと理由を添えて報告され、他のマクロはそのまま使える。 <sub>`macros_round_trip_through_the_user_folder_and_broken_files_are_reported`</sub>
- 値セットが無かった頃のマクロファイルもそのまま読めて挿入できる(プレースホルダも値セットも無いマクロとして扱われる)。 <sub>`a_macro_file_without_placeholders_still_loads_and_inserts`</sub>
- 挿入時に値セットを選ぶと、プレースホルダが指すシンボルの型番・値の欄へその値が書き込まれる。 <sub>`a_chosen_value_set_fills_in_the_value_field_of_its_targets`</sub>
- プレースホルダは型番欄の代わりに属性 (attrs.<名前>) も指せるので、定格や部品番号をそれぞれの欄へ入れられる。 <sub>`a_placeholder_can_write_into_a_named_attribute`</sub>
- 値セットの1つの値はプレースホルダの全対象へ一度に届き(複数のシンボル・複数の欄)、値セットは複数のキーを持てる。 <sub>`one_value_set_updates_every_target_of_every_key_at_once`</sub>
- 値セットを選ばずに挿入すると、各欄は保存したときのままになる。 <sub>`inserting_without_a_value_set_keeps_the_saved_values`</sub>
- 知らない値セットidはidを添えたエラーで拒否され、図面には何も置かれない。 <sub>`an_unknown_value_set_id_is_refused_and_places_nothing`</sub>
- マクロに無いエンティティを指す値セットは拒否され、他の値も一切適用されない(中途半端に埋まった回路は作らない)。 <sub>`a_target_that_is_not_in_the_macro_is_refused_without_applying_anything`</sub>
- マクロが宣言していないキーを持つ値セットは、そのキーを添えたエラーで拒否される。 <sub>`a_value_set_key_without_a_placeholder_is_refused`</sub>
- 選択範囲の外を指すプレースホルダや、存在しない欄へ書こうとするプレースホルダは保存時に拒否される(届かない対象を持つマクロは作れない)。 <sub>`saving_refuses_a_placeholder_target_outside_the_selection_or_an_unknown_field`</sub>
- 値セットを選んで挿入しても編集は1回のままなので、undo一発で値ごと回路全体が戻る。 <sub>`inserting_with_a_value_set_is_still_undone_in_one_step`</sub>
- プレースホルダと値セットはマクロフォルダへの往復でも残るので、保存したマクロは後からどの値セットでも挿入できる。 <sub>`placeholders_and_value_sets_round_trip_through_the_user_folder`</sub>
- プロジェクトに無いシートへの挿入は拒否され、知らないマクロidは名前を添えて拒否される。 <sub>`inserting_into_an_unknown_sheet_or_by_an_unknown_id_is_refused`</sub>
- 既存のマクロへ新しいバリアントキーで保存すると、そのバリアントが足され、既定と他のバリアントはそのまま残る。 <sub>`saving_with_a_new_variant_key_adds_a_variant_to_the_existing_macro`</sub>
- 登録済みのバリアントキーで保存すると、そのバリアントだけが置き換わる。キーAは既定の回路を置き換える。 <sub>`saving_over_a_registered_variant_replaces_only_that_variant`</sub>
- バリアントキーはAからZの1文字でなければならず、空・2文字・数字は拒否される。 <sub>`a_variant_key_must_be_one_letter`</sub>
- プレースホルダは新しいバリアントでも参照記号が同じシンボルへ結び付くので、そのバリアントを値セット付きで挿入しても値が入る。 <sub>`placeholders_follow_a_new_variant_by_designator`</sub>
- バリアントキーが無いとき、または既存マクロが無いときは、従来どおり新しいマクロとして保存される。 <sub>`saving_without_a_variant_or_existing_macro_makes_a_new_macro`</sub>
- ケーブルを配線や部品より先に選んで写したハーネスは、ケーブルを最後にして保存され、1回の編集で貼り付けられ、貼ったケーブルの芯は貼った配線と部品を指す。 <sub>`a_cable_selected_first_pastes_after_its_wires`</sub>
- K01のような先頭がゼロの参照記号もゼロ埋めを保って振り直されるので、マクロを2回挿入しても同じ記号は重なりません。 <sub>`zero_padded_tags_are_renumbered_with_their_padding`</sub>
- 次の番号がゼロ埋めの桁より大きくなるときは、桁がそのまま増えます(K009の次はK010)。 <sub>`a_padded_tag_grows_past_its_padding`</sub>
- 1つのマクロにあるK1とK01は別の機器として扱い、それぞれ別の新しい記号になります。 <sub>`tags_that_differ_only_in_padding_stay_two_devices`</sub>
- ゼロ埋めの記号を共有するコイルと接点は、挿入した後も同じ新しい記号を共有します。 <sub>`a_coil_and_contact_keep_sharing_a_padded_tag`</sub>
- ケーブルの参照記号も挿入時に振り直されるので、マクロを2回挿入しても同じ記号のケーブルはできません。 <sub>`cable_tags_are_renumbered_on_insert`</sub>
- 図面にすでにあるケーブルの番号の次から、挿入するケーブルの番号が始まります。 <sub>`an_existing_cable_raises_the_starting_number`</sub>
- 嵌合相手(mates_with)を指定したコネクタは、両方の記号が振り直された後も同じ相手を指します。 <sub>`a_mating_connector_reference_follows_the_new_tags`</sub>
- マクロの中だけで使うネットラベルはコピーごとに別の名前になるので、2回挿入した回路どうしはつながらず、各コピーの中の接続は保たれます。 <sub>`internal_labels_get_a_different_name_in_each_copy`</sub>
- 図面にすでにある名前のネットラベルは、名前を変えずにそのネットへつながります。 <sub>`a_label_that_exists_in_the_drawing_keeps_its_name`</sub>
- 図面の線番も既存のネット名として扱うので、同じ名前のネットラベルは名前を変えません。 <sub>`a_label_matching_a_wire_number_keeps_its_name`</sub>
- 図面の電源の印も既存のネット名として扱うので、同じ名前のネットラベルは名前を変えずにその電源へつながります。 <sub>`a_label_matching_a_power_mark_in_the_drawing_keeps_its_name`</sub>
- マクロの中に電源の印があれば、同じ名前のネットラベルは名前を変えず、その電源につながったままになります。 <sub>`a_label_matching_a_power_mark_in_the_macro_keeps_its_name`</sub>
- 図面にポートの名前か、その接点の名前がすでにあれば、挿入したポートのラベルと接点のラベルはどれも名前を変えずにつながります。 <sub>`port_and_contact_labels_keep_their_names_when_the_drawing_has_one_of_them`</sub>
- ポートの新しい名前は、図面がその接点の名前に使っている番号を飛ばして決まります。 <sub>`a_new_port_name_skips_numbers_used_by_contact_labels`</sub>
- マクロの中に1つしかないネットラベルは外への接続口なので、名前はそのままです。 <sub>`a_label_used_once_keeps_its_name`</sub>
- ネットラベルの新しい名前は、図面やマクロ内の別のラベルが使っている番号を飛ばして決まります。 <sub>`a_new_label_name_skips_names_already_taken`</sub>
- 比較から外すシートがあるとき、そのシートのラベル名は既存のネットと見なさず(新しい名前には使いません)、参照記号は使用済みとして数えます。 <sub>`renaming_can_leave_one_sheet_out_of_the_label_comparison`</sub>

### 製造用の帳票 (ハーネス表・マークチューブ・電線切断)

- 電線切断リストの1行は、接続1件の電線品番、線径、日本語の線色名、長さ、両端の端末処理を持つ。 <sub>`a_cut_row_has_part_size_colour_length_and_both_terminations`</sub>
- 長さのない接続は長さを空欄にし (0は書かない)、未入力の件数を示す。 <sub>`a_missing_length_stays_blank_and_is_counted`</sub>
- ケーブルの芯と端子台の渡りは単独の電線として切断しないので、電線切断リストに出さない。 <sub>`the_cut_list_leaves_out_cable_cores_and_jumpers`</sub>
- ケーブルの定義線で芯に割り当てた配線は、単独の電線として切断しないので電線切断リストに出さない。ケーブルの外の配線は出す。 <sub>`the_cut_list_leaves_out_wires_assigned_to_a_cable`</sub>
- 2枚のシートの配線がネットラベルでつながる接続は、シートごとではなく1本の電線として出す。 <sub>`a_connection_across_sheets_is_one_wire`</sub>
- 電源や接地のネットの配線は線番の代わりにネット名を書き、どちらもない配線は空欄にする。 <sub>`supply_names_stand_in_for_numbers`</sub>
- 行は線番の番号の順に並び (2は10より前)、線番のない行は最後になる。 <sub>`cut_rows_are_sorted_by_wire_number`</sub>
- 配置比較用の複製シートの配線は、製造用の帳票に重ねて出ない。 <sub>`check_variant_sheets_are_left_out`</sub>
- 接続になっていない配線 (片端が空いた配線) は行にせず、その本数を示す。 <sub>`a_loose_wire_is_counted_not_listed`</sub>
- ハーネス表は、ハーネスごとの接続の両端、長さ、端末処理を、ハーネス名の番号の順 (H2はH10より前) で出す。 <sub>`the_harness_table_lists_connections_by_harness`</sub>
- 同じ名前の囲みは、別のシートにあっても1つのハーネスとしてまとめる。 <sub>`harnesses_with_one_name_are_one_group`</sub>
- どのハーネスにも入らない接続はハーネス表に出さず、その件数を示す。 <sub>`connections_in_no_harness_are_counted`</sub>
- ケーブルの参照記号はハーネスではない。芯は、描いた配線が囲みに入るときだけハーネス表に出る。 <sub>`a_cable_reference_is_not_a_harness`</sub>
- マークチューブデータは接続の端ごとに1行で、線番、端子、行き先、個数1を持つ。 <sub>`mark_tubes_have_one_row_per_connection_end`</sub>
- ケーブルの芯の両端はケーブル芯の名前付きでマークチューブの行になり、渡りは行にならない。 <sub>`mark_tubes_cover_cores_but_not_jumpers`</sub>
- CSVは行の後ろに注記を書き、表計算ソフトが数式として実行する値を無効にし、+24Vはそのまま書く。 <sub>`the_csv_protects_formulas_and_ends_with_the_notes`</sub>
- 接続のない図面では、3つの帳票は見出しだけになる。 <sub>`an_empty_drawing_gives_headings_only`</sub>
- 配線が2つのハーネスを通る接続は、両方の名前を並べた1行にする (長さを2回数えない)。 <sub>`a_connection_through_two_harnesses_is_one_row`</sub>
- ハーネスの中の接続になっていない配線は、ハーネス表の注記で本数を示す。 <sub>`a_loose_wire_inside_a_harness_is_counted`</sub>
- ハーネスの中の配線を通る接続は、分岐で配線を共有する接続も含めて、すべてハーネス表に出る。 <sub>`every_connection_through_a_harness_wire_is_listed`</sub>
- 名前のないハーネスの接続は「(名前なし)」として最後に出し、ハーネスに入っていない接続には数えない。 <sub>`a_harness_without_a_name_is_visible`</sub>
- ハーネスの囲みを横切るだけで一部が外に出る配線はハーネスに入らず、入れ子の囲みでは内側の名前になる。 <sub>`a_crossing_wire_is_outside_and_the_inner_boundary_wins`</sub>
- 配線のないケーブルの芯のマークチューブには、同じネットの線番を書く (別のシートの配線の線番も使う)。 <sub>`a_cable_core_takes_the_wire_number_of_its_net`</sub>
- 同じ2つの端子をつなぐ2本目の配線も、切断とマークチューブの行になる。長さはその配線のもの、端末処理はルールのもの。 <sub>`a_parallel_wire_has_its_own_rows`</sub>
- 2つの接続が共有する配線の長さは、配線全体を使う接続の行に1回だけ書く。もう一方の接続には、接続に記録した長さを書く。 <sub>`the_length_of_a_shared_wire_is_printed_once`</sub>

### mate

- 互いを嵌合相手に指定し、極数も一致している2つのコネクタは、ERCの指摘を1つも出さない。 <sub>`a_reciprocated_matching_pair_has_no_erc_findings`</sub>
- 極数の違う相手を嵌合相手に指定したコネクタには、極数不一致の警告が出る。 <sub>`a_pole_count_mismatch_is_a_warning`</sub>
- 相手側からは指定されていない嵌合相手を宣言したコネクタには、片側宣言の参考情報が出る。 <sub>`a_one_sided_declaration_is_info`</sub>
- 存在しない参照記号を嵌合相手に指定すると警告になり、自分自身を指定した場合も同様。 <sub>`an_unknown_or_self_reference_is_a_warning`</sub>
- `mates_with`属性を持たないコネクタは、嵌合関連の指摘を一切出さない。 <sub>`a_connector_with_no_declaration_is_silent`</sub>
- 端子台は「connector」カテゴリを共有していても嵌合コネクタとしては扱わない (属性を付けても嵌合の指摘は出ない)。 <sub>`a_terminal_block_is_not_a_mating_connector`</sub>
- 同一シート上で50mm以内にある嵌合対は、図面に描く相手先ペアがちょうど1組できる。 <sub>`a_close_pair_on_one_sheet_produces_one_mate_link`</sub>
- 同一シート上でも50mmを超えて離れている嵌合対は、図面に線を描かない(対は帳票だけが伝える)。 <sub>`a_far_pair_produces_no_mate_link`</sub>
- コネクタインスタンスに宣言された嵌合相手が、電線リスト・From-To帳票の「嵌合相手」列にそのまま読まれる。 <sub>`declared_mate_reads_the_attribute`</sub>

### ドキュメントモデル

- 欄の名前は短い小文字の識別子で、それ以外は拒否される。 <sub>`free_field_names_are_lower_case_identifiers`</sub>
- 新しい項目より前に書かれた改訂行は、その項目が空で読み込まれ、空のまま書き戻されない。 <sub>`old_revision_rows_load_with_empty_new_fields`</sub>
- 用紙サイズはISO A列の寸法に従い、縦置きでは幅と高さが入れ替わる。 <sub>`paper_sizes_match_iso_and_orientation_swaps`</sub>
- 新規プロジェクトは「Sheet1」という1枚のシート・現行のファイル形式バージョン・空のPLC割付表で始まり、図枠テンプレートは未指定(=既定のJIS A3図枠)である。 <sub>`new_project_has_one_default_sheet`</sub>
- Entity::translateはエンティティの全座標を動かす: ワイヤは全頂点、シンボル/ラベル/テキストは基準点。 <sub>`translate_moves_all_coordinates`</sub>
- 新しいシートは回路図シートで、盤レイアウトシートはファイルに記録される別のシート種別である。 <sub>`a_new_sheet_is_schematic_and_a_panel_sheet_is_a_separate_kind`</sub>
- 盤レイアウトが無かった頃に保存されたシートは種別を持たないが、通常の回路図シートとして開く。 <sub>`a_sheet_without_a_kind_opens_as_a_schematic_sheet`</sub>
- シート種別は snake_case ("schematic" / "panel") のJSONで往復する。 <sub>`the_sheet_kind_is_serialized_in_snake_case`</sub>
- 盤シートを動かすと盤エンティティも動く: 盤外形・ダクト・フットプリントは左上の角が動き、DINレールは左右にも上下にも動く。 <sub>`translate_moves_panel_entities`</sub>
- 盤エンティティはそれぞれの種別タグでJSONを往復でき、どのクライアントからも送れる。 <sub>`panel_entities_have_their_own_json_kind_tags`</sub>
- テキスト装飾が無かった頃に書かれた注記は、従来どおりの見た目 (左揃え・黒・太字でない) で開く。 <sub>`an_old_note_opens_with_the_previous_look`</sub>
- テキストの基準位置は snake_case ("start" / "middle" / "end") のJSONで往復する。 <sub>`the_text_anchor_is_serialized_in_snake_case`</sub>
- 装飾を付けた注記は、基準位置・色トークン・太字の指定をJSONの往復でも保つ。 <sub>`a_styled_note_survives_a_json_round_trip`</sub>
- 図形を動かすと全ての頂点が動くので、矩形は大きさを保ち、折れ線は折れ方を保つ。 <sub>`translate_moves_every_point_of_a_shape`</sub>
- 図形は kind="shape" のJSONで往復し、図形の種類は snake_case で入るので、どのクライアントからも送れる。 <sub>`a_shape_is_serialized_under_the_shape_kind_tag`</sub>
- 4種類の図形はいずれも snake_case でJSONを往復する。 <sub>`the_shape_kinds_are_serialized_in_snake_case`</sub>
- 見た目の欄を省いて送られた図形は、既定色・細線・塗りなし・実線という素の形で開く。 <sub>`a_shape_without_look_fields_opens_plain`</sub>
- Entity::id()は種別によらず内側エンティティのUUIDを返す。 <sub>`entity_id_is_uniform_across_kinds`</sub>
- 区間ケーブルは芯が着く配線と部品をシート内参照として挙げ、写し替え (シート複製) で芯の端がすべて複製先を指す。複製先の無い端は落とす。 <sub>`a_run_cable_remaps_its_core_ends`</sub>
- 区間ケーブルを動かすと、1本線の区間の全頂点が動く。 <sub>`translating_a_run_cable_moves_its_run`</sub>
- 尺度を設定していないシートは1:1で、1:1はファイルに書かない。 <sub>`a_sheet_without_a_scale_is_one_to_one`</sub>
- 尺度1:5では、用紙がシート上の5倍の範囲になる。 <sub>`the_paper_of_a_panel_sheet_grows_with_the_scale`</sub>
- 回路図シートには尺度が効かず、一覧に無い値は1:1として扱う。 <sub>`only_a_panel_sheet_with_a_listed_value_is_scaled`</sub>

### net_tag

- タグ「右」のネットラベルは、置いた点から右へ先端が飛び出した五角形の旗として描かれる。 <sub>`tag_right_points_to_the_right`</sub>
- タグ「左」のネットラベルは、先端が左へ飛び出した左右反転した旗として描かれる。 <sub>`tag_left_points_to_the_left`</sub>
- 旗の本体はラベルを置いた点を覆わず、先端と反対側へ伸びる。ラベルが載っている配線が隠れない。 <sub>`the_flag_body_grows_away_from_the_point`</sub>
- ラベルを置いた点は先端の付け根にあたるので、左向きの旗と右向きの旗はちょうど鏡像になる。 <sub>`the_label_position_is_the_root_of_the_point`</sub>
- タグの文字は必ず旗の内側に収まり、旗の幅はネット名の長さに合わせて伸びる。 <sub>`tag_box_follows_the_text_width`</sub>
- 左向きと右向きのタグは同じ大きさになるので、左右のラベルが並んでも高さと幅がそろう。 <sub>`both_directions_have_the_same_size`</sub>
- シート間クロスリファレンスは旗の本体側の外へ逃がされるので、先端や配線の上には出ない。 <sub>`the_cross_reference_escapes_on_the_body_side`</sub>
- 注記文字高を小さくすると、文字・余白・先端がまとめて縮み、旗の形はそのままで小さくなる。 <sub>`a_smaller_annotation_height_shrinks_the_whole_flag`</sub>
- タグ属性の無いネットラベルは、これまでどおり文字だけの見た目のままになる。 <sub>`label_without_tag_attribute_stays_plain_text`</sub>
- 知らないタグの値(打ち間違いや "up")は無視され、失敗せずに文字だけの表示に戻る。 <sub>`unknown_tag_value_is_ignored`</sub>
- ゾーン住所の書き方では、行き先を渡しても旗も文字も変わらない (行き先なしと全く同じ)。 <sub>`the_zone_style_ignores_a_destination`</sub>
- シート名の書き方では、旗が広がって、太字のネット名のあとに行き先が文字高0.8倍で、ラベルの高さ1つぶんあけて入る。 <sub>`the_sheet_name_style_widens_the_flag_for_the_destination`</sub>
- 空白だけの行き先は無いものとして扱われ、名前だけの旗は普通のタグと同じ大きさになる。 <sub>`a_blank_destination_is_no_destination`</sub>
- tag_flow が out のときは、平らな辺がラベルの点にあり、先端は本体の遠い端にあって、旗は配線から離れる向きを指す。 <sub>`flow_out_moves_the_point_to_the_far_end`</sub>
- tag_flow が out 以外なら、今までの形のまま。 <sub>`other_flow_values_keep_the_old_shape`</sub>

### ネットリスト抽出

- 両端がシンボルのピンに一致するワイヤは、それらのピンを1つのネットに結合する。 <sub>`wires_connect_symbol_pins_into_one_net`</sub>
- ブロックのピンに届いた配線は、そのピンを番号ではなくピン名(例 "OUT1")でネットに参加させる。 <sub>`block_pins_join_nets_under_their_own_names`</sub>
- 2.5mm間隔のブロックのピンへ引いた配線はつながる: グリッドに置いた2つのブロック (片方は90度回転) をピンどうし2本の配線で結ぶと、2ピンずつのネットが2つでき、未接続のピンは無い。 <sub>`wires_to_the_pins_of_a_fine_block_connect`</sub>
- 単に交差しただけのワイヤは接続されない。ワイヤに付いたネットラベルはそのネットの名前になる。 <sub>`crossing_without_junction_stays_separate_and_label_names_net`</sub>
- ジャンクションは交差ワイヤを接続し、同名ラベルは離れたネットを1つに統合する。 <sub>`junction_connects_crossing_wires_and_same_labels_merge`</sub>
- シンボルのピンにぴったり置いたネットラベルは、配線を引かなくても同じ名前のネットへそのピンを繋ぐ。 <sub>`a_label_on_a_pin_joins_that_pin_to_the_net_of_the_same_name`</sub>
- ネットリストが使う載り判定は、配線の頂点上・線分の途中・シンボルのピン上のラベルを載っていると認め、わずかでも浮いたラベルは認めない。 <sub>`the_label_attachment_test_accepts_vertices_segments_and_pins`</sub>
- 無名ネットには決定的な連番名(N001, N002, …)が付く。 <sub>`unnamed_nets_get_deterministic_sequential_names`</sub>
- 同一シンボルで同じピン番号を持つ2つの接続点(貫通端子)は内部短絡され、ネットのピン一覧には1回だけ載る。 <sub>`same_pin_number_points_short_internally`</sub>
- 貫通ピン1と普通のピン2を持つブロックでは、ピン1の左右の配線は1つのネットになりピン1は1回だけ載り、ピン2はそのネットに入らない。 <sub>`a_block_feedthrough_pin_joins_its_two_wires_into_one_net`</sub>
- 貫通ピン1と2を持つブロックでは、組ごとに別のネットになり、2つの組どうしは短絡しない。 <sub>`two_block_feedthrough_pins_make_two_separate_nets`</sub>
- 多段端子台は段どうしを決して短絡しない: 同じ極でも段aと段bは別々のネットになる(各段自身の左右接続点は貫通端子として今までどおり内部短絡される)。 <sub>`each_level_of_a_multilevel_terminal_block_is_an_independent_net`</sub>
- ワイヤに書かれた線番は、ネットラベルが無いネットの表示名になる。 <sub>`wire_number_names_a_net_without_a_label`</sub>
- ネットラベルは常に線番より優先され、線番は自動名 (N001) より優先される。 <sub>`net_name_prefers_label_then_wire_number_then_auto_name`</sub>
- ピン座標はシンボルの回転(Y下向き座標系で時計回り)と配置位置を反映する。 <sub>`pin_positions_apply_rotation_and_translation`</sub>
- ミラーは回転より先に、縦軸に対してピンを反転する。 <sub>`pin_positions_apply_mirror_before_rotation`</sub>
- LTEハーネス (基板側の配線4本が1本線に分岐し、その線がUSBプラグに着く) は別々の4ネットになり、各ネットは芯を通して基板のピン1本とプラグの同じ番号のピンを結ぶ。 <sub>`a_run_cable_keeps_each_core_its_own_net`</sub>
- コネクタの全ピンの上を通る1本線でも、どのピンも繋がない (ケーブルの区間は位置では繋がらない)。 <sub>`a_run_over_a_pin_column_joins_nothing`</sub>
- 2つのコネクタを全長1本線で結ぶケーブル (3.5mm AUX の L・R・GND) は、配線が1本も無くても芯ごとに1ネットになる。 <sub>`a_connector_to_connector_run_gives_one_net_per_core`</sub>
- 芯だけのネットは配線のあるネットの後ろに名前が付くので、そういうケーブルを足しても今あるネットの名前は変わらない。 <sub>`core_only_nets_are_named_after_wire_nets`</sub>
- 1本線が着く部品を動かしても、どの芯も同じピンに繋がったまま (接続は割当てで決まり、描いた位置では決まらない)。 <sub>`moving_the_landing_part_keeps_core_connectivity`</sub>
- 2本のポートのピンを配線1本で結ぶと接点ごとに1ネットになり、名前は接点の順に N001.<接点>、どれにも両方のピンがその接点付きで、共有の配線と一緒に載る。 <sub>`two_ports_joined_by_one_wire_split_into_one_net_per_contact`</sub>
- 分けない方では USB の配線は1ネットのまま。ポートの無い図面は、どちらの関数でも全く同じネット (JSON も同じで、contact のキーは無い) になる。 <sub>`without_ports_nothing_changes`</sub>
- かみ合わせの片側は自分のネットの中で全部の接点を素通しにするが、プラグとソケットは今も繋がらない: ポート → ソケット | プラグ → ラベル … ポートは接点のネットの組2つになる。 <sub>`a_mate_half_passes_contacts_through_but_does_not_conduct`</sub>
- ポートのネットの中で、接点と同じ名前の普通のピンはその接点に入る。名前の違う普通のピンは元の名前の残りのネットに入り、ポートの報告に載る。 <sub>`a_plain_pin_joins_the_contact_with_its_name`</sub>
- LTE ハーネスを、基板側4本の配線から1本線になってポートのピン 39.U3 1本で終わる形で描くと4ネットになり、どれも基板のピン1本とポートの接点1つを持つ。 <sub>`the_lte_harness_lands_on_one_port_pin`</sub>
- 普通の配線に「<ポートのラベル>.<接点>」という名前のラベルを置くと、ポートのネットのその接点1つに繋がる。 <sub>`a_dotted_label_taps_one_contact`</sub>
- 配線が1本も無く、2本のポートのピンの間を1本線で結んでも、芯ごとに1ネットになり、どれにも両方のポートが載る。 <sub>`a_run_between_two_ports_gives_one_net_per_core`</sub>
- 接点の組が違う2つのポートは共通の接点だけが繋がる。それ以外は自分のポートだけのネットになり、残りのネットは出ず、報告に載る。 <sub>`ports_with_different_contacts_join_only_the_shared_ones`</sub>
- 芯が2つのポートのかたまりを繋ぐと、接点のネットは前のネットで付いた元の名前をそのまま使い、新しい番号は使わない。 <sub>`a_contact_net_across_two_port_clusters_reuses_the_earlier_base`</sub>
- ネットのピンは「参照記号:ピン」と書き、ポートの接点を運ぶなら「/接点」を添える。 <sub>`a_net_pin_prints_with_its_contact`</sub>
- free_pins のシンボルのグリッド外の接続点へ引いた配線はつながる: 3.3mm 離れた2つの接続点に終わる2本の配線は、それぞれそのシンボルのピンを持つ別々のネットになる。 <sub>`wires_connect_to_off_grid_pins_of_a_free_pin_symbol`</sub>
- 定義がネット名を持つシンボル (接地の印) は、間に配線が無くても、そのピンどうしをその名前の1つのネットにまとめる。 <sub>`symbols_with_a_net_name_join_into_one_net`</sub>
- ネット名が無ければ、同じ印でもつながらない: 配線ごとに別のネットになる。 <sub>`symbols_without_a_net_name_stay_separate`</sub>
- シンボルのネット名は、離れた場所に置いた同じ名前のネットラベルともつながる。 <sub>`a_symbol_net_name_joins_a_label_of_the_same_name`</sub>
- 同じ値の電源の印が2つあれば、間に配線が無くても、その値の名前の1つのネットにまとまる。 <sub>`two_power_rails_with_the_same_value_join_into_one_net`</sub>
- 値の違う電源の印どうしはつながらず、それぞれの値の名前の別のネットになる。 <sub>`power_rails_with_different_values_stay_separate`</sub>
- 値が空の電源の印はネット名を持たず、何ともつながらない。空白だけの値も空とみなす。 <sub>`a_power_rail_with_a_blank_value_joins_nothing`</sub>
- 電源の印は、同じ名前のネットラベルとも、同じ名前を固定で持つ印とも、1つのネットにまとまる。 <sub>`a_power_rail_joins_a_label_and_a_fixed_net_mark_of_the_same_name`</sub>
- 配線の途中のコネクタ接点は素通しで、左右の配線は1つのネットになり、ネットには接点が参照記号とピン1つ分だけ載る。 <sub>`a_connector_contact_passes_the_wire_through_and_is_listed_once`</sub>
- 同じコネクタの2つの接点が別々のネットにあるとき、ネットリストは極の番号で J7:2 と J7:5 のように区別して載せ、J7:1 が2つ並ぶことはない。 <sub>`two_contacts_of_one_connector_are_listed_by_their_poles`</sub>
- 値が空 (または空白だけ) の接点は、これまでどおりピンの鍵が 1 のままになる。 <sub>`a_contact_without_a_pole_keeps_the_key_one`</sub>
- 極の番号は前後の空白を除いて使うので、「 5 」と「5」は同じ極になる。 <sub>`spaces_around_a_pole_are_ignored`</sub>
- 回転して置いた2ピンのネット名付きシンボルは、回転後の位置にあるどちらのピンもその名前のネットにつながる。 <sub>`a_rotated_two_pin_net_symbol_joins_both_pins`</sub>
- どの配線にも触れていないネット名付きシンボルは、ほかの部品のピンをネットへ引き込まない。 <sub>`a_lone_net_symbol_joins_no_other_part`</sub>
- J7 というラベルのポートがあるシートでも、ポートに接点2が無ければ、普通の配線の J7.2 ラベルは J7.2 という普通のネットのままで、ポートのネットにその配線のピンは入らない。 <sub>`a_dotted_label_with_no_matching_contact_is_an_ordinary_net_name`</sub>
- J7 というラベルのポートに接点「2」があれば、普通の配線の J7.2 ラベルはその接点に繋がり、接点のネットに入る。 <sub>`a_dotted_label_on_a_real_port_net_still_taps_the_contact`</sub>
- 番号のあるピンが1つも無いブロックは、ピン名でネットに参加する。そのピンへ届いた配線は、名前のついたネットのピンになり、未接続にはならない。 <sub>`unnumbered_block_pins_join_nets_under_their_names`</sub>
- 端子台の2つの端子に渡りを入れると、両方の端子の配線が1つのネットになる。 <sub>`a_terminal_jumper_joins_the_two_terminals_into_one_net`</sub>
- 端子番号を振り直した端子台では、振り直した番号で書いた渡りが効く。 <sub>`a_jumper_on_renumbered_terminals_joins_them`</sub>
- 隣り合わない端子の渡りも、その2つの端子をつなぐ。 <sub>`a_jumper_between_distant_terminals_joins_them`</sub>
- 端子台に無い端子を指す渡りは、何もつながない。 <sub>`a_jumper_to_a_missing_terminal_joins_nothing`</sub>
- シートの渡りの一覧には、端子台と、渡りでつながる2つの端子が並ぶ。 <sub>`jumper_links_list_the_shorted_terminals`</sub>
- ネットラベル名の前後の空白は無視するので、「P24 」と「P24」は同じネットになる。 <sub>`net_label_names_ignore_surrounding_spaces`</sub>
- 名前が空白だけのネットラベルは、配線をつながず、ネットの名前にもならない。 <sub>`blank_net_labels_are_ignored`</sub>
- 線番の違う配線がつながると、数として小さい番号が使われる (「10」より「9」、「W10」より「W9」)。 <sub>`the_numerically_smaller_wire_number_wins`</sub>
- 配線がつながるとき、手書きの名前は数字だけの線番より優先される。 <sub>`a_hand_written_wire_name_wins_over_a_number`</sub>
- 1つのネットに2種類の線番があると報告され、使われる線番が先頭に並ぶ。 <sub>`a_net_with_two_wire_numbers_is_reported`</sub>
- 配線の線番がすべて同じネットは、報告されない。 <sub>`a_net_with_one_wire_number_is_not_reported`</sub>
- 多段端子台の同じ極の段と段に渡りを入れると、その2つの端子が1つのネットになる。 <sub>`a_jumper_between_levels_joins_the_two_terminals`</sub>
- 2つのピンをまったく同じ位置に重ねると、配線が無くてもつながります。 <sub>`two_pins_on_one_point_form_one_net`</sub>
- 3つのピンが同じ位置に重なると、1つのネットになります。 <sub>`three_pins_on_one_point_form_one_net`</sub>
- 重なった2つのピンに配線をつなぐと、配線の先のピンも同じネットになります。 <sub>`a_wire_to_stacked_pins_joins_one_net`</sub>
- 1つの部品の別々のピンが同じ位置にあるときも、つながります。 <sub>`pins_of_one_symbol_on_one_point_are_connected`</sub>
- 2.5mm離れたピンどうしは、配線が無ければつながりません。 <sub>`pins_one_grid_apart_are_not_connected`</sub>
- ピンを重ねただけのネットの自動名は配線のあるネットの後ろになり、配線のあるネットの名前は変わりません。 <sub>`a_stacked_pin_net_is_named_after_the_wired_nets`</sub>
- 重ねたピンの位置にネットラベルを置くと、そのネットの名前になります。 <sub>`a_label_on_stacked_pins_names_the_net`</sub>
- ピンを重ねた図面は、長さ0の配線を置いた図面と同じつながりになり、どの方法で調べても変わりません。 <sub>`stacked_pins_need_no_zero_length_wire`</sub>
- 配線がなくネットラベルを置いただけの端子は、別のシートの部品と一緒に、その名前のプロジェクト全体のネットに入ります。 <sub>`a_label_on_an_unwired_pin_joins_the_net_across_sheets`</sub>
- ネット所在一覧には、ネットラベルを置いただけの端子も、そのシート番号と一緒に載ります。 <sub>`the_cross_reference_table_lists_a_pin_that_only_has_a_label`</sub>
- 電線リストは、ラベルの先にある、別のシートでラベルを置いただけの端子まで辿ります。 <sub>`the_wire_list_reaches_a_pin_that_only_has_a_label`</sub>
- 渡りでつながった端子に置いたネットラベルは、そのシートだけでなく別のシートに対しても、渡りを含むネット全体の名前になります。 <sub>`a_label_on_a_jumpered_terminal_joins_across_sheets`</sub>
- 1つのネットに違うラベルが2つあれば、片方が配線の届かない端子に置いてあっても指摘します。 <sub>`a_label_conflict_through_a_jumper_is_reported_for_the_project`</sub>
- 渡りでつながった端子に置いたラベルでシートがつながるとき、2つのシートで違う線番を指摘します。 <sub>`wire_numbers_are_compared_through_a_label_on_a_jumpered_terminal`</sub>
- ポートのネットのラベル名を、別のシートの渡りでつながった端子に置くと、シートがつながらないと警告します。 <sub>`a_port_label_on_a_jumpered_terminal_is_warned`</sub>
- 同じ名前のネットラベルを置いた端子は、どのシートにも配線がなくてもつながり、クロスリファレンス表にもそのネットが載ります。 <sub>`labels_join_terminals_across_sheets_without_any_wire`</sub>
- 1枚のシートで、配線のない2つの端子に同じネットラベルを置くと、1つのネットになります。ほかのネットの名前は変わりません。 <sub>`labels_join_unwired_terminals_of_one_sheet`</sub>
- 配線のない端子1つだけに置いたラベルと、機器のない電源の印は、つなぐ相手がないのでネットになりません。 <sub>`a_lone_label_and_lone_power_marks_form_no_net`</sub>
- 渡りでつながった端子に置いたラベルに相手がなければネットにならず、端子は未接続と指摘されます。別のシートに相手があれば、渡りの端子もすべてつながります。 <sub>`a_lone_label_on_jumpered_terminals_forms_no_net`</sub>
- ポートのネットのラベル名を、別のシートの配線のない端子に置いたときも、シートがつながらないと警告します。 <sub>`a_port_label_on_an_unwired_terminal_is_warned`</sub>
- シート1枚だけの検証でも、配線のない渡りの端子に置いたラベルを含めて、1つのネットにある違うラベルを指摘します。 <sub>`a_label_conflict_through_a_jumper_is_reported_for_one_sheet`</sub>
- プロジェクトの検証では、ラベルで別のシートの端子とつながる端子を未接続と指摘しません。相手のないラベルを置いた端子は、今までどおり指摘します。 <sub>`a_terminal_joined_by_a_label_to_another_sheet_is_not_reported_as_unconnected`</sub>
- プロジェクト全体のネットは、各シートのネットリストに出るネットをそのまま持ちます。 <sub>`the_netlist_of_a_sheet_is_a_view_of_the_project_netlist`</sub>
- プロジェクト全体のネットでも、端子の渡りとケーブルの芯は端子どうしを1つのネットにします。 <sub>`jumpers_and_cable_cores_join_in_the_project_netlist`</sub>
- 配線の端、ピン、ラベルは、離れが0.01mm未満なら同じ位置としてつながり、0.02mm離れているとつながりません。 <sub>`wire_ends_pins_and_labels_share_one_tolerance`</sub>
- 別の配線の途中で終わる配線は、接続点がなければつながりません。 <sub>`a_wire_ending_on_the_middle_of_a_wire_does_not_join`</sub>

### ngspiceランナー

- ngspiceの'print all'出力はノード電圧(v(n1)→n1)と枝電流(v1#branch)に解釈され、無関係な行は無視される。 <sub>`parse_print_all_reads_nodes_and_branches`</sub>
- 桁数の多い計算結果も、桁を落とさずに読み取ります。 <sub>`parse_print_all_keeps_all_digits`</sub>
- ngspiceの実行ファイルは MADAKE_NGSPICE環境変数→PATH→OS既定パス の優先順で探索され、存在しないenv指定は次へフォールバックする。 <sub>`find_in_prefers_env_then_path_then_candidates`</sub>
- 24V・6+6Ωの分圧回路のDC動作点は中点12V・電源電流2Aになる(ngspice必須。未導入時はスキップ)。 <sub>`run_op_solves_a_divider_when_ngspice_is_installed`</sub>
- 200V の回路でも100万分の数V の電圧差が計算結果に残り、ごく短い電線の電流を計算できます。 <sub>`small_drops_on_a_high_voltage_are_kept`</sub>
- 回路のすべての節点に値がある計算結果は、そのまま使われる。 <sub>`a_complete_solution_is_accepted`</sub>
- 値のない節点がある計算結果はエラーになり、どの節点かが分かる。 <sub>`a_solution_missing_a_node_is_an_error`</sub>
- 節点のある回路で計算結果が空のときはエラーになる。 <sub>`an_empty_solution_is_an_error`</sub>
- 数値として成り立たない値 (非数や無限大) がある計算結果はエラーになる。 <sub>`a_value_that_is_not_finite_is_an_error`</sub>
- ngspiceが正常終了しても、一部の節点の値しか出力しないときはエラーになる。 <sub>`a_partial_output_with_a_normal_exit_is_an_error`</sub>

### number_table

- 枚数の多い図面のシートは並べて調べますが、結果は必ずシートの順に戻ります。 <sub>`sheets_examined_side_by_side_come_back_in_order`</sub>
- 1枚のシートの調べが失敗したら、そのシートを抜かした結果を返さず、全体が失敗します。 <sub>`a_failure_on_one_sheet_is_not_hidden`</sub>

### panel

- フットプリントは自分の寸法どおりの矩形を占め、90度回すと幅と高さが入れ替わる。 <sub>`a_rotated_footprint_swaps_width_and_height`</sub>
- 盤外形は筐体と、その内側に一回り小さい取付板(部品を留める板)を描く。 <sub>`the_panel_outline_carries_a_mounting_plate_inside_it`</sub>
- インセットより小さい盤外形には取付板が無い(描く余地が残らない)。 <sub>`a_tiny_panel_outline_has_no_mounting_plate`</sub>
- DINレールは取付線を中心とした横帯として描かれるので、取付線に合わせた部品はレールに乗る。 <sub>`a_din_rail_is_a_band_centred_on_its_mounting_line`</sub>
- 右から左へ引いたレールも、左から右へ引いたものと同じ範囲を覆う。 <sub>`a_rail_drawn_backwards_covers_the_same_span`</sub>
- ダクトは45度のハッチ(斜線)で埋まる。斜線はダクトの内側に収まり、一定間隔なので隣り合うダクトでも線がそろう。 <sub>`a_duct_is_filled_with_45_degree_hatch_lines`</sub>
- 幅や高さの無いダクトには描く斜線が無い。 <sub>`a_flat_duct_has_no_hatch_lines`</sub>
- 回路図にあって盤シートにまだフットプリントが無い部品は、型番と外形寸法つきで「未配置」として並ぶ。 <sub>`parts_without_a_footprint_are_listed_as_unplaced`</sub>
- 型番の寸法が部品DBに無い部品も配置できる。既定の矩形の大きさで並び、置いたあとで直せる。 <sub>`an_unknown_type_number_falls_back_to_the_default_footprint_size`</sub>
- 盤シートがまだ1枚も無いプロジェクトでは、回路図の部品は全て未配置になる。 <sub>`without_a_panel_sheet_every_part_is_unplaced`</sub>
- 同じ部品が回路図に何度も出てきても未配置の一覧には1件だけ載る(リレーのコイルと接点は同じ参照記号の1台)。 <sub>`a_device_drawn_several_times_is_listed_once`</sub>
- まだ参照記号が付いていないシンボル(盤へ置くものが決まっていない)は未配置の一覧に出ない。 <sub>`symbols_without_a_reference_are_not_listed`</sub>
- 回路図に無い参照記号のフットプリントは「みなしご」として報告される(参照記号を変えた・部品を消したときに盤へ置き去りにしないため)。 <sub>`a_footprint_with_no_matching_part_is_reported`</sub>
- 参照記号を結び付けていないフットプリント(盤だけの部品)はみなしごとして報告しない。 <sub>`a_footprint_without_a_reference_is_not_reported`</sub>
- アイテム番号は読み順(上の段から先に、段の中は左から右へ)に振られる。 <sub>`item_numbers_follow_reading_order`</sub>
- 同じDINレールに乗った部品は、外形の高さが違っても同じ段として左から右へ数える。 <sub>`parts_on_the_same_rail_form_one_row`</sub>
- 採番は読み順で 1..N を振るので、図面のバルーンは左上から順に読める。 <sub>`renumbering_hands_out_one_to_n`</sub>
- アイテム番号がまだ無いフットプリントにはバルーンが出ない(採番するまで何も描かない)。 <sub>`an_unnumbered_footprint_has_no_balloon`</sub>
- バルーンはフットプリントの左上角のすぐ外の小さな円で、短い引出線で角と結ばれる。 <sub>`the_balloon_sits_outside_the_top_left_corner`</sub>
- 盤に置いた参照記号ごとのアイテム番号が引けるので、部品表にも同じ番号を出せる。 <sub>`item_numbers_can_be_looked_up_by_reference`</sub>
- 凡例表は同じシートの採番済み部品を番号順に「アイテム番号・参照記号・型番」で並べる。 <sub>`the_legend_lists_the_numbered_parts_in_order`</sub>
- まだ採番していない部品も番号欄を空けて末尾に並ぶので、盤の上の部品が黙って抜け落ちない。 <sub>`unnumbered_parts_come_last_in_the_legend`</sub>
- 凡例表は行が増えるぶんだけ下へ伸び、幅は列幅で決まった固定値になる。 <sub>`the_legend_table_grows_with_its_rows`</sub>
- 盤内部品配置表は、フットプリントをアイテム番号・参照記号・型番・位置・レールで並べる。 <sub>`the_placement_table_lists_position_and_rail`</sub>
- レールに乗せずに吊った部品は、配置表のレール欄が空欄になる。 <sub>`a_part_off_the_rail_has_an_empty_rail_column`</sub>
- レールは盤の上から順に番号を振るので、「レール1」は配置表でもプロパティでも同じレールを指す。 <sub>`rails_are_numbered_from_the_top_down`</sub>
- 取付板の上で重なっている2つのフットプリントは、両方を留められないので指摘される。 <sub>`overlapping_footprints_are_reported`</sub>
- 辺が触れているだけのフットプリントは指摘しない(レールに並べた部品どうしは普通に接する)。 <sub>`footprints_that_only_touch_are_not_reported`</sub>
- どのDINレールにも乗っていない部品は「お知らせ」として出るので、レールの間に浮いた部品に気づける。 <sub>`a_part_hanging_off_the_rails_is_noted`</sub>
- DINレールを1本も描いていない盤では吊り配置を報告しない(その盤は取付板へ直付けする設計のため)。 <sub>`a_panel_without_rails_reports_nothing_as_hanging`</sub>
- DINレールごとに、長さのどれだけが部品で埋まっているか(充填率)が出る。 <sub>`each_rail_reports_how_full_it_is`</sub>
- 充填率が80%を超えたレールは注意になる(部品を足す・触る余地が残っていないため)。 <sub>`a_rail_packed_over_eighty_percent_becomes_a_warning`</sub>
- これらの検査は盤シートだけを見るので、回路図シートから盤の指摘は出ない。 <sub>`the_panel_checks_ignore_schematic_sheets`</sub>
- フットプリントに結び付いた銘板はその下に少し隙間を空けて中央揃えで付き、指定すれば上に付く。単独の銘板は置いた位置のまま。 <sub>`a_tied_nameplate_sits_centred_under_its_footprint`</sub>
- 説明に追従する銘板は、1行目が回路図の同じ参照記号の説明になる。追従しなければ自分の文字のまま。 <sub>`a_nameplate_can_follow_the_schematic_description`</sub>
- 2つのフットプリントの間の寸法線は、軸方向の中心間距離を測り、部品を動かすと追従する。 <sub>`a_dimension_measures_between_footprint_centres_and_follows_them`</sub>
- 寸法線を動かすと線の位置が動く (測っている端は部品に付いたまま)。 <sub>`moving_a_dimension_moves_its_line`</sub>
- 型番の付いた銘板は、部品表に型番ごとの枚数で載る。 <sub>`nameplates_are_counted_in_the_bom`</sub>
- 印刷される盤シートには、銘板の文字と寸法の値が描かれる。 <sub>`the_printed_panel_sheet_draws_nameplates_and_dimensions`</sub>
- シートに無いフットプリントに結び付いた銘板や、無い部品を指す寸法線の端は拒否される。 <sub>`nameplates_and_dimensions_must_point_at_footprints_on_the_sheet`</sub>
- 揃えると、選んだ他のフットプリントの端または中心が最初に選んだ部品に揃い、1回のコマンドでundoできる。 <sub>`aligning_lines_footprints_up_with_the_first_one`</sub>
- 上下方向の揃えでは、DINレールに乗っている部品は動かさない (レールから外さない)。 <sub>`vertical_alignment_keeps_rail_mounted_footprints_on_their_rail`</sub>
- 等間隔にすると、両端の部品の間を等分して並べるか、指定の中心間隔で先頭から並べる。 <sub>`distributing_spaces_footprints_evenly_or_at_a_pitch`</sub>
- 2個未満の揃え・ピッチ無しで3個未満の等間隔・0以下のピッチは拒否される。 <sub>`too_few_footprints_or_a_bad_pitch_is_refused`</sub>
- 部品表に使うアイテム番号は、配置比較用の複製シートの番号を使わない。 <sub>`item_numbers_ignore_layout_comparison_copies`</sub>
- 盤内部品配置表は、配置比較用の複製シートの部品を重ねて載せない。 <sub>`the_placement_table_ignores_layout_comparison_copies`</sub>
- 銘板に使う機器の説明は、配置比較用の複製シートからは取らない。 <sub>`device_descriptions_ignore_layout_comparison_copies`</sub>

### 部品データベース

- 新規DBを開くとスキーマ作成とサンプル投入が一度だけ行われ、開き直しても再投入されない。 <sub>`open_creates_schema_and_seeds_samples_once`</sub>
- 部品は登録・型番キーでの更新・取得ができ、名称の部分一致やカテゴリ完全一致で検索できる。 <sub>`upsert_get_and_search`</sub>
- 3Dモデルの登録は、その部品の3Dモデルのパスだけを変え、ほかの項目は変えません。 <sub>`setting_the_3d_model_changes_nothing_else`</sub>
- 空のパスを保存すると、3Dモデルの登録が解除されます。 <sub>`an_empty_path_unregisters_the_3d_model`</sub>
- 部品DBにない型番には3Dモデルを登録できず、部品も追加されません。 <sub>`a_3d_model_needs_a_registered_part_number`</sub>
- 電線品番は登録でき、線色+線径の完全一致で引き当てられる。 <sub>`wire_parts_crud_and_lookup`</sub>
- 旧スキーマv1のDBは開いた時点でv2へ移行され、既存データを保持したままspice_model列が使えるようになる。 <sub>`v1_database_migrates_to_v2_preserving_data`</sub>
- 旧スキーマv2のDBは開いた時点でv3へ移行され、既存データを保持したままcontact_config列が使えるようになる。 <sub>`v2_database_migrates_to_v3_preserving_data`</sub>
- 同梱のサンプルリレーは接点構成を持っているので、配置直後から接点数超過の検証ができる。 <sub>`sample_relay_part_has_a_contact_configuration`</sub>
- 旧スキーマv3のDBは開いた時点でv4へ移行され、既存データを保持したままplc_module列が使えるようになる。 <sub>`v3_database_migrates_to_v4_preserving_data`</sub>
- 前のバージョンで作られた部品DBを開くと同梱のPLCモジュールのサンプルが追補されるので、モジュールを手で登録しなくてもPLC I/O図面を作れる。 <sub>`an_older_database_gains_the_bundled_plc_module_samples`</sub>
- 同梱サンプルには三菱・Siemens・Allen-Bradleyのアドレス体系をひと通り含むPLCモジュールが入っている。 <sub>`sample_plc_modules_cover_the_three_address_styles`</sub>
- PLCモジュールの一覧はモジュール定義を持つ部品だけを返すので、普通の部品がモジュールライブラリに紛れ込まない。 <sub>`the_plc_module_list_contains_only_parts_with_a_module_definition`</sub>
- 旧スキーマv5のDBは開いた時点でv6へ移行され、既存データを保持したまま盤レイアウト用のフットプリント寸法の列が使えるようになる。 <sub>`v5_database_migrates_to_v6_preserving_data`</sub>
- 同梱のサンプル部品はフットプリント寸法を持っているので、盤シートへ置くと既定の矩形ではなくその部品の外形で入る。 <sub>`sample_parts_have_footprint_sizes`</sub>
- 前のバージョンで作られた部品DBを開くと、寸法の無い同梱サンプルにフットプリント寸法が追補される(自分で入れた寸法は書き換えない)。 <sub>`an_older_database_gains_the_bundled_footprint_sizes`</sub>
- 幅か高さの片方しか入っていない部品はフットプリント寸法を持たない扱いになる(外形を描くには両方必要なため)。 <sub>`a_half_filled_footprint_size_is_not_used`</sub>
- DBパスの既定はOSのアプリデータフォルダで、MADAKE_PARTS_DBで上書きできる。 <sub>`default_path_respects_env_override`</sub>
- 旧スキーマv7の部品DBは端子の定義の列が足され、登録した端子の定義は読み出せる。 <sub>`a_terminal_definition_is_stored_and_read_back`</sub>
- 端子の容量を保存すると、本数と線径だけが変わる。空の値は登録を削除する。 <sub>`the_terminal_capacity_is_saved_on_its_own`</sub>
- 本数0、0以下の線径、登録がない型番は拒否し、何も変わらない。 <sub>`an_impossible_terminal_capacity_is_refused`</sub>
- 部品は端子に接続できる本数と線径を保持し、以前の部品DBの部品は空欄になる。 <sub>`a_part_keeps_the_capacity_of_its_terminals`</sub>
- 読み取れない端子の定義を持つ部品は、登録を断る。 <sub>`an_unreadable_terminal_definition_is_refused`</sub>
- 旧スキーマv6のDBは開いた時点でv7へ移行され、既存データを保持したまま端子台の種別列が使えるようになり、同梱の端子台サンプルに種別が入り、端子台付属品のサンプルが足される。 <sub>`v6_database_migrates_to_v7_with_terminal_kinds_and_accessory_samples`</sub>
- 部品DBから作る部品表の引き当て表には、登録のある型番ごとにメーカ・品名・価格・通貨・購入先が入り、登録の無い型番は入らない。 <sub>`the_bom_catalog_holds_only_registered_part_numbers`</sub>
- 新しく作った部品DBには、種別入りの端子台サンプルと端子台付属品3種のサンプルが最初から入っている。 <sub>`a_new_database_has_terminal_kinds_and_accessory_samples`</sub>
- 部品データベースを新しい版に更新しても利用者の部品は残り、更新前のファイルの写しも隣に残ります。 <sub>`updating_the_database_keeps_a_copy_of_the_old_file`</sub>
- 部品データベースの更新が途中で失敗したら、元の版のまま何も変わりません。 <sub>`a_failed_update_leaves_the_database_at_the_old_version`</sub>
- 古い版のアプリで新しい部品データベースを開いて部品を編集しても、知らない端子の定義は消えません。 <sub>`an_older_app_keeps_the_terminal_definition`</sub>

### pin_groups

- 「範囲:名前」1項目と、ダッシュの無い単ピン指定は、それぞれ1つのグループとして解析される。 <sub>`a_range_and_a_single_pin_each_parse_to_one_group`</sub>
- チャート順で終点が始点より前に書かれた範囲は不正として報告され、グループにならない。 <sub>`a_backwards_range_is_reported_as_invalid`</sub>
- そのインスタンスに無いピンを指す範囲は不明ピンの診断コードで報告され、グループにならない。 <sub>`a_range_with_an_unknown_pin_is_reported`</sub>
- コロンが無い・範囲が空といった読めない記述はパニックせず不正として報告され、残りの項目は解析される。 <sub>`unparseable_text_is_reported_without_panicking`</sub>
- チャート順の範囲が重なる2つのグループはどちらも報告されグループにならないが、重ならない3つ目は残る。 <sub>`overlapping_groups_are_both_rejected`</sub>
- 多段端子台のチャート順は段ごとに並ぶ (1a,2a,…,1b,2b,…) ので、"1a-4a"のような範囲は1段の中で連続する。 <sub>`a_multilevel_range_within_one_level_parses`</sub>
- キャプションの折り返しは4文字ごとに順番どおり分割し、横書きの行を積んで縦書きを近似する。 <sub>`wrap_caption_splits_into_chunks_of_four`</sub>
- シンボル左側のピンにかける括弧は、いちばん上から下のピンまで縦棒でつながり、キャプションはさらに左に置かれる。 <sub>`a_bracket_on_left_pins_is_a_vertical_bar_further_left`</sub>
- ピン番号そのものに「-」が入っている端子はピングループに指定できず、「存在しないピン」ではなく使えない理由がそのまま報告される。 <sub>`a_pin_number_containing_a_hyphen_is_refused_with_its_own_reason`</sub>
- 多段端子台で2段目の端子にかけたグループの括弧は、その段の列の外側に出る (列と列の間には入らない)。 <sub>`a_multilevel_group_brackets_the_outside_of_its_own_column`</sub>
- 端子台の端子番号が上書きされていても、表示ラベルで書かれたピングループの範囲はピンを見つけて括弧を描き、「存在しないピン」も報告しない。 <sub>`a_range_written_with_the_displayed_labels_still_draws_its_bracket`</sub>
- 端子番号を上書きした多段端子台でも、1段ぶんの端子を指す範囲は上書きが無いときと同じようにその段の列に括弧を掛ける。 <sub>`a_multilevel_range_still_brackets_its_own_column_after_an_override`</sub>
- 多段端子台の段をまたぐ範囲は、黙って何も描かれるのではなく報告される: 段ごとに外側の辺が逆なので、1本の括弧では囲めないため。 <sub>`a_range_across_two_levels_is_reported_instead_of_silently_skipped`</sub>
- シンボルの2つの辺にまたがるピン (向きが揃わない) への括弧は拒否される: まっすぐな括弧にならないため。 <sub>`a_bracket_across_mixed_pin_directions_is_refused`</sub>

### pin_wiring

- プラグのピンは用紙上の位置で返り、向きは回転と反転に合わせて変わる。 <sub>`pin_direction_follows_rotation_and_mirror`</sub>
- コネクタの接点は極の番号で指せる。「J7.5#1」は値が5の接点を指し、get_pins もその接点のピンを鍵 5 で並べる。 <sub>`connect_pins_reaches_a_contact_by_its_pole`</sub>
- ブロックの名前付きピンは番号・名前・外側の位置で返り、外形は丸めた後の大きさで返る。 <sub>`block_pins_and_outline_are_reported`</sub>
- 参照記号で引くとその参照記号の部品を全部返し、entity id で引くとその部品だけを返す。 <sub>`parts_are_found_by_reference_or_entity_id`</sub>
- ピン指定は最後の「.」で分け、ピン番号で探してから名前で探す。 <sub>`a_pin_is_resolved_by_number_then_by_name`</sub>
- 誤ったピン指定は、直すのに要るもの(書き方・似た参照記号・部品のピン・選ぶentity id)を添えて断られる。 <sub>`a_wrong_specifier_is_refused_with_candidates`</sub>
- 左右向きのピンどうしは Z 字で結ばれ、縦の区間は2本の中央の2.5mmグリッド上に来る。 <sub>`horizontal_pins_get_a_z_route`</sub>
- 上下向きのピンどうしは Z 字で結ばれ、横の区間は中央に来る。 <sub>`vertical_pins_get_a_z_route`</sub>
- 左右向きと上下向きのピンは L 字で結ばれ、各端は自分の向きへ出る。 <sub>`mixed_pins_get_an_l_route`</sub>
- すでに一直線に並んだピンは、向きにかかわらず直線1本で結ばれる。 <sub>`aligned_pins_get_a_straight_wire`</sub>
- グリッドから外れたピンでも端点はピンの位置のままで、曲がる位置だけグリッドにそろう。 <sub>`off_grid_pins_keep_their_ends`</sub>
- 経由点があると順に通り、そろっていない区間には水平を先にした角を1つ足す。 <sub>`via_points_are_passed_in_order`</sub>
- かみ合わせの組は、どちらの向きでもオスがどちら側でも、プラグとソケットを5mm離して向かい合わせに置く。参照記号は両方に、値はソケットに付く。 <sub>`a_mate_pair_faces_each_other_in_every_layout`</sub>
- 経路が別のピンの上を通るとネットリスト上そのピンもつながってしまうので断り、どのピンかを知らせる。 <sub>`a_route_that_passes_over_another_pin_is_refused`</sub>
- 同じピンどうしの配線は、番号で書いても名前で書いても断られる。 <sub>`wiring_a_pin_to_itself_is_refused`</sub>
- 1つの部品に同じピン番号が2つある(貫通端子)ときは、番号だけの指定を両方の候補つきで断り、「#n」で片方を選べる。 <sub>`a_through_terminal_side_is_chosen_with_an_occurrence`</sub>
- 貫通ピンを持つブロックでは、番号だけの指定は両方の候補つきで断られ、「#1」は左のピン、「#2」は右のピンになる。 <sub>`a_block_feedthrough_pin_is_chosen_with_an_occurrence`</sub>
- かみ合わせの組は2.5mmグリッドにのり、2つは接するだけなので、整頓指標は組を重なりにもグリッド外にも数えない。 <sub>`a_mate_pair_is_tidy`</sub>
- かみ合わせの組のプラグ側は参照記号を印字しないので、共有する記号はソケット側に1回だけ描かれる。 <sub>`the_plug_hides_the_shared_designator`</sub>
- get_pins はポートのピンの接点を出し、普通のピンには出さない。 <sub>`part_pins_show_contacts`</sub>
- 番号のないピンのブロックはピン名で配線できる (get_pins は名前を鍵として返し、connect_pins はそれを受け付ける)。すき間と見出しの行はピンではない。 <sub>`unnumbered_block_pins_are_reported_and_wired_by_name`</sub>

### PLC I/O

- 三菱式のアドレスは8進で数えるので、Xモジュールの8点目はX8ではなくX10になる。 <sub>`mitsubishi_addresses_count_up_in_octal`</sub>
- Siemens式のアドレスは「バイト.ビット」で1バイト8点なので、9点目は%I1.0になる。 <sub>`siemens_addresses_are_written_as_byte_and_bit`</sub>
- Allen-Bradley式のアドレスは「ワード/ビット」で1ワード16点なので、17点目はI:1/0になる。 <sub>`allen_bradley_addresses_are_written_as_word_and_bit`</sub>
- アドレスの自動採番は開始点をずらせるので、2枚目のモジュールは1枚目の続きから振れる。 <sub>`auto_addresses_can_start_from_a_point_offset`</sub>
- モジュール定義は置くべき動的シンボルを知っている (入力=plc_di_{n}p、出力=plc_do_{n}p)。 <sub>`a_module_definition_names_its_drawing_symbol`</sub>
- モジュール定義は部品DBのJSON列を往復しても内容が変わらない。 <sub>`a_module_definition_round_trips_through_json`</sub>
- 割付表はアドレス・信号名・コメントの3列でCSVになり、読み直すと同じ行に戻る。 <sub>`the_assignment_table_round_trips_through_csv`</sub>
- マイナスや等号で始まる信号名・コメントは、割付表をCSVに書き出して読み直しても変わらない。 <sub>`names_starting_with_a_sign_survive_the_csv_round_trip`</sub>
- 見出し行の無いCSVもデータとして読めるので、見出しを付けずに書き出した表もそのまま取り込める。 <sub>`a_csv_without_a_header_row_is_still_read`</sub>
- CSVの取り込みは対象モジュールの行だけを置き換え、他のモジュールの割付はそのまま残る。undo一発で元の表に戻る。 <sub>`importing_a_csv_replaces_only_the_target_module`</sub>
- 3列に足りない行があるCSVは拒否され、図面の割付表は元のまま変わらない。 <sub>`a_malformed_csv_row_is_refused_without_changing_the_table`</sub>
- 割付表の各点は、図面の結線から接続先の機器と線番を拾ってくる。 <sub>`each_point_picks_up_its_target_and_wire_number_from_the_drawing`</sub>
- 図面に置かれたPLCモジュールは点数と入出力の種別つきで一覧でき、エディタの選択肢にできる。 <sub>`placed_modules_are_listed_with_their_point_count_and_kind`</sub>
- I/O図面の生成はシートを1枚増やし、そのラダーにはモジュールの点数ぶんのラングが並ぶ。 <sub>`generating_an_io_drawing_makes_one_rung_per_point`</sub>
- 同じモジュールのI/O図面をもう一度作ると、新しいシートには使われていない名前が付き、シート名は重複しない。 <sub>`a_second_io_sheet_of_a_module_gets_a_free_name`</sub>
- 生成したラングへ現場機器を結線すると、その機器が割付表の対応する点の接続先になる。 <sub>`a_device_wired_onto_a_generated_rung_becomes_that_points_target`</sub>
- ラングは指定したラング間隔で並び、先頭の指定本数ぶんの位置は空けられる。 <sub>`rungs_follow_the_requested_spacing_and_leading_skip`</sub>
- 生成したページ全体が1回の編集なので、undo一発でシートごと消える。 <sub>`a_generated_io_page_is_undone_in_one_step`</sub>
- 2回生成すると1枚目を上書きせず、2枚目のシートが増える。 <sub>`generating_twice_adds_a_second_sheet`</sub>
- 生成したI/Oページには ERC の指摘が出ない (全ての点が結線され、電線の端はどこかに繋がっている)。 <sub>`a_generated_io_page_passes_the_electrical_rule_check`</sub>
- 割付表が空のモジュールを生成すると、同じ1回の編集の中で自動採番したアドレスが表に入る。 <sub>`generating_fills_an_empty_assignment_table_with_auto_addresses`</sub>
- 生成しても既存の信号名は保たれる (信号名・コメントは割付表が正)。 <sub>`generating_keeps_the_signal_names_already_in_the_table`</sub>
- 横バス形式は上にバスを横に引き、点ごとに縦のラングを下のモジュールへ下ろす (点は左から右へ並ぶ)。ページはERCを通る。 <sub>`the_horizontal_bus_style_drops_vertical_rungs_left_to_right`</sub>
- 「収まる場合のみ同居」では、最後に生成したページの残りのラングに丸ごと入るモジュールは、新しいページではなくそのページへ入る。 <sub>`share_if_fits_puts_a_small_module_on_the_last_page`</sub>
- 「収まる場合のみ同居」で残りのラングに入らないモジュールは、丸ごと新しいページへ行く。 <sub>`share_if_fits_starts_a_new_page_when_the_module_does_not_fit`</sub>
- 「同居し必要なら分割」では、最後のページの残りのラングを分割の単位ごとに埋め、残りは新しいページへ続ける。各片は分割片のシンボルで描かれ続き参照が付き、undo一発ですべて消える。 <sub>`share_or_split_fills_the_last_page_and_continues_on_a_new_one`</sub>
- 「同居し必要なら分割」では、1ページに入らない大きなモジュールは必要な枚数のページに分かれ、どの片も1ページに収まる。 <sub>`share_or_split_spreads_a_big_module_over_several_pages`</sub>
- I/O図面の生成で追加したシートの表題欄には、プロジェクトの会社名と共通の図番が入る。元に戻す1回で、シートごと消える。 <sub>`a_generated_sheet_shows_the_company_and_the_common_drawing_number`</sub>
- シートごとに図番が違うプロジェクトでは、生成したシートの図番は空のままになり、ほかのシートの図番と重複しない。 <sub>`a_generated_sheet_does_not_repeat_a_sheet_specific_drawing_number`</sub>
- 生成したモジュールは、同じ参照記号で配置済みのモジュールの型番を引き継ぐ。部品表の型番が空にならない。 <sub>`a_generated_module_takes_over_the_part_number_of_the_placed_module`</sub>
- 機器を母線の近くに置いても、段の見出しは線番に重ならない。1段目ではいつも、間隔が12.5mm以上のときはどの段でも重ならない。 <sub>`a_row_heading_stays_clear_of_the_wire_number_near_the_bus`</sub>
- 分割の単位0や、ページにラングが1つも残らない先頭スキップは断られ、図面は変わらない。 <sub>`a_zero_split_unit_or_an_oversized_start_skip_is_refused`</sub>
- 同居できるのは同じラダー形式・同じラング間隔で生成したページだけで、違えば次のモジュールは新しいページから始まる。 <sub>`a_page_of_another_style_or_spacing_is_not_shared`</sub>
- 2.5mmグリッドの正の倍数でないラング間隔は断られるので、生成したページは必ずグリッドに乗る。 <sub>`an_off_grid_rung_spacing_is_refused`</sub>
- I/Oレポートは各点をアドレス・信号名・接続先・線番・コメントで並べ、プロジェクト全体版では先頭にモジュールの参照記号が付く。 <sub>`the_io_report_lists_address_signal_target_wire_number_and_comment`</sub>
- ケーブルの芯でつながる点にも接続先が入り、芯が分かれた配線の線番が入る。 <sub>`a_point_fed_by_a_cable_core_gets_its_target_and_wire_number`</sub>
- 配置比較用の複製シートにあるモジュールは、一覧に重ねて載らず、接続先も二重に読まれない。 <sub>`a_layout_copy_does_not_double_the_module_or_its_targets`</sub>
- 最後のI/Oページの後ろに配置比較用の複製シートがあっても、次のモジュールは元のページに同居する。 <sub>`a_layout_copy_is_not_chosen_as_the_page_to_share`</sub>
- 先頭にBOMが付くExcelのCSVも、BOMが無いCSVと同じように読み込まれる。 <sub>`a_csv_starting_with_a_byte_order_mark_is_read_like_any_other`</sub>
- ケーブルの芯から分かれた配線が着く点には、ケーブルの反対側の機器が接続先として入る。 <sub>`a_point_on_a_breakout_wire_gets_the_other_end_of_the_cable`</sub>
- 記号・カンマ・引用符・日本語を含む値は、CSVに書き出して読み直しても変わらない。 <sub>`special_characters_survive_the_csv_round_trip`</sub>
- 改行を含むコメントは、CSVに書き出して読み直しても1行のまま変わらない。 <sub>`a_line_break_inside_a_cell_survives_the_csv_round_trip`</sub>
- 引用符が閉じられていないCSVは、引用符が始まった行を示して拒否する。 <sub>`an_unclosed_quote_is_refused`</sub>
- 別々のシートの2つのモジュールが同じ参照記号なら、両方を一覧に載せて重複の印を付ける。 <sub>`two_modules_with_one_reference_are_marked_as_duplicates`</sub>
- 入力モジュールと出力モジュールが同じ参照記号なら、点番号が重ならなくても重複にする。 <sub>`an_input_and_an_output_module_with_one_reference_are_duplicates`</sub>
- 1つのモジュールを点の範囲ごとに分けて置いた場合は重複にしない。 <sub>`pieces_of_one_module_are_not_duplicates`</sub>
- 生成したI/Oページのモジュールは、配置済みのモジュールと同じものなので重複にしない。 <sub>`a_generated_page_is_not_a_duplicate_of_the_placed_module`</sub>
- 2つのモジュールが同じ参照記号を使っていると、I/Oレポートのモジュール欄に重複と表示する。 <sub>`the_io_report_marks_a_duplicated_module_reference`</sub>
- 重複の表示は、帳票の言語で書く。 <sub>`the_duplicate_mark_follows_the_language`</sub>
- 生成したページを並べ替えると、分割したモジュールの「続き」に書かれたシート番号も新しくなる。 <sub>`moving_a_sheet_updates_the_continuation_numbers`</sub>
- 生成したページより前のシートを削除すると「続き」の番号が詰まり、元に戻すと番号も戻る。 <sub>`removing_a_sheet_updates_the_continuation_numbers_and_undo_restores_them`</sub>
- 利用者が書き換えた「続き」の文字は、シートを移動してもそのまま残る。 <sub>`a_rewritten_continuation_note_is_not_touched`</sub>
- シートの移動を元に戻しても、やり直しても、「続き」の番号は毎回いまのシートの並びと合う。 <sub>`undo_and_redo_of_a_sheet_move_keep_the_continuation_numbers_right`</sub>
- シートの削除を元に戻しても、やり直しても、「続き」の番号は毎回いまのシートの並びと合う。 <sub>`undo_and_redo_of_a_sheet_removal_keep_the_continuation_numbers_right`</sub>
- 分割したページを複製すると、複製の「続き」も元のページと同じ次のページを指す。複製を元に戻しても、やり直しても番号は合う。 <sub>`a_copied_page_continues_to_the_same_next_page_as_the_original`</sub>
- 複製したページの「続き」の番号も、あとでシートを削除すると新しい番号になる。 <sub>`the_note_on_a_copied_page_follows_later_sheet_changes`</sub>
- 削除したシートを別の位置に戻すと、「続き」は新しい位置の番号になる。元に戻す操作と、やり直しもできる。 <sub>`a_sheet_restored_at_another_position_gets_the_current_numbers`</sub>
- 分割したページと空のシートを削除し、ページの削除だけを巻き戻したあとでも、その巻き戻しと以前の編集を順に元に戻せる。 <sub>`reverting_the_removal_of_a_split_page_can_be_undone`</sub>
- シートの移動だけを巻き戻しても、そのあとに利用者が書き換えた「続き」の文字は残る。 <sub>`reverting_a_sheet_move_keeps_a_note_the_user_rewrote`</sub>
- 元に戻す操作とやり直しを繰り返しても、画面へ送る変更の数は増えない。 <sub>`repeated_undo_and_redo_do_not_grow_the_changes`</sub>
- 「続き」の番号が変わらないシートの移動では、画面へ送る変更は移動の1件だけになる。 <sub>`a_move_that_changes_no_number_rewrites_no_note`</sub>
- マクロで別のシートに貼り付けた「続き」の文字は、シート番号が変わってもそのまま残る。元のページの番号は更新される。 <sub>`a_continuation_note_pasted_by_a_macro_is_left_alone`</sub>
- 先頭付近に閉じていない引用符がある長いCSVも、待たされることなく、その行を示して拒否される。 <sub>`a_long_csv_with_a_stray_quote_is_refused`</sub>
- セルの中の改行の前後に二重の引用符があっても、セルはそこで終わらない。 <sub>`escaped_quotes_around_a_line_break_stay_inside_the_cell`</sub>
- 機器の端子に直接重ねたPLCの点は、配線が無くてもその端子が接続先になる。線番は空欄のまま。 <sub>`a_point_stacked_on_a_device_pin_gets_that_pin_as_its_target`</sub>

### port

- ポートに繋がった普通のピンで、名前がどの接点とも合わないものは、ピン・ポート・接点を書いた警告になる。接点と同じ名前のピンは警告にならない。 <sub>`a_plain_pin_on_a_port_is_a_warning`</sub>
- 繋がった2つのポートのうち1つにしか無い接点は情報として知らせる。かみ合わせの片側にだけ繋いだポートでは出さない。 <sub>`a_contact_on_only_one_of_two_ports_is_reported_as_info`</sub>
- 区間ケーブルの芯の接点がポートのピンからなくなった (後でブロックを直した) ときは、その接点を書いた「芯の行き先なし」として知らせる。 <sub>`a_core_on_a_removed_contact_is_reported`</sub>
- 接点をすべて消したピンで、接点を指定している芯は、その接点を名指しで割当て無しと報告される (黙って普通のピンに載せない)。 <sub>`a_core_on_a_pin_without_contacts_is_reported`</sub>
- あるシートではポートのラベルなのに、別のシートではポートの無いネットに載っているラベルは、シートが繋がらないのでプロジェクトの警告になる。 <sub>`a_port_label_without_a_port_on_another_sheet_is_a_warning`</sub>
- 「ポートのラベル.接点」のラベルが別のシートのポートにつながるときは情報として知らせる (別の信号名のつもりでつながったことに気付けるようにする)。 <sub>`a_dotted_label_joining_a_port_on_another_sheet_is_reported`</sub>

### potential_tests

- 電池は、+側のネットに電源の電圧、−側のネットに0Vの直流の電位を与えます。 <sub>`a_battery_gives_two_dc_potentials`</sub>
- 単相の交流電源は、相のネットと中性線のネットを与えます。 <sub>`an_ac_source_gives_a_phase_and_a_neutral`</sub>
- 三相の交流電源は、線間電圧を持つL1・L2・L3と、中性線、保護接地を与えます。 <sub>`a_three_phase_source_gives_three_phases`</sub>
- ラベルに指定した電位は、全シートのそのネットの電位になり、電源の印の指定も同じように使います。 <sub>`an_entered_potential_applies_to_the_whole_net`</sub>
- ネット名だけでは電位を決めません。L1・N・E・P10・COMは不明のままです。 <sub>`a_name_alone_gives_no_potential`</sub>
- 1つのネットに異なる電圧を指定すると、両方の値とシートを示すエラーになります。 <sub>`two_entered_potentials_on_one_net_are_an_error`</sub>
- 1つの電源の+と−、直流と交流の電源、または異なる相をつなぐとエラーになります。 <sub>`joining_different_supply_potentials_is_an_error`</sub>
- 直列の電池、同じ向きの並列の電池、0V側の保護接地は、エラーにしません。 <sub>`ordinary_dc_arrangements_are_not_errors`</sub>
- 電源の両側に電圧を指定したときは、その差が電源の電圧と合わなければエラーになります。 <sub>`entered_voltages_must_match_the_source_between_them`</sub>
- 電源の両側に同じ電圧を指定すると、エラーは電源の電圧、指定の差、両側の場所を示し、3つとも選択できます。 <sub>`the_same_voltage_on_both_sides_of_a_source_names_what_conflicts`</sub>
- 相の電位は遮断器の先のネットに引き継ぎ、接点を通じて2つの電源が届くネットはエラーにせず不明にします。 <sub>`a_potential_follows_protective_devices_without_raising_errors`</sub>
- 整流器や変圧器を置いただけでは、電位の食い違いにしません。 <sub>`a_rectifier_or_transformer_raises_no_conflict`</sub>
- 種類に合わない項目を持つ電位の指定は受け付けません。 <sub>`a_potential_definition_is_checked`</sub>
- 電位を指定するとラベルに書き込み、元に戻すと指定前の状態になり、解除すると指定が消えます。 <sub>`set_potential_is_one_undo_step`</sub>
- ラベルでも電源の印でもない部品と、項目が合わない指定は受け付けません。 <sub>`set_potential_refuses_other_targets_and_bad_fields`</sub>
- 検証は、電位の食い違いをシート1枚でもプロジェクト全体でも1件だけ指摘します。 <sub>`verification_reports_the_conflict_once`</sub>
- 電源でつないだ中性線と保護接地、接地した0Vと中性線、接地したインバータの出力は、エラーにしません。 <sub>`ordinary_earthing_is_not_an_error`</sub>
- 接地のないネットで直流の0Vと交流の中性線をつなぐとエラーです。相や、指定した24Vを接地してもエラーです。 <sub>`wrong_joins_with_earth_or_neutral_are_errors`</sub>
- 指定した電圧が、そのネットの交流電源の電圧と違えばエラーです。相を決めないLの指定は、どの相とも食い違いません。 <sub>`an_entered_ac_voltage_must_match_the_source`</sub>
- +側だけに指定した電圧も直流電源の電圧と比べます。ただし、直列の電源の1つかもしれないときは比べません。 <sub>`an_entered_positive_voltage_is_checked_without_the_negative_one`</sub>
- 電圧の違う電源を並列につなぐと、両方を示す警告になります。同じ電圧や、電圧の指定がない電源では警告しません。 <sub>`parallel_sources_of_different_voltage_are_a_warning`</sub>
- 交流を出力する変換器の出力は接地できますが、2つの出力端子をつなぐとエラーになります。 <sub>`an_ac_converter_output_may_be_earthed_but_not_shorted`</sub>
- 食い違いのあるネットは不明のままで、遮断器の先のネットの電位を引き継ぎません。 <sub>`a_net_with_a_conflict_stays_unknown`</sub>
- 電位は、端子台のジャンパと、別のシートの区間ケーブルの芯の先にも届きます。そこで食い違うとエラーになります。 <sub>`jumpers_and_cable_cores_carry_a_potential`</sub>
- ラベルの写し、複製したシート、整えバリアントは同じ電位を持つので、食い違いになりません。 <sub>`copies_of_a_potential_are_not_conflicts`</sub>
- 電源の印の電位の指定を元に戻すと、図面は完全に元どおりになり、やり直すと同じ結果になります。同じ指定の繰り返しは履歴を増やしません。 <sub>`undo_and_redo_of_a_potential_are_exact`</sub>
- 2つの相の間に描いた単相電源は、2番の端子をNとせず、そこに指定した相を使います。 <sub>`an_entered_phase_overrides_the_neutral_of_a_single_phase_source`</sub>
- 電位が食い違うネットには、不一致の印が付きます。 <sub>`a_conflicted_net_is_marked`</sub>
- 電位の一覧の行を選ぶと、ほかのラベルや配線より先に、電位を指定したラベルを選びます。 <sub>`a_row_points_at_the_label_with_the_entered_potential`</sub>
- ラベルも線番もないネットは、名前のないネットとしてピンを1つ添えて一覧にし、選ぶと配線を選びます。 <sub>`an_unnamed_net_is_told_apart_by_a_pin`</sub>
- 電位が食い違うネットは、指定と電源の端子のすべてを、シートとゾーンを添えて示します。 <sub>`a_conflicted_row_lists_every_specification`</sub>
- ネットがない図面の電位の一覧は空です。 <sub>`a_drawing_without_nets_gives_an_empty_list`</sub>
- 電位の指定は一覧に反映され、元に戻すと消え、やり直すと戻ります。 <sub>`the_list_follows_set_potential_undo_and_redo`</sub>
- 食い違いの相手が保護接地の印のときは、参照記号がなくても、名前を添えた接地の印として示します。 <sub>`an_earth_mark_in_a_conflict_is_listed_with_a_name`</sub>
- 名前のないネットは、シンボルのピン番号ではなく、図面に印字する端子番号で見分けます。 <sub>`an_unnamed_net_shows_the_printed_terminal_number`</sub>
- 同梱の接地のシンボルにも電位を指定できます。つながっているネットの電位になり、一覧の行はそのシンボルを選び、元に戻すと消えます。 <sub>`a_potential_can_be_entered_at_an_earth_symbol`</sub>
- 指定を解除すると、属性そのものを削除します。 <sub>`clearing_a_potential_removes_the_attribute`</sub>
- ラベルの名前と電位は1回の操作で変わります。電位が正しくないときは名前も変わらず、元に戻す操作1回ですべて戻ります。 <sub>`the_name_and_the_potential_of_a_label_change_together`</sub>
- 複数のシートの同じ名前のラベルは1行になり、配置案の複製シートは数えません。2つのラベルの値が違えば、両方を挙げて不一致にします。 <sub>`labels_on_several_sheets_are_one_row_without_layout_copies`</sub>

### project_sim_tests

- 2枚目のシートのランプは、ネットラベルを通じて1枚目の電池から給電されます。 <sub>`a_label_carries_the_supply_to_another_sheet`</sub>
- 自分の電源が無いシートでも、端子台の渡りとケーブルの芯を通じて電流が流れます。 <sub>`a_jumper_and_a_cable_core_conduct_on_another_sheet`</sub>
- シートを指定すると、プロジェクト全体の計算結果から、そのシートの部品とネットだけを返します。 <sub>`a_sheet_filters_the_project_result`</sub>
- 導体を共有しない2つの直流の回路は、それぞれの電源の電圧で計算します。 <sub>`two_isolated_systems_keep_their_own_voltages`</sub>
- あるシートのコイルは、別のシートにある接点を動かします。 <sub>`a_coil_operates_its_contact_on_another_sheet`</sub>
- 別のシートにある自分のb接点で切れるコイルは状態が定まらず、どのシートの結果にもそのことを示します。 <sub>`a_self_interrupting_relay_is_reported_on_every_view`</sub>
- 動作したコイルは、電圧が動作電圧を下回っても、復帰電圧 (既定は10%) を超える間は動作したままです。 <sub>`an_operated_coil_holds_above_the_drop_out_voltage`</sub>
- 入力した復帰電圧より低い電圧になったコイルは、復帰します。 <sub>`a_coil_releases_below_its_entered_drop_out_voltage`</sub>
- どの電源にもつながらないシートは、0Vの結果ではなくエラーになります。 <sub>`a_sheet_with_no_path_to_a_source_is_an_error`</sub>
- 図面で開いている接点の先にあるシートは、エラーにせず、ランプに電流が流れない結果を返します。 <sub>`a_sheet_behind_an_open_contact_is_still_calculated`</sub>
- プロジェクトに電源が無いときは、そのことを伝えます。 <sub>`a_project_without_a_source_is_an_error`</sub>
- 別のシートに交流の電源があっても直流の計算は止まらず、そのシートには式の計算の結果を表示します。 <sub>`an_ac_supply_elsewhere_does_not_stop_the_dc_calculation`</sub>
- 計算ケースで別のシートのスイッチを操作した状態は、表示するシートの結果にも反映します。 <sub>`case_conditions_apply_across_sheets`</sub>
- 3枚のシートの電線の電圧降下は、電源から負荷まで合計します。1本ずつは限度内でも、合計が超えれば指摘します。 <sub>`voltage_drop_adds_up_across_sheets`</sub>
- どの電源にもつながらないシートがあっても、ほかのシートは計算します。そのシートのランプは0Vの結果にせず、計算していないと知らせます。 <sub>`an_unfed_sheet_is_reported_in_the_project_result`</sub>
- 電源側のラベルを間違えたランプは、もう片方が共通の0Vにつながっていても、計算していないと知らせます。 <sub>`a_lamp_connected_only_to_the_common_zero_volts_is_not_judged`</sub>
- 別のシートのランプの0V側だけがあるシートも、回路の一部として計算します。 <sub>`a_sheet_on_the_return_side_of_a_load_is_fed`</sub>
- 開いている接点の先のシートに電源があるかを調べるときも、置き換えた値を使います。 <sub>`a_replaced_supply_value_reaches_a_sheet_behind_an_open_contact`</sub>
- 交流の電源につながるコイルは接点を動作させず、接点は図面の状態で計算したことを知らせます。 <sub>`parts_on_an_ac_supply_are_named_as_not_calculated`</sub>
- 入力の下限の電圧がある電源装置は、閉じた回路で交流の電源につながっていれば、交流側を計算しなくても直流の出力を保ちます。 <sub>`a_power_supply_fed_by_ac_keeps_its_output`</sub>
- 入力がどの電源にもつながらない電源装置は出力を0Vとして計算し、その理由を知らせます。 <sub>`a_power_supply_without_an_input_supply_is_named`</sub>
- 定格電圧の無いコイルは、ほかの部品と直列でも、自分の回路の電源の電圧と比べます。 <sub>`an_unrated_coil_uses_the_supply_of_its_own_system`</sub>
- 互いにb接点で止め合うリレーは、シートの順番によらず、状態が定まらないと知らせます。 <sub>`an_interlock_does_not_depend_on_the_sheet_order`</sub>
- シートにまたがるリレーの連鎖は、長くても最後まで動作します。開路に指定した接点があれば、そこで止まります。 <sub>`a_long_relay_chain_settles_and_stops_at_a_forced_open_contact`</sub>
- 2枚のシートで自動の名前が同じネットは、つながりません。その名前を短絡に指定すると、どのシートを短絡したかを知らせます。結果に表示する名前で、もう一方を指定できます。 <sub>`a_repeated_net_name_is_not_joined_and_a_short_names_its_sheet`</sub>
- 参照記号の無い開いた接点も、シートを指定した結果の注意に、シンボルの名前で示します。 <sub>`an_unnamed_open_contact_is_listed_on_its_sheet`</sub>
- 名前の無いネットラベルは、置いた点どうしをつなぎません。 <sub>`labels_without_a_name_do_not_connect_sheets`</sub>
- 電流の分かる負荷が1つも無くても、どこにもつながらない部品のせいで計算が失敗することはありません。 <sub>`floating_parts_without_currents_do_not_stop_the_calculation`</sub>
- 電源につながらないネットには電圧の値がなく、給電される電源の戻り側は 0V のままです。整えバリアントでも同じです。 <sub>`an_unfed_net_has_no_voltage_and_the_return_side_is_zero`</sub>
- 開いた接点の先のネットは、接点を閉じれば給電されるため、計算した値を示します。 <sub>`a_net_behind_an_open_contact_keeps_its_voltage`</sub>
- 電源につながらない回路のヒューズは、定格内とは示しません。 <sub>`a_fuse_in_an_unfed_circuit_is_not_judged`</sub>
- 交流につながる電源装置は、入力のピンの電圧を示さず、出力のピンの電圧を示します。 <sub>`the_input_pins_of_a_power_supply_on_ac_have_no_voltage`</sub>
- 値を読み取れない電源はシートと部品の名前で知らせ、ほかの回路は計算します。 <sub>`an_unreadable_supply_is_named_with_its_sheet`</sub>
- 値を読み取れない電源しか無いときは、計算せずにエラーを返します。 <sub>`an_unreadable_only_supply_stops_the_calculation`</sub>
- 値を読み取れない電源と読み取れる電源が同じ回路にあるときは、その回路の値を示しません。 <sub>`a_circuit_shared_with_an_unreadable_supply_has_no_values`</sub>
- 表示中のシートに交流の電池があっても、そのシートの直流の結果を表示します。 <sub>`an_ac_battery_on_the_shown_sheet_is_left_out`</sub>
- 入力が電源につながらない変換器は、出力の値を示しません。その先の変換器も同じです。 <sub>`a_dead_converter_output_has_no_value`</sub>
- 変圧器を通して交流の電源につながる電源装置は、出力を計算します。 <sub>`a_power_supply_behind_a_transformer_keeps_its_output`</sub>
- 別のシートの、値を読み取れない電源だけにつながるシートは、電源がないとは示さず、その電源を示します。 <sub>`a_sheet_fed_by_an_unreadable_supply_elsewhere_names_it`</sub>
- 交流の電源と値を読み取れない電源しか無いときは、エラーに両方を示します。 <sub>`an_ac_supply_and_an_unreadable_supply_are_both_named`</sub>
- 電源が交流だけのときは式で計算し、判定できないものを示します。 <sub>`only_ac_supplies_are_calculated_by_formula`</sub>
- 計算していない負荷は、数の上限なしで1つずつ理由とともに一覧にします。 <sub>`every_part_that_is_not_calculated_is_listed_with_its_reason`</sub>
- シートを指定すると、計算していない部品もそのシートの分だけを返します。 <sub>`a_sheet_view_keeps_only_its_parts_that_are_not_calculated`</sub>
- 使える電源がないと、通常の呼び出しは失敗のままで、画面の呼び出しは「計算していない」結果と部品、直す電源を返します。 <sub>`without_a_usable_supply_only_the_screen_gets_a_result`</sub>
- 電源が1つもない図面は「計算していない」になり、どの負荷も電源につながっていない理由になります。 <sub>`a_drawing_without_any_supply_lists_its_loads`</sub>
- 自分の接点で切れるコイルは、解いた回数と機器を知らせ、状態を固定すると知らせなくなります。 <sub>`unstable_contacts_name_the_passes_and_the_device`</sub>
- 計算できる交流の電源と読み取れない直流の電源があると、画面は交流の値、読み取れない電源、その先の部品を受け取ります。 <sub>`the_screen_keeps_the_alternating_values_beside_an_unreadable_supply`</sub>
- 何も計算できないときは、読み取れない電源をすべて注意に示します。 <sub>`every_unreadable_supply_is_named_when_nothing_is_calculated`</sub>
- 電圧を読み取れない交流の電源だけの図面は計算済みにならず、値はなく、負荷の理由にその電源を示します。 <sub>`an_unreadable_alternating_supply_is_not_a_success`</sub>
- 交流の電源だけ、または読み取れない電源だけの整えバリアントは、その理由とともに「計算していない」結果になります。 <sub>`a_variant_without_a_usable_supply_is_listed_with_its_reason`</sub>
- 安定しない接点と計算していない部品は両方を知らせ、注意に名前のある部品はすべて一覧にもあります。 <sub>`the_notes_never_name_a_part_that_the_list_leaves_out`</sub>
- 交流の電源だけの図面では、計算した負荷は一覧に出さず、電流の値がない負荷はその理由とともに出します。 <sub>`a_calculated_alternating_load_is_not_listed_as_left_out`</sub>

### protection_tests

- 電線の許容電流より定格の大きい保護機器の下流にある電線は、電線と保護機器を示して指摘する。 <sub>`a_wire_thinner_than_its_protective_device_is_reported`</sub>
- 戻りの電線を含め、すべての電線の許容電流がヒューズの定格以上なら、超過も判定していない指摘もない。 <sub>`wires_that_carry_the_rating_pass_including_the_return_wire`</sub>
- 1つのヒューズから給電する負荷の戻りの電線は、そのヒューズの定格と比べる。 <sub>`the_return_wire_is_compared_with_the_device_that_feeds_the_load`</sub>
- 一番近い上流の保護機器だけと比べる。大きいヒューズの先の小さいヒューズより下流では、細い電線も適合する。 <sub>`only_the_nearest_upstream_device_counts`</sub>
- 保護機器のある回路の隣の、保護機器のない回路の電線は、超過ではなく「判定していません」と本数を示して知らせる。 <sub>`wires_without_a_protective_device_are_not_judged`</sub>
- 電源と最初の保護機器の間の電線は上流に保護機器がないので、1件の「判定していません」にまとめて知らせる。 <sub>`the_lead_from_the_source_to_the_first_device_is_not_judged`</sub>
- 保護機器が1つもない図面では、どの電線も定格と比較していないことを、シートごとに1件の「判定していません」で知らせる。 <sub>`a_drawing_without_protective_devices_says_nothing_was_compared`</sub>
- 三相のうち2相だけに遮断器がある場合、残りの1相の電線は適合とせず「判定していません」と知らせる。 <sub>`a_phase_without_a_breaker_is_not_passed`</sub>
- 0V側だけにヒューズがある場合、電源の＋側から負荷までの電線は適合とせず「判定していません」と知らせる。 <sub>`a_device_only_in_the_return_does_not_protect_the_supply_side`</sub>
- 両極の主遮断器がある回路では、分岐の戻りの電線は主遮断器ではなく分岐のヒューズの定格と比べる。 <sub>`a_branch_return_behind_a_two_pole_main_breaker_is_compared_with_the_branch_fuse`</sub>
- コネクタの相手側の回路と共用する戻りの電線は、見えない回路の電流が流れるかもしれないので適合としない。 <sub>`a_return_wire_shared_with_a_connector_is_not_judged`</sub>
- PLCの出力のように部品を通して給電する電線は、「保護機器を通らない」ではなく、部品を通すため判定していないと知らせる。 <sub>`a_wire_fed_through_a_part_is_named_as_such`</sub>
- 1台の遮断器の極を並列に使うと定格より大きい電流が流れるので、極の数だけ足した定格が許容電流以下のときだけ適合とする。 <sub>`parallel_poles_of_one_breaker_are_added_up`</sub>
- 正逆転の回路のように、接点がヒューズの先と0V側をつなぐ場合も、電線を黙って通さず「判定していません」と知らせる。 <sub>`wires_of_a_reversing_circuit_are_not_silently_passed`</sub>
- 整えバリアントの複製シートは、そのシートだけの検証でも、プロジェクト全体の検証と同じく電線と保護機器を比べる。 <sub>`a_layout_variant_is_compared_in_both_checks`</sub>
- シート1枚だけの検証でも、プロジェクト全体と同じく電線と保護機器を比べる。 <sub>`a_single_sheet_check_compares_the_wires_too`</sub>
- 並列のヒューズは、定格の合計が許容電流を超えれば判定せず、合計が許容電流以内なら適合とする。 <sub>`parallel_devices_are_judged_only_when_their_sum_fits`</sub>
- 並列のヒューズのうち1つでも定格が許容電流を超えれば、超過として指摘する。 <sub>`one_parallel_device_above_the_ampacity_is_an_excess`</sub>
- 2つのヒューズの回路が共用する戻りの電線は、片方の定格では超過にせず、合計が許容電流を超えれば判定しない。 <sub>`a_shared_return_wire_is_not_judged_against_one_fuse`</sub>
- 定格電流のない保護機器の下流の電線は、機器を示して「判定していません」とする。超過とはしない。 <sub>`a_device_without_a_rating_is_not_judged`</sub>
- ヒューズと電線の間に開いた押しボタンがあっても、その先の電線を判定する。 <sub>`open_contacts_do_not_hide_a_wire`</sub>
- 断路器は保護機器とみなさず、その先の電線は手前のヒューズと比べる。 <sub>`a_disconnector_is_not_a_protective_device`</sub>
- 変圧器の一次側のヒューズは、二次側の電線の保護機器とみなさない。 <sub>`a_device_before_a_transformer_does_not_protect_the_secondary`</sub>
- 電源装置の出力の制限値は保護機器とみなさず、出力側の電線は判定していないと知らせる。 <sub>`a_current_limit_of_a_supply_is_not_a_protective_device`</sub>
- 低減係数を掛けた許容電流と比べる。 <sub>`the_reduction_factor_applies`</sub>
- 表の範囲外の太さと未入力の太さは、超過にせず、電線ごとに1回だけ知らせる。 <sub>`a_size_that_cannot_be_judged_is_reported_once`</sub>
- ケーブルは、芯ごとの太さで保護機器と比べる。 <sub>`a_cable_core_is_judged_with_its_own_size`</sub>
- 別のシートにある保護機器も、ネットラベルでつながる電線の上流として扱う。 <sub>`devices_apply_across_sheets`</sub>
- 計算の前提に、保護協調と動作特性曲線は判定しないことを書く。 <sub>`the_assumptions_say_coordination_is_not_judged`</sub>
- 直流の回路で定格が負荷電流より小さい遮断器は、ヒューズと同じく指摘する。 <sub>`a_breaker_below_its_load_current_is_reported`</sub>
- 定格電流を読み取れない遮断器は、判定していないと知らせる。 <sub>`a_breaker_without_a_rating_is_not_judged`</sub>
- 遮断容量が電源に入力した短絡電流より小さければエラーにし、以上なら指摘しない。 <sub>`a_breaking_capacity_below_the_short_circuit_value_is_reported`</sub>
- compared like the values entered in the panel; a text that cannot be read is not judged. <sub>`a_breaking_capacity_written_as_an_attribute_is_compared`</sub>
- 遮断容量と短絡電流の片方だけなら「判定していません」と知らせ、どちらもなければ何も出さない。 <sub>`a_breaking_capacity_with_one_value_is_not_judged`</sub>
- 整流器の出力側の遮断器が、別の電源と0Vだけを共用する場合、その電源の短絡電流とは比べない。 <sub>`a_shared_zero_volt_does_not_make_a_source_feed_the_breaker`</sub>
- サーマルリレーは短絡電流を遮断する機器ではないので、遮断容量を求めない。 <sub>`a_thermal_relay_has_no_breaking_capacity_check`</sub>
- 遮断容量のない保護機器は、シートごとに1件にまとめ、先頭の5台の参照記号と残りの台数を示す。 <sub>`missing_breaking_capacities_are_one_entry_per_sheet`</sub>
- 交流の電源の線に直流のコイルをつなぐと、電圧の区分の混在を1件指摘する。 <sub>`alternating_and_direct_parts_on_one_net_are_reported`</sub>
- 同じ交流や直流どうしで電圧が違うだけなら、区分の混在とはしない (電圧の高さの区分は定めていない)。 <sub>`different_voltages_of_one_kind_are_not_a_mix`</sub>
- コイルの値の欄の接点の定格 (AC250V 5A) は、コイルの電圧とみなさない。 <sub>`a_contact_rating_on_a_coil_is_not_a_voltage_class`</sub>
- PEのピンが保護接地につながらない部品は指摘する。 <sub>`a_pe_pin_without_protective_earth_is_reported`</sub>
- PEのピンが保護接地の印につながれば指摘しない。 <sub>`a_pe_pin_on_the_protective_earth_passes`</sub>
- ネット名がPEだけで保護接地の印も電位もないときは、判定していないと知らせる。 <sub>`a_net_only_named_pe_is_not_judged`</sub>
- 交流の電源があるのに、図面に保護接地がひとつもなければ指摘する。 <sub>`an_ac_supply_without_any_protective_earth_is_reported`</sub>
- 保護接地の電線は、保護機器の定格とは比べない。 <sub>`protective_conductors_are_left_out_of_the_wire_check`</sub>
- 保護機器一覧には、機器ごとに定格、下流の電線の本数、一番小さい太さと許容電流を載せる。 <sub>`the_protection_table_lists_the_device_and_its_thinnest_wire`</sub>
- 下流の電線がすべて定格以上の機器は「適合」、定格が分からない機器は「未判定」と理由を載せる。 <sub>`the_protection_table_tells_passing_from_not_judged`</sub>
- 回路計算プログラムがなくても、直流の負荷は一覧に載せ、判定していない理由を示す。 <sub>`the_load_table_without_a_solver_says_why_it_is_not_judged`</sub>
- 電線の長さを入力すると、負荷の一覧に計算電流、負荷の電圧、電圧降下を載せる。 <sub>`the_load_table_gives_the_direct_current_drop`</sub>
- 長さが未入力の電線で給電する負荷は、電圧降下を「適合」にせず「未判定」にする。 <sub>`a_load_behind_wires_without_length_is_not_passed`</sub>
- 交流の負荷は、回路計算プログラムがなくても電圧降下を一覧に載せる。 <sub>`the_load_table_gives_the_alternating_current_drop`</sub>
- 保護機器一覧は、電線と遮断容量を別の列で判定する。遮断容量と短絡電流がなければ、遮断容量は「未判定」になる。 <sub>`the_protection_table_judges_wires_and_breaking_capacity_apart`</sub>
- 戻りの電線を保護機器のない回路と共用する機器は、一覧で「適合」にせず「未判定」と理由を載せる。 <sub>`the_protection_table_does_not_pass_a_device_with_unjudged_wires`</sub>
- 電流がほとんど流れない負荷は、電圧降下がなくても「適合」にせず「未判定」にする。 <sub>`a_load_without_current_is_not_passed`</sub>
- 消費電力から求めた電流は計算電流に載せ、入力していない定格電流は空欄にする。 <sub>`a_rated_current_that_was_not_entered_is_blank`</sub>
- 値の欄が型番だけなら定格電圧は空欄にし、電圧が書かれていればその文字を載せる。名称は日本語で載せる。 <sub>`a_part_number_is_not_listed_as_a_rated_voltage`</sub>
- 定格がなく下流の電線もたどれない保護機器は、保護機器一覧に両方の理由を載せる。 <sub>`a_device_without_rating_or_wires_gives_both_reasons`</sub>
- 判定していない電線の英語の知らせは、1本なら "1 wire"、複数なら "2 wires" と書きます。 <sub>`unjudged_wires_are_counted_in_singular_and_plural_in_english`</sub>

### rating

- 単位のない数は、その欄の単位の値として読み取ります。 <sub>`a_bare_number_is_in_the_expected_unit`</sub>
- 500mA は 0.5A として読み取ります。 <sub>`milliamperes_are_converted`</sub>
- 「3P 20A」の極数は読まず、定格電流は 20A になります。 <sub>`a_pole_count_is_not_the_rated_current`</sub>
- 電圧と電流の両方が書かれた文字からは、必要な単位の値を読み取ります。 <sub>`each_unit_is_picked_from_a_combined_rating`</sub>
- 電圧や電流の前後に DC や AC が書かれていても読み取ります。 <sub>`dc_and_ac_marks_are_accepted`</sub>
- k などの接頭語と、V、W、Ω、sq の単位を読み取ります。 <sub>`prefixes_and_other_units_are_read`</sub>
- VA は電力として読み取り、電圧や電流とは区別します。 <sub>`volt_amperes_are_power`</sub>
- 直流の電圧として、1つだけの電圧 (交流の印があるものを除く) か、複数の中でDCの印があるただ1つを使います。 <sub>`the_direct_voltage_is_chosen_by_its_mark`</sub>
- φ22 のような直径は、交流の相数とは区別します。 <sub>`a_diameter_is_not_a_phase_count`</sub>
- 全角の数字と英字も半角と同じように読み取ります。 <sub>`full_width_characters_are_read`</sub>
- 型番の中の数字は定格として読み取りません。 <sub>`part_numbers_are_refused`</sub>
- 電流の値が2つ書かれた文字は読み取りません。 <sub>`two_values_are_ambiguous`</sub>
- A・V・W の前の大文字の M は、m (ミリ) の誤記とみられるため読み取りません。 <sub>`an_upper_case_m_before_ampere_volt_or_watt_is_refused`</sub>
- MΩ や Mohm と書いた抵抗は、メガオームとして読み取ります。 <sub>`mega_ohms_are_read`</sub>
- すべて大文字の MOHM は、ミリとメガを区別できないため読み取りません。 <sub>`an_all_capitals_mohm_is_refused`</sub>
- 分数で書かれた電流は読み取りません。 <sub>`fractions_are_refused`</sub>
- 「AC100/200V」のように2つの電圧が並ぶ文字から電圧は読み取りません。並べて書かれた電流は読み取ります。 <sub>`two_voltages_sharing_a_unit_are_refused`</sub>
- 「1 500A」のように空白で区切られた数値は読み取りません。 <sub>`a_number_split_by_a_space_is_refused`</sub>
- 「2×5A」や「5A×2」のように個数を掛けた定格は読み取りません。 <sub>`a_rating_with_a_multiplier_is_refused`</sub>
- 極数やシリーズ名など、数値でない文字が並んでいても定格を読み取ります。 <sub>`words_beside_a_rating_do_not_matter`</sub>
- 電流の欄に電圧だけが書かれていても読み取りません。 <sub>`another_unit_is_refused`</sub>
- 効率などの比率は、数値だけを受け付けます。 <sub>`a_ratio_is_only_a_bare_number`</sub>
- 表にある太さには、それぞれの許容電流があります。 <sub>`each_size_has_its_allowable_current`</sub>
- 14sq の電線の許容電流は 83A です。 <sub>`a_14_sq_wire_allows_83_a`</sub>
- 表の間の太さは、1つ細い太さの値を使います。 <sub>`a_size_between_rows_uses_the_thinner_row`</sub>
- 0.3sq より細い電線と 325sq より太い電線は判定しません。 <sub>`sizes_outside_the_table_have_no_value`</sub>
- 0以下の太さや数値でない太さは判定しません。 <sub>`invalid_sizes_have_no_value`</sub>
- 属性に数値が2つあると、機器名を挙げて1つだけの入力を求めます。 <sub>`an_ambiguous_attribute_is_reported`</sub>
- 空欄の属性は指摘しません。 <sub>`an_empty_attribute_is_not_reported`</sub>
- 負の電流は指摘します。そのままでは電流が未入力の負荷として計算されるためです。 <sub>`a_negative_current_is_reported`</sub>
- 電圧・抵抗・効率も負の値なら同じように指摘し、0 は指摘しません。 <sub>`other_negative_ratings_are_reported`</sub>
- 変換器の値から出力電圧を読み取れないときは、その回路を計算しないことを知らせます。 <sub>`an_unreadable_converter_value_is_reported`</sub>
- 属性 voltage が入力された電源では、値の文字は確かめません。 <sub>`a_source_with_a_voltage_attribute_ignores_its_value`</sub>
- 接頭語の p、n、G も読み取ります。 <sub>`pico_nano_and_giga_prefixes_are_converted`</sub>
- 値の欄に電流が2つある負荷は指摘します。指摘しないと、理由を示さずに計算から外れるためです。 <sub>`a_load_value_with_two_currents_is_reported`</sub>
- 効率や内部抵抗が読み取れないと回路計算を止めます。限度の値が読み取れなくても計算は止めません。 <sub>`only_values_of_the_calculation_block_it`</sub>
- 計算の前提に、使っている許容電流表の名前を示します。 <sub>`the_ampacity_table_is_named`</sub>
- 電源や変換器の「AC100V/DC24V」は、交流の入力と並ぶ直流の電圧が1つだけなので、出力 24V と読み取ります。 <sub>`an_ac_input_and_one_dc_output_give_the_output`</sub>
- 「AC100-240V/DC24V 5A」は出力 24V と読み取り、入力の範囲は電圧として使いません。 <sub>`an_ac_input_range_does_not_hide_the_dc_output`</sub>
- 「DC24V 5A」は、電源では 24V、ヒューズと負荷では 5A と読み取ります。 <sub>`a_dc_voltage_with_a_current_is_read_for_each_part`</sub>
- 「AC200V」は、電源の電圧にも変換器の出力にも、直流の電圧としては使いません。 <sub>`an_ac_voltage_alone_is_not_a_direct_voltage`</sub>
- 「24V 5W」は、電源では 24V、負荷では約 0.21A と読み取ります。 <sub>`a_voltage_with_a_power_is_read_for_each_part`</sub>
- 「RLY-24V」のような型番からは、電圧も電流も読み取りません。 <sub>`a_part_number_gives_no_value_for_any_part`</sub>
- どちらが出力か分からない2つの電圧は、読み取りません。 <sub>`an_unclear_pair_of_voltages_is_not_read`</sub>
- 遮断器の「3P 20A」「2P1E 30AF/20AT」は定格 20A と読み取り、フレームの大きさ (AF) は使いません。 <sub>`a_breaker_rating_is_the_trip_and_not_the_frame`</sub>
- 値の前後に続けて日本語が書かれていても、値を読み取ります。 <sub>`japanese_words_beside_a_value_do_not_matter`</sub>
- ㎟ や ㎃ のような1文字の単位は、mm2 や mA と同じように読み取ります。 <sub>`single_character_units_are_read`</sub>
- 形の違う横線で書いた負の符号や範囲も、半角のハイフンと同じに扱います。 <sub>`other_dashes_are_hyphens`</sub>
- 出力電圧が未入力の変換器は指摘し、仮の電圧では計算しません。 <sub>`a_converter_without_an_output_voltage_is_reported`</sub>
- 0 より大きく 1 以下でない効率は指摘し、回路計算をしません。 <sub>`an_impossible_efficiency_is_reported`</sub>
- 値の欄に電流が2つあるヒューズと、負の電流のヒューズは指摘します。 <sub>`a_fuse_value_with_two_or_negative_currents_is_reported`</sub>
- コイルの値は、電圧がすべて交流なら交流です。範囲、全角、「交流」の表記も読み、小文字のaは接点の数とみなします。接点の電流か直流の電圧があれば、交流とはしません。 <sub>`an_ac_coil_is_read_from_ordinary_value_texts`</sub>
- 「交流100V」と書いた電源は交流の電源で、直流の100Vとしては計算しません。 <sub>`a_supply_written_in_japanese_as_ac_is_ac`</sub>

### relay_xref

- 同じ参照記号を持つコイルと接点は、1つのリレーデバイスとしてまとめられる。 <sub>`same_reference_groups_coil_and_contacts_into_one_device`</sub>
- リレーのコイル・接点以外のシンボルは、リレーデバイスには含まれない。 <sub>`non_relay_symbols_are_not_relay_devices`</sub>
- デバイスの接点はシート順→ゾーン順に並ぶので、端子対の連番は図面の読み順どおりになる。 <sub>`contacts_are_ordered_by_sheet_then_zone`</sub>
- 端子対はIEC 60947-1に従い、先頭の数字が接点の連番、末尾がa接点なら3/4・b接点なら1/2になる。 <sub>`terminal_pairs_follow_iec_position_and_function_digits`</sub>
- コイル下の接点マップには、配置済みの接点が端子対と図面上の住所とともに並ぶ。 <sub>`contact_map_lists_used_contacts_with_their_addresses`</sub>
- 部品の接点構成が分かっているときは、まだ使っていない接点も行として並び、所在の代わりに「—」が入る。 <sub>`contact_map_shows_dash_for_unused_contacts`</sub>
- 接点構成が分からないときは実際に描かれた接点だけが並び、空の行は作られない。 <sub>`contact_map_omits_unused_rows_without_contact_config`</sub>
- それぞれの接点の脇には、その接点を動かすコイルの住所が丸括弧付きで出る。 <sub>`contact_shows_the_location_of_its_coil`</sub>
- コイルが見つからない接点には、コイル所在が一切表示されない。 <sub>`contact_without_a_coil_shows_no_location`</sub>
- シートごとの接点マップはコイルのentity idで引くので、そのシートに居るコイルだけが表を持つ。 <sub>`sheet_contact_maps_are_keyed_by_the_coil_on_that_sheet`</sub>
- 「2NO+2NC」のような接点構成は、その部品が実際に持つa接点・b接点の数として読み取られる。 <sub>`contact_config_parses_make_and_break_counts`</sub>
- 読み取れない接点構成は、接点数を推測せずに無視される。 <sub>`unreadable_contact_config_is_ignored`</sub>
- 割り当てた部品が持つ数より多くの接点を使うとエラーになり、足りない接点の種別が示される。 <sub>`using_more_contacts_than_the_part_has_is_an_error`</sub>
- プロジェクトのどこにも同じ参照記号のコイルが無い接点はエラーになる。 <sub>`a_contact_without_a_coil_is_an_error`</sub>
- 接点を1つも動かしていないコイルは、これから足す可能性があるので警告にとどまる。 <sub>`a_coil_without_contacts_is_a_warning`</sub>
- 読み取れない接点構成は、接点数の検証が黙って効かなくなるため警告として報告される。 <sub>`an_unreadable_contact_config_is_a_warning`</sub>
- 正しく組まれたリレー(コイル+接点構成の範囲内の接点)には、クロスリファレンスの指摘が一切出ない。 <sub>`a_correct_relay_produces_no_diagnostics`</sub>
- プロジェクト全体の検証には、コイル⇔接点クロスリファレンスの検査が含まれる。 <sub>`project_verification_includes_relay_checks`</sub>
- c接点(切換接点)も、a接点・b接点と同じようにそのリレーの接点として数えられる。 <sub>`a_changeover_contact_belongs_to_its_relay`</sub>
- c接点で組んだリレーは、「接点を動かしていないコイル」として誤って指摘されなくなる。 <sub>`a_relay_with_changeover_contacts_is_not_reported_as_contactless`</sub>
- c接点の端子は「11-12-14」のように、共通・b側・a側の3つを並べて書かれる。 <sub>`changeover_terminals_are_written_common_break_make`</sub>
- コイル下の接点マップには、c接点も3つの端子と所在つきで並ぶ。 <sub>`contact_map_lists_changeover_contacts`</sub>
- 「2CO」のような接点構成は、c接点2極として読み取られる。 <sub>`contact_config_parses_changeover_poles`</sub>
- 「2CO」のリレーに接点を1つだけ描いたときは、残り1極がc接点の未使用行として並ぶ。 <sub>`contact_map_shows_the_remaining_changeover_poles`</sub>
- c接点の極はa接点・b接点としても描けるので、「2CO」のリレーはa接点2個の使い方も受け付ける。 <sub>`a_changeover_pole_can_be_used_as_a_make_or_break_contact`</sub>
- 部品の極数を超えて使えばやはりエラーになり、メッセージにc接点と示される。 <sub>`using_more_changeover_contacts_than_the_part_has_is_an_error`</sub>
- c接点の図記号が使っている極は、a接点が借りることはできない。 <sub>`a_make_contact_cannot_borrow_a_pole_already_in_use`</sub>
- 接点マップの表はコイルの真下に中央揃えで置かれ、接点1個につき1行ずつ下へ伸びる。 <sub>`contact_map_table_is_centred_under_the_coil`</sub>
- 接点マップはコイルの外形の下にぶら下がり、横向きの接点のコイル所在は、配線が右へ出るので外形のすぐ上に置かれる。 <sub>`annotations_are_anchored_to_the_symbol_outline`</sub>
- コイル所在は、どの接点の図記号でも、回転やミラーをしても、ピンの配線にも、接点自身の参照記号・型番・機能ラベルにも重ならない。 <sub>`coil_location_keeps_off_the_wires_and_the_contacts_own_labels`</sub>
- 接点のすぐ上を別の配線が通るときは、コイル所在は接点の下に置かれる。離れた配線では動かない。 <sub>`coil_location_keeps_off_other_wires_of_the_sheet`</sub>
- 機能ラベルのあるコイルでは、ラベルはいつもの位置に書かれ、接点マップはその下にぶら下がる。ラベルが無ければ、これまでどおり外形の2.5mm下になる。 <sub>`the_contact_map_hangs_below_the_function_label`</sub>
- 切換接点のコイル所在は、上の配線に付く注記と重ならないよう逃げる (G22の衝突の再現)。 <sub>`coil_location_moves_off_a_colliding_wire_note`</sub>
- 上も塞がっているときは、コイル所在は外形の下へ逃げる。 <sub>`coil_location_falls_back_below_when_above_is_also_occupied`</sub>
- 接点自身に型番が書かれているときは、コイル所在はその文字の上へは逃げず、さらに先の外形の反対側へ回る (G22)。 <sub>`coil_location_does_not_escape_onto_the_instances_own_value_label`</sub>
- 逃がしの判定はそのシートが実際に描く文字高で配線注記を測るので、注記文字を大きくしたシートでもコイル所在はきちんと逃げる (G20とG22)。 <sub>`coil_location_measures_the_wire_note_at_the_sheets_own_text_height`</sub>
- コイルは`attrs["device_block"]`がちょうど`"true"`のときだけ実機ブロック表示になり、それ以外(空文字含む)は従来どおりの分散配置になる。 <sub>`device_block_attribute_selects_the_display_mode`</sub>
- 実機ブロックの接点イメージには、接点マップと同じ並びで端子対と所在が並ぶ。 <sub>`device_block_lists_the_same_contacts_as_the_contact_map`</sub>
- 型番が空のときは、空の型番行ではなく型番行そのものが無い実機ブロックになる。 <sub>`device_block_has_no_part_number_line_when_blank`</sub>
- シートの実機ブロック一覧に入るのは`device_block`が付いたコイルだけで、従来どおりの分散配置のコイルは入らない。 <sub>`sheet_device_blocks_only_includes_flagged_coils`</sub>
- 実機ブロックで表示するコイルには、コイルの下にぶら下げる別表としての接点マップはもう付かない(接点はブロックの中に既に並んでいるので)。 <sub>`device_block_coils_are_excluded_from_the_separate_contact_map`</sub>
- 実機ブロックの外形はコイルのピン間隔を下回らないので、幅が最小のときはA1/A2ピンがそのまま外形の左右端になり、引き出し線は要らない。 <sub>`device_block_layout_is_no_narrower_than_the_pin_span`</sub>
- 実機ブロックの最小幅はリレーコイルのシンボル定義のピン間隔そのものなので、いちばん細いブロックでもコイルの両ピンに届く。 <sub>`device_block_min_width_is_the_coil_symbols_pin_span`</sub>
- 型番があるとヘッダは2行になり、内容で外形がピン間隔より広がっても引き出し線でピンは外形まで届く。 <sub>`device_block_layout_grows_for_the_part_number_and_keeps_the_pins_reachable`</sub>
- 行の仕切り線はコイルの引き出し線が付く高さには来ないので、2本の引き出し線がブロックを横切る1本の線で繋がって見えることはない。 <sub>`device_block_rows_keep_clear_of_the_lead_height`</sub>
- 外形がどれだけ横に広がっても、回していないコイルの引き出し線は水平のまま、配線が来るピンの高さで外形の左右の辺に届く (G7)。 <sub>`device_block_leads_run_along_the_pin_axis_however_wide_the_block`</sub>
- 90度・270度に回したコイルの引き出し線は真上・真下へ伸びて外形の上端・下端で止まり、接点が何行あっても接点イメージの文字を横切らない (G7)。 <sub>`a_turned_device_blocks_leads_run_vertically_without_crossing_the_rows`</sub>
- 実機ブロックはどの回転でも正立のまま: 外形の大きさも位置も変わらず、回るのはピンだけなので、引き出し線はピン自身の軸に沿って外形へ届く。 <sub>`device_block_bounds_stay_upright_when_the_instance_turns`</sub>
- 実機ブロックの接点の行はヘッダ行のすぐ下に続き、外形全体の高さは隙間なく全ての行をちょうど覆う。 <sub>`device_block_layout_stacks_contact_rows_under_the_header`</sub>
- 配置比較用の複製シートのリレーは、二重に数えない。 <sub>`layout_comparison_copies_are_not_counted_as_relay_parts`</sub>
- 配置比較用の複製シートにも、元のシートと同じ接点表とコイルの所在が表示される。 <sub>`a_layout_comparison_copy_shows_its_own_contact_table`</sub>
- 複製シートのコイルと接点も所在を表示済みとして扱うので、所在の注記は重ねて付かない。 <sub>`copied_coils_and_contacts_count_as_annotated`</sub>
- 同じゾーンにある接点は、内部のidに関係なく、上から下、同じ高さなら左から右の順に番号が付く。 <sub>`contacts_in_one_zone_are_ordered_by_position`</sub>
- ゾーンの列は数の大きさで比べるので、2列目の接点は10列目の接点より前に並ぶ。 <sub>`zone_columns_are_ordered_numerically`</sub>
- シートを複製すると部品のidは変わるが、端子対と接点の位置の組み合わせは変わらない。 <sub>`pin_pairs_keep_their_positions_on_a_duplicated_sheet`</sub>
- まったく同じ位置に重ねて置いた接点は、a接点、b接点、c接点の順に並ぶので、端子対はidに左右されない。 <sub>`stacked_contacts_are_ordered_by_kind`</sub>
- 相互参照を出さない設定のシートには、コイルの下の接点表も、接点の脇のコイルの所在も出ない。 <sub>`a_sheet_without_cross_references_shows_no_relay_address`</sub>
- 相互参照を出さないシートにある接点も、他のシートの接点表には従来どおり並ぶ。 <sub>`contacts_on_a_sheet_without_cross_references_are_still_listed_elsewhere`</sub>
- 相互参照を出さないシートの実機ブロックには、端子と未使用の接点の「—」は残り、使用中の接点の所在は空欄になる。 <sub>`a_device_block_without_cross_references_has_blank_addresses`</sub>

### 帳票 (部品表 / 電線リスト)

- 部品表はシンボルを型番でまとめ、数量を集計する。 <sub>`bom_groups_by_value_and_counts`</sub>
- 接地の印 (定義にネット名を持つシンボル) は部品ではないので、部品表に載せない。普通のシンボルは載ったまま。 <sub>`bom_leaves_out_ground_marks`</sub>
- ネット名が空白だけのシンボルは普通の部品なので、部品表に載る。 <sub>`bom_keeps_a_symbol_whose_net_name_is_blank`</sub>
- 部品表は電源の印を載せず、同じ参照記号のコネクタ接点を1つのコネクタとして数える (別の参照記号は別に数える)。 <sub>`bom_counts_contacts_of_one_designator_as_one_connector`</sub>
- 電線リストでは、接地の印に届いた電線の端を、空の参照記号とピン番号ではなく印のネット名で書く。 <sub>`a_wire_end_on_a_ground_mark_is_written_as_its_net_name`</sub>
- 電線リストでは、電源の印に届いた電線の端を、印の値 (ネット名) で書く。 <sub>`a_wire_end_on_a_power_rail_is_written_as_its_value`</sub>
- 接地の印に届いた電線は、同じ名前の別の印の先にあるデバイスが1つならそこまで辿る。印そのものはデバイスに数えない。 <sub>`a_ground_mark_end_follows_the_net_to_the_one_device_beyond_the_other_mark`</sub>
- 部品表の先頭列は盤のアイテム番号なので、盤図面のバルーンと部品表が突き合わせられる。 <sub>`bom_starts_with_the_panel_item_number`</sub>
- まだ盤に置いていない部品はアイテム番号の欄が空欄になり、部品表の他の欄はそのまま出る。 <sub>`bom_leaves_the_item_number_empty_for_unplaced_parts`</sub>
- 配線の無いプロジェクトには電線集約行が1行も付かない (部品だけの部品表はそのまま)。 <sub>`bom_has_no_wire_rollup_rows_without_any_wires`</sub>
- 部品行の後ろに、電線品番ごとの集約行が付き、数量欄にプロジェクト全体の使用長合計 (m単位・小数第2位まで) が入る。 <sub>`bom_rolls_up_wires_by_part_number_after_the_component_rows`</sub>
- 品番を引けない配線は「(未割当)」の1行にまとまり、勝手に品番を作ったり黙って消えたりしない。 <sub>`bom_rolls_up_unresolved_wires_under_one_unassigned_row`</sub>
- 部品表の各行は型番を部品カタログで引き当て、メーカ・品名・単価・通貨・金額 (数量×単価)・購入先を表示する。 <sub>`bom_fills_maker_name_price_and_amount_from_the_catalog`</sub>
- 部品カタログに無い型番も部品表の行は残り、カタログ由来の欄だけが空欄になる。 <sub>`a_part_missing_from_the_catalog_keeps_its_row_with_empty_catalog_columns`</sub>
- 電線の単価は1mあたりとして扱い、電線集約行の金額は合計の長さ (m) × 単価になる。 <sub>`a_wire_roll_up_row_is_priced_per_metre`</sub>
- 単価のある行が1つでもあれば、部品表の末尾に通貨ごとの合計行が付き、単価が無くて合計から除いた行の数も書かれる。 <sub>`the_bom_ends_with_a_total_per_currency_noting_rows_without_a_price`</sub>
- 英語の合計行は、単価のない行の数を、1行なら単数形、2行以上なら複数形で書く。 <sub>`the_english_total_note_uses_singular_and_plural`</sub>
- 日本語の部品表では、型番に (unassigned) と入力した部品も普通の型番として扱う。 <sub>`the_english_unassigned_word_is_an_ordinary_part_number_in_japanese`</sub>
- 部品カタログで引き当てる型番は、部品表に出る空でない型番を1回ずつで、電線の「(未割当)」行は含まない。 <sub>`the_part_numbers_to_look_up_skip_blanks_and_the_unassigned_wire_row`</sub>
- 部品表CSVは部品表の図面シートと同じ11列で、カタログ由来の欄が埋まる。 <sub>`the_bom_csv_carries_the_catalog_columns`</sub>
- 端子台の付属品は部品表に型番ごとの1行として載り、数量欄に使用個数、参照記号欄に使っている端子台が入り、電線集約行の後ろに来る。 <sub>`bom_counts_terminal_accessories_by_part_number`</sub>
- 型番の無い付属品や、端子台チェックが読めない付属品の項は、部品表に行を作らない。 <sub>`bom_skips_accessories_without_a_part_number_or_that_cannot_be_read`</sub>
- 品番を引けない配線に使用長が1本も入っていないときは、「(未割当) 0.00 m」の行を出さない。 <sub>`bom_adds_no_unassigned_row_when_those_wires_have_no_length`</sub>
- カンマを含む項目は引用符で囲まれ、CSVが壊れない。 <sub>`bom_escapes_fields_with_commas`</sub>
- コネクタの接点に届いているワイヤの端は、いつも J7:1 ではなく、コネクタと極の番号 (例 J7:5) で書かれる。 <sub>`the_wire_list_names_a_contact_by_its_pole`</sub>
- 電線リストはFrom-To形式で、各行はシート名とワイヤ両端の接続先、続いて嵌合相手・備考列 (G14/G18) が並ぶ。旧来の列順 (シート・線番・ハーネス…) はもう出力されない。 <sub>`wire_list_is_a_from_to_list`</sub>
- シンボルのピンに届いているワイヤの端は「参照記号:ピン番号」(例 K1:A1) と書かれる。 <sub>`a_wire_end_on_a_pin_is_written_as_reference_and_pin_number`</sub>
- ブロックのピンに届いたワイヤの端はピン名つき(例 CTRL1:OUT1)で書かれ、ブロック自体も部品表に数えられる。 <sub>`a_wire_end_on_a_block_pin_uses_the_pin_name_and_the_block_is_in_the_parts_list`</sub>
- ネットラベルが付いているワイヤの端は、そのラベル名で書かれる。 <sub>`a_wire_end_with_a_net_label_is_written_as_the_label_name`</sub>
- ネットラベルに届いたワイヤの端は、そのネットに他のピンがちょうど1つだけあれば、そのデバイスのピンまで辿って解決される (G18)。 <sub>`a_label_end_resolves_to_the_one_to_one_device`</sub>
- 直接の配線が無くても同名のネットラベル2つだけで繋がったネット (2つのラベルを介した鎖) でも正しく解決され、鎖の両側のワイヤがそれぞれ反対側のデバイスへ解決される。 <sub>`the_net_chains_through_two_same_named_labels`</sub>
- 同じラベルに3つの機器があるときは、端子から端子への2行になり、ラベル名で終わる行は無い。 <sub>`three_devices_on_a_label_give_two_rows_between_terminals`</sub>
- どこにもデバイスのピンが無い、ラベル同士だけのネットは両端ともラベル名のまま残り、備考は多端点とは別の「none」(辿る先が無い) になる。 <sub>`a_label_to_label_net_with_no_device_keeps_the_label_name`</sub>
- 嵌合相手を宣言したコネクタに届くワイヤは、電線リストの嵌合相手列にその参照記号を載せる (G14)。 <sub>`wire_list_carries_the_declared_mate`</sub>
- 両端とも嵌合相手を宣言したコネクタに届くワイヤは、どちら向きに描いても嵌合相手列に同じ並びで両方が載る (G14)。 <sub>`the_mate_column_does_not_depend_on_the_direction_the_wire_was_drawn`</sub>
- どちらも嵌合相手を宣言したコネクタではない2つのデバイス間のワイヤは、嵌合相手列が空欄のままになる。 <sub>`wire_list_mate_column_is_empty_without_a_declaration`</sub>
- 何にも接続していないワイヤの端は、リストでは空欄になる。 <sub>`an_unconnected_wire_end_is_empty`</sub>
- 両端のうち表記の辞書順で小さい方がFromになるので、どちら向きに描いたワイヤでもFrom/Toは常に同じになる。 <sub>`from_is_the_alphabetically_smaller_of_the_two_ends`</sub>
- 片側だけ接続しているワイヤでは、接続している方が必ずFrom、空欄の方が必ずToになる。 <sub>`a_connected_end_becomes_from_and_the_unconnected_end_becomes_to`</sub>
- 貫通端子の左右は同じ端子番号なので、同じ端子の内側・外側につながる電線はどちらも「TB1:1」と書かれる。 <sub>`both_sides_of_a_feed_through_terminal_use_the_same_terminal_number`</sub>
- 電線リストには線番採番で入った線番の列があり、そのワイヤに書かれた線番が入る (未採番なら空欄)。 <sub>`wire_list_has_a_wire_number_column`</sub>
- 電線リストにはハーネス列があり、そのワイヤを完全に囲んでいるハーネス境界の名前が入る (どの囲みにも入らない線は空欄)。 <sub>`wire_list_has_a_harness_column`</sub>
- 部品表のシンボルの列には、ライブラリのキーではなくシンボルの日本語名が出る。 <sub>`bom_prints_the_japanese_symbol_name`</sub>
- 日本語名の無いシンボルは英語名、名前がどちらも無いシンボルと定義の見つからないシンボルはキーで出る。 <sub>`bom_symbol_cell_falls_back_to_the_name_and_then_the_key`</sub>
- 名前が同じでも別のシンボルは、部品表で別の行のままになる。 <sub>`bom_keeps_two_symbols_with_the_same_name_on_separate_rows`</sub>
- 電線リストの線色の列は、標準の色を日本語名で出し、それ以外の文字は入力のまま出す。 <sub>`wire_list_prints_japanese_colour_names`</sub>
- light_blueで保存した配線も、「水色」と書いた電線品番表の行から品番を引ける。 <sub>`wire_list_finds_the_part_number_from_a_japanese_table_row`</sub>
- 電線リストには各ワイヤの線色・線径・長さ・品番が載る。 <sub>`wire_list_contains_attributes`</sub>
- 電線リストの品番列はプロジェクトの電線品番表 (線色+線径) から埋まるので、ワイヤ1本ずつ品番を書く必要はない。 <sub>`wire_list_part_number_comes_from_the_wire_part_table`</sub>
- 電線品番表に無い線色+線径の組み合わせは、品番の列が空欄のままになる。 <sub>`wire_list_part_number_is_empty_when_the_table_has_no_match`</sub>
- ワイヤ自身に書かれた品番は、表に別の品番があってもそのまま電線リストに載る。 <sub>`wire_list_keeps_a_part_number_written_on_the_wire`</sub>
- 長さが決まっていないワイヤの長さ列は空欄になる (長さは後で3D配線から書き戻される)。 <sub>`wire_list_length_is_empty_until_it_is_known`</sub>
- 行はシートごとにFrom→Toの順に並ぶので、同じ図面を2回出力すると全く同じファイルになる。 <sub>`rows_are_sorted_by_from_then_to`</sub>
- 1本線のケーブルは芯ごとに端から端まで1行になる: 分岐の配線の先の基板のピン、芯が着くプラグのピン、芯の色、ケーブルの線径・長さ・型番、ハーネス列にケーブル、「ケーブル/芯」の列。分岐の配線だけの行は出ない。 <sub>`a_run_cable_gives_one_wire_list_row_per_core`</sub>
- 分岐の配線の先がネットラベルで、シート上にそのラベルを持つ他の相手が無いとき (続きは別シート)、芯の行はラベル名と備考「none」を出す。 <sub>`a_breakout_wire_ending_on_a_label_shows_the_label`</sub>
- ケーブルの芯になっている配線 (1本線のケーブルの分岐の配線と、定義線が横切った配線) は、ケーブル行が数えているので部品表の電線集約に重ねて足さない。 <sub>`cable_core_wires_are_not_counted_as_loose_wire`</sub>
- 極番号 (pole) を持つ静的なプラグ・ソケットは、電線リストで唯一のピン1の代わりにその極番号 (X44A:2) で表記される。極番号の無いものは従来どおり。 <sub>`wire_list_shows_the_pole_of_a_mate_half`</sub>
- ポートのピンに着く区間ケーブルの芯は、From-To の行に接点を書く (39:U3/VBUS)。 <sub>`a_core_on_a_port_pin_shows_its_contact`</sub>
- 電線リストでは、2つの USB ポートの間の配線はポートのピンからポートのピンへの1行のまま (接点は書かない)。 <sub>`a_usb_wire_is_one_wire_list_row`</sub>
- 同じ参照記号の部分表示は、いくつのシートにあっても部品表では1つの部品: 参照記号は1回だけ載り数量は1。同じ型番の別の参照記号の部分表示は1つ増える。 <sub>`views_on_two_sheets_count_once_in_the_bom`</sub>
- 部品表の型番は、シートの並び順で最初の「型番が空でない」部分表示から取る。 <sub>`the_bom_takes_the_part_number_from_the_first_view_that_has_one`</sub>
- 部分表示の印が無い普通のブロックは、参照記号と型番が同じでも今までどおり1個ずつ数える。 <sub>`plain_blocks_still_count_one_each_in_the_bom`</sub>
- 端子番号を振り直した端子台に届く電線は、新しい端子番号で表記される。 <sub>`wire_ends_on_a_renumbered_terminal_use_the_new_number`</sub>
- ネットラベル名の前後の空白は、電線リストに書かれない。 <sub>`blanks_around_a_label_name_are_not_listed`</sub>
- 3つの機器のT字は、幹の接続が先で、分岐の機器は幹の最後の機器からつなぐ。 <sub>`a_branch_on_a_junction_is_chained_after_the_trunk`</sub>
- 接続点が無ければ、別の電線の途中で終わる端はつながっていないので空欄のままになる。 <sub>`an_end_on_the_middle_of_a_wire_without_a_junction_stays_empty`</sub>
- 1本の接続を2本の電線に分けて描いたときは、端子から端子への1行になる。 <sub>`a_wire_drawn_in_two_pieces_is_one_row`</sub>
- つながった先に他の機器が無い端は、その接続のラベル名が書かれる。 <sub>`a_joined_end_without_a_device_lists_the_label_name`</sub>
- どこにもつながっていない電線の端は空欄で、備考も付かない。 <sub>`a_dangling_end_stays_empty_without_a_remark`</sub>
- ラベルで終わる電線は、同じラベルの機器が別のシートに1つだけあるときも、その機器が行き先に書かれる。 <sub>`a_label_end_reaches_the_only_device_on_another_sheet`</sub>
- 同じラベルの機器が別のシートに複数あるときは、読み順に端子から端子へつないだ行になる。 <sub>`devices_sharing_a_label_on_other_sheets_are_chained`</sub>
- 別のシートのコネクタへラベル越しに届くときも、そのコネクタの嵌合相手が嵌合相手列に書かれる。 <sub>`the_mate_of_a_connector_on_another_sheet_is_listed`</sub>
- 線番の無い電線は、線番の欄にその接続のラベル名が書かれる。 <sub>`a_wire_without_a_number_shows_the_label_name_as_its_number`</sub>
- 配置比較用の複製シートは、部品表の数量に数えない。 <sub>`the_bom_quantity_ignores_layout_comparison_copies`</sub>
- 配置比較用の複製シートは、部品表の電線の合計長さに数えない。 <sub>`the_wire_total_length_ignores_layout_comparison_copies`</sub>
- 配置比較用の複製シートの電線は、電線リストに載せない。 <sub>`the_wire_list_ignores_layout_comparison_copies`</sub>
- 配置比較用の複製シートは、端子台付属品の数量に数えない。 <sub>`the_accessory_count_ignores_layout_comparison_copies`</sub>
- コイルと複数の接点に分けて描いたリレーは、部品表ではコイルの型番の1台になる。 <sub>`a_relay_coil_and_its_contacts_count_as_one_part`</sub>
- 型番が同じリレー2台は、部品表の1行にまとまって数量が2になる。 <sub>`two_relays_of_the_same_part_number_share_a_row`</sub>
- コイルを描いていないリレーの接点だけでも、1台として数える。 <sub>`contacts_without_a_coil_count_as_one_part`</sub>
- コイルと接点が別のシートにあっても、リレー1台として数える。 <sub>`a_coil_and_contacts_on_different_sheets_count_as_one_part`</sub>
- 参照記号が同じ1極のプラグとソケットは、まとめて1個のコネクタとして数える。 <sub>`connector_halves_of_one_reference_count_as_one_part`</sub>
- 部品表の1行の参照記号は、番号の順に並ぶ (K2はK10より前)。 <sub>`bom_references_are_listed_in_number_order`</sub>
- 端子台付属品の行の端子台は、番号の順に並ぶ。 <sub>`accessory_references_are_listed_in_number_order`</sub>
- 復帰文字を含むCSVの欄は、引用符で囲まれる。 <sub>`a_field_with_a_carriage_return_is_quoted`</sub>
- 表計算ソフトが数式として実行する文字列は、先頭に一重引用符を付けて書き出す。 <sub>`a_field_that_looks_like_a_formula_is_neutralised`</sub>
- 数値と普通の文字列は、そのまま書き出す。 <sub>`numbers_and_ordinary_text_are_not_changed`</sub>
- 一重引用符を付けた欄にカンマがあれば、引用符でも囲む。 <sub>`a_neutralised_field_with_a_comma_is_still_quoted`</sub>
- 読み込み直すためのCSVは、一重引用符を付けずに元の文字列のまま書き出す。 <sub>`the_raw_row_keeps_the_text_as_it_is`</sub>
- CSVファイルは先頭にUTF-8のBOMが付くので、Excelで日本語が文字化けしない。 <sub>`a_csv_file_starts_with_a_byte_order_mark`</sub>
- すでにBOMがある文字列には、BOMを重ねて付けない。 <sub>`the_byte_order_mark_is_not_doubled`</sub>
- 参照記号が同じプラグとソケットでも、型番が違えば部品表では別々の行になる。 <sub>`connector_halves_with_different_part_numbers_keep_both_rows`</sub>
- 参照記号が同じプラグとソケットは、型番も同じなら1個のコネクタとして数える。 <sub>`connector_halves_with_the_same_part_number_count_as_one`</sub>
- ラベルと継ぎ目の間の電線は、機器が継ぎ目側に書かれた1つだけなら、ラベル側はラベル名のまま書かれる。 <sub>`a_label_end_does_not_repeat_the_device_of_the_joined_end`</sub>
- 2つの機器の間で3本つないだ電線は、1行になる。 <sub>`a_wire_between_two_joints_lists_the_device_on_each_side`</sub>
- 電線の両端がどちらも同じ端子にしか届かないときは、その端子は片側にだけ書かれ、もう片側は空欄になる。 <sub>`a_wire_whose_both_ends_lead_to_one_pin_lists_it_once`</sub>
- どの端子にも触れないラベル間の電線は、届かない機器ではなくラベル名で出る。 <sub>`a_wire_between_two_labels_is_listed_with_the_label_names`</sub>
- 分岐の先は、渡りでつながる隣の端子ではなく、描いた電線をたどって届く機器が書かれる。 <sub>`a_branch_end_follows_the_wires_and_not_a_terminal_jumper`</sub>
- 渡りのある端子から出てラベルで終わる電線は、渡りの隣の端子ではなく、同じラベルの唯一の機器が書かれる。 <sub>`a_label_end_does_not_count_the_terminals_joined_by_a_jumper`</sub>
- 渡りのある端子台のほかに機器が無いラベルは、ラベル名のまま備考が none になる。 <sub>`a_label_end_with_only_the_jumpered_block_is_marked_none`</sub>
- 1つの接続に2つのラベルが付いているときは、別のシートからどちらのラベルでもその機器に届く。 <sub>`a_label_end_reaches_a_device_through_any_label_of_the_connection`</sub>
- 2枚のシートに描いた同じ端子は1つの端子なので、そこからラベルへの電線の行き先がその端子自身になることはない。 <sub>`a_pin_drawn_on_two_sheets_is_not_its_own_destination`</sub>
- 2枚のシートに描いた同じ端子は1つと数えるので、同じラベルの押しボタン1つが行き先に書かれる。 <sub>`a_pin_drawn_on_two_sheets_counts_once_as_a_destination`</sub>
- 線番の前後の空白は、線番の欄に書かれない。 <sub>`blanks_around_a_wire_number_are_not_listed`</sub>
- ケーブルの芯から分かれた配線が別の電線に継がれているときは、継いだ電線も芯の行に含まれる。 <sub>`a_core_whose_breakout_wire_is_joined_lists_the_device_beyond`</sub>
- 分岐した接続の行の電線品番は、線色と同じく分岐した配線のもので、分かれる前の幹の配線の品番は混じらない。 <sub>`a_branch_row_has_the_part_number_of_the_branch_wire`</sub>
- 部品表の行は参照記号の順 (英字、次に番号) に並び、型番に関係なくK2はK10より前になる。 <sub>`bom_rows_are_ordered_by_reference_in_number_order`</sub>
- 複数の部品がまとまった行は一番小さい参照記号の位置に並び、「R1, R5」の行は「R2」の行より前になる。 <sub>`a_grouped_row_is_ordered_by_its_smallest_reference`</sub>
- 参照記号の無い行は、参照記号のある行の後ろに並ぶ。 <sub>`a_row_without_a_reference_comes_last`</sub>
- 先頭の参照記号が同じ行は、型番の順に並ぶ。 <sub>`rows_with_the_same_reference_are_ordered_by_part_number`</sub>
- 参照記号も型番も同じ行は、シンボルの順に並ぶ。 <sub>`rows_with_the_same_reference_and_part_number_are_ordered_by_symbol`</sub>
- 電線の行は、部品の行の後ろのままになる。 <sub>`wire_rows_stay_after_the_part_rows`</sub>
- イコールかアットマークで始まる文字列には、必ず一重引用符を付ける。 <sub>`a_field_starting_with_equals_or_at_is_guarded`</sub>
- タブで始まる文字列には、一重引用符を付ける。 <sub>`a_field_starting_with_a_tab_is_guarded`</sub>
- 復帰文字で始まる文字列には、一重引用符を付けて引用符で囲む。 <sub>`a_field_starting_with_a_carriage_return_is_guarded`</sub>
- プラスやマイナスの記号1文字だけの欄は、そのまま書き出す。 <sub>`a_lone_sign_is_not_changed`</sub>
- +24Vや-0.3sqのように、符号の後が数字で始まり文字・数字・ピリオドだけの値は、そのまま書き出す。 <sub>`signed_electrical_values_are_not_changed`</sub>
- 符号の後が数字で始まらない文字列や、記号や空白を含む文字列には、一重引用符を付ける。 <sub>`signed_text_that_could_be_a_formula_is_guarded`</sub>
- 改行で始まる文字列には、一重引用符を付けて引用符で囲む。 <sub>`a_field_starting_with_a_line_feed_is_guarded`</sub>
- 途中に改行がある文字列は、引用符で囲むだけで、一重引用符は付けない。 <sub>`a_line_feed_inside_a_field_adds_no_single_quote`</sub>
- 全角のイコールかアットマークで始まる文字列には、必ず一重引用符を付ける。 <sub>`a_field_starting_with_full_width_equals_or_at_is_guarded`</sub>
- 全角の符号だけの欄や、符号の後が半角数字で始まり文字・数字・ピリオドだけの値は、そのまま書き出す。 <sub>`full_width_signed_values_are_not_changed`</sub>
- 全角の符号の後がそれ以外の文字列には、半角の符号と同じように一重引用符を付ける。 <sub>`full_width_signed_text_that_could_be_a_formula_is_guarded`</sub>
- 2つの端子を重ねた位置で終わる電線は、名前順で先の端子が行き先に書かれ、行き先が複数あることを示す multi が備考に付く。 <sub>`a_wire_end_on_stacked_pins_is_marked_multi`</sub>
- 同じ端子を同じ位置に2回描いても行き先は1つと数えるので、備考は付かない。 <sub>`a_terminal_drawn_twice_on_one_point_is_one_destination`</sub>
- 重ねた2つの端子からラベルへ引いた電線では、その2つのどちらもラベルの先の機器とは数えない。 <sub>`stacked_pins_are_not_the_destination_of_their_own_label`</sub>
- 参照記号のない部品、端子台、ケーブルも部品表の数量に数えるが、参照記号の欄に空の項目やカンマは残さない。 <sub>`blank_references_are_counted_but_not_printed_in_the_bom`</sub>

### rollback

- まとめた編集のどの位置で失敗しても、それより前のコマンドは取り消され、図面は編集の前と同じになる。 <sub>`a_failure_at_any_position_leaves_the_drawing_as_before`</sub>
- 部品と配線の編集、元に戻す、やり直しは、図面全体を複製せずに、その場で書き換える。 <sub>`common_edits_do_not_copy_the_drawing`</sub>
- 部品を置いたあとで失敗した編集を取り消しても、前からその部品を指していたFreeCADの対応付けは残る。 <sub>`taking_back_an_added_part_keeps_the_link_that_named_it`</sub>
- 配線の編集を取り消すと、線番の無い配線に付いていた確定の印も含めて、編集の前と同じ内容に戻る。 <sub>`taking_back_a_wire_edit_restores_a_mark_without_a_number`</sub>
- 接続ごとの線番で、いくつかの線番をまとめて付けて1つでも付けられなければ、どの線番も付かない。 <sub>`wire_numbers_of_connections_are_all_set_or_none`</sub>
- 芯の呼び名が重複する表は、ケーブルにまだデバイスが無いときも、何も書く前に断る。 <sub>`a_refused_core_list_does_not_leave_a_new_device`</sub>

### search

- 1回の検索で5種すべて(参照記号・型番・ネット名・線番・テキスト)を対象にする。 <sub>`search_covers_all_five_targets`</sub>
- クエリは語の一部にも当たり、大文字小文字も区別しない。「my2」で型番「MY2N」が見つかる。 <sub>`search_is_case_insensitive_and_partial`</sub>
- フィルタチップで対象を絞ると、その種別だけが残る。「K1」を参照記号だけで探すと注記のヒットは消える。 <sub>`kinds_filter_narrows_the_targets`</sub>
- 空のクエリは何も返さない(図面全体を並べたりしない)。空欄のフィールドもヒットしない。 <sub>`empty_query_finds_nothing`</sub>
- 結果は図面の読み順(シート番号→ゾーン→エンティティ)で返るので、同じ図面なら並びは常に同じになる。 <sub>`results_are_in_reading_order`</sub>
- ヒットは所在(シート・ゾーン・選択するエンティティ)を持ち、住所を「/シート.ゾーン」の形で表す。 <sub>`hit_carries_its_location`</sub>
- 型番のヒットはどの部品のものかを、参照記号のヒットはその部品の型番を、それぞれ添えて返す。 <sub>`hits_carry_the_partner_field_as_detail`</sub>
- シンボルのヒットは、そのシンボルがデバイスの中で果たす機能も返すので、結果一覧に「リレー 接点 13-14」と出せる。 <sub>`symbol_hits_say_what_the_symbol_does`</sub>
- 接点構成のような属性の値も、型番と一緒に検索できる。 <sub>`attribute_values_are_searched_as_part_numbers`</sub>
- リレーのデバイスはコイルを先に、続けて接点を並べ、端子の呼び名は接点マップと同じになる。 <sub>`relay_device_lists_coil_then_contacts`</sub>
- リレーは、接点構成のうちまだ図面に描いていない接点を未配置機能として並べる。端子の呼び名は接点マップの未使用行と同じで、置くときのシンボルも持つ。 <sub>`a_relay_lists_its_undrawn_contacts_as_unplaced`</sub>
- 接点構成が無い・読めないリレーと、リレー以外のデバイスには未配置機能が無い。 <sub>`devices_without_a_contact_configuration_have_nothing_unplaced`</sub>
- 端子台は全極をまとめた「端子」1行として並び、極数はデバイス側に持つ。 <sub>`terminal_block_device_shows_its_terminal_range`</sub>
- 多段端子台は端子の数ではなく極数で数える: 4極2段の端子台は「4極2段」で、端子の行は最初から最後の端子番号まで (1a-4b) になる。 <sub>`multilevel_terminal_block_device_counts_poles_not_terminals`</sub>
- 機能に分かれない普通の部品は、「本体」1行だけのデバイスとして、シンボルの名前つきで出る。 <sub>`plain_part_is_a_single_body_row`</sub>
- デバイスは参照記号でまとまるので、複数シートに散っていても1デバイスになる。参照記号の無いシンボルはデバイスにならない。 <sub>`devices_group_by_reference_across_sheets`</sub>
- 空のプロジェクトにデバイスは無く、ツリーは参照記号の順に並ぶ。 <sub>`device_tree_is_ordered_and_can_be_empty`</sub>
- 機能の行はジャンプ先のシートとゾーンを持つ。ナビゲータと参照サーフィンはこれを使って図面を表示する。 <sub>`every_function_knows_where_to_jump`</sub>
- フィルタ名はAPI上ではsnake_caseの文字列で、未知の名前は推測せずに拒否する。 <sub>`filter_names_parse_from_the_api`</sub>
- 1本線のケーブル (定義線を持たない) のヒットは、用紙の原点ではなく区間の始点の位置になる。 <sub>`a_run_cable_hit_is_at_its_run`</sub>

### shape

- 新しい図形は既定色・細線・塗りなし・実線で始まるので、プロパティを何も触らずに引いた矩形は図枠の線と同じ見た目になる。 <sub>`a_new_shape_starts_plain`</sub>
- 矩形は対角の2点で表し、どの向きにドラッグしても同じ矩形へ正規化される。 <sub>`a_rectangle_is_two_diagonal_corners`</sub>
- 円は中心の点と円周上の点で表すので、半径はその2点の距離になる。 <sub>`a_circle_is_a_centre_and_a_point_on_its_edge`</sub>
- 折れ線は描いた順に全ての点をそのまま持つ。 <sub>`a_polyline_keeps_every_point`</sub>
- 矩形・線・円は2点ちょうどでなければ拒否され、折れ線は2点以上が必要である。 <sub>`the_number_of_points_must_match_the_shape_kind`</sub>
- 図形の色は名前付きトークンだけで生の色コードは使えないので、紙に出せない色の図形が生まれることはない。 <sub>`a_shape_colour_must_be_a_token`</sub>
- 線幅は、A3に印刷できる最も細い線と、2.5mmグリッドを潰さない最も太い線の間でなければならない。 <sub>`the_stroke_width_has_a_printable_range`</sub>
- 実数でない座標は拒否されるので、壊れた図形が図面を描けなくすることはない。 <sub>`a_non_finite_coordinate_is_rejected`</sub>
- 図形はトークンが表す色で刷られ、塗りを指定していない図形は塗られない。 <sub>`shapes_print_in_their_token_colour`</sub>
- 図形は電気的な意味を持たない: 配線の真上に重ねて描いても、ネットリストも検証結果も変わらない。 <sub>`shapes_are_invisible_to_the_netlist_and_the_checks`</sub>
- 図形は部品表にも電線リストにも出ず、図形の中に入った配線のハーネス列は空のままである (筐体の囲みをハーネスではなく図形で描く理由)。 <sub>`shapes_never_reach_the_parts_list_or_the_wire_list`</sub>
- 図形は整頓メトリクスの対象外なので、注記の枠をグリッドから外して描いても図面の点数は下がらない。 <sub>`shapes_are_left_out_of_the_tidy_metrics`</sub>
- シートの図形を数えると図形だけが返り、配線・注記・ハーネス境界は混ざらない。 <sub>`only_shapes_are_listed`</sub>
- 終点に矢印を付けた線・折れ線には三角が付く。先端は最後の点で、最後の区間の向きを向く。長さは2mm+線幅の2倍。指定が無いとき、矩形や円には矢印は付かない。 <sub>`an_arrow_sits_at_the_end_of_a_line`</sub>

### sheet_names

- シート名は、前後の空白を取り除いて登録される。 <sub>`spaces_around_a_sheet_name_are_removed`</sub>
- 空の名前と空白だけの名前は断り、何も変わらない。 <sub>`an_empty_sheet_name_is_refused`</sub>
- ほかのシートが使っている名前は、前後の空白が違うだけでも断る。 <sub>`a_sheet_name_in_use_is_refused`</sub>
- 今と同じ名前への変更は何も変えず、元に戻す操作も増えない。 <sub>`renaming_to_the_same_name_is_not_an_edit`</sub>
- 同じ名前のシートがある古いファイルでも名前を変更でき、元に戻すと元の名前に戻る。 <sub>`duplicate_names_of_an_old_file_stay_editable`</sub>
- 複製で指定する名前も、名前の変更と同じ規則で確認する。 <sub>`a_duplicate_cannot_take_a_name_in_use`</sub>
- 追加するシートの名前も、名前の変更と同じ規則に従う。前後の空白は取り除き、空の名前と使用中の名前は断る。 <sub>`an_added_sheet_follows_the_name_rule`</sub>
- 最後の1枚のシートは削除できない。シートがなくなる一括編集は、何も変えずに断る。 <sub>`the_last_sheet_cannot_be_removed`</sub>
- シートが1枚もない古いファイルに追加したシートも、元に戻す操作で取り消せる。 <sub>`adding_the_first_sheet_can_be_undone`</sub>
- エージェントの編集の巻き戻しでシートがなくなる場合は断り、図面は変わらない。 <sub>`a_revert_that_would_leave_no_sheet_is_refused`</sub>
- エージェントによる名前の変更の巻き戻しは、元の名前を別のシートが使っている場合は断る。 <sub>`a_revert_that_would_repeat_a_sheet_name_is_refused`</sub>
- 複製の自動の名前は、古いファイルで前後に空白のある名前も使用中と数えて、空いている番号にする。 <sub>`the_automatic_name_of_a_copy_is_free_when_spaces_are_ignored`</sub>

### DCシミュレーション

- 計算の前提は、回路の解析が直流だけで、単相と平衡した三相の交流は式で計算すると示す。交流や三相を計算しないとは示さない。 <sub>`the_assumptions_do_not_deny_the_ac_calculation`</sub>
- コイルの入力電圧が数字だけのときは、交流か直流かを値の欄で判断します。 <sub>`a_bare_coil_voltage_takes_the_kind_from_the_value`</sub>
- 不正なngspice実行ファイルでのシミュレーションは明示的なエラーになる(暗黙のフォールバックはしない)。 <sub>`missing_ngspice_is_an_explicit_error`</sub>
- スイッチを操作すると、DC動作点はネットごとの電圧(この例では0〜24V)と部品ごとの電流・電力を報告する(2Aランプは約2A/約48W)。 <sub>`op_reports_net_voltages_and_component_currents`</sub>
- what-ifで操作状態のスイッチを開路指定すると負荷電流はゼロになり、結果にどのスイッチを開いたかが明記される。 <sub>`open_switch_cuts_the_current`</sub>
- 2つのポートを結ぶ配線は、電圧の一覧で1ネットになる (SPICE はポートを知らないので、接点ごとに同じ電圧を写したネットにはしない)。 <sub>`a_port_wire_is_one_net_in_the_voltages`</sub>
- 電源の役割を付けたユーザーシンボルが、負荷の役割を付けたユーザーシンボルに電流を流す: 負荷は属性 current_a どおり 2A を流し、電源とヒューズも同じ電流になる。 <sub>`a_user_source_feeds_a_user_load_at_its_current`</sub>
- current_a の無い負荷は、これまでどおり存在を示すだけ (ごく小さい電流) になる。 <sub>`a_user_load_without_current_draws_almost_nothing`</sub>
- ヒューズの属性 rating_a を超える電流は、測った電流と定格を添えたヒューズの指摘になる。 <sub>`a_current_above_the_fuse_rating_is_a_finding`</sub>
- rating_a の無いヒューズは、値の文字 (例 "5A") を定格として使う。 <sub>`a_fuse_without_rating_uses_its_value_text`</sub>
- 置き換えは部品の属性をその1回だけ差し替える (ここでは拘束で 9A 流れる負荷)。結果に置き換えが書かれ、ヒューズの指摘は新しい電流で出る。 <sub>`an_override_changes_a_load_for_one_run`</sub>
- 図面に無い参照記号への置き換えは、黙って無視せず注意として知らせる。 <sub>`an_override_for_an_unknown_reference_is_a_warning`</sub>
- 負荷の電源側のネットを接地へ短絡させると、電流は電源の内部抵抗で決まり、ヒューズは事故電流を見る。図面に無いネット名は注意になる。 <sub>`a_short_to_ground_shows_the_fault_current`</sub>
- 電源の属性 i_max_a を超える電流は、電源の過負荷として指摘される。 <sub>`a_source_above_its_maximum_current_is_a_finding`</sub>
- 長く細い電線のせいで端子電圧が属性 v_min を下回る負荷は、実際に受ける電圧を添えて指摘される。 <sub>`a_load_below_its_minimum_voltage_is_a_finding`</sub>
- 変換器は2つ目の電源電圧を作る: 出力は負荷に対して v_out を保ち、入力は「出力電力 ÷ (効率 × 入力電圧)」の電流を引く。 <sub>`a_converter_feeds_a_second_voltage_and_loads_its_input`</sub>
- 役割「なし」のコネクタでも同じ番号のピンは電流を通し、属性 pin_rating_a を超えるピン電流はピン番号付きで指摘される。 <sub>`a_connector_pin_above_its_rating_is_a_finding`</sub>
- 太さの許容電流を超えて流れる電線はエラーになる。許容電流の表の範囲外の電線は判定せず、情報で知らせる。 <sub>`wire_currents_are_checked_against_their_size`</sub>
- シミュレーションの条件はどの項目も省略して送れる。空のオブジェクトは「図面のまま」を意味する。 <sub>`simulation_options_default_to_the_drawing_as_it_is`</sub>
- 絶縁された変換器の出力 (帰路が入力側とつながっていない) は負極を接地の基準にするので、ネットは浮いた値でなく 0V と 12V になり、結果にもそう書かれる。 <sub>`an_isolated_converter_output_is_referenced_to_ground`</sub>
- eta の無い変換器は効率 90% で計算し、計算の前提でそのことを示します。 <sub>`a_converter_without_an_efficiency_uses_ninety_percent`</sub>
- 効率が 0〜1 の範囲にない変換器と、出力電圧が未入力の変換器は、シミュレーションしません。 <sub>`a_converter_with_unusable_values_stops_the_simulation`</sub>
- 電流が流れるヒューズの定格が未入力のときは、判定していないことを知らせます。 <sub>`a_fuse_without_a_rating_is_listed_as_not_judged`</sub>
- ヒューズの役割の部品を開路にすると (切れたヒューズ・切ったブレーカー)、負荷の電流は止まる。 <sub>`opening_a_fuse_role_part_cuts_the_current`</sub>
- 置き換えは、同じ参照記号を持つ全ての部品に効く (例: 離して描いたリレーのコイルと接点)。 <sub>`an_override_reaches_every_part_with_the_reference`</sub>
- 同梱の battery の電圧も置き換えられる (属性 voltage)。例: 残量が少ないときの電圧で計算する。 <sub>`the_built_in_battery_voltage_can_be_overridden`</sub>
- 役割が指すピンを持たない部品は、黙って消さず、注意を出して計算から除く。 <sub>`a_role_pin_that_is_missing_is_a_warning`</sub>
- i_limit_a を持つ変換器は、出力を短絡すると出力電流が上限で止まる (理想電源のように際限なく流さない)。上限より下ではこれまでどおり動く。 <sub>`a_current_limited_converter_stops_at_its_limit`</sub>
- v_in_min を持つ変換器は、入力電圧がその値より低いと止まる (出力も入力電流も無い)。実際の変換器の低電圧停止と同じ。 <sub>`a_converter_below_its_minimum_input_voltage_stops`</sub>
- 電線ごとに、電流・両端の電圧・太さから決まる許容電流と負荷率が出る。 <sub>`a_wire_load_has_current_end_voltages_and_ampacity`</sub>
- 太さの無い電線と、許容電流の表の範囲外の電線も電流は出るが、限度と負荷率は無い。 <sub>`a_wire_without_a_known_ampacity_has_no_limit`</sub>
- ヒューズは定格を限度として出し、ピンごとの電圧をピンの順に出す。 <sub>`a_fuse_load_uses_its_rating`</sub>
- 役割の無いコネクタも、同じ番号のピンを電流が通るので負荷の行が出て、ピン定格が限度になる。 <sub>`a_connector_load_uses_its_pin_rating`</sub>
- 電源は許容電流を、変換器は定格の出力電流を限度として出す。 <sub>`source_and_converter_loads_use_their_ratings`</sub>
- 限度を複数持つ部品 (ピン定格もあるヒューズ) は、一番超えそうな限度を出す。 <sub>`the_highest_ratio_limit_wins`</sub>
- 負荷率が 1 を超えた部品と、ヒューズ・ピン・電源・変換器の指摘が出る部品は一致する。 <sub>`loads_over_one_match_the_findings`</sub>
- 電線で指定した短絡はその電線を接地へつなぎ、手前のヒューズに事故電流が流れる。 <sub>`a_short_on_a_wire_gives_the_fault_current`</sub>
- 部品のピンで指定した短絡も、同じようにそのピンを接地へつなぐ。 <sub>`a_short_on_a_pin_gives_the_fault_current`</sub>
- 電線で指定した断線はその電線を回路から外し、その先の負荷には電流が流れない。 <sub>`an_open_wire_stops_the_current`</sub>
- 電線・部品・ピンが無くなった故障は、注意を出して飛ばし、計算はそのまま成功する。 <sub>`faults_on_missing_targets_are_skipped_with_warnings`</sub>
- 計算ケースを当てると、その開路・置き換え・故障が足される。同じ依頼で直接指定した値はケースより優先する。 <sub>`a_study_case_is_applied_on_top_of_explicit_options`</sub>
- 計算ケースの操作する機器は、依頼で指定した機器に重複なく足されます。 <sub>`a_study_case_adds_its_operated_devices`</sub>
- 計算ケースを指定した依頼はそのケースの条件で計算し、無いケースの id はエラーになる。 <sub>`options_for_case_applies_the_named_case`</sub>
- 無い計算ケースを指定したときのエラーは、英語でも受け取れます。 <sub>`an_unknown_study_case_is_reported_in_english`</sub>
- 計算ケースの故障のうち、プロジェクトの別のシートにあるものは、このシートの計算では外す (「見つかりません」と言わない)。どのシートにも無い対象の故障は残し、計算で注意を出す。 <sub>`faults_on_other_sheets_are_left_out`</sub>
- 計算ケースで指定した機器のうち、別のシートにあるものは、このシートの計算では外します。どのシートにもない機器は残し、注意を出します。 <sub>`devices_on_other_sheets_are_left_out`</sub>
- ngspiceが一部の値しか返さないときは、0Vを表示せずにシミュレーションがエラーになる。 <sub>`a_partial_solution_fails_the_simulation`</sub>
- シミュレーションに成功した結果には、計算できたことと計算の前提が示される。 <sub>`a_solved_result_states_its_status_and_assumptions`</sub>
- 200V の回路で、長さが未入力の電線を端の近くの接続点で分けても、どの区間の電流も負荷の電流と同じになります。 <sub>`a_short_wire_segment_on_a_high_voltage_has_the_load_current`</sub>
- 14sq の電線に 60A が流れても指摘はありません。 <sub>`a_14_sq_wire_at_60_a_has_no_finding`</sub>
- 14sq の電線に 90A が流れるとエラーになり、許容電流の条件も示されます。 <sub>`a_14_sq_wire_at_90_a_is_a_finding_with_the_conditions`</sub>
- 400sq の電線に電流が流れると、判定していないことを知らせ、限度は出しません。 <sub>`a_400_sq_wire_is_unchecked_and_has_no_limit`</sub>
- 電圧を読み取れない電源は、電圧を推定して計算することはしません。 <sub>`an_unreadable_source_voltage_stops_the_simulation`</sub>
- 電源が交流だけのときの文は、交流を計算しないことを示し、値を読み取れないとは書きません。 <sub>`an_ac_only_circuit_is_refused_with_the_real_reason`</sub>
- 置き換えた定格が読み取れないときは、機器名つきのエラーにし、その定格は判定しません。 <sub>`an_unreadable_replaced_rating_is_a_finding`</sub>
- a接点の押しボタンの先のランプは、押しボタンを操作すると電流が流れます。 <sub>`a_make_pushbutton_passes_current_only_when_operated`</sub>
- 非常停止の先のランプは、非常停止を操作すると電流が止まります。 <sub>`an_emergency_stop_cuts_the_current_when_operated`</sub>
- 結果には、操作指定した機器が示されます。 <sub>`the_result_names_the_operated_devices`</sub>
- シミュレーションの計算の前提には、スイッチと接点をどの状態で計算したかが示されます。 <sub>`the_assumptions_state_the_contact_positions`</sub>
- 図面の状態で開いているa接点の参照記号が結果に示され、電流が流れない理由が分かります。 <sub>`a_make_contact_open_at_rest_is_named`</sub>
- 操作指定した接点は、開いている接点として示されません。 <sub>`an_operated_contact_is_not_named_as_open`</sub>
- 図面の状態で閉じているb接点は、開いている接点として示されません。 <sub>`a_break_contact_is_not_named_as_open`</sub>
- c接点は、a接点側が図面の状態で開いているため、参照記号が示されます。 <sub>`a_changeover_at_rest_is_named`</sub>
- 開いている接点は20個まで参照記号を示し、残りは個数で示します。 <sub>`many_open_contacts_are_shortened`</sub>
- 1つしかない電源の設定に存在しないピンがあると、シミュレーションのエラーに機器名とピン番号が示されます。 <sub>`a_source_with_a_missing_pin_is_named_in_the_simulation_error`</sub>
- 電源、ヒューズ、負荷は部品ごとに、電圧、電流、比べた定格を返します。 <sub>`each_rated_device_has_voltage_current_and_rating`</sub>
- 電流が分からない負荷は、電流の値を返さず、未評価にします。 <sub>`a_load_without_current_has_no_current_value_and_is_not_judged`</sub>
- 比べる定格がない部品は、未評価にします。 <sub>`a_device_without_a_rating_is_not_judged`</sub>
- 配線していない部品は、値を返さず、未評価にします。 <sub>`an_unwired_device_has_no_values`</sub>
- 逆向きにつないだ負荷の電圧は、電圧不足の指摘と同じ負の値になります。 <sub>`a_reversed_load_shows_the_voltage_of_its_finding`</sub>
- 電流の通るピンや接点がない部品のピン定格は比べる電流がないので、部品は未評価にします。 <sub>`a_pin_rating_without_a_pin_current_is_not_judged`</sub>
- ピン定格だけがあり、ヒューズ定格がないヒューズは、電流が流れていなくても未評価にします。 <sub>`a_fuse_with_only_a_pin_rating_is_not_judged`</sub>
- 1つのピン番号の両側に配線したコネクタは回路にあり、ピン定格と比べます。 <sub>`a_pass_through_connector_is_compared_with_its_pin_rating`</sub>
- 変換器の電流は、入力の電流のほうが大きくても、定格と比べる出力の電流です。 <sub>`a_converter_shows_the_output_current_that_is_compared`</sub>
- 配線したヒューズを開路にすると未評価になり、理由は開いていることです。 <sub>`an_open_fuse_gives_open_as_the_reason`</sub>
- 端子台の渡りだけでつながった2つの端子を通って、その先のランプに電流が流れます。 <sub>`a_terminal_jumper_carries_current`</sub>
- 区間ケーブルの芯だけでつながったランプは点灯し、電源の電圧がそのまま届きます。 <sub>`a_run_cable_core_feeds_a_lamp`</sub>
- 長さと太さのあるケーブルは、銅の抵抗の分だけ電圧が下がります (0.75sq で 100 m、2A なら約 4.67V)。 <sub>`a_run_cable_drops_voltage_by_its_length_and_size`</sub>
- ケーブルの線径より細い芯の電圧降下は、その芯の太さで計算します。 <sub>`a_thin_core_drops_voltage_by_its_own_size`</sub>
- 芯の許容電流は、ケーブルの線径ではなく、その芯の太さで判定します。 <sub>`a_thin_core_is_judged_by_its_own_size`</sub>
- 存在しないピンを指す芯の端は、何も言わずに飛ばし、計算はそのまま成功します。 <sub>`a_core_with_an_unresolvable_end_is_ignored`</sub>
- ポートのピンに着く芯は計算せず、その芯が何本あっても注意はケーブルごとに1件だけ出します。 <sub>`a_core_on_a_port_pin_is_a_warning`</sub>
- ブロックの普通のピンに着く芯は、ほかのピンと同じように計算します。 <sub>`a_core_on_a_block_pin_is_calculated`</sub>
- 太さの許容電流を超えて電流が流れるケーブルの芯は、ケーブル名と芯の名前を示すエラーになります。 <sub>`a_cable_core_above_its_ampacity_is_an_error`</sub>
- 許容電流の表より太いケーブルの芯は、合格ではなく「判定していない」と知らせます。 <sub>`a_cable_core_outside_the_table_is_unchecked`</sub>
- 区間ケーブルは、芯の電流と太さの許容電流を持つ項目として、負荷の一覧に並びます。 <sub>`a_cable_has_a_load_entry`</sub>
- 押しボタンを操作するとコイルに電圧がかかり、同じ参照記号のa接点が閉じてランプが点灯します。 <sub>`an_energized_coil_closes_its_contact`</sub>
- 何も操作していなければコイルに電圧はかからず、ランプは消えたままです。 <sub>`nothing_operates_at_rest`</sub>
- 開いている接点の注意には、コイルが動いた後もまだ開いている接点だけを並べます。 <sub>`the_open_contact_warning_lists_the_final_state`</sub>
- 手で操作した自己保持のリレーは、自分の接点を通ってコイルに電圧がかかり続けます。 <sub>`a_self_holding_relay_stays_energized`</sub>
- インターロックが働き、K1 に電圧がかかっている間は、K1 の b接点が K2 を動かしません。 <sub>`a_break_contact_interlocks_another_coil`</sub>
- 定格の半分の電圧しかかからないコイルは、接点を動かしません。 <sub>`a_coil_at_half_voltage_does_not_operate`</sub>
- 図面の検証がコイルの電圧不足を警告するのは、シミュレーションで接点が切り替わらないときと一致します。 <sub>`verification_and_simulation_use_the_same_pickup_voltage`</sub>
- 交流の電源だけの図面はシミュレーションせず、その電源を計算できないことを示します。 <sub>`an_ac_source_is_named_instead_of_a_missing_source`</sub>
- 直流の回路と並ぶ交流の電源は「判定できなかった項目」に示し、図面全体の結果と区別します。 <sub>`an_ac_source_beside_a_dc_circuit_is_listed`</sub>
- 電源の種類が、どの書き方でも交流なら、直流としては計算しません。 <sub>`a_supply_marked_ac_is_never_dc`</sub>
- 定格電圧は値の欄から読むので、48V のコイルは 24V の電源では動きません。 <sub>`a_coil_rated_above_the_supply_does_not_operate`</sub>
- コイルは定格電圧のちょうど85%で動きます (30V のコイルに 25.5V)。 <sub>`a_coil_operates_at_eighty_five_percent_of_its_rating`</sub>
- 値の欄の電圧のうち、コイルの定格として使うのは直流だけです。電流と並ぶ交流の電圧は接点の定格として使わず、交流の電圧だけなら交流のコイルとします。 <sub>`the_coil_rating_is_the_direct_voltage`</sub>
- 電圧がかかっているのに動作電圧に届かないコイルは、両方の電圧を示して注意します。 <sub>`a_coil_below_its_pickup_voltage_is_a_warning`</sub>
- 動作したコイル、電圧のないコイル、手で操作したコイルには、動作電圧の注意を出しません。 <sub>`a_coil_that_needs_no_notice_has_no_pickup_warning`</sub>
- 12個のリレーが順に動く回路は、すべて動作した状態に落ち着き、安定しないとは知らせません。 <sub>`a_chain_of_twelve_relays_settles`</sub>
- 同じ状態に戻らないまま上限の回数に達したときは、計算した回数を示して最後の結果を表示します。 <sub>`reaching_the_limit_without_a_repeat_has_its_own_text`</sub>
- 図面にない参照記号を指定すると注意を出し、操作した機器の一覧には入れません。 <sub>`unknown_references_are_warnings`</sub>
- 自分の b接点で切れるコイルは状態が安定しないので、計算を打ち切って最後の結果を返し、そのことを知らせます。 <sub>`a_buzzer_circuit_stops_with_an_unstable_finding`</sub>
- 直流の回路にある交流のコイルは接点を動かさず、判定していないことを知らせます。 <sub>`an_ac_coil_is_not_operated_by_direct_current`</sub>
- コイルの種類に直流を指定したコイルは、値の欄に交流とあっても動作させます。 <sub>`a_coil_entered_as_dc_is_operated`</sub>
- コイルに電圧がかからないリレーを手で操作すると、指定どおりに計算して注意を出します。 <sub>`operating_an_unpowered_relay_is_a_warning`</sub>
- 操作と開路の両方に指定した機器は、開いたままです。 <sub>`open_wins_over_an_energized_coil`</sub>
- 図面の属性で操作状態にした機器も、操作した機器の一覧に並びます。 <sub>`a_device_operated_by_attribute_is_listed`</sub>
- 計算の前提には、動作電圧 (既定は定格の85%) 以上がかかったコイルに接点が連動することを示します。 <sub>`the_assumptions_describe_the_coil_rule`</sub>
- 値の欄に電力があるランプは、電力を電圧で割った電流が流れます。 <sub>`a_lamp_draws_the_current_of_its_wattage`</sub>
- 値の欄に電流があるランプは、その電流が流れます。 <sub>`a_lamp_draws_the_current_in_its_value`</sub>
- 値の欄が型番だけなら電流は流れず、読み取れない定格としても指摘しません。 <sub>`a_part_number_in_the_value_is_not_a_rating`</sub>
- 同梱の電池は、負荷の電流が最大電流を超えると過負荷を指摘します。 <sub>`a_bundled_battery_above_its_maximum_current_is_a_finding`</sub>
- 長くて細い電線の先で下限の電圧に届かない同梱のランプは、指摘になります。 <sub>`a_bundled_load_below_its_minimum_voltage_is_a_finding`</sub>
- 同梱のランプには極性がないので、逆向きにつないでも電圧が足りていれば指摘しません。 <sub>`a_reversed_bundled_load_is_compared_by_absolute_voltage`</sub>

### SPICEネットリスト生成

- スイッチを操作した直列回路はSPICEデッキに変換される: 電圧源1つ・battery負極がGND・ワイヤごとの抵抗(ρL/A)・部品の橋・負荷の属性 current_a を流す電流源。 <sub>`series_circuit_builds_deck_with_source_ground_and_resistors`</sub>
- ワイヤ途中のジャンクションは、その位置の幾何学的長さ比でワイヤ抵抗を分割する。 <sub>`junction_splits_wire_resistance_proportionally`</sub>
- 離れた場所にある同じ名前のネットラベルは1つの節点になり、間に抵抗は入りません。 <sub>`same_name_labels_are_one_node`</sub>
- ラベル名の前後の空白では別のネットにならない。「 P24 」と「P24」はネットリストと同じく1つのノードになる。 <sub>`spaces_around_a_label_name_do_not_split_the_node`</sub>
- ネットラベルでつないだ 1A のランプが40個あっても、どのランプにも電源とほぼ同じ電圧がかかります。 <sub>`many_labelled_loads_see_the_source_voltage`</sub>
- 端子に直接置いたネットラベルで2つの電池を並列につないでも、回路計算ができます。 <sub>`batteries_in_parallel_through_labels_are_solved`</sub>
- 両端に同じ名前のネットラベルがある電線があっても、回路計算ができます。 <sub>`a_wire_between_two_labels_of_one_name_is_harmless`</sub>
- 24V と 12V の別々の回路があっても、それぞれのランプには属性 current_a の電流が流れます。 <sub>`a_lamp_draws_its_own_current_whatever_the_other_supply`</sub>
- ランプは、2つの端子のどちらを電源の + 側につないでも同じ電流が流れます。 <sub>`a_lamp_has_no_polarity`</sub>
- 直列の2つのランプも計算でき、どちらにも電流の小さいほうの値が流れます。 <sub>`lamps_in_series_are_solved`</sub>
- 間に配線の無い2つの接地の印 (ネット名を持つシンボル) を通る帰り道は、デッキでも1つにつながったノードになる。 <sub>`a_return_path_through_two_ground_marks_is_one_node`</sub>
- 間に配線の無い、同じ値の2つの電源の印は、接地の印と同じにデッキでも1つのノードになる。値が違えばつながらない。 <sub>`power_rails_with_the_same_value_are_one_node_in_the_deck`</sub>
- 配線の途中のコネクタ接点は、デッキでは 0Ω の素通し (同番号ピンの橋) になり、接点の先の配線は手前の配線と同じかたまりに入る。 <sub>`a_connector_contact_is_a_pass_through_in_the_deck`</sub>
- シミュレーションに模型の無い部品 (トランジスタ・フォトカプラ・オペアンプ・TVS) は、役割の無い部品が今そうであるように、デッキに素子を作らない。電流はその部品を通らない。 <sub>`parts_without_a_model_add_no_elements`</sub>
- 電源の無い図面は変換できない(明示的なNoSourceエラー)。 <sub>`no_battery_is_an_error`</sub>
- 電源が「電源の役割を付けたユーザーシンボル」だけの図面も変換できる: 電源の負極が接地になり、負荷は定電流源になり、浮いた部分も解けるよう全ノードに大きな漏れ抵抗が入る。 <sub>`a_user_source_and_load_become_spice_sources`</sub>
- 同梱の battery と電源の役割のユーザーシンボルが両方あるときは、battery の負極が接地になる。 <sub>`a_built_in_battery_is_ground_before_a_user_source`</sub>
- 電流を入力した負荷がない、同梱シンボルだけの図面には、漏れ抵抗の指定を足さない。 <sub>`a_built_in_only_drawing_gets_no_shunt_option`</sub>
- ヒューズの役割を付けたピン番号1〜4の2極ブレーカーは、同梱の多極機器と同じく極ごと (1-2 と 3-4) に導通し、極どうしはつながない。 <sub>`a_two_pole_protective_device_conducts_per_pole`</sub>
- 役割「なし」のシンボルは回路に加わらない: ピンどうしをつながず、負荷にもならない。 <sub>`a_symbol_with_no_role_adds_no_element`</sub>
- デッキ出力は毎回同一(決定的)で、GNDノード0はbatteryの負極ピンになる。 <sub>`node_names_are_deterministic_and_ground_is_battery_minus`</sub>
- SPICEの回路には値が必要な節点の一覧が付き、接地は一覧に入らない。 <sub>`the_deck_lists_its_nodes_without_ground`</sub>
- 電流制限のある変換器の内部の節点も、一覧に入る。 <sub>`the_nodes_inside_a_limited_converter_are_listed`</sub>
- 回路計算では、操作していないc接点は共通端子とb接点側だけをつなぎます。 <sub>`a_changeover_at_rest_bridges_the_break_side`</sub>
- 回路計算では、操作したc接点は共通端子とa接点側だけをつなぎます。 <sub>`an_operated_changeover_bridges_the_make_side`</sub>
- a接点は、機器を操作するまで回路計算では開いています。 <sub>`a_make_contact_closes_only_when_operated`</sub>
- 属性 sim_state を operated に置き換えても、機器を操作した状態で計算します。 <sub>`a_sim_state_override_operates_the_device`</sub>
- 1つのシンボルの属性で操作状態にすると、コイルと接点のように同じ参照記号のシンボルがすべて操作状態になります。 <sub>`symbols_sharing_a_reference_move_together`</sub>
- b接点は、機器を操作するまで回路計算では閉じています。 <sub>`a_break_contact_opens_when_operated`</sub>
- 開路に指定した機器は、操作状態にしても開いたままです。 <sub>`an_open_switch_wins_over_the_operated_state`</sub>
- 接点をすべて閉じて計算するときは、a接点もb接点もつながります。 <sub>`all_closed_closes_make_and_break_contacts`</sub>
- 接点をすべて閉じて計算するときも、c接点は指定した側だけをつなぎます。 <sub>`all_closed_keeps_one_side_of_a_changeover`</sub>
- 接点をすべて閉じて計算するとき、3位置切替スイッチは指定した側 (端子3側または端子2側) をつなぎます。 <sub>`all_closed_picks_a_side_of_a_three_position_switch`</sub>
- 接点をすべて閉じて計算するとき、電磁接触器の補助a接点と補助b接点はどちらもつながります。 <sub>`all_closed_closes_both_kinds_of_auxiliary_contact`</sub>
- シミュレーションの設定で3端子すべてを指定したc接点も、つながるのは片側だけです。 <sub>`a_changeover_with_all_pins_named_connects_one_side`</sub>
- 共通端子とa接点側だけを指定したc接点は、操作するまで開いています。 <sub>`a_changeover_with_the_make_side_named_is_open_at_rest`</sub>
- 1つしかない電源のシミュレーションの設定に存在しないピンがあると、エラーに機器名とピン番号が示されます。 <sub>`a_source_with_a_missing_pin_is_named_in_the_error`</sub>
- 導通するピンの組を決められない機器はどこもつながず、機器を挙げて注意を出します。 <sub>`an_undecidable_device_is_left_open_with_a_warning`</sub>
- シミュレーションの設定で導通するピンを指定したスイッチも、操作するまでは開いています。 <sub>`explicit_pins_still_follow_the_contact_type`</sub>
- 電池・電源の役割の部品・変換器の出力端子と、通常のランプの端子が一覧になります。 <sub>`the_deck_lists_supplies_and_lamp_terminals`</sub>
- 入力がつながっていない変換器は入力電流を引かないので、電圧が異常な値になりません。 <sub>`an_unfed_converter_input_keeps_voltages_sane`</sub>
- 属性 current_a があれば、値の欄より優先します。 <sub>`the_current_attribute_wins_over_the_value`</sub>
- 属性 current_a が読み取れないときは電流なしとし、値の欄は代わりに使いません。 <sub>`an_unreadable_current_attribute_does_not_fall_back`</sub>
- 空欄の current_a は未入力として扱い、値の欄を使います。 <sub>`a_blank_current_attribute_uses_the_value`</sub>
- 電力 (W、kW、VA) は、同じ値の欄に書いた直流の電圧で割ります。 <sub>`watts_use_the_voltage_in_the_value`</sub>
- 電圧の書いていない電力からは電流を計算しません。何Vで使う値か分からないためです。 <sub>`watts_without_a_voltage_give_no_current`</sub>
- 交流の機器の電力からは電流を計算しません。 <sub>`watts_of_an_ac_device_give_no_current`</sub>
- リレーコイルの値の欄の「5A」や「2a」は接点の定格や数なので、コイルの電流としては読みません。 <sub>`a_coil_never_reads_amperes_from_its_value`</sub>
- リレーコイルの電流は、属性 current_a か、値の欄の電力と直流の電圧から求めます。 <sub>`a_coil_current_comes_from_its_attribute_or_power`</sub>
- 負荷の値の欄からは、大文字の A や mA などで書いた電流を読み取ります。 <sub>`a_load_reads_amperes_with_an_upper_case_a`</sub>
- 小文字の a は接点の数とみなし、電流が2つある値はどちらか決められないので、電流として読み取りません。 <sub>`a_load_ignores_contact_counts_and_double_currents`</sub>
- 単位のない数字、型番、0、負の値からは電流を読み取りません。 <sub>`values_without_a_positive_rating_give_no_current`</sub>
- シミュレーションの役割を持たない同梱部品も、電源、ヒューズ、負荷、導通部品として判定します。 <sub>`bundled_symbols_have_an_effective_role`</sub>
- 読み取れない定格や負の定格は、値の欄や既定の値に置き換えません。 <sub>`an_unreadable_rating_is_not_replaced`</sub>

### strip_drawing_tests

- 隣の端子のジャンパは太線で描くので、ほかの図形は足さない。 <sub>`adjacent_jumpers_add_nothing`</sub>
- 同じシンボルの離れた端子のジャンパは、内部側の外形から1.25mm外の線と両端の黒丸になる。 <sub>`distant_jumper_is_a_line_with_dots`</sub>
- 電線のジャンパは細い線になり、内部側が右なら右に描く。 <sub>`wire_jumper_on_the_right`</sub>
- 範囲が重なるジャンパは1.25mmずつ外へずれる。重ならない範囲は同じ位置に描く。 <sub>`overlapping_jumpers_move_outward`</sub>
- 別のシンボルの端子とのジャンパは、両方の端子に短い線と相手先の文字を付ける。 <sub>`partner_on_another_symbol_gets_an_address`</sub>
- 別のシートの相手はシート番号で示し、各シートは自分の側だけを描く。 <sub>`partner_on_another_sheet`</sub>
- 何もつながないジャンパは描かない。 <sub>`jumpers_that_connect_nothing_are_not_drawn`</sub>
- ジャンパの図形を求めても、接続は変わらない。 <sub>`drawing_does_not_change_connections`</sub>
- 回転したシンボルでは、線もシンボルと一緒に回る。 <sub>`rotated_symbol`</sub>
- 書き出した図面 (SVGと、そこから作るPDF) に、線と黒丸と相手先の文字が出る。 <sub>`svg_draws_the_marks`</sub>
- 1つの端子に相手が複数あるときは1行に続けて書き、隣の端子の文字に重ねない。 <sub>`several_partners_share_one_line`</sub>
- 途中を通るだけのジャンパの線の上には、相手先の黒丸を置かない。線の端の端子では黒丸を共有する。 <sub>`partner_dot_stays_off_a_passing_jumper`</sub>
- 相手先の文字は、左右どちらの側でも配線の上に書き、端子が横に並ぶ向きでは配線に沿って書く。 <sub>`addresses_follow_the_paper_direction`</sub>
- 内外を入れ替えた端子の相手先は、その端子の内部側に書く。 <sub>`a_swapped_terminal_is_marked_on_its_internal_side`</sub>
- 端子が横に並ぶ向きでは、書き出した図面の相手先の文字も配線に沿って回る。 <sub>`svg_turns_the_address`</sub>

### strip_split_tests

- 後ろの4端子を分けると、残る端子は同じ位置のままで、同じ端子台のシンボルが1つ増える。 <sub>`splits_the_last_terminals_off`</sub>
- 元に戻す1回で1つのシンボルに戻り、やり直すと再び分かれる。 <sub>`one_undo_step`</sub>
- 番号、種類を持つジャンパ、付属品、内外を入れ替えた端子は、2つのシンボルにまたがるジャンパを含めて分けた後も同じ。 <sub>`keeps_the_strip_content`</sub>
- 残る端子の配線はつながったまま。移した端子の配線は図面に残り、どの端子にもつながらない。 <sub>`leaves_the_wires_of_moved_terminals_unconnected`</sub>
- 移した端子の接続に記録したデータは、新しいシンボルの同じ端子に付く。 <sub>`connection_data_follows_the_terminal`</sub>
- 配線の位置が変わらなければ、中ほどの端子も分けられる。 <sub>`splits_terminals_from_the_middle`</sub>
- 残る端子が配線の付いたまま詰まる、または配線の上へ詰まる分け方は断る。 <sub>`refuses_to_move_wired_terminals`</sub>
- 先頭の端子を分けても、残る端子の位置は変わらない。 <sub>`splits_the_first_terminals_off`</sub>
- 回転したシンボルでも、残る端子の位置は変わらない。 <sub>`keeps_positions_of_a_rotated_symbol`</sub>
- 多段の端子台は極の番号で分け、すべての段を保つ。 <sub>`splits_a_multi_level_strip_by_pole`</sub>
- 分けたシンボルを、さらに分けられる。 <sub>`splits_again`</sub>
- 新しいシンボルは別のシートに配置できる。 <sub>`places_the_new_symbol_on_another_sheet`</sub>
- ピングループは端子と一緒に分かれる。分け目をまたぐグループは両方のシンボルに残る。 <sub>`divides_pin_groups`</sub>
- 移す端子がほかの端子の配線に着く位置には、配置できない。 <sub>`refuses_a_position_on_another_terminals_wire`</sub>
- 端子が元あった位置に配置すると、その端子の配線につながる。 <sub>`a_terminal_may_return_to_its_own_wire`</sub>
- 端子なし、すべての端子、無い端子、読めない指定は、何も変えずに断る。 <sub>`refuses_wrong_input`</sub>
- 端子が1つのシンボルは分けられない。 <sub>`refuses_one_terminal`</sub>
- 移した端子に着くケーブルの芯は、新しいシンボルの同じ端子に着く。 <sub>`cable_cores_follow_the_terminal`</sub>
- どの回転と反転でも、すべての端子に配線した端子台を2つに分けると、残る端子は自分の配線につながったままで、外れた配線はどの端子にも着かない。 <sub>`a_fully_wired_strip_splits_in_every_orientation`</sub>
- 配線した端子が詰まる分け方は、先に分ける端子を知らせて断る。そのとおりに分けると、ほかの配線はつながったまま残る。 <sub>`a_wired_gap_can_be_split_in_two_steps`</sub>
- 断るときに知らせる端子は、詰まる側の端までのまとまりになる。 <sub>`the_refusal_names_the_terminals_up_to_the_end`</sub>
- 移す端子が、ほかの端子の回路の配線に着く位置には、同じシートでも別のシートでも配置できない。 <sub>`refuses_a_position_on_another_terminals_circuit`</sub>
- 残る端子のピンの数え方が変わっても、指定した接続順は同じ端子を指す。 <sub>`net_order_follows_the_terminals`</sub>
- 計算ケースの短絡の場所は、残る端子でも移す端子でも、同じ端子のままになる。 <sub>`study_case_faults_follow_the_terminals`</sub>
- 1段でも多段でも、同じシートでも別のシートでも、番号、ジャンパ、付属品、内外スワップ、ピングループ、ケーブルの芯、接続のデータは一緒に移り、元に戻すとやり直しは1回で同じ状態になる。 <sub>`everything_moves_in_one_undo_step`</sub>

### stroke_font

- CSF/1の各命令は形式のとおりにペンを動かすか線を引き、空白で定義が終わる。 <sub>`csf1_commands_move_and_draw_the_pen`</sub>
- フォントの行は16進の番地で読み、注釈の行は飛ばす。同梱フォントの行は7514件。 <sub>`kst_records_are_read_by_address`</sub>
- 番地は文字に対応する。ASCIIと半角カナは半角、ISO 8859-15は専用の領域、JIS X 0208の区点は全角。3区の空きは同じ位置のASCII記号の全角の字。 <sub>`addresses_map_to_unicode`</sub>
- 同梱フォントはkst32bとして登録され、第1・第2水準の漢字、かな、英字と空白を持つ。大文字は3行目に立ち28行目に届く。 <sub>`the_bundled_font_is_registered`</sub>
- 半角の大文字の高さはフォントサイズの0.72倍、送りは0.432倍。全角の字は2倍送る。 <sub>`layout_scales_glyphs_to_the_font_size`</sub>
- 英数字を全角にするとASCIIはフォントの全角の字で描かれる。字間は文字の間だけを広げ、最後の字の後ろは広げない。 <sub>`full_width_latin_and_spacing`</sub>
- 全角の字形が無い文字は、文字列ごと諦めずに半角の字形で描く。 <sub>`full_width_falls_back_to_half_width`</sub>
- フォントに無い字を1つでも含む文字列は配置しない。空の文字列と空白は線なしで配置する。 <sub>`missing_characters_and_empty_strings`</sub>
- 線の太さはフォントサイズの0.07倍で、0.13mmより細くならない。太字はその1.5倍。 <sub>`stroke_width_follows_the_size`</sub>
- キャンバスへ送る字形データは、全ての字形を文字をキーに持ち、線は x, y の並びに平らにしてある。 <sub>`glyph_data_for_the_canvas`</sub>
- 予約の値 0x27・0x5C・0x5D は空白と同じく定義を終わらせ、その後ろは読まない。 <sub>`reserved_bytes_end_a_definition`</sub>
- 0x7E はペンを0行目へ移動し、他のyの移動と同じく先に指定したxを使う。 <sub>`tilde_moves_to_row_zero_with_a_pending_x`</sub>
- 配置は共有のケース表 (キャンバスの配置も同じ表で確かめる) のとおりの幅と最初の点になる。 <sub>`layout_matches_the_shared_cases`</sub>

### SVG出力 (JIS図枠)

- 出力SVGにはJIS図枠・表題欄の文字・配線・参照記号が含まれる。 <sub>`svg_contains_frame_wire_and_symbol`</sub>
- コネクタ接点は半径1mmの円に参照記号と極の番号を添えて描かれ、電源の印は値 (ネット名) を棒の近くに印字する。 <sub>`svg_draws_the_connector_contact_and_the_power_rail`</sub>
- 図面の補助の記号を1枚に並べた SVG を、目で確かめるために書き出す (手で実行する)。 <sub>`draws_every_drawing_aid_symbol_for_a_proof_image`</sub>
- ブロックシンボルは、インスタンスの属性から外形・ピン番号・ピン名まで描かれる。 <sub>`svg_draws_block_outline_with_pin_numbers_and_names`</sub>
- Task 5 の挙動の回帰テスト (最初から通る): プラグの黒い差し込みは、コネクタの無い同じブロックより黒く塗った多角形が1つ多い形で描かれるので、この SVG から作る PDF・PNG にも出る。 <sub>`svg_draws_a_plug_insert_as_a_black_polygon`</sub>
- 独自の列を持つ改訂欄は、テンプレートの見出し語と、各列に対応する改訂の項目を、改訂欄が指定する行高で印字する。 <sub>`a_configured_revision_table_prints_its_own_columns`</sub>
- 行数を固定すると、改訂が無くても全行の罫線を描き、改訂のほうが多いときは新しい行だけを表示する。 <sub>`fixed_rows_are_ruled_even_when_empty_and_show_the_newest`</sub>
- 固定行数が改訂の数より少ないとき、改訂欄の高さは「固定行数+見出し1行」ちょうどになり、古い改訂は表示されない。 <sub>`fewer_fixed_rows_than_revisions_cut_the_oldest`</sub>
- 列より長い内容は列幅まで縮められ、2行の内容は行の中に2行で描かれる。 <sub>`long_and_two_line_descriptions_stay_inside_the_cell`</sub>
- 7mmの行に収まらない3行の内容は、行高÷(行数×フォント×1.25)の倍率で縮められ、3行がちょうど行の中に収まる。 <sub>`a_three_line_description_is_reduced_to_fit_the_row`</sub>
- 記号の形が三角のとき、改訂記号は上向きの三角の中に中央揃えで描かれる。 <sub>`a_triangle_is_drawn_around_each_revision_mark`</sub>
- 文字の大きさを大文字の高さで指定するだけのテンプレートは、従来の4列と日本語の見出しのまま、すべてのフォントを0.72で割って描く。 <sub>`cap_text_size_alone_draws_the_classic_columns_with_scaled_fonts`</sub>
- 辺ごとの余白があるとき、外枠は(左, 上)から(用紙−右, 用紙−下)まで描かれる。 <sub>`margins_per_side_set_the_border_rectangle`</sub>
- ゾーン目盛を隠すと、図枠にゾーンの英字・数字も目盛線も出ない。 <sub>`hidden_zones_draw_no_labels_and_no_ticks`</sub>
- 裁断マークは用紙の四隅のL字で、端から4mm内側、腕15mm。線は8本。 <sub>`trim_marks_are_an_l_at_each_paper_corner`</sub>
- 中心マークは外枠の各辺の中央から外向きに伸び、長さはその辺の余白(最大10mm)。 <sub>`centre_marks_run_outwards_from_the_middle_of_each_side`</sub>
- mediumの罫線は0.5mm、heavyは1mmで描かれる。指定の無い罫線は0.25mmのまま。 <sub>`rule_weights_set_the_stroke_width`</sub>
- ふつうのセルはこれまでと全く同じに書かれる(セルの位置に、セルのサイズで、text要素が1つ)。 <sub>`a_plain_cell_is_written_as_before`</sub>
- 大文字高さの指定では、フォントはサイズを0.72で割った値になる。 <sub>`a_capital_height_cell_uses_a_larger_font`</sub>
- fitのセルは、見積もった文字幅がセル幅になるまでフォントを縮める。もともと収まる文字はそのまま。 <sub>`a_fitted_cell_shrinks_long_text_only`</sub>
- fitの2行セルは、いちばん長い行に合わせて縮み、2行とも縮めたサイズで描かれる。 <sub>`a_fitted_two_line_cell_shrinks_by_its_widest_line`</sub>
- 改行を含む値はtext要素2つで描かれ、2行目は1行目からフォントサイズの1.25倍下になる。 <sub>`a_two_line_cell_is_drawn_as_two_lines`</sub>
- 90回転のセルは、アンカー点を中心に時計回りに回る。 <sub>`a_rotated_cell_turns_about_its_anchor`</sub>
- boxedのセルは、見積もった文字の箱の0.8mm外側に細い矩形が付く。 <sub>`a_boxed_cell_gets_a_rectangle_around_the_text`</sub>
- boxedのセルを中央揃え・右揃えにしても、枠はアンカー点ではなく文字のまわりに付く。 <sub>`a_boxed_cell_follows_the_alignment`</sub>
- jis-a3図枠テンプレートで描いた図枠は、これまで出力してきたJIS図枠とSVGの1文字まで同一である(外枠・ゾーン目盛・改訂欄・表題欄の全セル)。 <sub>`the_jis_a3_template_reproduces_the_previous_frame_exactly`</sub>
- 改訂の無い空のA4シートも従来どおりの図枠を出す(改訂欄は描かれず、表題欄のセルは空欄のまま残る)。 <sub>`an_empty_sheet_reproduces_the_previous_frame_exactly`</sub>
- A4縦テンプレートでは190×277の図枠が描かれ、110mm幅の表題欄が右下に、ゾーン目盛は同じ4×6で出る。 <sub>`the_a4_portrait_template_draws_a_narrower_frame_and_title_block`</sub>
- 図面は図枠テンプレートに従う: プロジェクトをA4縦へ切り替えると全シートの図枠が変わり、undoで元へ戻る。 <sub>`switching_the_project_frame_template_changes_the_output`</sub>
- 自分の図枠テンプレートを持つシートはその図枠で書き出され、同じプロジェクトの他のシートはプロジェクトの図枠のまま。 <sub>`a_sheet_frame_template_changes_only_that_sheet`</sub>
- 誰も知らない図枠テンプレートを指しているプロジェクトも、既定のJIS A3図枠で問題なく出力できる。 <sub>`an_unknown_frame_template_still_prints_with_the_default_frame`</sub>
- 表題欄のセルにはバインドの解決結果が出る: 「何枚中の何枚目」・プロジェクト名・最新改訂がそのまま欄に入る。 <sub>`title_block_cells_print_resolved_binds`</sub>
- 画像を読み込めたロゴは、ロゴ枠の中にその画像として描かれ、置き場所を示す矩形は描かれない。 <sub>`a_loaded_logo_is_drawn_as_an_image`</sub>
- ロゴ枠を持つ図枠テンプレートは、ロゴの位置に空の矩形を描く(画像を入れる前でも場所が確保される)。 <sub>`a_logo_frame_is_drawn_as_an_empty_rectangle`</sub>
- 品名などの特殊文字(<, >, &, 引用符)はSVG内でXMLエスケープされる。 <sub>`svg_escapes_xml_special_chars`</sub>
- 改訂が2件あると表題欄の真上に改訂表が描かれ、古い行が下・新しい行が上に積まれ、最下段に列見出し(記号/日付/内容/承認)が出る。 <sub>`svg_draws_revision_table_above_title_block`</sub>
- 改訂が0件のシートには改訂欄をまったく描かない(空の枠だけも描かない)。 <sub>`svg_omits_revision_table_when_no_revisions`</sub>
- 表題欄のRev欄には最新改訂の記号が出る。改訂が無いときは表題欄に保存された値がそのまま出る。 <sub>`svg_title_block_rev_follows_latest_revision`</sub>
- 改訂が7件あると新しい6行だけが描かれ、最も古い行は図面から省かれる(データとしては残る)。 <sub>`svg_revision_table_shows_only_newest_six_rows`</sub>
- 装飾を付けていない注記は、これまでと寸分違わない形で出力される (左揃え・黒・普通の太さ)。 <sub>`an_unstyled_note_is_exported_exactly_as_before`</sub>
- 既定の色トークンを明示的に選んでも、出力される図面は何も変わらない。 <sub>`the_default_colour_token_changes_nothing_in_the_export`</sub>
- 注記の基準位置・色トークン・太字は、そのまま出力図面に反映される。 <sub>`a_styled_note_is_exported_with_its_anchor_colour_and_weight`</sub>
- 引き出し先の無い注記は、図枠・表題欄だけが描く線の本数と変わらない (引き出し線が足されない)。この機能が無かった頃の図面と同じ。 <sub>`a_note_without_a_leader_target_draws_no_leader_line`</sub>
- 対象の真上に置いた注記は、下辺の中点から対象の外接矩形の上辺まで直線を引き、対象側の端には配線の分岐点と同じ丸印を描く。 <sub>`a_note_with_a_leader_target_draws_a_leader_line_to_it`</sub>
- シンボルの機能ラベル (第3のテキスト欄) は、上に並ぶ参照記号・型番とは反対に、シンボル外形の下へ中央揃えで描かれる。 <sub>`the_function_label_is_printed_under_the_symbol`</sub>
- 機能ラベルの無いシンボルは従来どおり、参照記号と型番だけを添えて描かれる。 <sub>`a_symbol_without_a_function_label_is_drawn_as_before`</sub>
- 横向きの配線の線番は、配線の中点の2.5mm上に等幅フォントで描かれる。 <sub>`svg_draws_wire_number_above_a_horizontal_wire`</sub>
- 縦向きの配線の線番は、配線の中点の2.5mm左に描かれる。 <sub>`svg_draws_wire_number_left_of_a_vertical_wire`</sub>
- 1つのネットの線番は、何本のワイヤで描かれていても、最も長い線分の中点に1回だけ描かれる。 <sub>`svg_draws_the_wire_number_once_on_the_longest_segment`</sub>
- 線番の無いネットには線番テキストを一切描かない。 <sub>`svg_omits_wire_number_for_unnumbered_nets`</sub>
- ハーネス境界は、囲んだ配線のまわりに破線の矩形 (IEC 61082-1のグループ囲み) として描かれる。 <sub>`svg_draws_a_harness_as_a_dashed_rectangle`</sub>
- ハーネス名は囲みの左上角のすぐ外側に描かれる。 <sub>`svg_labels_the_harness_at_its_top_left_corner`</sub>
- 同一シート上で50mm以内にある嵌合対は、外形どうしを結ぶ短い破線で結ばれる (G14)。 <sub>`svg_draws_a_dashed_line_between_a_mated_pair_on_one_sheet`</sub>
- 30mm離れた3極コネクタ2つの嵌合線は、双方の外形の向かい合う辺の上、配置基準点の高さを結ぶ (G14)。 <sub>`the_mate_link_runs_between_the_facing_outline_edges`</sub>
- ちょうど50mm離れた嵌合対は描かれる: 距離の上限は50mmちょうどを含む。 <sub>`the_mate_link_distance_limit_includes_exactly_fifty_millimetres`</sub>
- 外形の内側にある点は、その外形のいちばん近い辺の上へ押し出される (嵌合線がシンボルの内側から始まらない)。 <sub>`a_point_inside_the_outline_is_pushed_out_to_the_nearest_edge`</sub>
- 50mmを超えて離れた嵌合対は線を一切描かない (対は帳票が伝える)。 <sub>`svg_draws_no_line_for_a_mated_pair_more_than_50mm_apart`</sub>
- 名前の無いハーネスは破線の囲みだけを描き、ラベルは出さない。 <sub>`svg_omits_the_label_of_an_unnamed_harness`</sub>
- 矩形の図形は、与えた2つの角の位置にそのまま矩形として描かれる。 <sub>`svg_draws_a_rectangle_shape`</sub>
- 線の図形は2点を結ぶ直線として、折れ線の図形は与えた点を順にたどる線として描かれる。 <sub>`svg_draws_line_and_polyline_shapes`</sub>
- 円の図形は中心の位置に、円周上の点までの距離を半径にして描かれる。 <sub>`svg_draws_a_circle_shape`</sub>
- 図形はトークンが表す色・指定した線幅で刷られ、破線に設定すれば破線に、塗りを指定すれば薄く塗られる。 <sub>`svg_honours_the_colour_width_dash_and_fill_of_a_shape`</sub>
- 図形は配線より背面に描かれるので、塗りつぶした強調枠がその上の回路を隠すことはない。 <sub>`svg_draws_shapes_behind_the_wires`</sub>
- 回転したシンボルは形状ごと回転して描かれる(90度で抵抗の本体が縦長になる)。 <sub>`svg_renders_rotated_symbol_primitives`</sub>
- プロジェクトの一部として書き出したシートには、各ネットラベルの脇に他シートの同名ラベルの住所「/シート.ゾーン」が出る。 <sub>`svg_draws_cross_reference_address_next_to_net_label`</sub>
- 相互参照を出さない設定のシートは、他のシートに同名のラベルがあっても「/シート.ゾーン」の住所なしで書き出される。 <sub>`svg_omits_cross_reference_on_a_sheet_that_hides_them`</sub>
- 他のシートに相手がいないネットラベルには、クロスリファレンスの文字が出ない。 <sub>`svg_omits_cross_reference_when_there_is_no_counterpart`</sub>
- プロジェクトの文脈なしにシート単体を書き出したときは、クロスリファレンスを描かない。 <sub>`svg_of_a_lone_sheet_has_no_cross_reference`</sub>
- コイルのあるシートには、コイルの下に接点マップ(端子対と所在の行)が描かれる。 <sub>`svg_draws_the_contact_map_under_the_coil`</sub>
- 接点のあるシートには、そのすぐ上にコイルの住所が丸括弧付きで描かれ、接点の右へ出る配線には重ならない。 <sub>`svg_draws_the_coil_location_beside_the_contact`</sub>
- コイルの機能ラベルは、コイルと接点マップの間に印字され、接点マップと重ならない。 <sub>`svg_prints_the_coil_function_label_above_the_contact_map`</sub>
- シート単体の書き出しでは相手のシートが分からないので、接点マップは描かれない。 <sub>`svg_of_a_lone_sheet_has_no_contact_map`</sub>
- `hide_reference`属性が`"true"`のシンボルは、参照記号をデータには持ったまま印字しないので、嵌合するプラグ/ソケットの片方が同じ記号を二重に描かない。 <sub>`svg_does_not_print_a_hidden_designator`</sub>
- `device_block`属性が`"true"`のコイルは、小さなコイル図形と別表の接点マップの代わりに、参照記号・型番・接点イメージをまとめた1つの外形として描かれる (G7)。 <sub>`svg_draws_a_device_block_for_a_flagged_coil`</sub>
- 実機ブロックのコイルをどの向きに回しても反転しても、引き出し線は必ず実際のA1/A2ピンの点から出るので、そこに繋いだ配線は繋がったまま (G7)。 <sub>`a_turned_device_block_keeps_its_leads_on_the_coil_pins`</sub>
- 実機ブロックのコイルをどの向きに回しても反転しても、表は正立したまま描かれる: どの行の文字も外形の中に収まり、行どうしが重なることはない (G7)。 <sub>`a_turned_device_block_keeps_its_lettering_upright_and_inside_the_outline`</sub>
- 実機ブロックで表示するコイルでも、機能ラベルは従来の分散配置と同じく外形の下に描かれる (G4)。 <sub>`a_device_block_keeps_the_function_label_under_its_outline`</sub>
- `device_block`を付けなければ従来どおりの分散配置のまま: 小さなコイル図形の下に別表の接点マップが付く。 <sub>`svg_keeps_the_distributed_placement_without_the_attribute`</sub>
- リレー以外の参照記号が2枚のシートに描かれていると、両方のシートに「/2.B3」形式のクロスリファレンスが自動で添えられる (G13)。 <sub>`svg_draws_a_device_cross_reference_for_a_designator_on_two_sheets`</sub>
- 盤レイアウトシートは回路図と同じ図枠つきで書き出され、そこに盤外形と取付板が描かれる。 <sub>`svg_of_a_panel_sheet_draws_the_enclosure_and_its_mounting_plate`</sub>
- ダクトは45度のハッチ(斜線)で埋めた矩形として描かれる。 <sub>`svg_of_a_panel_sheet_hatches_the_duct`</sub>
- DINレールは取付線を中心にした横帯として描かれる。 <sub>`svg_of_a_panel_sheet_draws_the_din_rail`</sub>
- フットプリントは外形の矩形として描かれ、その中に参照記号と型番が入る。 <sub>`svg_of_a_panel_sheet_draws_the_footprint_with_its_reference`</sub>
- 部品は後ろのDINレールを隠す。外形を白で塗ってレールの後に描くので、レールの線が参照記号と型番に重ならない。 <sub>`svg_draws_a_device_over_the_rail_behind_it`</sub>
- 90度回したフットプリントは横倒しに描かれる(幅と高さが入れ替わる)。 <sub>`svg_draws_a_rotated_footprint_lying_down`</sub>
- 採番したフットプリントにはバルーンが付く(アイテム番号を入れた白丸と、部品へ伸びる短い引出線)。 <sub>`svg_draws_a_balloon_on_a_numbered_footprint`</sub>
- まだ採番していないフットプリントには図面にバルーンが出ない。 <sub>`svg_draws_no_balloon_before_numbering`</sub>
- 凡例表は置いた場所に描かれ、そのシートの部品のアイテム番号・参照記号・型番が並ぶ。 <sub>`svg_draws_the_legend_table`</sub>
- 電線品番凡例ブロックは置いた場所に描かれ、そのシートの配線の線色・線径・品番・使用長合計が並ぶ。 <sub>`svg_draws_the_wire_legend_block`</sub>
- 配線の無いシートでも、電線品番凡例ブロックの列見出しは描かれる。 <sub>`svg_draws_the_wire_legend_header_even_with_no_wires`</sub>
- 電線品番凡例ブロックは、電線リストと同じ規則でプロジェクトの電線品番表から品番を引く。 <sub>`svg_wire_legend_resolves_part_number_from_the_project_table`</sub>
- シート単体の書き出しでも、呼び出し元が電線品番表を渡せば凡例の品番欄は埋まる。 <sub>`svg_wire_legend_resolves_part_number_on_the_sheet_only_export`</sub>
- 全ての配線は線径・線色・電線長を配線の下に印字する(現場が電線を作るのに必要な情報)。 <sub>`svg_annotates_each_wire_with_gauge_colour_and_length`</sub>
- 配線注記は図面そのものの一部なので、何も設定しなくてもSVG・PDFに出る。 <sub>`wire_notes_are_exported_by_default`</sub>
- 画面で表示クラスを消しても出力ファイルは変わらない(出力は常に図面の全部を描く)。 <sub>`export_ignores_screen_only_view_classes`</sub>
- 線径も色も長さも無い配線には、注記が何も付かない。 <sub>`svg_omits_the_note_of_a_bare_wire`</sub>
- タグ「右」のネットラベルは右を向いた旗の枠として描かれ、ネット名は置いた点の左へ伸びる本体の中に入る。 <sub>`svg_draws_a_directional_flag_around_a_tagged_net_label`</sub>
- 注記文字高を小さくしたシートは、線番・配線注記・ネットタグだけが小さくなって出力される。 <sub>`svg_follows_the_sheet_annotation_text_height`</sub>
- タグの無いネットラベルは従来どおり文字だけで、周りに枠は描かれない。 <sub>`svg_draws_no_outline_for_an_untagged_net_label`</sub>
- 知らないタグの値は無視され、出力が壊れるのではなく文字だけの表示に戻る。 <sub>`svg_ignores_an_unknown_tag_value`</sub>
- ジャンパバーは、ジャンパの掛け方や端子台の向き・反転にかかわらず、どの端子番号にも重ならない場所に描かれるので、番号はいつでも読める。 <sub>`a_jumper_bar_never_covers_a_terminal_number`</sub>
- 隣り合う2端子間のジャンパは、図面上でその2つの印(丸)の隙間を埋める短い太いバー1本として描かれ、ほかの図形は足されない。 <sub>`svg_draws_a_jumper_bar_between_adjacent_terminals`</sub>
- 多段端子台で段記号付きに書かれたジャンパ ("1a-1b") は、その極の行の上、2つの段の列の印の隙間にバーとして描かれる。 <sub>`svg_draws_a_jumper_bar_across_the_levels_of_a_multilevel_block`</sub>
- ジャンパバーは端子台シンボルの一部なので、シンボルと一緒に出たり隠れたりし、単独で消えることはない: 表示クラスの概念を持たない書き出しでは、端子台の向きにかかわらず常に描かれる。 <sub>`svg_export_always_draws_the_jumper_bar_with_its_symbol`</sub>
- ジャンパバーは端子台と一緒に回るので、90度回した端子台では、バーも回転後の端子の間に横向きに描かれる。 <sub>`svg_draws_the_jumper_bar_turned_with_a_rotated_terminal_block`</sub>
- シンボルの中の文字 (モータの「M」など) はシンボル定義が決めた場所に描かれ、シンボルを回しても反転してもその場所から動かない (文字そのものは常に水平に書くため)。 <sub>`the_lettering_inside_a_symbol_stays_put_when_the_symbol_is_turned`</sub>
- 採番後のジャンパバーは、単に幾何的に近いというだけでなく、実際に繋ぐ端子の印刷ラベルのテキストと紐付けて帰属確認する。最寄りマークのテストでは端子番号の入れ替わりを検出できなかったフェーズ6の積み残しを閉じる。 <sub>`a_jumper_bar_is_attributed_to_its_terminals_by_label_text_after_renumbering`</sub>
- 1〜2文字の端子番号は、端子台をどの向きに回しても反転しても、自分の印(丸)の中に丸ごと収まり、その中央に載る。だから回した端子台でも端子ごとに番号が読める。 <sub>`a_turned_terminal_block_keeps_a_short_number_inside_its_own_mark`</sub>
- 出力図面(SVG/PDF)では、回していない端子台のどの端子番号も、自分の印の中心のちょうど文字高の半分(端子番号の文字高2.0mmに対して1.0mm)だけ下にベースラインが来る。単段でも多段でも同じ(画面のキャンバスはこれより小さい独自の下げ幅を使う)。 <sub>`a_terminal_number_sits_half_a_character_below_its_mark_centre`</sub>
- 3文字の端子番号 (多段端子台の`10a`など) は自分の印と同じ幅なので、印の中央に載せたうえで、印から出るのは最大0.3mmまでに収まる。そのうえでジャンパバーにも隣の端子の印にも掛からない。 <sub>`a_three_character_terminal_number_hangs_at_most_a_little_over_its_own_mark`</sub>
- `attrs["terminal_numbers"]`は各印に描かれるラベルを上書きする: シンボル定義の生のピン番号は一切現れず、上書きラベルはそれぞれちょうど1回だけ現れる。 <sub>`svg_draws_the_overridden_terminal_number_instead_of_the_raw_pin_number`</sub>
- 採番などで生じた3文字の上書きラベル (多段の"11a"や接頭辞付き"P12") も、シンボル既定の3文字番号で確かめた可読性の範囲に収まる: 自分の印の中央に載り、はみ出しは同じ許容量まで、ジャンパバーにも隣の印にも掛からない。 <sub>`an_overridden_three_character_label_hangs_at_most_a_little_over_its_own_mark`</sub>
- ジャンパバーはシンボルの普通の線の2倍以上の太さで描かれるので、端子の印どうしの狭い隙間に入る短いバーでも、印刷したときにショートバーだと分かる。 <sub>`the_jumper_bar_is_at_least_twice_as_thick_as_a_symbol_line`</sub>
- 隣り合わない2端子間のジャンパは2つの端子を接続するが、図面にはバーを描かない。 <sub>`svg_draws_no_bar_for_a_jumper_between_non_adjacent_terminals`</sub>
- 複数のジャンパを持つ端子台には、ジャンパの数だけバーが描かれる。 <sub>`svg_draws_one_bar_per_jumper_when_there_are_several`</sub>
- ジャンパの無い端子台にはバーが描かれず、端子台以外のシンボルは"jumpers"属性を持っていてもバーが描かれない。 <sub>`svg_draws_no_bar_without_jumpers_or_on_a_non_terminal_block`</sub>
- pin_groups の範囲は、角括弧のポリライン1本とそのキャプション文字をシートに描く。 <sub>`svg_draws_a_bracket_and_caption_for_a_pin_group`</sub>
- 端子番号を採番したあとでもピングループの括弧は描かれ続ける: 範囲はその端子台の表示番号と突き合わせられ、採番はその表示番号へ範囲を書き換えているため。 <sub>`svg_still_draws_the_bracket_after_the_terminals_are_renumbered`</sub>
- pin_groups属性が無い・空のシンボルには括弧のポリラインが描かれない。 <sub>`svg_draws_no_bracket_without_pin_groups`</sub>
- 重なるpin_groups項目は (verify.rsで検証済みのとおり) 括弧を一切描かず、同じインスタンスの関係ない有効な項目は変わらず描かれる。 <sub>`svg_draws_nothing_for_overlapping_pin_groups_but_keeps_the_rest`</sub>
- ピングループの括弧とキャプションは、ブロック・端子台・コネクタのいずれでも、全ての回転とミラーで、ピン番号・ピン名・参照記号・型番・機能ラベルのどれにも重ならない。 <sub>`svg_pin_group_boxes_never_land_on_any_label_at_any_rotation`</sub>
- ピングループの部品どうし (括弧と、折り返したキャプションの各行) は決して重ならないので、複数行に割れたキャプションは全ての回転・ミラーで読める。 <sub>`svg_pin_group_pieces_never_overlap_each_other_at_any_rotation`</sub>
- 複数行に割れたキャプションは、シンボルをどう回しても文字は横書きのままなので、用紙の上では必ず縦に積まれる (各行は同じ中心線に並び、順に下へ下がる)。 <sub>`svg_pin_group_caption_lines_stack_downwards_on_paper`</sub>
- ピングループのキャプションは塊ごと括弧の外側に出る: どの行も括弧に触れず、シンボルから見て括弧の棒より遠くにある。回転・ミラーでも変わらない。 <sub>`svg_pin_group_caption_block_sits_wholly_beyond_its_bracket`</sub>
- 実機ブロック表示のコイルは、ピングループの属性を持っていても括弧のための余白を取らない (そこには括弧を描かないため)。外形も、それに従う参照記号・接点マップの位置も、属性が無いときと寸分違わない。 <sub>`a_device_block_coil_reserves_no_room_for_brackets_it_never_draws`</sub>
- 注記の引き出し線の対象端に描く丸印は、配線の分岐点の丸印とぴったり同じ大きさで描かれる (図面上で同じ印に見える)。 <sub>`svg_leader_dot_is_the_size_of_a_wire_junction_dot`</sub>
- 上辺にピンのあるブロックは参照記号・型番を外形の左上の角に右揃え (text-anchor end) で描く。上辺にピンの無いブロックは今まで通り中央揃え。 <sub>`svg_puts_top_pin_block_captions_in_the_top_left_corner`</sub>
- 裁断マークは辺ごとに指定した位置に従う。裁断線の四隅それぞれに腕が2本描かれる。 <sub>`trim_marks_follow_insets_per_side`</sub>
- 裁断線まで伸ばす中心マークは、外枠の各辺の中央から裁断線まで指定の太さで引かれ、その端に開いた矢印が付く。 <sub>`centre_marks_reach_the_trim_line_with_an_arrow_head`</sub>
- 余白の無い辺には、中心マークを描かない。 <sub>`a_centre_mark_without_room_is_not_drawn`</sub>
- 改訂欄に指定した文字サイズが改訂行と見出しに使われ、列の境には表の上端から表題欄まで罫線が引かれる。 <sub>`revision_text_sizes_and_column_rules`</sub>
- 形を指定した記号の三角は、行と同じ高さ・指定の縦横比で列の左端から始まり、斜辺の中ほどを空け、改訂の無い行にも描かれる。 <sub>`a_styled_mark_triangle_is_drawn_in_every_row`</sub>
- 列のsuffixの項目は、罫線を挟まず同じセルに印字される。記号の列では三角の横に、その他の列では主の文字のあとに続く。 <sub>`a_suffix_field_shares_the_cell`</sub>
- 三角より長い記号は、三角に収まるまで縮められる。 <sub>`a_long_mark_is_fitted_to_the_triangle`</sub>
- 値が空の枠付きセルは、枠を描かない。 <sub>`a_boxed_cell_without_text_draws_no_box`</sub>
- 見出しの揃えを別に指定した列は、見出しをその揃えで、改訂行を列の揃えで印字する。 <sub>`a_header_can_be_aligned_apart_from_its_rows`</sub>
- ストロークフォントでは、図枠と表題欄を含むシートの全ての文字が線のパスになり、text要素は残らない。 <sub>`a_stroke_font_turns_all_text_into_paths`</sub>
- ストロークフォントを選んでも変わるのは文字だけで、書き出したシートの他の要素は全て同じである。 <sub>`a_stroke_font_moves_no_geometry`</sub>
- 線にした文字はアンカーから始まり、大文字がフォントサイズの0.72倍になる縮尺で、文字の色と、サイズに応じた線幅で描かれる。 <sub>`a_stroked_text_sits_on_its_anchor`</sub>
- 太字は1.5倍の太さの線で描かれる。 <sub>`bold_stroked_text_is_thicker`</sub>
- フォントに無い字を含む文字列はtext要素のまま残り、空の文字列は何も書かず、有効な書体はその範囲の外へ持ち越されない。 <sub>`missing_glyphs_fall_back_and_the_scope_ends`</sub>
- 文字を収めるときの幅は、ストロークフォントが有効ならその線の幅、そうでなければ見積もりの幅になる。 <sub>`text_advance_follows_the_active_font`</sub>
- 英数字を全角にする図枠テンプレートは、セルを全角の字で描き、シートの他の文字はプロジェクトの設定のまま。 <sub>`a_frame_template_can_use_full_width_latin`</sub>
- セルの字間は文字の間を広げ、幅に収める処理はその字間を含めたストロークの幅を使う。 <sub>`cell_spacing_and_fitting_use_the_stroke_width`</sub>
- 配線は、太さを設定していないシートでは0.35mm、設定したシートではその太さで描かれる。 <sub>`wires_are_drawn_at_the_weight_of_the_sheet`</sub>
- 配線注記を描かないシートは、色付きの配線を色のまま描くが色名は書かない。同じシートでこの設定を外すと色名が出る。 <sub>`a_sheet_can_hide_the_wire_notes`</sub>
- 90・180・270度回した注記は、自分の基準点を中心にした回転の中に描かれる。回していない注記は回転を付けず、これまでと同じに書かれる。 <sub>`a_turned_note_is_rotated_about_its_anchor`</sub>
- block_caption が "inside" のブロックは、参照記号と型番を外形の中に中央揃えで書き、2行のまとまりを箱の中央の高さにそろえる。属性が無ければ箱の上のまま。 <sub>`a_block_can_write_its_caption_inside_the_outline`</sub>
- 参照記号だけ、または型番だけのとき、中に書く1行は箱の中央の高さにそろう。 <sub>`a_single_inside_caption_line_is_centred`</sub>
- 分岐点の丸は、既定の配線の太さでは半径0.6mmのまま、太い配線のシートでは太さの0.9倍になり、線に埋もれない。 <sub>`the_junction_dot_grows_with_a_thick_wire`</sub>
- シンボルの外形は、太さを設定していないシートでは0.3mm、設定したシートではその太さで描かれる。 <sub>`symbol_outlines_are_drawn_at_the_weight_of_the_sheet`</sub>
- 鮮やかな配線の色のシートは、黄の配線を純色の黄で描く。設定が無ければ紙で見やすい濃い色で描く。配線の色名は変わらない。 <sub>`a_sheet_can_draw_wires_in_vivid_colours`</sub>
- 配線は破線にでき、その線だけの太さを持てる: その配線は破線・自分の太さで描かれ、同じシートの普通の配線は実線・シートの太さのまま。 <sub>`a_wire_can_be_dashed_with_its_own_weight`</sub>
- 終点に矢印のある線の図形は、線と同じ色で塗った三角と一緒に描かれる。矢印の無い同じ線には三角は無い。 <sub>`a_line_shape_can_end_in_an_arrow`</sub>
- 書体にペンの太さがあると、文字は大きさによらずその太さで描かれ、太字は1.5倍になる。ペンの太さが無ければ、太さは文字の大きさに比例する。 <sub>`a_text_pen_fixes_the_stroke_width`</sub>
- caption_layout を持つシンボルは、参照記号を配置点からの指定のずれ・大きさ・寄せで書く。指定の無い型番の行はこれまでの場所のまま。非表示にした行は書かない。 <sub>`a_caption_layout_places_each_line`</sub>
- 書体の字間は全ての文字を詰め、注記の字間はそれに掛かる: 書体が0.5で注記が2.0なら、字間なしの文字と同じ幅になる。 <sub>`font_and_note_spacing_multiply`</sub>
- 矢印のある線は、三角の先端ではなく付け根で止まる。太い線の角が先端の横からはみ出さない。 <sub>`the_line_of_an_arrow_stops_at_the_base_of_the_head`</sub>
- ネット名を明示した配線は、その名前を線番として表示する。線番を描かないシートは名前を書かず、名前は配線に残る。 <sub>`a_sheet_can_hide_the_wire_numbers`</sub>
- 書体の横の伸縮率は、字形と幅を一緒に縮め、高さは変えない。注記の伸縮率はそれに掛かる。 <sub>`the_text_stretch_scales_glyphs_and_width`</sub>
- 書体の横の伸縮率は図枠には効かない: 図枠の文字の範囲の中では、文字は伸縮率なしと同じ幅になり、範囲を出ると伸縮率が戻る。 <sub>`the_frame_text_ignores_the_font_stretch`</sub>
- シート名の書き方では、タグ付きラベルは太字のネット名と、行き先のシート名 (文字高0.8倍) を旗の中に描き、旗の外には何も描かない。 <sub>`the_sheet_name_style_draws_the_destination_inside_the_flag`</sub>
- ゾーン住所の書き方では、同じタグ付きラベルが今までどおりゾーン住所を旗の外に描く。 <sub>`the_zone_style_keeps_the_address_outside_the_flag`</sub>
- tag_dest は、ゾーン住所の書き方では旗の外の文字を、シート名の書き方では旗の中の文字を置き換える。シート単体の出力でも同じ。 <sub>`tag_dest_replaces_the_text_in_both_styles`</sub>
- 他のシートに同名が無いと、シート名の旗には名前だけが出る。タグの無いラベルは、この書き方でも旗の外でなくラベルの脇にゾーン住所を描く。 <sub>`a_flag_without_a_destination_shows_only_the_name`</sub>
- 既定の書き方のシートは、ゾーン住所の書き方を明示した場合とバイトまで同じSVGになる。tag_flow out は旗の多角形だけを変える。 <sub>`the_default_style_renders_as_before_and_flow_out_only_moves_the_polygon`</sub>
- ブロックの見出しの行は箱の中に太字で描かれる。番号のないピンは名前を1回だけ書いて番号は書かず、すき間の行は何も描かない。 <sub>`svg_draws_block_captions_in_bold_and_unnumbered_pins_by_name`</sub>
- block_pin_text は図面のピン名・見出し・番号の文字の大きさを決める。既定の大きさを明示しても何も変わらない。 <sub>`svg_draws_block_texts_at_the_block_pin_text_size`</sub>
- block_number_align が "edge" なら、外に描く長いピン番号はその辺の外形から0.5mm外で終わり、箱から離れる向きへ伸びる (左右とも)。属性が無ければ今までどおりリードの中央に置く。 <sub>`svg_ends_outside_numbers_at_the_box_edge_with_block_number_align_edge`</sub>
- block_number_align の無いブロック、または "edge" 以外の値のブロックは、今までとバイトまで同じSVGになるので、古いファイルの絵は変わらない。 <sub>`a_block_without_edge_alignment_renders_byte_identical_svg`</sub>
- 形式27のファイル (3枚のシートのタグ付き・タグなしのラベル、古い種類のブロック全部、接地の印) をこのビルドで開くと、どのシートも形式27のビルドが描いたものとバイトまで同じSVGになる。 <sub>`a_format_27_file_renders_byte_identical_svg_after_migration`</sub>
- プロジェクトの一部として書き出したシートには、他のシートに残りの部分表示がある機器の部分表示の脇に「/シート.ゾーン」の場所の文字が出ない。 <sub>`svg_draws_no_location_text_beside_views`</sub>
- 渡りで線番5と6の配線がつながっていても、SVGにはそれぞれの配線に5と6の両方が描かれる。 <sub>`svg_prints_both_wire_numbers_of_a_jumpered_net`</sub>
- つながっていない2本の配線がどちらも線番5のとき、SVGにはそれぞれの配線に5が描かれる。 <sub>`svg_prints_the_same_wire_number_on_each_unconnected_net`</sub>
- 渡りだけでつながる2本の配線がどちらも線番5のとき、SVGには渡りの両側に5が描かれる。 <sub>`svg_prints_the_same_wire_number_on_both_sides_of_a_jumper`</sub>
- 同じ名前のネットラベルでつながる2本の配線は1つのネットなので、線番は1か所だけに描かれる。 <sub>`svg_prints_a_wire_number_once_across_equal_net_labels`</sub>
- 同じ線番が何度も出てくる図面でも、2回書き出した内容は完全に同じになる。 <sub>`svg_with_repeated_wire_numbers_is_the_same_every_time`</sub>
- 尺度1:5では、盤は実寸のまま、5分の1に縮めたグループの中に描く。 <sub>`svg_at_one_to_five_scales_the_panel_content`</sub>
- 図枠と表題欄は尺度の文字を除いてどの尺度でも同じ。 <sub>`the_frame_does_not_change_with_the_scale`</sub>
- 銘板の刻印の文字は実寸で、尺度で拡大しない。 <sub>`nameplate_text_stays_real_size`</sub>

### シンボルライブラリ

- 同梱シンボルはすべて一意のidを持ち、最低1つのピンを持つ。 <sub>`builtin_symbols_have_unique_ids_and_pins`</sub>
- ピン数可変の端子台(例: 8極)は端子ごとに左右1点ずつの接続点を持ち、すべて2.5mmグリッド上・上下中央揃えになる。 <sub>`dynamic_terminal_block_has_through_pins_on_grid`</sub>
- 多段端子台(8極2段)は段記号付きのピン番号(1a,1b,2a,…8b)を持ち、単段と同じく1端子=1ピン番号・左右2接続点になる。 <sub>`dynamic_multilevel_terminal_block_numbers_pins_with_level_letters`</sub>
- 多段端子台は段ごとに1列の端子が横に並ぶ形で描かれ、3段なら3列が左から等間隔に並ぶ。 <sub>`a_multilevel_terminal_block_draws_one_terminal_column_per_level`</sub>
- 同じ極の端子は段が違っても同じ行に並ぶので、1aと1bは同じ高さになり、行のピッチは単段と同じ5mmのままになる。 <sub>`every_level_of_the_same_pole_sits_on_one_row`</sub>
- 多段端子台の接続点はすべて2.5mmグリッド上にあり、別の端子どうしが同じ点を共有することはないので、どの端子にも別々に配線できる。 <sub>`multilevel_terminal_block_pins_are_on_the_grid_and_never_coincide`</sub>
- 段数が0や4(1〜3の範囲外)の端子台は、極数が範囲外のときと同様に未知のシンボルとして拒否される。 <sub>`multilevel_terminal_block_rejects_level_count_outside_one_to_three`</sub>
- `terminal_block_8p_1l`は`terminal_block_8p`の別名として受け付けず、未知のシンボルとして拒否する: 単段端子台のsymbol_idの綴りは1通りだけにする (Task 3 多段端子の生成・解除)。 <sub>`multilevel_terminal_block_rejects_the_one_level_alias_spelling`</sub>
- 単段の端子台id(`terminal_block_{n}p`)は多段対応の追加後もそのままの数字だけのピン番号(1,2,…)を持ち、既存プロジェクトは有効なまま使える。 <sub>`single_level_terminal_block_id_is_unaffected_by_multilevel_support`</sub>
- 動的生成のconnector_2pは旧静的定義と完全に同じピン座標を持ち、既存図面に影響しない。 <sub>`dynamic_connector_2p_matches_legacy_static_def`</sub>
- resolve_symbolは同梱idを見つけ、不正・範囲外の動的ID(0極・51極・数値なし)は拒否する。 <sub>`resolve_symbol_rejects_invalid_ids_and_finds_builtins`</sub>
- sheet_symbol_defsは同梱ライブラリに加え、シートで実際に使われている動的シンボルの定義を返す。 <sub>`sheet_symbol_defs_includes_dynamic_ids_in_use`</sub>
- ユーザーシンボルの置き場に左右されるのは、同梱でも極数可変でもない記号の部品がある図面だけ (置き場にその記号が無い場合も含む)。 <sub>`only_a_drawing_with_user_symbols_reads_the_library`</sub>
- PLC入力モジュールのシンボル (例: 16点) は縦長の箱で、左側に点数ぶんの接続点が2.5mmグリッド上に並ぶ。 <sub>`a_plc_input_module_has_one_connection_point_per_io_point`</sub>
- PLCモジュールの分割片 plc_di_{n}p_s{start} は点番号を開始点から振るので、ピンにはモジュール本来の点番号が付く。 <sub>`a_split_plc_module_piece_numbers_its_points_from_the_start`</sub>
- PLCモジュールには入力用と出力用があり、どちらも参照記号の接頭辞はPLCになる。 <sub>`plc_modules_come_in_input_and_output_flavours`</sub>
- PLCモジュールのシンボルは1〜64点まで作れ、その外の点数はシンボルとして存在しない。 <sub>`plc_module_point_counts_are_limited_to_one_through_sixty_four`</sub>
- リレーコイルのシンボルは、JISのコイル端子記号A1・A2と参照記号の接頭辞Kを持つ。 <sub>`relay_coil_has_a1_a2_terminals`</sub>
- リレー接点はa接点・b接点の2種類があり、コイルと同じ参照記号の接頭辞を持ち、2つの接続点が2.5mmグリッド上にある。 <sub>`relay_contacts_come_in_make_and_break_types`</sub>
- シンボル定義はJSONに往復変換しても失われない。 <sub>`symbol_json_roundtrip`</sub>
- 同梱ライブラリはJIS C 0617の主要記号を50種規模で網羅し、idはすべて一意である。 <sub>`library_covers_the_main_jis_symbols`</sub>
- すべてのピンは2.5mmグリッド上にあり、接続点ごとに番号が決まっていて、シンボル本体の外側を向いている。 <sub>`every_pin_is_on_the_grid_and_points_outwards`</sub>
- すべてのシンボルは4つの属性スロット(参照記号・型番・説明・定格)を持ち、外形に重ならない位置に置かれる。 <sub>`every_symbol_exposes_the_standard_attribute_slots`</sub>
- シンボルは部品挿入ダイアログの表示順にカテゴリごとまとまって並び、英語・日本語のキーワードで検索できる。 <sub>`symbols_are_grouped_by_category_in_display_order`</sub>
- 初版から同梱している記号はid・カテゴリ・参照記号の接頭辞・ピン番号・ピン位置が変わらないため、ライブラリ拡充前に描いた図面もそのまま同じに描画される。 <sub>`legacy_symbols_keep_their_definition`</sub>
- 電磁接触器(3極)は極ごとにコンタクタの半円付きa接点を描き、端子は1/2・3/4・5/6、極をつなぐ連動線は破線で表す。 <sub>`contactor_3p_has_three_ganged_main_contacts`</sub>
- 単極の配線用遮断器(MCB)は固定接点に遮断器の×印を付けたa接点で、端子は1と2である。 <sub>`circuit_breaker_1p_marks_the_fixed_contact_with_a_cross`</sub>
- 2極・3極の配線用遮断器は極を5mmピッチで並べ、端子を1/2・3/4(・5/6)と振る。 <sub>`circuit_breaker_multipole_numbers_terminals_by_pole`</sub>
- 断路器は固定接点を、遮断器の×印ではなく可動接点に直交する短い棒で表す。 <sub>`disconnector_marks_the_fixed_contact_with_a_bar`</sub>
- 3極の断路器は3つの可動接点を連動させ、端子は1/2・3/4・5/6になる。 <sub>`disconnector_3p_gangs_three_blades`</sub>
- b接点の押しボタンは、a接点と同じ2つの接続点を持ち、押しボタンの操作子が付く。 <sub>`pushbutton_nc_is_a_break_contact_with_a_button_actuator`</sub>
- 非常停止は、きのこ形の頭部を持つb接点で、叩くと回路が開く。 <sub>`emergency_stop_is_a_break_contact_with_a_mushroom_head`</sub>
- 切替スイッチは共通端子1つと固定接点2つを持ち、操作していない状態では可動接点がb接点側に載っている。 <sub>`switch_spdt_has_a_common_and_two_fixed_contacts`</sub>
- 3位置切替スイッチは可動接点が中立位置にあり、どちらの固定接点にも接触していない状態で描く。 <sub>`switch_3pos_shows_the_blade_in_neutral`</sub>
- リミットスイッチはa接点・b接点の2種類があり、どちらも位置スイッチの操作子(ロッド先端の塗りつぶし四角)で動く。 <sub>`limit_switch_comes_in_make_and_break_types`</sub>
- リレーの切替接点(c接点)は、IECの端子番号11(共通)・12(b接点)・14(a接点)を使う。 <sub>`relay_contact_co_uses_iec_terminal_numbers`</sub>
- 変圧器(2巻線)は鉄心を挟んで両側に巻線を半円で描き、一次側が端子1/2、二次側が端子3/4になる。 <sub>`transformer_has_two_windings_around_a_core`</sub>
- 交流電源は円の中に正弦波を描いた記号で、接続点は2つである。 <sub>`ac_source_is_a_circle_with_a_sine_wave`</sub>
- 三相交流電源は「3~」と書いた四角の記号で、L1、L2、L3、N、PEの端子が2.5mmグリッドに並び、端子の横に名前を書く。 <sub>`the_three_phase_source_has_five_terminals_on_the_grid`</sub>
- 整流器(ブリッジ)は菱形の中にダイオードを描いた記号で、交流側が左右、直流側が上(+)と下(-)の端子になる。 <sub>`rectifier_bridge_has_ac_and_dc_terminals`</sub>
- 保護接地は接地記号を円で囲み、機能接地(フレーム接地)はシャーシ記号で表す。どちらも接続点は1つ。 <sub>`earth_symbols_distinguish_protective_and_frame_earth`</sub>
- ツェナーダイオードはダイオードの形を保ちつつ、陰極バーの両端を折り曲げた形で描く。 <sub>`zener_diode_bends_the_cathode_bar`</sub>
- 有極性コンデンサは片方の極板を塗りつぶし、プラス側の端子を「+」で示す。 <sub>`capacitor_polarized_marks_the_positive_plate`</sub>
- インダクタ(コイル)は導線の上に並んだ半円で描く。 <sub>`inductor_is_a_row_of_half_circles`</sub>
- 可変抵抗器は抵抗器の外形を斜めに貫く矢印を加えた形で描く。 <sub>`resistor_variable_adds_an_arrow_across_the_body`</sub>
- バリスタは抵抗器を斜線が貫き「U」を添えた形で、電圧に依存する抵抗であることを示す。 <sub>`varistor_is_a_voltage_dependent_resistor`</sub>
- 三相電動機は円の上側にU・V・Wの3つの相端子を持つ。 <sub>`motor_3ph_has_u_v_w_terminals`</sub>
- 単相電動機と直流電動機は電動機の円を共有し、中に書く「1~」と直流記号で区別する。 <sub>`motor_1ph_and_dc_are_told_apart_by_the_mark_inside`</sub>
- ベルは底辺の上に半円を載せたドーム形で、接続点は2つである。 <sub>`bell_is_a_dome_with_two_terminals`</sub>
- 拡声器はコイルの箱と開いたコーンをつないだ形で、接続点は平らな (コイル側の) 辺に2つある。 <sub>`loudspeaker_is_a_coil_box_joined_to_a_cone`</sub>
- ブザーは接続点の側に平らな辺を向けた半円で、ベルのドーム (底辺が平ら) とは向きが違う。 <sub>`buzzer_is_a_half_circle_facing_its_terminals`</sub>
- サイレンは直角三角形で、接続点は三角形の底辺の両角の下にある。 <sub>`siren_is_a_right_triangle`</sub>
- 送風機は3枚羽根の風車を正方形の外囲で囲んだ形で、接続点は左右にある。 <sub>`fan_is_a_pinwheel_in_a_square_housing`</sub>
- 電圧計・電流計は「V」「A」を書いた円で、2端子の計器として回路に入れる。 <sub>`voltmeter_and_ammeter_are_circles_marked_v_and_a`</sub>
- 変流器は一次導体が鉄心を貫き、二次側にS1・S2の2端子を持つ。 <sub>`current_transformer_has_primary_through_and_secondary_terminals`</sub>
- 差込接続器のプラグとソケットは向かい合う形で、プラグはくさび形、ソケットはそれを受ける半円形になる。 <sub>`connector_plug_and_socket_face_each_other`</sub>
- 多極機器は極ごと(端子1-2・3-4・5-6)に導通するため、相どうしがつながっている扱いにはならない。 <sub>`multipole_devices_conduct_pole_by_pole`</sub>
- 操作していないc接点は、共通端子とb接点側だけがつながります。 <sub>`a_changeover_at_rest_conducts_to_the_break_side`</sub>
- 操作したc接点は、共通端子とa接点側だけがつながります。 <sub>`an_operated_changeover_conducts_to_the_make_side`</sub>
- c接点がとり得るつながりは2通りに分かれ、a接点側とb接点側がつながることはありません。 <sub>`a_changeover_never_joins_its_two_fixed_contacts`</sub>
- 11・12・14、21・22・24 の番号を持つc接点は、極ごとに切り替わります。 <sub>`iec_numbered_changeover_contacts_switch_per_pole`</sub>
- R・S・T・U・V・W の端子を持つ機器は、R-U・S-V・T-W がつながり、相どうしはつながりません。 <sub>`rst_uvw_terminals_pair_by_phase`</sub>
- L1〜L3・T1〜T3 の端子を持つ機器は、同じ番号のLとTがつながります。 <sub>`line_and_load_terminals_pair_by_number`</sub>
- 「1/L1」「2/T1」のように書いた端子は、L1-T1 のように組になります。 <sub>`terminals_with_a_number_prefix_pair_by_label`</sub>
- 主回路の1〜6と補助接点の13-14は別々の組になり、コイル端子 A1・A2 はつなぎません。 <sub>`main_poles_and_an_auxiliary_contact_pair_separately`</sub>
- 主回路と補助a接点13-14・補助b接点21-22を持つ電磁接触器は、操作していないときは21-22だけがつながり、操作すると入れ替わります。 <sub>`auxiliary_contact_numbers_decide_make_or_break`</sub>
- 1〜12 の通し番号を持つ機器の端子11-12は6極目として扱い、補助b接点とはみなしません。 <sub>`terminals_numbered_in_sequence_are_main_poles`</sub>
- 端子の組を決められない3端子の機器は、どの端子もつながりません。 <sub>`an_unknown_three_pin_device_has_no_pairs`</sub>
- 同梱のスイッチ・接点・保護機器は、a接点・b接点・c接点・中立オフ・常時閉のいずれかとして扱います。 <sub>`built_in_devices_have_a_contact_kind`</sub>
- 3位置切替スイッチは中立では開き、操作すると共通端子と端子2がつながります。 <sub>`a_three_position_switch_is_open_at_rest`</sub>
- 図面の補助の記号は、期待するピンを持つ: トランジスタは B C E、フォトカプラは A K C E、オペアンプは - + OUT V+ V-、TVS ダイオードは2ピン、電源の印は1ピン、コネクタ接点は同じ番号の左右2ピン。 <sub>`the_drawing_aid_symbols_have_their_pins`</sub>
- 図面の補助の記号のピンは、すべて2.5mmグリッド上にあり、描かれたリード線の端に一致する (ピンが外形から離れて浮かない)。 <sub>`drawing_aid_symbol_pins_are_on_the_grid_and_at_lead_ends`</sub>
- 定義の性質: 電源の印は値からネット名を取り、コネクタ接点は貫通で、それぞれ自然な分類に入る。ほかの同梱シンボルはこの性質を使わない。 <sub>`net_from_value_and_through_belong_only_to_the_new_marks`</sub>
- 置いた電源の印は、自分の値からネット名を取る。2つの印は別々の名前になり、値が空なら名前は無い。 <sub>`a_placed_power_rail_is_named_by_its_value`</sub>

### ユーザーシンボルライブラリ

- シンボルのファイルが1つも無いフォルダではユーザーシンボルは0件になり、「JSONをここへ置く」置き場のパスだけが返る。 <sub>`an_empty_symbols_folder_lists_nothing_but_its_path`</sub>
- 保存したユーザーシンボルはidの名前のJSONファイル1つになり、図形・接続点・属性スロットがそのまま一覧に戻ってくる。 <sub>`a_saved_user_symbol_round_trips_through_the_folder`</sub>
- ファイルにどの分類が書かれていても、ユーザーシンボルの分類は常に「user」になり、部品挿入ダイアログでは独立した「ユーザー」グループに並ぶ。 <sub>`a_user_symbol_is_always_filed_under_the_user_category`</sub>
- 部品挿入の一覧は「同梱が先・ユーザーが後」の並びになり、ユーザーの記号が同梱の分類の並びに割り込まない。 <sub>`the_insert_list_puts_user_symbols_after_the_bundled_ones`</sub>
- JSONとして壊れているファイルがあっても一覧は止まらず、残りのシンボルは読み込まれ、壊れたファイルはパスと理由つきで報告される。 <sub>`a_broken_json_file_is_reported_with_its_path_and_reason`</sub>
- JSONとしては読めても使えないシンボル(ここでは2.5mmグリッドから外れた接続点)は、一覧に載らず理由つきで報告される。 <sub>`a_symbol_file_that_fails_validation_is_reported_instead_of_listed`</sub>
- ユーザーシンボルは同梱シンボルと同じidを名乗れない。許すと、ファイルを置いただけで、そのシンボルを使っている既存図面の見た目が黙って変わってしまうため。 <sub>`a_user_symbol_may_not_take_the_id_of_a_bundled_symbol`</sub>
- ピン数可変シンボル(例 terminal_block_8p)のidも名乗れない。その名前は必要に応じて自動生成されるものだから。 <sub>`a_user_symbol_may_not_take_a_parametric_symbol_id`</sub>
- 同じidのファイルが2つあるときは先のファイル(ファイル名順)を採用し、後のファイルは理由つきで報告する。どちらが勝つかがフォルダの読み順で変わらないようにするため。 <sub>`two_files_with_the_same_id_keep_the_first_and_report_the_second`</sub>
- 保存は問題を一度に全部返し、ファイルは1つも書かない。直しかけの定義がライブラリに残らないようにするため。 <sub>`saving_an_invalid_symbol_reports_every_problem_and_writes_nothing`</sub>
- 接続点は2.5mmグリッドの上に無ければならない。グリッドに沿って引いた配線がぴったり接続するため。 <sub>`pins_must_sit_on_the_grid`</sub>
- 同じ番号の接続点を離れた2点に置くのは正しい。貫通端子(左右が内部で短絡している端子)はこう描くため。 <sub>`the_same_pin_number_at_two_points_is_a_through_terminal`</sub>
- 同じ番号の接続点が同じ位置に2つあるのは拒否する(2つ目には決して接続できないため)。 <sub>`the_same_pin_number_at_the_same_point_is_rejected`</sub>
- 違う番号の接続点が同じ位置に重なっているのは拒否する(そこへ引いた配線がどちらの端子に繋がったのか決まらないため)。 <sub>`two_different_pin_numbers_at_the_same_point_are_rejected`</sub>
- 接続点には番号が必要(ネットリストや端子台チャートに出るのはこの番号)。名前は空でもよい。 <sub>`a_pin_needs_a_number_but_not_a_name`</sub>
- シンボルには参照記号のスロット(TAG)が必須。無いと、配置した部品にK1・PB2といった記号を表示できないため。 <sub>`a_symbol_without_a_tag_slot_is_rejected`</sub>
- 描画側が知らない属性スロットのキー(打ち間違いなど)は、黙って何も描かれるより先に拒否する。 <sub>`an_unknown_attribute_slot_key_is_rejected`</sub>
- シンボルには図形が最低1つ・接続点が最低1つ必要。無ければ何も見えないし、配線もできないため。 <sub>`a_symbol_needs_at_least_one_shape_and_one_pin`</sub>
- idはそのままファイル名になるので、使えるのは英数字・アンダースコア・ハイフンだけ。 <sub>`an_id_with_unusable_characters_is_rejected`</sub>
- 日本語だけで名前を付けたシンボルも保存でき、英語名には日本語名がコピーされる(英語UIでも名前が出るようにするため)。 <sub>`a_japanese_only_name_fills_both_name_fields`</sub>
- 同梱シンボルを複製すると、空いている新しいid・「コピー」の名前・ユーザー分類を持った下書きが返る(この時点ではファイルには書かない)。 <sub>`duplicating_a_bundled_symbol_gives_a_free_id_and_a_copy_name`</sub>
- 同じシンボルを2回複製してもidは重複しない(2つ目には番号が付く)。 <sub>`duplicating_twice_never_reuses_an_id`</sub>
- ユーザーシンボルも複製できる(これで似た記号の一族を作る)。ピン数可変シンボルからも始められる。 <sub>`a_user_symbol_and_a_parametric_symbol_can_both_be_duplicated`</sub>
- 存在しないシンボルの複製は、空のシンボルを作らずにエラーになる。 <sub>`duplicating_an_unknown_symbol_fails`</sub>
- ユーザーシンボルを削除するとフォルダからファイルが消える。知らないidの削除はエラーになり、何も消えない。 <sub>`deleting_a_user_symbol_removes_its_file`</sub>
- 使用数は、そのシンボルがプロジェクト全体(全シート)で何個置かれているかを返す。削除の前に警告を出すために使う。 <sub>`the_usage_count_counts_placements_across_every_sheet`</sub>
- free_pins を付けたユーザーシンボルは、接続点を2.5mmグリッドの外に置け、ほかのシンボルと同じように一覧に出る。指定が無ければ、同じシンボルはグリッド外の接続点を理由に断られる。 <sub>`a_free_pin_symbol_may_leave_the_grid`</sub>
- free_pins のシンボルでも座標は数でなければならない: 有限の数でない接続点は断る。 <sub>`a_free_pin_symbol_still_needs_finite_coordinates`</sub>
- free_pins を使わないシンボルは、その指定を書き出さない。これまでのシンボルファイルは変わらない。 <sub>`free_pins_is_written_only_when_set`</sub>
- シンボルのネット名は保存して読み直しても残る。ネット名の無いシンボルは、その項目を書き出さない。 <sub>`a_net_name_is_kept_and_written_only_when_set`</sub>
- シンボルのシミュレーションの役割 (例: 「ピン1と2の負荷」) は保存して読み直しても残る。役割の無いシンボルは、その項目を書き出さない。 <sub>`a_simulation_role_is_kept_and_written_only_when_set`</sub>
- シミュレーションの役割は、ピンの数が合わない (負荷は2つ、変換器は4つ) か、シンボルに無いピンを指すと断られる。 <sub>`a_simulation_role_with_wrong_pins_is_refused`</sub>
- net_from_value と through は保存して読み直しても残る。使わないシンボルはその項目を書き出さないので、これまでのシンボルファイルは変わらない。 <sub>`net_from_value_and_through_are_written_only_when_set`</sub>
- ユーザーシンボルは、固定のネット名と net_from_value を同時には決められない。どちらか一方だけなら保存できる。 <sub>`a_fixed_net_and_net_from_value_conflict`</sub>
- 貫通のシンボルは同じ番号の接続点が2つ以上要る。組が無ければ断られる。 <sub>`a_through_symbol_needs_a_pair_of_same_numbered_pins`</sub>
- 貫通のユーザーシンボルは、シンボルファイルに保存して読み直しても貫通の印が残る。 <sub>`a_saved_through_symbol_loads_back_with_its_marks`</sub>

### 開始テンプレート

- 同梱テンプレートは「24V制御基本・モータ起動回路・非常停止回路」の3種がこの順で並び、それぞれ英語と日本語の名前・説明を持つ。 <sub>`the_three_bundled_templates_are_listed_in_both_languages`</sub>
- リソースのディレクトリが無い環境でも、ビルドへ埋め込んだ同梱テンプレートが使える。 <sub>`templates_are_available_without_the_resource_directory`</sub>
- 「24V制御基本」を適用すると、直流電源・ヒューズ・4極端子台と24V/0Vのネットラベルが図面に入る。 <sub>`applying_the_24v_template_places_its_parts_on_the_sheet`</sub>
- テンプレートの適用は1回の編集なので、undo一発で図面が空に戻り、redo一発で全部戻ってくる。 <sub>`applying_a_template_is_undone_in_one_step`</sub>
- 同梱テンプレートはどれも検証でエラー0・ERC警告0になる(浮いたピンの無い、そのまま使える出発点)。 <sub>`every_bundled_template_verifies_without_errors_or_erc_warnings`</sub>
- モータ起動回路は、電池からの24Vと0Vの母線とモータの主回路を、どれもモータの電流が流れるので2sqで描き、制御の配線を0.75sqで描く。 <sub>`the_motor_starter_rails_are_two_square_on_both_sides`</sub>
- モータ起動回路の0V側は、電池とモータの間が端から端まで2sqで、コンタクタのコイルは別の0.75sqの接続になる。 <sub>`the_motor_starter_return_has_one_size_per_connection`</sub>
- 非常停止回路は、非常停止を専用のb接点の図記号で描き、24V側とリセットボタンの間につなぐ。操作するとリレーが復帰する。 <sub>`the_emergency_stop_template_uses_the_emergency_stop_symbol`</sub>
- 同じテンプレートは2回適用できる(2回目は新しいidが振られ、1回目と衝突しない)。 <sub>`the_same_template_can_be_applied_twice`</sub>
- テンプレートは複数シートのプロジェクトでも、指定したシートにだけ入る。 <sub>`a_template_lands_on_the_requested_sheet`</sub>
- 知らないテンプレートidはidを添えたエラーで拒否され、図面は変わらない。 <sub>`an_unknown_template_id_is_refused`</sub>
- ユーザーが自分のテンプレートフォルダに置いたテンプレートは同梱テンプレートの後に並び、同じように適用できる。 <sub>`user_templates_are_listed_after_the_bundled_ones`</sub>
- JSONとして壊れている(または知らないコマンドを含む)テンプレートは、パスと理由を添えて報告され、他のテンプレートはそのまま使える。 <sub>`a_broken_template_file_is_reported_with_its_path`</sub>
- ユーザーテンプレートは同梱テンプレートと同じidを使うことで差し替えられる(自社版が優先される)。 <sub>`a_user_template_replaces_the_bundled_one_with_the_same_id`</sub>

### 端子台チャート

- 端子台のチャートは端子1個につき1行で、端子番号の順に並ぶ。 <sub>`the_chart_has_one_row_per_terminal_in_number_order`</sub>
- 端子の左側に繋がっているものが内部側 (盤内)、右側に繋がっているものが外部側 (盤外) になる。 <sub>`the_left_side_is_the_inside_and_the_right_side_is_the_outside`</sub>
- 端子台を180度回転させると内外も入れ替わる。内部側はあくまで用紙上で左に描かれている側である。 <sub>`a_terminal_block_rotated_180_degrees_still_takes_the_paper_left_as_the_inside`</sub>
- 端子台を90度回して横向きに置くと接続点は上下に並び、上側が内部側として扱われる。 <sub>`a_sideways_terminal_block_takes_the_upper_connection_as_the_inside`</sub>
- どちら側にも電線が繋がっていない端子は、内部側・外部側とも空欄の予備端子として行が残る。 <sub>`an_unwired_terminal_stays_as_a_spare_row`</sub>
- 各行にはその電線に振られた線番と、電線の仕様 (線色・線径sq・品番) が載る。 <sub>`a_row_shows_the_wire_number_and_the_wire_specification`</sub>
- 区間ケーブルの分岐の配線は線色も線径も持たないので、行には芯の線色とケーブルの線径・型番が載る。 <sub>`a_breakout_wire_row_shows_the_core_and_cable_specification`</sub>
- 内部側と外部側で電線が違うときは、行に両方の電線が並ぶ。 <sub>`both_wires_are_listed_when_the_inside_and_outside_differ`</sub>
- 行はまとめた電線欄とは別に、内部側の電線と外部側の電線を分けて持つ。 <sub>`a_row_keeps_the_wire_of_each_side_separately`</sub>
- 行は保存した線色のキーのまま持ち、端子台チャートのCSVには日本語の色名を印字する。 <sub>`rows_keep_the_stored_colour_and_the_csv_prints_the_japanese_name`</sub>
- 保存した色の書き方が違っても、印字する色名が同じ電線は1回だけ印字する。 <sub>`wires_that_print_alike_are_printed_once`</sub>
- 行は各側の電線が属するハーネス名を持ち、どのハーネスにも属さない電線では空欄になる。 <sub>`a_row_records_the_harness_of_each_side`</sub>
- ジャンパの記述は正規化される。各組は小さい番号が先になり、重複は除かれ、昇順に並ぶ。 <sub>`jumpers_are_normalized`</sub>
- 隣り合っていない端子どうしもジャンパで接続でき、同じ端子どうしの指定は受け付けない。 <sub>`a_jumper_joins_non_adjacent_terminals_but_not_one_terminal`</sub>
- 端子番号2つの組になっていないジャンパの記述は、異常終了せずエラーとして報告される。 <sub>`unreadable_jumper_text_is_reported`</sub>
- 端子台に無い端子番号を指すジャンパは、存在しない端子として報告される。 <sub>`a_jumper_to_a_terminal_that_does_not_exist_is_reported`</sub>
- ジャンパの記述が空なら、ジャンパは無いという意味になる。 <sub>`no_jumper_text_means_no_jumpers`</sub>
- ジャンパは、それが繋ぐ両方の端子のジャンパ欄に表示される。 <sub>`a_jumper_is_shown_on_both_of_its_terminals`</sub>
- 端子台チャートのCSVは 端子・Lv・内部側・線番・電線・外部側・ジャンパ の列を持ち、端子1個につき1行になる。 <sub>`the_terminal_chart_csv_has_the_designed_columns`</sub>
- 多段端子台はチャートのLv列に段記号が入り、端子列は完全なピン番号 ("1a") になるので、2つの段が同じ端子に見えることはない。 <sub>`a_multilevel_terminal_block_shows_its_level_letter_in_the_lv_column`</sub>
- `attrs["terminal_numbers"]`が既定の番号を上書きしていると、チャートの行・ジャンパ欄・CSVはどれもシンボル既定のピン番号ではなく上書きラベルを表示する。 <sub>`an_overridden_terminal_number_shows_up_in_the_chart_and_csv`</sub>
- 端子番号の指定は前後の空白を落とした値で判定される: ラベル前後の空白は無視され、空白しか違わない2つのラベルは重複と数え、保存形の区切り記号 (カンマ) を含むラベルは拒否される。 <sub>`a_number_list_is_validated_on_its_trimmed_values`</sub>
- ラベル対応表は生のピン番号を表示ラベルへ、表示ラベルを生のピン番号へ相互変換する。上書きの無い端子台では恒等変換になるので、呼び出し側は分岐なしで素通しできる。 <sub>`the_label_map_converts_a_raw_pin_number_both_ways`</sub>
- 端子台ではないシンボルには、手編集のファイルに`terminal_numbers`が残っていてもラベル対応表は作られない。上書きは端子台だけの仕組みであるため。 <sub>`a_symbol_that_is_not_a_terminal_block_has_no_label_map`</sub>
- ジャンパ指定の書き換えは認識できた端子番号だけを置き換え、それ以外 (空白・区切り記号・読めない項目) は元のまま残すので、同じ書き換えを逆向きに走らせれば元の文字列へ戻る。 <sub>`rewriting_a_jumper_spec_only_touches_the_numbers_it_recognises`</sub>
- 端子数と合わない上書き (ラベルが多い・少ない) は無効なので、チャートは行を失ったり異常終了したりせず、シンボル既定の番号へフォールバックする。 <sub>`an_invalid_override_falls_back_to_the_default_numbers`</sub>
- 多段端子台で極だけを増分2以上で変える上書き (例 "11a"と"13a") でも、ジャンパの隣接判定はシンボルの生のピン配置から決めるので、表示ラベルの数値差では判定しない。だから増分2の採番後もジャンパは有効なまま。 <sub>`adjacency_after_an_override_is_based_on_the_raw_pin_layout_not_the_label_arithmetic`</sub>
- 多段端子台のジャンパは段記号まで書く。"1a-1b" は同じ極の2つの段を繋ぐ指定として受け付けられる。 <sub>`a_jumper_can_link_the_two_levels_of_one_pole`</sub>
- 多段端子台でも、同じ段の隣り合う極どうしのジャンパ ("1a-2a") は単段の端子台と同じように受け付けられる。 <sub>`a_jumper_can_link_neighbouring_poles_of_one_level`</sub>
- 多段端子台に段記号なしのジャンパ ("1-2") を書くと、どの段に掛けるのか分からないので受け付けられない。 <sub>`a_jumper_without_a_level_letter_is_refused_on_a_multilevel_block`</sub>
- 多段端子台に無い段を指すジャンパ (2段の端子台への "1a-1c") は、存在しない端子として受け付けられない。 <sub>`a_jumper_to_a_level_the_block_does_not_have_is_refused`</sub>
- 極も段も違う端子どうし ("1a-2b") もジャンパで接続できる。 <sub>`a_jumper_across_a_pole_and_a_level_is_accepted`</sub>
- 多段端子台のチャートのジャンパ欄には、そのジャンパが実際に繋ぐ2行にだけ表示され、同じ極の別の段には出ない。 <sub>`a_multilevel_jumper_is_shown_only_on_the_rows_it_links`</sub>
- 端子台チェックは、多段端子台に段記号なしで書かれたジャンパをエラーとして報告するので、図面と帳票が食い違うことはない。 <sub>`the_check_reports_a_jumper_without_a_level_letter_as_an_error`</sub>
- 端子台ではないものにチャートを求めても何も返らない。 <sub>`only_terminal_blocks_have_a_chart`</sub>
- 端子台チェックは未結線の端子をすべて情報として報告するので、予備端子は間違い扱いされずに見える。 <sub>`the_check_reports_unwired_terminals_as_information`</sub>
- 端子台チェックは、同じ端子どうしのジャンパをエラーとして報告する。 <sub>`the_check_reports_an_invalid_jumper_as_an_error`</sub>
- 端子台チェックは、存在しない端子へのジャンパをエラーとして報告する。 <sub>`the_check_reports_a_jumper_to_a_missing_terminal_as_an_error`</sub>
- 全端子が結線されジャンパも正しい端子台は、チェックで何も指摘されない。 <sub>`a_fully_wired_terminal_block_passes_the_check`</sub>
- 端子台エディタの一覧には、プロジェクトの全端子台がシート順・参照記号順に、所在シート・極数・ジャンパ付きで並ぶ。 <sub>`the_editor_lists_every_terminal_block_with_its_sheet_poles_and_jumpers`</sub>
- 多段端子台の概要は極数・段数を端子数と区別して持つ: 4極2段の端子台は極数4・段数2・端子数8になる。 <sub>`a_multilevel_terminal_block_summary_separates_poles_levels_and_terminals`</sub>
- 単段の端子台は段数1として報告されるので、極数と端子数は同じ数になる。 <sub>`a_single_level_terminal_block_summary_has_one_level`</sub>
- 8極の単段端子台を2段化すると、symbol_idが多段の動的idに変わる。 <sub>`multilevel_id_turns_a_single_level_block_into_two_levels`</sub>
- 多段を解除して1段に戻すと、`_1l`という別名ではなく元の単段idそのものに戻る。 <sub>`multilevel_id_normalises_one_level_to_the_plain_single_level_id`</sub>
- 0段や上限を超える段数は、勝手に丸められず拒否される。 <sub>`multilevel_id_rejects_zero_and_too_many_levels`</sub>
- 端子台以外のsymbol_idはそもそも拒否する (段数は端子台にしか意味が無い)。 <sub>`multilevel_id_rejects_a_symbol_that_is_not_a_terminal_block`</sub>
- 2段から3段へ増やすときも、極数は現在のsymbol_idから読み取ったものを使う。 <sub>`multilevel_id_keeps_the_pole_count_when_changing_between_multilevel_counts`</sub>
- 段を増やすと、極ごとのプレーンなラベルが段数ぶんに展開される。極→段の順で段記号を付け足す ("11,12" → "11a,11b,12a,12b")。 <sub>`relabel_for_levels_expands_plain_labels_into_lettered_levels_pole_major`</sub>
- 段を減らして単段へ戻すと、消える段のラベルは落ち、残る段記号は取り除かれる。 <sub>`relabel_for_levels_drops_vanishing_levels_and_strips_the_letter_at_one_level`</sub>
- 2段から3段に増やすと、既存の段a・段bのラベルはそのまま残り、極ごとに新しい段cのラベルが増える。 <sub>`relabel_for_levels_adds_a_new_level_on_top_of_existing_ones`</sub>
- 段aのラベルの末尾が段aの記号と一致するときだけ土台から取り除く。段aのラベルがたまたま別の文字で終わる上書き(この仕組みが付け足した段記号ではなく、ユーザーが書いた表記の一部)ではその文字を残すので、別の文字で終わる上書きをした2つの極の土台が同じになって潰れることがない(Task 3再レビューの持ち越し: 以前は末尾がアルファベットなら何でも取り除いており、手で書いたラベルの一部を壊したり土台が重複したりし得た)。 <sub>`relabel_for_levels_only_strips_a_trailing_letter_that_matches_level_as_own_letter`</sub>
- 指定した端子の後ろに予備を1個挿入すると、シンボルの極は末尾に足される (既存ピンは動かない) が、返る番号列はそれより後ろの極の番号がすべて1つ繰り下がり、空いた番号が新しい予備に渡る。 <sub>`inserting_a_spare_pushes_the_numbers_after_the_chosen_terminal`</sub>
- 挿入位置を指定しない (末尾挿入) と、番号もそのまま続く: 新しい極は物理的にも番号的にも最後になるので、既存のどの端子の番号も変わらない。 <sub>`inserting_a_spare_at_the_end_does_not_renumber_anything`</sub>
- 純関数の番号列で新しい予備の位置に来る行は、チャートではふつうの予備行として出る: 両側未結線で`spare`が立ち、シンボル既定の端子と見分けが付く特別扱いは何も無い。 <sub>`the_inserted_spares_row_is_unconnected_in_the_chart`</sub>
- 0個の指定は、何もしない変更として素通しせず拒否される。 <sub>`inserting_zero_spares_is_refused`</sub>
- 端子台に無い端子番号を挿入位置に指定すると、「末尾扱い」に読み替えず拒否される。 <sub>`inserting_after_an_unknown_terminal_is_refused`</sub>
- 動的シンボルの極数上限を超える挿入は拒否される。 <sub>`inserting_past_the_pole_cap_is_refused`</sub>
- 多段端子台では、挿入した1つの予備極が段の数だけの端子になる (2段なら新しいラベルは"3a"/"3b"の2つ)。各段の記号はそのまま保たれる。 <sub>`inserting_a_spare_on_a_multilevel_block_adds_one_terminal_per_level`</sub>
- 同じ端子台への2回目・3回目の予備挿入もそのまま通る。挿入位置をチャートに出る順 (番号順) で数えるので、1回目の挿入がわざと食い違わせた物理的なピン順には引きずられない。 <sub>`inserting_a_second_spare_counts_the_position_in_the_charts_order`</sub>
- 1回目の途中挿入のあとに選べる挿入位置はどれも通る (ポップオーバー既定の末尾も含む)。指定した位置は表示番号の中から探すので、1回目の予備が取った番号とぶつからない。 <sub>`every_insertion_point_still_works_after_a_mid_block_insertion`</sub>
- 多段端子台への2回目の挿入も通り、やはり1極につき段数ぶんの端子が増える。番号はチャートの順で最後の極の次になる。 <sub>`inserting_a_second_spare_on_a_multilevel_block_adds_one_terminal_per_level`</sub>
- 予備のラベルは隣の端子の表記の数値部だけを増やして作るので、接頭辞を付けて採番した端子台は接頭辞を保つ (「読めない番号」の番兵で桁溢れすることもない)。 <sub>`inserting_a_spare_keeps_a_prefixed_labels_prefix`</sub>
- 数字を1つも含まないラベルからは番号を決められないので、パニックしたりラベルを黙って壊したりせず、理由を添えて拒否する。 <sub>`inserting_a_spare_next_to_a_label_without_digits_is_refused`</sub>
- 後ろの番号を動かさない扱い (「予備を空き番号のまま残す」) では既存のラベルが1つも変わらず、選んだ端子の次の空き番号が予備に渡る。 <sub>`leaving_the_following_numbers_alone_gives_the_spare_the_vacant_number`</sub>
- 「空き番号のまま残す」扱いで、予備の番号が既にある端子とぶつかる挿入は、重複したラベルを書かずに理由を添えて拒否する。 <sub>`leaving_the_following_numbers_alone_is_refused_when_the_number_is_taken`</sub>
- チャートは物理的な極の位置ではなく、番号が示す位置に予備を表示する: 既定 (数値順) は解析した極番号で並べ直すので、ブロックの途中への挿入もチャートの途中への挿入として読める。 <sub>`the_chart_shows_the_spare_after_its_chosen_terminal_not_at_the_physical_end`</sub>
- 付属品指定の書き換えは各項の先頭の端子番号トークンだけに効き、種別・型番・末尾指定の`end`・知らない端子を指す項は1バイトも変わらない。 <sub>`rewrite_accessory_labels_only_replaces_the_terminal_number_token`</sub>
- 既定値と同じラベルを明示的に書いたterminal_numbersも、キーがあり値が妥当なので上書きとして扱われる (展開結果が既定と同じかどうかだけでは判定しない)。 <sub>`terminal_numbers_override_reports_a_key_that_matches_the_default_value`</sub>
- 個数が合わない無効なterminal_numbersは上書きとして扱わない (表示は既定へフォールバック済みで、復元できる妥当な値が無い)。 <sub>`terminal_numbers_override_is_none_for_an_invalid_value`</sub>
- terminal_numbersキー自体が無ければ上書きは無い。 <sub>`terminal_numbers_override_is_none_when_the_key_is_absent`</sub>
- シートを指定すると、そのシートに描かれている端子台だけの一覧になる。 <sub>`naming_a_sheet_narrows_the_terminal_block_list_to_that_sheet`</sub>
- 端子台ではないシンボルは一覧に出ない。 <sub>`other_symbols_never_show_up_in_the_terminal_block_list`</sub>
- 端子台のチャートとチェックは、どのシートにあるかを知らなくてもentity idだけで引ける。 <sub>`a_terminal_block_can_be_looked_up_by_id_across_sheets`</sub>
- 同じ極の2つの段を繋ぐジャンパバーは、その極の行の上、2つの段の列の印の隙間に引かれる。 <sub>`a_cross_level_jumper_bar_lies_on_the_row_between_the_two_marks`</sub>
- ジャンパバーの両端はちょうど自分の端子の印の縁の上にあり、ほかのどの端子よりも自分の端子に近いので、どの2端子を繋いでいるか読み違えようがない。 <sub>`each_jumper_bar_end_sits_on_the_edge_of_its_own_terminal_mark`</sub>
- ジャンパバーの長さは、繋ぐ2つの端子の印の隙間ちょうど、つまりその端子台の端子の間隔から両端の印の半径を引いた長さになる。 <sub>`a_jumper_bar_is_exactly_as_long_as_the_gap_between_the_two_marks`</sub>
- 同じ列の2端子を繋ぐジャンパは、2つの印の間の隙間だけに描かれるので、端子台の配線接続点の上を通ることはない。 <sub>`a_column_jumper_stays_in_the_gap_between_the_two_marks`</sub>
- 1つの端子台に複数のジャンパがあれば、それぞれ独立したバーの線分になる。 <sub>`multiple_jumpers_each_produce_their_own_bar_segment`</sub>
- 端子台に無い端子番号を指すジャンパは、パニックせず線分を作らない。 <sub>`a_jumper_to_a_missing_terminal_produces_no_bar_segment`</sub>
- ジャンパは通常のupdate_entityコマンドで設定するので、チャートに反映され、undoで元に戻る。 <sub>`setting_jumpers_through_update_entity_is_undoable`</sub>
- `attrs["row_order"]`が未設定・空・未知語なら数値順 (既定) に落ちる。 <sub>`an_unset_or_unknown_row_order_falls_back_to_number_order`</sub>
- 数値順 (既定) は極番号を数として昇順に並べる。10極以上でも桁の大小どおりになる。 <sub>`number_order_sorts_poles_as_integers`</sub>
- 数値順は表示ラベルを解析した極番号で並べる。行が最初に持っていた物理的な(生ピンの)並びでは決まらないので、予備端子挿入 (Task 4) が作るような物理順と食い違う上書きでも数値の昇順で出る。 <sub>`number_order_sorts_by_the_parsed_label_even_when_the_physical_order_disagrees`</sub>
- 英数順は端子番号を文字列として辞書順に並べるので、10極以上では数値順と違う結果になる ("10"が"2"より前に来る)。 <sub>`alnum_order_compares_terminal_numbers_as_text`</sub>
- ページ順は、その極の配線が図面上で読み順(上→下、左→右)に最初に現れる位置で並べる。番号は逆でも、読み順で先に来る方が先になる。配線の無い極(予備)は最後に極番号順で並ぶ。 <sub>`page_order_follows_where_the_wiring_first_appears_on_the_sheet`</sub>
- 外部ケーブル順は、外部ハーネス名が最初に現れた極の順にその名前の極をまとめる (名前の辞書順ではなく初出順)。ハーネス名の無い極は最後に極番号順で並ぶ。 <sub>`cable_order_groups_poles_by_their_external_harness_in_first_seen_order`</sub>
- ジャンパ順は、ジャンパが1本でも掛かっている極を極番号順でまとめて先頭に出し、ジャンパの無い極をその後ろに極番号順で並べる。 <sub>`jumper_order_brings_every_jumpered_pole_to_the_front`</sub>
- 3段の端子台では、どの並べ替え順を選んでも同じ極の3段 (a/b/c) が並びの中で必ず隣り合う (段がバラバラの位置に散らばらない)。 <sub>`every_row_order_keeps_the_three_levels_of_one_pole_adjacent`</sub>
- チャートCSVの行順は、常にチャート(エディタ)の行順と一致する (row_orderで並べ替えても、CSVは`chart.rows`をそのまま使うので食い違わない)。 <sub>`the_csv_row_order_always_matches_the_chart_row_order`</sub>
- 付属品の指定は「端子番号:種別:型番」を並べたもので、`end`は最後の端子の後ろを指し、型番は省略できる。 <sub>`accessories_are_read_in_order_with_end_and_optional_part_number`</sub>
- 種別が3種以外・端子台に無い端子番号・書式が壊れた付属品の項は、その項だけが飛ばされて報告され、ほかの項は生きる。 <sub>`a_bad_accessory_item_is_skipped_alone_and_reported`</sub>
- 端子台チャートでは、付属品は指定した端子の直前に自分の行を持ち、`end`の付属品は最後の端子の後ろに来る。 <sub>`accessory_rows_sit_before_their_terminal_and_end_rows_come_last`</sub>
- 端子台チェックは、読めない付属品の項をWarningとして報告し、どの項かを名指しする。 <sub>`the_terminal_check_warns_about_a_broken_accessory_item`</sub>
- 端子の内外をスワップすると、チャートではその端子の内部側と外部側だけが入れ替わり、ほかの端子はそのまま。 <sub>`swapping_a_terminal_exchanges_only_its_inside_and_outside`</sub>
- 内外スワップの指定が空なら、どの端子も入れ替わらない。 <sub>`an_empty_swap_setting_swaps_nothing`</sub>
- 内外スワップの指定に端子台に無い端子番号があると、その項目だけを無視し、端子台チェックがWarningで知らせる。 <sub>`an_unknown_swapped_terminal_is_ignored_and_warned_about`</sub>
- 3段端子台で内外スワップと並べ替えを同時に指定しても、行は並べ替えどおりに並び、入れ替わるのは指定した端子だけ。 <sub>`swapping_and_sorting_a_three_level_block_work_together`</sub>
- ケーブルの芯だけがつながる端子は予備端子ではなく、芯の行き先・線色・線径・ケーブルがチャートに載る。 <sub>`a_cable_fed_terminal_shows_the_core_destination_and_specification`</sub>
- ケーブルの芯が着いている端子は、端子台チェックで未結線 (予備端子) と報告されない。 <sub>`the_check_does_not_report_a_cable_fed_terminal_as_unconnected`</sub>
- 端子の2つ目の接続点に着くケーブルの芯は、その側 (外部側) に載る。 <sub>`a_core_on_the_second_connection_point_is_on_the_outside`</sub>
- 端子の接続点を折れ点も端も作らずに通り抜ける配線は、その端子につながっていると扱う。 <sub>`a_wire_passing_through_a_connection_point_is_connected`</sub>
- 端子の2つの接続点をまっすぐ通る1本の配線は、左の端が内部側、右の端が外部側に載る。 <sub>`a_wire_across_both_connection_points_splits_into_inside_and_outside`</sub>
- 配置比較用の複製シートにある端子台は、端子台の一覧に重ねて載らない。 <sub>`a_layout_copy_does_not_list_its_terminal_blocks_again`</sub>
- 端子の内部側の接続点を通って外部側の接続点で終わる配線は、内部側にだけ載る。 <sub>`a_wire_ending_on_the_far_side_of_a_terminal_is_listed_on_the_side_it_comes_from`</sub>
- 端子の外部側から出て左へ折り返す配線でも、その先の接続先は外部側に載る。 <sub>`a_wire_that_doubles_back_keeps_its_far_end_on_the_side_it_leaves`</sub>
- 端子の片側からもう片側へ戻るだけの配線では、端子は予備にならず、接続先は空欄になる。 <sub>`a_wire_looping_back_to_the_same_terminal_has_no_destination`</sub>
- ケーブルの芯から分かれた配線が着く端子には、ケーブルの反対側の機器とケーブル名が載る。 <sub>`a_terminal_on_a_breakout_wire_shows_the_other_end_of_the_cable`</sub>
- すべての端子に配線があり指定にも誤りが無い端子台には、チェックの指摘が出ない。 <sub>`a_clean_terminal_strip_has_no_check_messages`</sub>
- 端子の左右を入れ替えても、2色の配線が混じる接続の線色と線径は、片側ずつのまとまりのまま出力される。 <sub>`swapping_a_terminal_keeps_a_mixed_colour_cell_whole`</sub>
- 読み取れないジャンパは、端子台と入力した内容を示すエラーとして一覧に出る。 <sub>`an_unreadable_jumper_is_listed_with_its_message`</sub>
- 端子台に無い端子を指すジャンパは、エラーとして一覧に出る。 <sub>`a_jumper_to_a_missing_terminal_is_listed`</sub>
- 読み取れない付属品の指定は、警告として一覧に出る。 <sub>`a_broken_accessory_is_listed_as_a_warning`</sub>
- 端子台に無い端子の内外スワップ指定は、その端子番号つきの警告として一覧に出る。 <sub>`an_unknown_swapped_terminal_is_listed_with_its_number`</sub>
- 配線の無い端子は1個ずつ、端子番号つきの情報として一覧に出る。 <sub>`each_spare_terminal_is_listed`</sub>
- 指摘は端子台の名前順、次に端子番号順に並び、数字は大きさで比べるのでTB2はTB10より前になる。 <sub>`check_messages_are_ordered_by_strip_then_terminal`</sub>
- 配置比較用の複製シートの端子台は、二重にチェックしない。 <sub>`copy_sheets_are_not_checked_twice`</sub>
- プロジェクトの検証は、端子台の誤ったジャンパ指定を報告する。 <sub>`project_verification_reports_terminal_strip_problems`</sub>
- 配線の無い端子は未接続ピンの指摘に出るので、プロジェクトの検証で重ねて報告しない。 <sub>`project_verification_does_not_repeat_spare_terminals`</sub>
- 他の部品の端子に直接重ねた端子は予備端子ではなく、重なった側にその端子が接続先として載る。電線の欄は空のまま。 <sub>`a_terminal_stacked_on_another_pin_shows_that_pin`</sub>
- 他の部品の端子が重なっている端子は、端子台チェックで未結線 (予備端子) と報告されない。 <sub>`the_check_does_not_report_a_stacked_terminal_as_unconnected`</sub>

### text_style

- 注記の色はどれも印刷色を持つ名前付きトークンで、既定のトークンは黒で刷られる。 <sub>`every_colour_token_has_a_print_colour`</sub>
- 生の色コードは色トークンではないので、図面に紛れ込むことはない。 <sub>`a_raw_colour_code_is_not_a_colour_token`</sub>
- 色を指定していない注記は既定色で描かれ、トークンを指定した注記はそのトークンの印刷色で描かれる。 <sub>`a_note_without_a_colour_uses_the_default_colour`</sub>
- 3つの基準位置はSVGの text-anchor の3つの値に対応し、既定は従来の図面が使ってきた左揃えである。 <sub>`anchors_map_to_svg_text_anchor`</sub>
- 機能ラベルの属性が無いシンボルには、余分に描くものが無い。 <sub>`a_symbol_without_a_function_label_draws_nothing_extra`</sub>
- 空白だけの機能ラベルは「無し」と同じ扱いになるので、うっかりの空白で空行が刷られることはない。 <sub>`a_blank_function_label_counts_as_no_label`</sub>
- 同梱シンボル (機能スロットを持たない) では、機能ラベルはシンボル外形のすぐ下に、配置基準点を中心にして置かれる。 <sub>`the_function_label_sits_below_a_symbol_that_defines_no_slot`</sub>
- シンボル定義がFUNCTIONスロットを持つ場合、機能ラベルは自動位置ではなくそのスロット (回転も込み) に従う。 <sub>`the_function_label_follows_a_slot_defined_by_the_symbol`</sub>

### 整えメトリクス (交差・重なり・グリッド)

- 2本の配線がX字に横切っていると、配線交差数は1になる。 <sub>`two_wires_laid_across_each_other_count_as_one_crossing`</sub>
- 触れ合わない配線どうしには交差が無い。 <sub>`wires_that_never_meet_have_no_crossings`</sub>
- 端点を共有してつながっている2本の配線は接続であって交差ではない。 <sub>`wires_joined_at_a_shared_endpoint_are_not_a_crossing`</sub>
- 片方の端点が相手の途中に乗るT分岐は接続点であり、交差には数えない。 <sub>`a_t_branch_landing_on_another_wire_is_not_a_crossing`</sub>
- 1本の折れ線配線の曲がり角は交差ではない: 同じ配線の連続する線分どうしは数えない。 <sub>`the_corner_of_a_polyline_wire_is_not_a_crossing`</sub>
- 自分自身の上を横切るように引き回した配線は、離れた線分どうしが交差するので交差に数える。 <sub>`a_wire_crossing_its_own_route_counts_as_a_crossing`</sub>
- 一部が重なって二重に引かれた配線は交差1件として数える (直すべき箇所が1つだから)。 <sub>`wires_drawn_on_top_of_each_other_count_as_one_crossing`</sub>
- 同一直線上で端どうしが突き合わさっているだけの配線は接続であり、重なりではない。 <sub>`wires_meeting_end_to_end_on_one_line_are_not_a_crossing`</sub>
- 重なって印字される2つの注記は、重なり1件として数える。 <sub>`two_notes_printed_over_each_other_overlap`</sub>
- 外枠が辺で接しているだけの2つの注記は、重なりに数えない。 <sub>`notes_that_only_touch_along_an_edge_do_not_overlap`</sub>
- 十分に離して置かれた注記は重ならない。 <sub>`notes_placed_well_apart_do_not_overlap`</sub>
- シンボルの外形の上に印字された注記は、重なりとして数える。 <sub>`a_note_printed_over_a_symbol_outline_overlaps`</sub>
- シンボルの外形の上端でぴたりと止まる注記は、接しているだけで重なっていない。 <sub>`a_note_stopping_at_the_symbol_edge_does_not_overlap`</sub>
- 重ねて置かれたシンボルどうしの重なりは、ラベルの重なりとは別に数える。 <sub>`symbols_placed_on_top_of_each_other_are_counted_separately`</sub>
- シンボル自身の参照記号は、その持ち主のシンボルとの重なりには数えない。 <sub>`a_reference_designator_never_overlaps_its_own_symbol`</sub>
- ピングループのキャプション(G8)もシートの文字として測られるので、他の文字と重なっていれば重なりの指標が拾う。 <sub>`a_pin_group_caption_is_measured_as_a_text_box`</sub>
- タグ付きネットラベルの文字は旗の中として測られるので、重なりの数は実際に印字される見た目と一致する。 <sub>`a_tagged_net_label_is_measured_inside_its_flag`</sub>
- 注記文字高を小さくすると、測られるネットラベル・線番の大きさも一緒に小さくなる。 <sub>`measured_annotation_text_follows_the_sheet_setting`</sub>
- シンボル原点も配線頂点も2.5mmグリッドに乗っていれば、グリッド外は0件になる。 <sub>`entities_on_the_grid_report_no_off_grid_points`</sub>
- グリッドから0.1mmずれた点は数えられ、ずれた頂点1つにつき1件になる。 <sub>`a_point_shifted_a_tenth_of_a_millimetre_is_off_grid`</sub>
- 印字しない参照記号は、整えメトリクスの文字の当たり判定に入らない。 <sub>`a_hidden_designator_has_no_text_box`</sub>
- 何も置かれていないシートは完全に整っており、全てのメトリクスが0になる。 <sub>`an_empty_sheet_scores_zero_on_every_metric`</sub>
- tidy_metricsは1枚のシートの4つの数値をまとめて1つの値で返す。 <sub>`tidy_metrics_gathers_the_four_counts`</sub>
- 同じシートを2回測ると全く同じ数値になるので、エージェントは編集の前後を比べられる。 <sub>`measuring_the_same_sheet_twice_gives_the_same_numbers`</sub>
- tidy_issuesは数えた問題を1件ずつ、種類・関係するエンティティ・文字・場所つきで並べ、件数と一致するので、エージェントは1件ずつ見つけて直せる。 <sub>`tidy_issues_name_each_counted_problem`</sub>
- 区間ケーブルの文字 (注記・芯数・扇の芯の呼び名) はケーブルが持つ文字として測られるので、ブロックの外形に乗った注記は文字の重なりとして詳細にも出て、何も無い所の注記は出ない。 <sub>`run_cable_text_is_measured_and_can_overlap`</sub>
- グリッド外の接続点を持つシンボルをグリッドの外に置いても、その接続点で終わる配線も、グリッド外には数えない。そうした接続点に触れない配線は数える。 <sub>`free_pin_symbols_and_their_wires_are_not_off_grid`</sub>
- 線番を描かないシートでは、描かれない線番を「重なる文字」に数えない。 <sub>`hidden_wire_numbers_are_not_counted_as_text`</sub>
- シート名の書き方では、タグ付きラベルの行き先も別の文字の矩形として測られ、広がった旗に合わせて名前の矩形も動く。自動の行き先はラベル名で渡せる。 <sub>`the_destination_inside_a_flag_is_measured`</sub>
- 自分の tag_dest は、自動の行き先が無くても測られる。 <sub>`an_own_tag_dest_is_measured_without_automatic_ones`</sub>
- 渡りで線番5と6の配線がつながっているとき、描かれる2つの番号が、それぞれの位置で測られる。 <sub>`both_wire_numbers_of_a_jumpered_net_are_measured`</sub>
- つながっていない2本の配線がどちらも線番5のとき、描かれる2つの5が両方とも測られる。 <sub>`the_same_number_on_two_nets_is_measured_twice`</sub>
- 渡りのネットのどちらの線番に注記を重ねても、線番が空いている場所へ移るので重なりは数えられない。配線の周りを全て覆う注記を重ねると、文字の重なりとして数えられる。 <sub>`a_note_over_the_second_number_of_a_jumpered_net_is_an_overlap`</sub>

### transform_tests

- 移動は点を指定した量だけずらす。 <sub>`translating_shifts_a_point`</sub>
- 回転は基準点を中心に、部品の回転角を90度増やすのと同じ向きに点を回す。 <sub>`rotating_turns_a_point_around_the_pivot`</sub>
- 左右反転はXを、上下反転はYを基準点の反対側へ移す。 <sub>`mirroring_reflects_a_point_across_the_pivot`</sub>
- どの向きと反転の部品を回転・反転しても、すべてのピンは元のピン位置を同じように変換した位置に来る。 <sub>`every_pin_follows_the_transform_of_its_old_position`</sub>
- ネットラベルは回転すると向きが90度増え、反転すると指す向きが入れ替わる。 <sub>`a_net_label_changes_its_direction`</sub>
- テキストは回転しても位置だけが変わり、文字の向きは変わらない。 <sub>`a_text_only_moves_its_place`</sub>
- 図形・ハーネス境界・ケーブルは、すべての点が回転・反転される。 <sub>`shapes_harnesses_and_cables_turn_with_all_their_points`</sub>
- ダクトと盤の外形は回転すると幅と高さが入れ替わり、中心は回転先に来る。 <sub>`boxes_swap_width_and_height_when_rotated`</sub>
- フットプリントは回転すると中心のまわりで0度と90度が入れ替わり、反転では位置だけが変わる。 <sub>`a_footprint_toggles_its_rotation`</sub>
- 表 (凡例表と電線品番の凡例) は向きを保ったまま、表全体が移動先へ動く。 <sub>`a_table_block_keeps_its_upright_form`</sub>
- 部品に結び付いた銘板は部品に付いて動くので変えず、単独の銘板は中心が移動先へ動く。 <sub>`a_nameplate_moves_only_when_it_stands_alone`</sub>
- 寸法線は回転すると測る向きが入れ替わり、端の点と寸法線の位置も一緒に回る。 <sub>`a_dimension_swaps_its_axis_when_rotated`</sub>
- DINレールは反転できるが、水平しか無いので回転はできない。 <sub>`a_din_rail_cannot_be_rotated`</sub>
- 部品を1つだけ選んだときは、その部品の配置点が回転の中心になる。 <sub>`the_pivot_of_one_part_is_its_place`</sub>
- 複数を選んだときは、全体を囲む四角の中心をグリッドに合わせた点が中心になる。 <sub>`the_pivot_of_many_things_is_their_snapped_centre`</sub>
- 何も選んでいないときは原点を返す。 <sub>`the_pivot_of_nothing_is_the_origin`</sub>
- 図形だけを選んだときは、用紙の角ではなく図形の中心のまわりを回る。 <sub>`the_pivot_of_shapes_is_their_centre`</sub>
- 配線に沿って部品を動かすと、水平な配線は2点のまま長さが変わる。 <sub>`a_straight_wire_changes_length`</sub>
- 配線と直角に部品を動かすと、両端が水平に出るZ形に折れ、反対側の端は動かない。 <sub>`a_straight_wire_bends_into_a_z_shape`</sub>
- L字の配線は、部品を動かすと曲がり角が滑って3点のまま追従する。 <sub>`an_l_shaped_wire_slides_its_corner`</sub>
- 縦の区間で終わる配線を横に動かすと、縦に出るZ形になる。 <sub>`a_vertical_wire_bends_with_vertical_exits`</sub>
- 始点がピンにつながる配線は、点の並び順を保ったまま追従する。 <sub>`a_wire_attached_by_its_first_point_keeps_its_direction`</sub>
- 追従する配線は色や線径などの属性を保つ。 <sub>`a_following_wire_keeps_its_other_fields`</sub>
- 斜めの区間で終わる配線は、端の点を新しいピン位置に差し替える。 <sub>`a_slanted_wire_moves_its_end_straight`</sub>
- 端が反対側の端に重なる移動では、配線は2点のまま残る。 <sub>`a_collapsed_wire_keeps_two_points`</sub>
- 両端が選んだ部品につながる配線は、形を変えずにまとめて移動する。 <sub>`a_wire_between_two_selected_parts_moves_rigidly`</sub>
- 選んだ配線は移動対象にそのまま含まれる。 <sub>`a_selected_wire_moves_with_the_selection`</sub>
- 追従を切ると、選んでいない配線は変わらない。 <sub>`wires_stay_when_following_is_off`</sub>
- ピンにつながっていない配線は変わらない。 <sub>`an_unconnected_wire_is_not_touched`</sub>
- 動きがゼロのときは配線を書き換えない。 <sub>`a_zero_movement_changes_no_wire`</sub>
- 部品のピンに配線が2本つながっているときは、片方が元の接続位置を通ったままピンまで伸び、配線どうしの接続が切れない。 <sub>`two_wires_meeting_on_a_moved_pin_stay_joined`</sub>
- ピンの位置に接続点があるときも、配線は元の接続位置を通ったままピンまで伸びる。 <sub>`a_wire_keeps_passing_a_junction_on_the_moved_pin`</sub>
- 部品を回転すると配線の端は回転後のピンに乗り、すべての区間は水平か垂直のままになる。 <sub>`a_wire_follows_a_rotated_part_at_right_angles`</sub>
- 部品を左右反転すると配線の端は反転後のピンに乗り、すべての区間は水平か垂直のままになる。 <sub>`a_wire_follows_a_mirrored_part_at_right_angles`</sub>
- 両端が同じ部品につながる配線は、部品と一緒に回転する。 <sub>`a_loop_wire_rotates_with_its_part`</sub>
- 部品を左右に反転すると、配線はもう一方のピンに触れずに部品をよけて反対側へ回り込む。 <sub>`a_wire_goes_around_a_mirrored_part`</sub>
- 部品を90度回しても、追従した配線はもう一方のピンに触れない。 <sub>`a_following_wire_avoids_the_other_pin_after_a_turn`</sub>
- ほかのピンが邪魔にならない移動では、回り込まずに最短の形のまま追従する。 <sub>`the_shortest_shape_is_kept_when_nothing_is_in_the_way`</sub>
- 配線の途中の接続点は、部品を動かしたあとも追従した配線が通るので、分岐が外れない。 <sub>`a_following_wire_keeps_a_junction_on_its_middle`</sub>
- 配線の途中のネットラベルは、部品を動かしたあとも配線の上に残り、ネット名が消えない。 <sub>`a_following_wire_keeps_a_net_label_on_its_middle`</sub>
- 追従した配線は、近くにある別の部品のピンの上を通らない。 <sub>`a_following_wire_avoids_neighbouring_pins`</sub>
- 選んだ2つの部品の間の配線は形を変えずに一緒に動き、分岐した配線と接続点も付いていく。 <sub>`a_carried_wire_takes_its_junction_and_branch`</sub>
- ピン同士が重なった位置の長さの無い配線は、片方の部品を離すとその間をつなぐ配線に戻る。 <sub>`a_zero_length_wire_stretches_between_parting_pins`</sub>
- 変更後のピン位置には、動いた部品と動かない部品の両方のピンが含まれる。 <sub>`the_plan_reports_every_pin_after_the_edit`</sub>
- 定義が見つからない部品のピンは数えない。 <sub>`a_part_without_a_definition_has_no_pins`</sub>
- 変形コマンドで部品を動かすと配線も付いてきて、元に戻す1回で全部戻る。 <sub>`moving_a_part_drags_its_wire_in_one_undo_step`</sub>
- 指定が無ければ配線は付いてきて、回転の中心は選んだものから決まる。 <sub>`following_is_the_default_and_the_pivot_is_optional`</sub>
- 追従を切ると部品だけが動く。 <sub>`following_can_be_turned_off`</sub>
- 動かした配線の端がほかの配線の途中に乗ると接続点が足され、元に戻すと消え、やり直すと同じ接続点が戻る。 <sub>`a_junction_is_added_where_a_moved_end_lands_on_a_wire`</sub>
- 追従して長さが無くなった配線は削除され、元に戻すと戻る。 <sub>`a_wire_dragged_down_to_nothing_is_removed`</sub>
- 配線の端のネットラベルまでピンを寄せても、配線は消えずにネット名が残る。続けて動かすとラベルも一緒に動く。 <sub>`a_wire_to_a_net_label_is_kept_when_the_pin_reaches_the_label`</sub>
- 無いidや無いシートを指定すると拒否され、図面は変わらない。 <sub>`unknown_ids_and_sheets_are_refused`</sub>
- 動きがゼロのときや何も選ばないときは編集にならず、元に戻す段は増えない。 <sub>`doing_nothing_adds_no_undo_step`</sub>
- DINレールを含む選択の回転は全体が拒否され、理由にレールの種類が示される。 <sub>`a_selection_with_a_rail_is_not_rotated_partially`</sub>
- 部品を測る寸法線は部品を含めずに回転できず、部品と一緒なら回転できる。 <sub>`a_dimension_rotates_only_with_the_parts_it_measures`</sub>
- 作図要素をまとめて90度ずつ4回回転すると、元の形に戻る。 <sub>`four_turns_bring_drawing_elements_back`</sub>
- 配線の角に載っているピンの部品を動かすと、その配線は動かず、角からピンまでの配線が足されてつながりが保たれる。1回のundoで消え、やり直すと同じ配線が戻る。 <sub>`a_part_on_a_wire_corner_stays_connected_when_moved`</sub>
- 配線の角に載っているピンの部品を回転・反転しても、つながりは保たれる。足される配線は、部品のほかのピンを避けて通る。 <sub>`a_part_on_a_wire_corner_stays_connected_when_turned`</sub>
- まっすぐな配線の途中に載っているピンは、配線から離れると配線が足される。配線に沿って動くだけなら何も足されない。 <sub>`a_part_on_the_middle_of_a_wire_stays_connected`</sub>
- 別の配線の途中にあるピンで終わる配線は、部品を動かすと伸び、元の位置に接続点が足されて3つともつながったままになる。 <sub>`a_tee_on_a_moved_pin_stays_connected`</sub>
- 動かす部品のピンで終わり、途中で別の動かす部品のピンを通る配線は、両方のピンにつながったままになる。 <sub>`a_wire_ending_on_one_moved_pin_and_passing_another_keeps_both`</sub>
- 部品から並んで出ている配線は、部品を横へ動かしても離れたままになる。1本ずつ違う高さで曲がり、間隔はグリッド1つ分以上で、交差もしない。部品の上下左右のどの側の配線でも、どちらへ動かしても、配線をどの順に描いても同じ。 <sub>`a_bundle_turns_as_a_staircase_in_all_directions`</sub>
- 40本の束でも、場所があれば1本ずつ別の通り道になる。 <sub>`a_bundle_of_forty_wires_stays_apart`</sub>
- 部品を動かして元の位置へ戻すと、束はまっすぐな配線に戻る。何回かに分けて動かしても、1回で動かしたときより曲がりは増えない。 <sub>`a_bundle_comes_back_and_does_not_collect_bends`</sub>
- すでに曲がっている配線は、その曲がりを保ったまま角が動く。ほかの配線に重なる配線だけが別の場所を通る。 <sub>`a_bundle_with_bends_keeps_its_bends`</sub>
- 途中に分岐の接続点がある配線は、追従しても接続点の下を通り続け、分岐はつながったままになる。 <sub>`a_bundle_keeps_its_branch_dots`</sub>
- 追従する配線は、動かない配線の上に重ならず、グリッド1つ分より近くにも並ばず、その端にも触れない。 <sub>`a_bundle_avoids_wires_that_stay`</sub>
- 全部の配線を分ける場所が無いときは、配線が重なったままになることがある。その場合も、ほかの配線のピンや端には触れないので、つながることはない。 <sub>`without_room_wires_overlap_but_never_connect`</sub>
- 部品を上下に反転すると、配線は部品の図形の上を通らず、部品の外側を回ってピンに入る。 <sub>`wires_go_around_a_part_that_was_turned_over`</sub>
- 追従した配線は、線番・長さ・線色・線径・端末処理を保つ。元に戻すと、図面は完全に元どおりになる。 <sub>`a_followed_bundle_keeps_its_data_and_undoes_exactly`</sub>
- 動かす部品のピンだけを結ぶ分かれ目 (スター結線の中性点など) は、配線と接続点ごと一緒に動く。 <sub>`a_star_point_of_the_moved_parts_moves_with_them`</sub>
- 分かれ目に動かさない部品もつながっているときと、一緒に動かすと別のネットに触れるときは、分かれ目は元の位置に残る。 <sub>`a_star_point_shared_with_other_things_stays`</sub>
- 動かす2つの部品の間の配線は、動いた先にある動かない部品のピンを避けて曲がる。 <sub>`a_wire_between_moved_parts_avoids_other_pins`</sub>
- 部品と一緒に選んだ配線は、動かない部品のピンから外れない。配線を追従させないときと、配線だけを選んだときは、そのままの形で動く。 <sub>`a_selected_wire_stays_on_a_part_that_stays`</sub>
- 動かす2つの部品の間の配線の途中に載っている、動かない部品のピン (コネクタの接点など) は、つながったまま残る。 <sub>`a_staying_pin_on_the_middle_of_a_wire_stays_connected`</sub>
- ピンに直接置いたネットラベルは、部品と一緒に動く。同じピンに配線もあるときは、ラベルは配線の上に残る。 <sub>`a_label_on_a_pin_moves_with_the_part`</sub>
- 選んだものを回転・反転すると別々の接続がつながる場合は、操作を断り、図面を変えない。 <sub>`turning_a_selection_never_changes_the_net_list`</sub>
- 端子台を動かすと、その配線にかかるケーブルの定義線が付いてきて、全部の芯を横切ったままになる。元に戻す1回で元の位置に戻る。 <sub>`a_cable_definition_line_follows_the_moved_terminal_strip`</sub>
- 選んだ部品の2つのピンが入れ替わるだけのときも、一緒に選んだ配線の端がほかの接続につながる反転は断る。 <sub>`a_part_that_swaps_its_pins_does_not_excuse_a_joining_wire`</sub>
- 枝分かれしていた配線を回転して離すだけなら、何もつながらないので実行する。 <sub>`turning_a_branch_away_from_its_wire_is_allowed`</sub>

### 整えバリアント (シート複製 / 採用)

- 案の複製は用紙・表題欄・改訂欄・シート種別・注記文字高と全エンティティを元のまま持ち、シートidとエンティティidだけ新しく、名前にラベルが付き、どのシートの複製かの印が付き、元id→新idの対応表が全要素分できる。 <sub>`duplicate_keeps_content_with_fresh_ids_and_a_full_map`</sub>
- 複製の引き出し線つき注記は「複製側の対象」を指すので、複製だけで成り立つ正しいシートになる。対象は複製の中に実在し、シートの外を指す参照は残らず、図面検証も引き出し線の対象欠落を出さない。 <sub>`duplicate_repoints_leader_lines_inside_the_copy`</sub>
- 案の複製がある間も、元シートと各案のシート間クロスリファレンス住所 (`/2.B3`) は増えない。複製は「同じ参照記号を持つ別シート」として数えないため。 <sub>`variant_copies_do_not_grow_cross_reference_addresses`</sub>
- 英語で開始した案のシートは「Variant A」「Variant B」という名前になり、日本語では「案A」「案B」になります。 <sub>`variant_sheets_are_named_in_the_language_of_the_start`</sub>
- N案で開始すると既存シートの後ろへ入るRestoreSheetがN個でき、案ごとにラベルと対応表が付く。1〜4以外の数は拒否される。 <sub>`start_builds_one_restore_sheet_per_variant`</sub>
- 採用すると、動かした要素は元idのまま更新、案で消えた要素は削除、案で増えた要素は新idで追加、変わらない要素は触らず、最後に全ての案シートが消える。 <sub>`adopt_maps_changes_back_to_original_ids`</sub>
- 何も変わっていない案を採用すると、案シートを消すだけになる。引き出し線つき注記は複製側と元で対象idが違っても「変わっていない」と見なす。 <sub>`adopting_an_unchanged_variant_only_removes_sheets`</sub>
- 案が引き出し線を張り替えた場合と、引き出し線つき注記を増やした場合の採用は、対象を元シート側のidへ写してエンジンを通る。案が消した要素を指していた引き出し線は宙ぶらりんにせず外す。 <sub>`adopt_repoints_leaders_to_original_side_ids`</sub>
- 案が引き出し線の対象を消した場合、採用は「残らない対象」を書き戻さずに引き出し線を外す。 <sub>`adopt_drops_a_leader_whose_target_the_variant_deleted`</sub>
- 終了は、元シートや案シートが無い実行・その元シートの案ではないシート・写し先が元シートのidになっている対応表・案に含まれない採用先・比較開始後に元シートが手編集された採用を、理由つきで断る。手編集後でも破棄はできる。 <sub>`finish_validates_the_run_against_the_current_drawing`</sub>
- エンジンで開始→案を編集→採用すると、元シートが案の配置になり案シートは残らない。開始・編集・採用はそれぞれundo1回で戻る。 <sub>`engine_round_trip_is_one_undo_per_step`</sub>

### 検証 (ERC・電気検証)

- 完全に結線された回路ではERCの指摘は出ない。 <sub>`fully_wired_pair_has_no_erc_findings`</sub>
- 用紙の内側に収まっているエンティティは`erc.outside_paper`警告を出さない。 <sub>`an_entity_inside_the_paper_has_no_outside_paper_warning`</sub>
- 用紙の縁ちょうどに収まるエンティティは指摘されない (縁を越えたときだけ指摘する)。 <sub>`an_entity_exactly_on_the_paper_edge_has_no_warning`</sub>
- シートの用紙の外に出ているエンティティは、動かしたり消したりせずに`erc.outside_paper`として報告される。 <sub>`an_entity_outside_the_paper_is_reported`</sub>
- 未接続ピンはシンボルごとに1件の警告として、該当ピン番号を列挙して報告される。 <sub>`unconnected_pins_are_reported_per_symbol`</sub>
- ブロックの未接続ピンはピン名で列挙されるので、コントローラの未配線入力が番号ではなく名前で分かる。 <sub>`unconnected_block_pins_are_listed_by_pin_name`</sub>
- Task 5 の挙動の回帰テスト (最初から通る): 配線済みのピンにコネクタを付けると接続点が2.5mm外へ動き、ERC がそれを知らせる: まっすぐの配線はピンに届いたまま端が浮き、横へ出ていた配線ではピンが未接続として名前で挙がる。 <sub>`a_wired_pin_that_gets_a_connector_is_flagged_by_erc`</sub>
- 端子台の端子は左右どちらか一方が結線されていれば接続済みとみなす。 <sub>`terminal_block_terminal_counts_connected_if_either_side_wired`</sub>
- 参照記号の未設定・重複は指摘されるが、リレーのコイル+接点が同じ記号を共有するのは正当として許容される。 <sub>`empty_and_duplicate_references_are_flagged_but_relays_allowed`</sub>
- 同じ参照記号を持つプラグとソケットは1つの嵌合コネクタなので重複エラーにならないが、無関係な部品と同じ記号のプラグは指摘される。 <sub>`a_plug_and_socket_may_share_a_designator`</sub>
- 他のグループと重なる・端子台に無いピンを指すpin_groups属性は、黙って無視されるのではなく端子台とその項目名を添えたERCエラーとして報告される。 <sub>`a_bad_pin_groups_item_is_reported_as_an_erc_error`</sub>
- 実機ブロック表示のコイルにはピングループ括弧を描けないので、黙って消えるのではなくERCエラーとして理由が報告される。 <sub>`pin_groups_on_a_device_block_coil_are_reported_instead_of_silently_dropped`</sub>
- 引き出し先を後から削除された注記は指摘される。行き先の無い引き出し先を黙って抱えたままにしない。 <sub>`a_note_whose_leader_target_was_deleted_is_reported`</sub>
- どこにも接続されていないワイヤ端点は指摘される(ジャンクション無しで他ワイヤの途中に乗る端点も含む)。 <sub>`dangling_wire_end_is_flagged_including_missing_junction`</sub>
- 別々のネットの配線が同じ直線の上で重なっていると、重なっている配線をまとめて1件の警告になる。 <sub>`wires_of_different_nets_on_one_line_are_flagged_together`</sub>
- 交差しているだけの配線、端が突き合っているだけの配線、並んでいる配線、同じネットの配線は、重なりとして指摘しない。 <sub>`crossing_and_parallel_wires_are_not_overlaps`</sub>
- ネットラベルや端子台のジャンパで同じネットになっている配線の重なりと、ケーブルの線やハーネスの枠との重なりは指摘しない。 <sub>`overlaps_within_one_net_and_with_cables_or_harnesses_are_not_reported`</sub>
- 健全な直列回路(電源・ヒューズ・スイッチ・ランプ)では電気検証の指摘は出ない。 <sub>`healthy_series_circuit_has_no_elec_findings`</sub>
- 電源から切り離された負荷(断線・開路)は「到達不能」として報告される。 <sub>`load_cut_off_from_source_is_unreachable`</sub>
- 負荷電流がワイヤの許容電流を超えるとエラー、ヒューズ定格を超えると警告になる。 <sub>`overloaded_wire_and_fuse_are_flagged`</sub>
- ngspice があれば、ヒューズの役割を付けたユーザーシンボルも同梱のヒューズと同じに確かめる: シミュレーションの電流が属性 rating_a を超えると警告になる。 <sub>`a_user_fuse_is_checked_in_the_simulation`</sub>
- 電源から負荷まで往復の電圧降下が電源電圧の3%を超えると指摘し、短い電線では指摘しません。 <sub>`excessive_voltage_drop_is_flagged`</sub>
- current_a属性が無い負荷は電流計算から除外され、Infoとして通知される。 <sub>`load_without_current_attr_gets_info_and_no_current_checks`</sub>
- ngspiceがあれば電気検証はソルバの実測値で報告され、近似モードの通知は出ない。 <sub>`simulation_mode_reports_measured_values_when_ngspice_installed`</sub>
- ソルバ結果が無い場合はグラフ近似にフォールバックし、その旨をInfoで明示する。 <sub>`fallback_mode_emits_approximate_info`</sub>
- 1つのネットに異なるネットラベルが混在する状態(異電位の短絡)はエラーになる。 <sub>`conflicting_net_labels_on_one_net_are_an_error`</sub>
- 接地の印 (定義にネット名を持つシンボル) に参照記号が無くても指摘しない。普通のシンボルに無ければ、これまでどおり指摘する。 <sub>`a_ground_mark_needs_no_reference_designator`</sub>
- 同じ参照記号を持つ接地の印どうしは重複として指摘しない (印は部品ではない)。 <sub>`ground_marks_sharing_a_reference_are_not_duplicates`</sub>
- ネット名が空白だけのシンボルは普通のシンボルなので、参照記号が無ければ指摘する。 <sub>`a_blank_net_name_still_needs_a_reference_designator`</sub>
- 値が空 (空白だけも同じ) の電源の印には erc.empty_net_name の警告が1件付く。値があれば付かない。 <sub>`a_power_rail_without_a_value_is_warned`</sub>
- 電源の印は参照記号が無くてよく、同じ参照記号を持っても重複とは指摘しない (印は部品ではない)。 <sub>`power_rails_need_no_reference_and_may_share_one`</sub>
- 同じ参照記号 (コネクタ名) のコネクタ接点を何個置いても重複とは指摘しない。参照記号が無い接点は指摘し、普通の部品と参照記号を分け合えば重複になる。 <sub>`connector_contacts_share_one_designator`</sub>
- 同じコネクタの同じ極の接点が別々のネットにあると、J7:2 がどこを指すか決まらないので、両方の接点を挙げてエラーにする。 <sub>`the_same_pole_on_two_nets_is_reported`</sub>
- 同じ極を同じネットの上に2回描いても、同じ接点を2回描いただけなので指摘しない。 <sub>`the_same_pole_twice_on_one_net_is_allowed`</sub>
- 同じコネクタでも極が違う接点が別々のネットにあるのは正しく、別のコネクタの同じ極も指摘しない。 <sub>`different_poles_or_different_connectors_are_not_reported`</sub>
- 接地の印 (ネット名 GND) と別の名前のネットラベルを配線でつなぐと、ラベルの衝突として指摘される。 <sub>`a_ground_mark_and_a_different_label_on_one_net_conflict`</sub>
- ネット名の違う2つの印 (GND と PE) を配線でつなぐと、ラベルの衝突として指摘される。 <sub>`two_marks_with_different_net_names_on_one_net_conflict`</sub>
- 接地の印と同じ名前のネットラベルが1つのネットにあっても、衝突にはならない。 <sub>`a_ground_mark_and_a_same_named_label_do_not_conflict`</sub>
- 配線の頂点上・配線の途中・シンボルのピン上にあるネットラベルはきちんと載っているので、指摘されない。 <sub>`a_net_label_on_a_wire_or_a_pin_is_not_reported`</sub>
- 配線から0.5mmでもずれたネットラベルは、黙ってネットから外れてしまうので、ラベル名を挙げた警告として報告される。 <sub>`a_net_label_that_floats_off_the_wire_is_reported`</sub>
- 接続の許容誤差 (0.01mm) の内側にあるネットラベルは載っている扱いなので、ふつうの丸め誤差で警告が出ることはない。 <sub>`a_net_label_within_the_connection_tolerance_is_still_attached`</sub>
- シート1枚の中のラベル競合は、プロジェクト全体を検証しても1件だけ報告される。 <sub>`project_verification_reports_a_single_sheet_label_conflict_once`</sub>
- 同名ラベルでシートを跨いで繋がったネットは1ネットとして検査されるので、2枚に跨る競合も全ラベルを挙げた1件として報告される。 <sub>`project_verification_merges_label_conflicts_across_sheets`</sub>
- 同じラベル名でシートを跨いで続くネットは、競合ではない。 <sub>`project_verification_accepts_a_net_continued_onto_another_sheet`</sub>
- 多極の遮断器は極ごとに導通するため、結線されていない極につながる負荷は電源から到達できないと報告される。 <sub>`multipole_breaker_does_not_connect_its_poles_to_each_other`</sub>
- 盤レイアウトシートは回路図の規則で検査しない。配線を持たないシートなので、未接続ピンや宙ぶらりんの配線として指摘されるものは無い。 <sub>`a_panel_sheet_is_not_checked_against_the_schematic_rules`</sub>
- 回路図のどこにも無い参照記号のフットプリントが盤に置かれていると注意として報告され、プロジェクト全体の検証では回路図の指摘と一緒に出る。 <sub>`an_orphan_footprint_is_reported_by_the_project_check`</sub>
- 配線1本で結んだ2つの USB ポートには、未接続ピンもほかの ERC の指摘も出ない。 <sub>`a_wired_usb_link_has_no_erc_findings`</sub>
- ポートのネットでは、ラベル USB_MIC と、取り出した配線の点付きラベル USB_MIC.VBUS は同じ名前で、ラベルの競合にならない。 <sub>`a_dotted_label_is_not_a_label_conflict`</sub>
- 同じコネクタの同じ極の接点を2枚のシートに描き、それぞれ別のネットにあると、プロジェクトの検証が1件だけ指摘し、両方の接点を挙げる。 <sub>`the_same_pole_on_two_sheets_on_different_nets_is_reported`</sub>
- 同じ極が2枚のシートにあっても、ネットラベルで同じネットにつながっていれば、同じ接点を2回描いただけなので指摘しない。 <sub>`the_same_pole_on_two_sheets_on_one_net_is_allowed`</sub>
- 1枚のシートの中で極が重なっているときも、プロジェクトの検証では1件だけで、シートの検証と合わせて二重に出ない。 <sub>`a_repeated_pole_on_one_sheet_is_reported_once_by_the_project_check`</sub>
- 同じ参照記号の部分表示を1枚のシートに何個置いても、1つの部品なので参照記号の重複とは指摘しない。 <sub>`views_of_one_reference_on_one_sheet_are_not_duplicates`</sub>
- 部分表示が普通のシンボルと参照記号を分け合っているときは、今までどおり重複として指摘する。 <sub>`a_view_and_a_plain_symbol_of_one_reference_are_duplicates`</sub>
- 部分表示と、同じ参照記号の普通のシンボルが別々のシートにあると、プロジェクトの検証が重複として1件だけ指摘し、両方を挙げる。 <sub>`a_view_and_a_plain_symbol_on_two_sheets_are_one_duplicate`</sub>
- 図面に配置したPLCモジュールと、生成したI/O図面の同じモジュールは、同じ参照記号を使っても重複とは指摘しない。 <sub>`a_placed_plc_module_and_its_io_drawing_are_not_duplicates`</sub>
- 入力モジュールと出力モジュールが同じ参照記号を使うと、重複として指摘する。 <sub>`an_input_and_an_output_plc_module_of_one_reference_are_a_duplicate`</sub>
- PLCモジュールと普通のシンボルが同じ参照記号を使うと、重複として指摘する。 <sub>`a_plc_module_and_a_plain_symbol_of_one_reference_are_a_duplicate`</sub>
- 1枚のシートに部分表示と普通のシンボルが既に同居していれば、別のシートにもう1つ部分表示があっても、指摘は1件のまま。 <sub>`a_mixed_reference_is_reported_once_even_across_sheets`</sub>
- 同じ参照記号の部分表示を何枚かのシートに分けて置き、普通のシンボルが無ければ、重複とは指摘しない。 <sub>`views_on_several_sheets_are_not_duplicates`</sub>
- 部分表示の印が無い普通のブロックを同じ参照記号で2個置いたときは、今までどおり重複として指摘する。 <sub>`two_plain_blocks_of_one_reference_are_still_duplicates`</sub>
- 同じピンを1枚のシートの2つの部分表示が両方とも出していると、両方の部分表示を挙げてエラーにする。 <sub>`a_pin_shown_by_two_views_on_one_sheet_is_reported`</sub>
- 同じピンを別々のシートの部分表示が出している場合も、同じようにエラーにする。 <sub>`a_pin_shown_by_two_views_on_two_sheets_is_reported`</sub>
- 同じ参照記号の部分表示が別々のピンを出している場合や、別々の参照記号が同じピンを持つ場合は指摘しない。 <sub>`views_with_different_pins_or_different_references_are_not_reported`</sub>
- 同じ参照記号の部分表示が違う型番を持っていると、両方の部分表示を挙げて警告にする。 <sub>`views_that_disagree_on_the_part_number_are_reported`</sub>
- 型番が空の部分表示は、型番を持つ部分表示と食い違いとは見なさない。型番が同じなら食い違わない。 <sub>`a_blank_part_number_does_not_disagree`</sub>
- ngspiceが一部の結果しか返さないときは、回路計算の失敗を警告する。 <sub>`a_partial_solution_is_reported_as_a_failed_calculation`</sub>
- ngspiceがエラーで終了したときは、回路計算の失敗を原因とともに警告する。 <sub>`a_solver_error_is_reported_with_its_reason`</sub>
- 回路計算に失敗しても、電流は近似計算で確認される。 <sub>`a_failed_calculation_still_checks_by_approximation`</sub>
- ngspiceがないときは近似計算で判定したことを知らせ、回路計算は実行していないと示す。 <sub>`without_a_solver_the_report_says_it_did_not_run`</sub>
- 回路計算ができた図面では、計算できたことと計算の前提が示される。 <sub>`a_solved_circuit_states_the_assumptions`</sub>
- 負荷があって電源がないシートでは、電流と電圧を計算していないことを知らせる。 <sub>`a_load_without_a_source_is_not_evaluated`</sub>
- 負荷も電源もないシートには、回路計算についての通知を出さない。 <sub>`a_sheet_without_load_and_source_has_no_calculation_note`</sub>
- 電源を置いただけで配線していない図面でも、回路計算の失敗にはならない。 <sub>`an_unwired_source_is_not_a_failed_calculation`</sub>
- 回路計算の失敗の原因には、後に続くメッセージではなくngspiceの致命的エラーの行を示す。 <sub>`the_fatal_error_line_is_the_reason`</sub>
- 14sq の電線に約60Aが流れても、許容電流の指摘は出ません。 <sub>`a_14_sq_wire_at_60_a_is_not_an_error`</sub>
- 14sq の電線に約90Aが流れるとエラーになり、許容電流の条件も示されます。 <sub>`a_14_sq_wire_at_90_a_is_an_error_with_the_conditions`</sub>
- 許容電流の表の範囲外の電線は、判定していないことだけを知らせます。 <sub>`a_wire_outside_the_table_is_noted_as_unchecked`</sub>
- 計算の前提には、許容電流の条件も含まれます。 <sub>`the_assumptions_include_the_allowable_current_conditions`</sub>
- 電流を 500mA と入力した負荷は、0.5A として計算します。 <sub>`a_load_in_milliamperes_draws_half_an_ampere`</sub>
- 値が「3P 20A」のヒューズは、定格 20A で判定します。 <sub>`a_fuse_with_a_pole_count_is_judged_against_its_current`</sub>
- 値が型番のヒューズは、定格を読み取れないことを機器名つきで知らせ、定格の判定はしません。 <sub>`a_fuse_with_a_part_number_is_reported_as_unreadable`</sub>
- 数値でない電流の入力は、機器名つきで知らせます。 <sub>`an_unreadable_load_current_is_reported`</sub>
- 値が型番の電源はエラーにし、電圧を推定して回路計算することはしません。 <sub>`an_unreadable_source_voltage_is_not_guessed`</sub>
- 電源電圧を読み取れなくても、入力された負荷の電流で許容電流は判定します。 <sub>`the_allowable_current_is_judged_without_a_source_voltage`</sub>
- 値の欄に電流が2つある負荷はエラーにし、電流の未入力としては重ねて指摘しません。 <sub>`a_load_with_two_currents_in_its_value_is_an_error`</sub>
- 計算プログラムの失敗は、回路を組み立てられなかった場合と区別します。 <sub>`a_solver_failure_has_its_own_cause`</sub>
- c接点のb接点側とa接点側の負荷は、どちらも電源から到達できる扱いです。 <sub>`loads_on_both_sides_of_a_changeover_are_reachable`</sub>
- c接点を切り替えたときだけ過電流になる電線は1回だけ指摘し、共通端子の電線には両側の電流を足しません。 <sub>`each_side_of_a_changeover_is_checked_separately`</sub>
- c接点の位置に関係しない指摘は、1回だけ示されます。 <sub>`a_finding_common_to_both_sides_is_listed_once`</sub>
- c接点の切り替え後の計算だけが失敗しても、回路計算の失敗として示します。 <sub>`a_failure_on_either_side_of_a_changeover_is_a_failed_calculation`</sub>
- 電源の両極を切り替えるc接点があっても、電源が短絡した扱いにはなりません。 <sub>`a_changeover_between_the_source_terminals_is_not_a_short`</sub>
- シンボルで導通ピンを指定したスイッチの先の負荷は、電源から到達できる扱いです。 <sub>`a_switch_with_explicit_pins_reaches_its_load`</sub>
- 検証ではa接点の押しボタンを閉じた状態で計算するため、その先の負荷への細い電線も指摘します。 <sub>`a_load_behind_a_make_pushbutton_is_still_checked`</sub>
- 検証の計算の前提には、スイッチと接点を閉じた状態で、c接点は両側を計算したことが示されます。 <sub>`the_verification_assumptions_state_closed_contacts`</sub>
- 別のシートからネットラベルで給電する負荷は、1つの回路として確認します。 <sub>`a_load_fed_from_another_sheet_is_reachable_in_the_project_check`</sub>
- 別のシートから給電する細い電線の過電流は、その電線があるシートの指摘になります。 <sub>`a_finding_of_the_project_check_belongs_to_the_sheet_of_the_wire`</sub>
- 電源のないシートを1枚だけ検証すると、電流と電圧は計算せず、そのことを知らせます。 <sub>`a_sheet_without_a_source_is_not_judged_on_its_own`</sub>
- シート単体の検証では、ネットラベルの先の負荷は指摘せず、ラベルのない行き止まりの負荷は指摘します。 <sub>`a_labelled_load_is_left_to_the_project_check`</sub>
- 電源の役割を持つユーザーシンボルから給電する負荷は、到達できる扱いです。 <sub>`a_role_source_feeds_its_load`</sub>
- シートが1枚のプロジェクトの電気検証は、そのシート単体の検証と同じ結果になります。 <sub>`a_one_sheet_project_matches_the_sheet_check`</sub>
- 整えバリアントの複製シートは、プロジェクト全体の回路には足しません。 <sub>`a_variant_copy_does_not_double_the_load`</sub>
- プロジェクト全体の検証結果では、回路計算の状態と計算の前提が分かります。 <sub>`the_project_report_has_the_solve_status_and_assumptions`</sub>
- 1本ずつは3%以下でも、往復の合計が3%を超えると、負荷ごとに1回指摘します。 <sub>`the_voltage_drop_is_summed_from_source_to_load_and_back`</sub>
- 回路計算ができないときも電圧降下は同じ値になり、近似計算と示します。 <sub>`the_approximate_voltage_drop_matches_the_solved_one`</sub>
- 往復の合計が3%以内なら、電圧降下は指摘しません。 <sub>`a_small_total_drop_is_not_reported`</sub>
- 電圧降下は、行きの電線と帰りの電線の両方を足して判定します。 <sub>`the_return_wire_counts_in_the_voltage_drop`</sub>
- 電流が流れる電線の長さが未入力なら、電圧降下を計算していない電線として知らせます。 <sub>`wires_without_a_length_are_listed`</sub>
- 帰りの電線が切れて電流が流れない負荷には、電圧降下を指摘しません。 <sub>`a_load_without_current_has_no_voltage_drop`</sub>
- 導通するピンの組を決められないスイッチは、開路として計算することを機器名つきで知らせます。 <sub>`a_device_left_out_of_the_calculation_is_reported`</sub>
- 別々の電源を持つ回路が別のシートにあっても、まとめて回路計算できます。 <sub>`separate_circuits_on_two_sheets_are_solved_together`</sub>
- 電源が変換器だけのシートは、変換器の出力を電源にして回路計算します。 <sub>`a_sheet_fed_only_by_a_converter_is_calculated`</sub>
- 同じ参照記号を2枚のシートで1回ずつ使うと、両方のシート名を挙げてエラーになります。 <sub>`a_reference_used_on_two_sheets_is_a_duplicate`</sub>
- 1枚のシート内の重複と別のシートの同じ参照記号は、プロジェクトの検証でまとめて1件になります。 <sub>`a_duplicate_is_reported_once_by_the_project_check`</sub>
- 同じシートに同じ参照記号のリレーコイルを2個置くとエラーになります。 <sub>`two_coils_of_one_reference_are_a_duplicate`</sub>
- 別々のシートに置いた場合も、同じ参照記号のリレーコイル2個はエラーになります。 <sub>`two_coils_on_two_sheets_are_a_duplicate`</sub>
- コイル1個と接点2個を別々のシートに置いても、1つのリレーなので指摘しません。 <sub>`a_coil_and_its_contacts_on_other_sheets_are_allowed`</sub>
- 同じ参照記号の接点だけを2枚のシートに置いても、重複とは指摘しません。 <sub>`contacts_without_a_coil_are_not_duplicates`</sub>
- 抵抗とリレー接点が同じ参照記号を使うと、別のシートでも重複になります。 <sub>`a_resistor_sharing_a_relay_reference_is_a_duplicate`</sub>
- 整えバリアントの複製シートは元のシートの写しなので、参照記号を重ねて数えません。 <sub>`a_variant_copy_does_not_count_as_a_duplicate`</sub>
- プラグとソケット、コネクタの接点は、シートが分かれても同じ参照記号を使えます。 <sub>`mate_halves_and_contacts_may_share_a_reference_across_sheets`</sub>
- つながっていない2本の配線に同じ線番を付けると、両方の配線を挙げてエラーになります。 <sub>`one_wire_number_on_two_nets_is_an_error`</sub>
- つながった2本の配線が同じ線番を持つのは正しいので指摘しません。 <sub>`one_wire_number_on_one_net_is_allowed`</sub>
- 同じネットラベルでつながる2枚のシートの配線は、同じ線番を付けられます。 <sub>`one_number_on_a_labelled_net_across_sheets_is_allowed`</sub>
- 別々のシートのつながっていない配線に同じ線番を付けると、プロジェクトの検証でエラーになります。 <sub>`one_number_on_unconnected_nets_of_two_sheets_is_an_error`</sub>
- 1つのネットの配線に違う線番が付いていると、線番を並べて警告します。 <sub>`two_numbers_on_one_net_are_a_warning`</sub>
- ネットラベルでつながる2枚のシートで線番が違うと、プロジェクトの検証で1件の警告になります。 <sub>`two_numbers_on_a_net_across_sheets_are_a_warning`</sub>
- 線番のない配線 (空や空白だけを含む) は、線番の指摘を出しません。 <sub>`unnumbered_wires_give_no_wire_number_findings`</sub>
- 1枚のシート内の線番の問題は、プロジェクトの検証でも1件だけ指摘します。 <sub>`wire_number_findings_are_reported_once_by_the_project_check`</sub>
- 抵抗のピンの上を配線が通り抜けていると、参照記号とピン番号を挙げて警告します。 <sub>`a_wire_passing_over_a_pin_is_warned`</sub>
- ピンの上に接続点があれば意図した接続なので、警告しません。 <sub>`a_junction_on_the_pin_allows_the_wire`</sub>
- ピンで終わる配線は普通の接続なので、警告しません。 <sub>`a_wire_ending_on_a_pin_is_not_warned`</sub>
- 配線の曲がり角がピンに重なっていると、警告します。 <sub>`a_wire_corner_on_a_pin_is_warned`</sub>
- コネクタの接点は配線の途中に置くものなので、警告しません。 <sub>`a_connector_contact_on_a_wire_is_not_warned`</sub>
- 計算したどの接点の状態でも電流が流れない負荷は、判定していないことを知らせます。 <sub>`a_load_that_is_never_energized_is_listed`</sub>
- c接点の片側でだけ電流が流れる負荷は、電流が流れない負荷として知らせません。 <sub>`a_load_energized_on_one_side_is_not_listed`</sub>
- 電源から到達できないと指摘した負荷は、電流が流れない負荷として重ねて知らせません。 <sub>`an_unreachable_load_is_reported_only_once`</sub>
- シート単体の検証では、別のシートから給電されうる負荷を、電流が流れない負荷として知らせません。 <sub>`a_load_fed_from_elsewhere_is_not_listed_on_one_sheet`</sub>
- 直列の2つの電池から給電する負荷は、電圧降下を判定していないことを知らせます。 <sub>`a_load_on_two_batteries_in_series_is_listed`</sub>
- ネットラベルでつないだ負荷が40個あっても、ラベルだけで電圧降下を指摘することはありません。 <sub>`labels_alone_cause_no_voltage_drop_finding`</sub>
- 24V のシートと 12V のシートをまとめて検証しても、それぞれのランプの電流で判定します。 <sub>`sheets_with_different_voltages_use_their_own_load_current`</sub>
- ヒューズの役割を持つユーザーシンボルは、回路計算ができないときも、先の負荷へ電流を通し、定格を超えると指摘します。 <sub>`a_user_fuse_is_checked_on_both_paths`</sub>
- 3端子すべてを指定したc接点でも、b接点側からa接点側へは給電しません。 <sub>`a_named_changeover_does_not_feed_across_its_fixed_contacts`</sub>
- 太さが未入力の電線に電流が流れるときは、判定していないことを電線ごとに知らせます。 <sub>`wires_without_a_size_are_listed`</sub>
- c接点のどちらの状態でも電線が過電流になるときは、大きいほうの電流を示します。 <sub>`the_larger_overload_of_the_two_positions_is_shown`</sub>
- 1つしかない電源のシミュレーションの設定に存在しないピンがあるときは、機器名とピン番号を挙げて知らせます。 <sub>`a_source_with_a_missing_pin_is_reported`</sub>
- 整えバリアントのシートは、計算についての通知をプロジェクト全体の検証に足しません。指摘は残ります。 <sub>`variant_sheets_add_no_calculation_notes`</sub>
- 電流のない負荷の通知は、計算の前提と同じ「未入力」という言葉で示します。 <sub>`a_missing_current_is_called_not_entered`</sub>
- ネットラベルでつないで2枚のシートに分けた回路の電気検証は、1枚に描いた回路と同じ結果になります。 <sub>`two_joined_sheets_give_the_findings_of_one_sheet`</sub>
- 端子に直接ネットラベルや電源の印を置いた電源からも、別のシートの負荷へ給電できます。 <sub>`a_supply_labelled_on_its_terminals_feeds_another_sheet`</sub>
- シートごとのネットを名前でつないだ結果は、全シートを1枚に描いた図面のネットと同じです。ポートや、配線のない端子も同じです。 <sub>`joined_nets_match_the_nets_of_one_drawing`</sub>
- 配線300本のシートが30枚あるプロジェクトの検証にかかる時間を表示します (手動で実行する計測用です)。 <sub>`the_time_to_check_a_large_project_is_printed`</sub>
- 正転と逆転の回路は接触器を片方ずつに分けて計算するので、誤った過電流は指摘されません。 <sub>`a_reversing_circuit_reports_no_false_overcurrent`</sub>
- 同時に閉じない接点を分けて計算したことを通知し、計算の前提にも同じ内容を載せます。 <sub>`a_reversing_circuit_says_it_was_calculated_separately`</sub>
- 何も操作していない状態でも短絡している回路は、これまでどおり過電流を指摘します。 <sub>`a_short_at_rest_is_still_an_overcurrent`</sub>
- 1つだけしか閉じてはいけない3つの接触器も、誤った過電流を出さずに計算します。 <sub>`three_exclusive_contactors_are_calculated_separately`</sub>
- 主スイッチの先で配線を − 側につなぎ間違えた回路は本当の短絡なので、過電流を指摘します。 <sub>`a_short_behind_a_main_switch_is_an_overcurrent`</sub>
- 1つのリレーのa接点が電源の両端をつなぐ回路は、リレーが動くと短絡するので、過電流を指摘します。 <sub>`a_single_relay_contact_across_the_supply_is_an_overcurrent`</sub>
- 同じリレーの2つのa接点を直列にした回路は、両方が同時に閉じるので、これも短絡です。 <sub>`two_contacts_of_one_relay_across_the_supply_are_an_overcurrent`</sub>
- スイッチと押しボタンは人が操作し、同時に閉じることがあるので、両方を通る短絡は過電流を指摘します。 <sub>`a_switch_and_a_push_button_across_the_supply_are_an_overcurrent`</sub>
- スイッチの先に別々のリレーのb接点が直列にある回路は、何も動いていないとき両方が閉じているので、短絡として指摘します。 <sub>`break_contacts_behind_a_switch_are_an_overcurrent`</sub>
- 1つのリレーのa接点とb接点を直列にした回路は、両方が同時に閉じることがないので、過電流を指摘しません。 <sub>`a_make_and_a_break_contact_of_one_relay_are_not_a_short`</sub>
- 正転と逆転の回路と並んで本当の短絡があるときも、過電流を指摘します。 <sub>`a_real_short_beside_a_reversing_circuit_is_an_overcurrent`</sub>
- 主スイッチとヒューズの先にあるHブリッジは、リレーだけを分けて計算し、主スイッチは常に閉じたままです。 <sub>`an_h_bridge_behind_a_main_switch_keeps_the_switch_closed`</sub>
- 2つのスイッチの先に正転・逆転のモータが3台または5台ある回路では、部品を置いた順によらず、細い正転側の電線を必ず指摘します。 <sub>`a_thin_forward_feed_of_reversing_motors_is_always_reported`</sub>
- 計算しきれない数の正転・逆転のモータがあると、計算していない接触器の名前を警告と計算の前提に示します。 <sub>`contactors_left_out_of_the_calculation_are_named`</sub>
- 計算していない接触器が複数あるとき、日本語の文章は名前を「、」で、英語の文章はコンマで区切ります。 <sub>`several_left_out_contactors_are_listed_in_each_language`</sub>
- 短絡させる接点を区別できないときは、すべて閉じた状態で計算していることを警告します。 <sub>`contacts_without_a_reference_are_reported_as_undecided`</sub>
- 接点を閉じても電源が短絡しないシートには通知を出さず、これまでどおり判定します。 <sub>`a_sheet_without_a_contact_short_has_no_note`</sub>
- ネットラベルでつないだ2枚のシートに描いた正転と逆転の回路も、プロジェクトの検証で分けて計算します。 <sub>`a_reversing_circuit_on_two_sheets_is_calculated_separately`</sub>
- 値の欄に電力と電圧だけを書いたランプも、電流の計算に含めます。 <sub>`a_load_current_is_read_from_the_value`</sub>
- 電圧のない電力の値からは電流を計算せず、電流が未入力の負荷として知らせます。電線の超過は指摘しません。 <sub>`a_power_without_a_voltage_is_not_a_current`</sub>
- 電流が分からないリレーコイルには、電力と電圧の入力を案内します。値の欄の電流は接点の定格とみなすためです。 <sub>`a_coil_without_a_current_is_told_to_enter_its_power`</sub>
- 属性にも値にも電流がない負荷には、入力のしかたを知らせます。 <sub>`a_load_without_any_current_is_told_how_to_enter_it`</sub>
- 端子台の渡りを通して給電するランプは、電源につながっていて電流が流れます。 <sub>`a_lamp_behind_a_terminal_jumper_is_fed`</sub>
- 区間ケーブルだけで給電するランプは、電源につながっていて電流が流れます。 <sub>`a_lamp_behind_a_run_cable_is_fed`</sub>
- 太さを個別に指定した芯の許容電流は、ケーブルの線径ではなく、その芯の太さで判定します。 <sub>`a_thin_core_is_checked_by_its_own_size`</sub>
- 許容電流を超える電流が流れるケーブルの芯は、ケーブルと芯の名前を示してエラーにします。 <sub>`an_overloaded_cable_core_is_an_error`</sub>
- 許容電流の表にない太さや太さが未入力のケーブルの芯は、判定していないことを知らせます。 <sub>`a_cable_core_without_a_usable_size_is_unchecked`</sub>
- 長さを入力した区間ケーブルは、その抵抗の分も電圧降下に含めます。 <sub>`a_long_run_cable_causes_a_voltage_drop`</sub>
- 端子台の渡りでつながる配線には同じ線番を付けられます。シート単体でもプロジェクト全体でも指摘しません。 <sub>`jumpered_wires_may_share_a_number`</sub>
- 端子台の渡りでつながる配線の線番が違うと、同じネットなので警告します。 <sub>`jumpered_wires_with_two_numbers_are_a_warning`</sub>
- ngspiceがないときの計算しない理由は、計算プログラムがないことです。 <sub>`a_missing_solver_is_its_own_cause`</sub>
- 電源がないときの理由は、ngspiceがない場合でも電源がないことです。 <sub>`a_missing_source_is_its_own_cause`</sub>
- 盤レイアウトのシートや回路図シートのないプロジェクトは、計算の対象外です。 <sub>`a_panel_is_not_applicable_to_the_calculation`</sub>
- 計算の状態は、理由の分類をプログラムで読める言葉にして画面へ渡します。 <sub>`the_state_is_written_with_its_cause`</sub>
- 尺度1:5の盤レイアウトシートでは、用紙より大きい盤を描いても用紙の外の警告は出ない。 <sub>`a_scaled_panel_sheet_is_not_reported_outside_the_paper`</sub>
- 尺度1:5の盤レイアウトシートの用紙の外の判定は、用紙の5倍の範囲を超えたところから始まり、文にもその大きさを書く。 <sub>`a_scaled_panel_sheet_reports_only_what_leaves_the_scaled_paper`</sub>
- 値を読み取れない電源につながらないシートは通常どおり計算し、計算していない回路を知らせます。 <sub>`a_sheet_without_the_unreadable_supply_is_still_calculated`</sub>
- 同じシートの中でも、値を読み取れない電源とつながらない回路は計算します。 <sub>`a_separate_circuit_on_the_same_sheet_is_still_calculated`</sub>
- 値を読み取れない電源の回路と共用する 0V の電線は、両方の回路の電流で判定します。 <sub>`a_shared_return_wire_counts_the_uncalculated_current`</sub>
- 電源の値が「AC100V/DC24V」や「AC100-240V/DC24V 5A」なら 24V で計算し、型番だけなら計算しません。 <sub>`a_supply_with_an_ac_input_and_a_dc_output_is_calculated`</sub>
- 定格が未入力のヒューズは、判定していないことを知らせます。 <sub>`a_fuse_without_a_rating_is_not_judged`</sub>
- 出力電圧が未入力の変換器があっても、ほかの回路は計算し、変換器の入力電流を含めていないことを知らせます。 <sub>`a_converter_without_an_output_voltage_is_told_with_its_input_current`</sub>
- 入力が交流の電源や値を読み取れない電源につながる電源装置の先の回路は、出力の電圧がある状態で判定します。 <sub>`a_circuit_behind_a_power_supply_on_an_uncalculated_supply_is_judged`</sub>
- 電源が交流だけのとき、シートの回路計算は電源と負荷を示し、プロジェクトは式で計算します。どちらも合格にはせず、ngspiceがなくても同じです。 <sub>`only_ac_supplies_is_never_a_pass`</sub>
- 直流の回路の隣で交流の電池につながる負荷は、接点の組み合わせではなく、交流のため判定していないことを知らせます。 <sub>`a_load_on_an_ac_battery_is_named_with_the_reason`</sub>
- 交流の電池は判定していないことを知らせ、隣の直流の回路は一部だけの計算とせず通常どおり判定します。 <sub>`an_ac_battery_is_not_reported_as_unreadable`</sub>
- 直流の電圧がかかる交流のコイルは、動作電圧で判定せず、判定していないことを知らせます。 <sub>`an_ac_coil_on_direct_current_is_not_judged`</sub>
- 交流の電源につながる負荷は式で計算し、電流が流れない回路とは示しません。 <sub>`a_load_on_an_ac_supply_is_not_called_unenergized`</sub>
- 図面の検査と電気の検査の指摘コードは、どれも件数に1回ずつ数えます。 <sub>`every_check_code_is_counted_once`</sub>
- 検証結果は検査の項目数を返し、図面の検査はシート1枚よりプロジェクト全体のほうが多くなります。 <sub>`the_report_counts_the_checks`</sub>
- 盤レイアウトだけの図面では盤の検査だけを数え、盤レイアウト1枚の検証は検査をしないので0になります。 <sub>`a_panel_only_project_counts_the_panel_checks`</sub>

### voltage_drop_tests

- 限度を超える負荷は電源と負荷の電圧とともに示し、検証も同じ負荷を同じ電圧降下で指摘します。 <sub>`a_load_over_the_limit_matches_the_verification`</sub>
- 限度内の負荷も一覧に示し、検証は指摘しません。 <sub>`a_load_within_the_limit_is_listed_without_a_warning`</sub>
- 指定した負荷は電源から負荷へ、負荷から電源への区間の内訳を返し、合計が電圧降下になります。 <sub>`the_requested_load_lists_the_sections_in_order`</sub>
- 経路に長さのない電線があると判定せず、分かっている長さだけで限度を超える場合は超過にします。 <sub>`a_wire_without_a_length_leaves_the_load_unjudged_unless_already_over`</sub>
- 電流の値がない負荷は、判定していない負荷として示します。 <sub>`a_load_without_a_current_is_not_judged`</sub>
- 電源につながらない負荷は、一覧に出しません。 <sub>`a_load_without_a_supply_is_not_listed`</sub>
- 計算ケースの属性の置き換えは、電圧降下の計算に使う電流を変えます。 <sub>`a_case_override_changes_the_drop`</sub>
- 単相の交流は式で往復を合計し、検証と同じ値を示します。 <sub>`an_alternating_load_adds_both_ways_and_matches_the_verification`</sub>
- 並列の2本の電線は電流を分け合い、電圧降下は合成した抵抗で決まります。 <sub>`parallel_wires_share_the_current`</sub>
- 負荷までの道と並列の電線に長さがないと、どちらの道をたどっても判定しません。 <sub>`a_parallel_wire_without_a_length_leaves_the_load_unjudged`</sub>
- 別の負荷だけにつながる電線に長さがなくても、この負荷は判定します。 <sub>`a_branch_without_a_length_does_not_affect_the_other_load`</sub>
- 並列の2つの電源は電流を分け合い、どちらかの電源までの電線に長さがないと判定しません。 <sub>`two_supplies_feed_one_load`</sub>
- 共通の戻りの電線の電圧降下には、その電線を使うすべての負荷の電流が入ります。 <sub>`a_common_return_wire_carries_the_current_of_every_load`</sub>
- 太さのない電線があると、回路計算でも近似計算でも「限度内」にしません。 <sub>`a_wire_without_a_size_leaves_the_load_unjudged`</sub>
- 近似計算の値には近似計算の印が付き、回路計算の値には付きません。 <sub>`an_approximate_value_is_marked`</sub>
- 切り替え接点の片側の道に長さのない電線があると、もう片側が限度内でも「限度内」にしません。 <sub>`an_unmeasured_side_of_a_changeover_is_not_hidden`</sub>
- 負荷の一覧の帳票とパネルは、同じ電圧降下を示し、同じ負荷を判定していません。 <sub>`the_load_report_gives_the_same_drop`</sub>
- 電流の値がない交流の負荷も、直流と同じく判定していない負荷として示します。 <sub>`an_alternating_load_without_a_current_is_listed`</sub>
- 別の盤に同じ参照記号のデバイスが2つあるとき、片方を指定した計算ケースは、その片方だけを変えます。 <sub>`a_case_names_one_of_two_devices_with_the_same_reference`</sub>
- ケーブルの芯の電圧降下は、回路計算でも近似計算でも数え、長さのないケーブルがあると判定しません。 <sub>`a_cable_core_counts_in_the_drop`</sub>

### wire_legend

- 区間ケーブルの分岐の配線は芯の線色とケーブルの線径で数えるので、空欄の行を増やさない。 <sub>`a_breakout_wire_adds_no_blank_row`</sub>
- 英語の凡例では、標準の線色はどの行でも英語の名前で、利用者が入力した線色は入力のまま表示する。 <sub>`english_rows_translate_only_standard_colours`</sub>
- 電線品番凡例と盤の凡例の列見出しは、日本語でも英語でも列の幅に収まる。 <sub>`legend_headings_fit_their_columns`</sub>
- 凡例ブロックを置いてもシートのネットリストは変わらない (電気的な意味を持たない作図要素だから)。 <sub>`a_legend_block_does_not_appear_in_the_netlist`</sub>
- 凡例ブロックを置いても、そのブロックについての検証指摘は出ず、他の指摘も増減しない。 <sub>`a_legend_block_raises_no_verification_diagnostic`</sub>
- 凡例ブロックを置いても部品表は変わらない (部品でもなく、電線の使用長も増やさない)。 <sub>`a_legend_block_does_not_change_the_bom`</sub>
- 凡例ブロックを置いても電線リストは変わらない (導体ではないから)。 <sub>`a_legend_block_does_not_change_the_wire_list`</sub>
- 配線が1本も無いシートでも、凡例ブロックは列見出しだけの表として出る。 <sub>`an_empty_sheet_has_only_the_header_row`</sub>
- 線色・線径・引き当てた品番が同じ配線は1行にまとまり、使用長は合算される。 <sub>`wires_of_the_same_colour_gauge_and_part_number_are_summed_into_one_row`</sub>
- 英語名と日本語名で書かれた同じ線色は同じ電線なので、1行にまとまり使用長も合算される。 <sub>`a_colour_written_in_english_and_in_japanese_makes_one_row`</sub>
- 凡例に出る色名は、同じシートの配線注記が印字する色名と同じになる。 <sub>`the_legend_prints_the_same_colour_name_as_the_wire_annotation`</sub>
- 行は線色順、同じ線色の中では線径順に並ぶ。 <sub>`rows_are_sorted_by_colour_then_gauge`</sub>
- 足し合わせると二進小数で誠実に表せない使用長も、桁の並んだ長い数字ではなく短い小数で表示される。 <sub>`a_summed_length_is_rounded_instead_of_showing_floating_point_noise`</sub>
- 電線品番表に無い組み合わせの配線は品番欄が空欄のままで、勝手に品番が作られることはない。 <sub>`an_unresolved_part_number_shows_as_blank`</sub>

### 線番採番

- 線番の確定は、印の指定があるときだけ付け外しされ、指定なしの線番変更では印が残る。各操作はundoで元に戻る。 <sub>`the_fixed_mark_is_set_kept_cleared_and_undone`</sub>
- 線番を消すと確定の印も外れ、undoで両方とも戻る。 <sub>`clearing_a_wire_number_removes_the_fixed_mark`</sub>
- 線番の無い配線を確定しようとすると拒否され、図面は何も変わらない。 <sub>`fixing_a_wire_without_a_number_is_refused`</sub>
- 確定の印がある線番は全振り直しでも変わらず、ほかのネットには配られない。 <sub>`a_marked_number_survives_renumbering_and_is_not_reused`</sub>
- 採番コマンドに確定として渡した線番は、その回は変わらず、ほかのネットにも配られない。 <sub>`a_number_passed_to_the_command_is_kept_and_not_reused`</sub>
- 同じ線番に確定の印がある2つのネットは、どちらもその線番のままになる。 <sub>`two_marked_nets_with_the_same_number_both_keep_it`</sub>
- 確定した線番と同じ番号を持つ印の無いネットは、振り直しでは、図面で先にあっても新しい番号になる。 <sub>`renumber_changes_an_unmarked_duplicate_of_a_marked_number`</sub>
- 追い番は書いてある番号を変えないので、確定した線番と同じ番号を持つ印の無いネットも、その番号のままになる。 <sub>`append_keeps_an_unmarked_duplicate_of_a_marked_number`</sub>
- 図面全体の振り直しでは、別のシートで確定した線番と同じ番号を持つ印の無いネットは、シートの順番に関係なく新しい番号になる。追い番では、どちらの番号も変わらない。 <sub>`an_unmarked_duplicate_of_a_number_marked_on_another_sheet_changes_only_when_renumbering`</sub>
- 同じネットラベルで2枚のシートにまたがるネットは、片方のシートで線番を確定していても、両方の配線が同じ線番のままになる。 <sub>`a_number_shared_through_a_net_label_stays_on_both_sheets`</sub>
- 確定したネットに後からつないだ番号の無い配線には、追い番でも振り直しでも確定の線番と印が付き、undoで両方とも外れる。 <sub>`an_unnumbered_wire_joined_to_a_marked_net_takes_the_number_and_the_mark`</sub>
- 別の番号を持つ配線を確定したネットにつなぐと、振り直しでは確定の線番と印が付く。追い番では、その配線の番号は変わらない。 <sub>`a_numbered_wire_joined_to_a_marked_net_changes_only_when_renumbering`</sub>
- 渡りでつないだ線番5と6の配線のうち6が確定のとき、追い番では6の側の番号の無い配線に6と確定の印が付き、undoで両方とも外れる。 <sub>`append_marks_a_wire_that_takes_a_marked_number_in_a_net_with_two_numbers`</sub>
- 渡りでつないだ2つの線番がどちらも確定なら、振り直しでも両方の番号が残り、ほかのネットには使われない。 <sub>`renumber_keeps_two_marked_numbers_of_a_jumpered_net`</sub>
- プレビューは1シートの採番で実際に書かれる内容と一致し、ほかのシートの線番と確定の印も同じように避ける。 <sub>`preview_matches_the_command_for_one_sheet`</sub>
- 採番コマンドは確定する線番の一覧を素のJSONで受け取り、省略もできる。 <sub>`the_renumber_command_reads_the_fixed_list_from_json`</sub>
- 追い番モードは線番の無いネットにだけ番号を振り、すでに線番を持つネットはそのまま残す。 <sub>`append_numbers_only_unnumbered_nets`</sub>
- 新しく振る番号は、図面ですでに使われている番号とは決して衝突しない。 <sub>`append_skips_numbers_already_in_use`</sub>
- 振り直しモードは数字の線番を全て捨て、開始番号から順に新しい連番を振り直す。 <sub>`renumber_reassigns_every_numeric_wire_number`</sub>
- 全振り直しは、数字ではない手動の番号 (例: "24V_1") も置き換える。 <sub>`renumber_replaces_a_typed_number_that_is_not_digits`</sub>
- 信号の名前のネットラベルが付いたネットには、ほかのネットと同じように線番が付き、電源の名前のネットには付かない。 <sub>`a_signal_label_does_not_stop_numbering_and_a_supply_label_does`</sub>
- 1つのネットに属する全ワイヤには、別々に描かれていても同じ線番が入る。 <sub>`every_wire_of_a_net_gets_the_same_number`</sub>
- 自動採番のundoは、線番が無かったワイヤも含めて全ての線番を元の状態へ戻す。 <sub>`undo_restores_previous_wire_numbers`</sub>
- 採番は上から下へ、同じ高さなら左から右へ進むため、同じ図面なら常に同じ線番になる。 <sub>`numbering_order_is_top_to_bottom_then_left_to_right`</sub>
- 開始番号は自由に指定でき、例えば2面目の盤を100番から始められる。 <sub>`numbering_starts_at_the_given_start_number`</sub>
- シートを指定しない採番はプロジェクトの全シートをシート順に処理し、番号は図面全体で重複しない。 <sub>`numbering_without_a_sheet_covers_the_whole_project`</sub>
- 線番は1本ずつ直接編集でき、undoで以前の値に戻る。 <sub>`set_wire_numbers_edits_one_wire_and_is_undoable`</sub>
- 採番コマンドは素のJSON ({"type":"renumber_wires","mode":"append","start":1}) で表現でき、AIやCLIから送れる。 <sub>`renumber_command_is_plain_json`</sub>
- コネクタ同士を結ぶ1本線ケーブルがあるシートで線番を振り直しても、配線は1, 2と飛ばずに番号が付く (配線の無い芯のネットは番号を使わない)。 <sub>`core_only_nets_take_no_wire_number`</sub>
- 2つの USB ポートの間の配線は接点のネットを4つ運ぶが線番は1つで、次の配線には次の番号が付く。 <sub>`a_usb_wire_between_two_ports_gets_one_wire_number`</sub>
- 渡りでつないだ端子は1つのネットなので、自動採番では両方の端子の配線に同じ線番が入る。 <sub>`jumpered_terminals_get_one_wire_number`</sub>
- 別々の2つのネットに同じ番号がある場合 (ネットを2つに分けた後など) も、追い番ではどちらの番号も変わりません。 <sub>`append_keeps_a_duplicate_number_on_two_nets`</sub>
- 振り直しでは、確定する線番に指定した番号が別々の2つのネットにある場合、どちらのネットもその番号のままになります。 <sub>`renumber_keeps_a_duplicate_fixed_number_on_both_nets`</sub>
- 別々の2つのネットに付いた同じ手書きの名前は、そのまま残る。 <sub>`a_hand_written_name_on_two_nets_is_left_alone`</sub>
- 確定する線番に入れていない手動の番号は、振り直しのプレビューに「変わる線番」として出る。 <sub>`preview_lists_a_number_that_is_not_fixed`</sub>
- 確定した線番はその配線に残り、ほかのネットには使われない。 <sub>`a_fixed_number_is_kept_and_not_reused`</sub>
- 振り直しのプレビューをしても、図面は変わらない。 <sub>`preview_changes_nothing`</sub>
- プレビューの内容を反映すると、プレビューに出たとおりの線番が書き込まれる。 <sub>`applying_the_preview_writes_the_previewed_numbers`</sub>
- 確定する線番が無ければ、プレビューは実際の振り直しと同じ結果になる。 <sub>`preview_without_fixed_numbers_matches_renumbering`</sub>
- 図面全体の採番では、配置比較用の複製シートの配線は変わらない。 <sub>`numbering_the_project_skips_layout_comparison_copies`</sub>
- 追い番では、ラベル名が5のネットが別にあっても、線番5のネットの番号は変わりません。ラベルのネットには空いている次の番号が付きます。 <sub>`append_keeps_a_number_that_is_the_label_of_another_net`</sub>
- 追い番では、渡りで1つのネットになった線番5と6の配線は、どちらも番号が変わりません。 <sub>`append_keeps_both_numbers_of_a_jumpered_net`</sub>
- 番号が2種類あるネットの番号の無い配線には、渡りを越えずに直接つながる配線の番号が付きます。 <sub>`append_gives_a_wire_the_number_of_its_own_side_of_a_jumper`</sub>
- 番号が2種類あるネットで、渡りを越えずにつながる配線に番号が無い配線は、番号が無いままになります。 <sub>`append_leaves_a_wire_empty_when_its_side_has_no_number`</sub>
- 追い番では、接続点で出会う線番5と6の配線は番号が変わらず、両方につながる番号の無い配線は空のままになります。 <sub>`append_leaves_an_ambiguous_wire_at_a_junction_empty`</sub>
- 追い番では、ネットラベルが付いたネットの配線に書いた番号は、ほかのネットには使いません。 <sub>`append_does_not_reuse_a_number_printed_on_a_labelled_net`</sub>
- 振り直しでは、線番5と6だった渡りのネットの配線すべてに、同じ新しい番号が付きます。 <sub>`renumber_gives_a_jumpered_net_one_new_number`</sub>
- 番号が2種類あるネットの追い番を元に戻すと、すべての配線が実行前の状態に戻ります。 <sub>`undo_restores_a_net_with_two_numbers`</sub>
- 追い番のプレビューには番号が付く配線だけが出て、番号のある配線は出ません。 <sub>`append_preview_never_lists_a_numbered_wire`</sub>
- 食い違いの一覧には、シートと、1つのネットで出会っている番号が出ます。 <sub>`conflicting_numbers_are_listed_per_sheet`</sub>
- どのネットの番号も1種類の図面では、食い違いは出ません。 <sub>`a_clean_drawing_has_no_conflicts`</sub>
- 存在しないシートの食い違いを調べると、空の一覧になります。 <sub>`conflicts_of_an_unknown_sheet_are_empty`</sub>
- 1枚のシートだけのプレビューでは、ほかのシートで使っている番号を避けた番号が出ます。 <sub>`preview_of_one_sheet_skips_numbers_used_on_other_sheets`</sub>
- 1枚のシートのプレビューを反映した図面は、そのシートを実際に採番した図面と同じになります。 <sub>`preview_of_one_sheet_matches_numbering_that_sheet`</sub>
- シートのプレビューでは、同じ回路である配置比較用の複製シートの番号は避けません。 <sub>`preview_of_one_sheet_ignores_its_own_layout_copy`</sub>
- 存在しないシートのプレビューは、空の一覧になります。 <sub>`preview_of_an_unknown_sheet_is_empty`</sub>

### wire_note

- 線径・線色・電線長がそろったワイヤには「0.75sq 白 0.4m」という注記が付く。 <sub>`note_shows_gauge_colour_and_length`</sub>
- 欠けている属性は注記から省かれ、長さの無いワイヤは「0.75sq 白」と書かれる。 <sub>`note_omits_missing_attributes`</sub>
- 線径も長さも無い黒の配線には注記を付けない (黒は既定の色で、全ての線に「黒」と書くと図面が埋まるため)。線径か長さのある黒の配線は色名も書く。 <sub>`a_plain_black_wire_gets_no_note`</sub>
- 帳票は標準の12色を日本語の色名で印字し、それ以外の保存された文字はそのまま印字する。 <sub>`reports_print_the_standard_colours_in_japanese`</sub>
- 線径も色も長さも無いワイヤには、空の注記ではなく注記そのものが付かない。 <sub>`wire_without_attributes_has_no_note`</sub>
- 色名は英字の大小と前後の空白を無視して照合される。知っている色は表示用の名前で、知らない色は入力のまま (ただし小文字にそろえて) 書かれる。 <sub>`colour_names_are_matched_ignoring_capitals_and_space`</sub>
- 横向きのワイヤの注記は配線の下に置かれ、上に出る線番とは反対側になる。 <sub>`horizontal_wire_note_sits_below_the_wire`</sub>
- 縦向きのワイヤの注記は配線の右に置かれ、左に出る線番とは反対側になる。 <sub>`vertical_wire_note_sits_right_of_the_wire`</sub>
- 注記はワイヤ1本ごとに付く(ネットごとに1回だけ描かれる線番とは違う)。 <sub>`each_wire_gets_its_own_note`</sub>
- 注記文字高を設定していないシートは、これまでどおり2.0mmの注記で描かれる。 <sub>`a_sheet_without_a_setting_keeps_the_default_note_height`</sub>
- シートの注記文字高を1.4mmにすると、配線注記はちょうどその高さで描かれる。 <sub>`the_sheet_setting_is_the_wire_note_height`</sub>
- 注記文字を小さくすると注記が配線に寄るので、5mm間隔で並ぶ配線でも読める余白が残る。 <sub>`smaller_annotation_text_moves_the_note_closer_to_the_wire`</sub>
- 英語で訳す線色は標準の線色だけで、利用者が「青」と入力した色は、つないで書くときも入力のまま表示する。 <sub>`a_colour_typed_in_japanese_is_not_translated`</sub>
- 折れ曲がったワイヤの注記は、いちばん長い直線部分に置かれて読みやすくなる。 <sub>`note_is_placed_on_the_longest_straight_run`</sub>

### 電線品番 (線色+線径の表)

- ワイヤの電線品番は、線色と線径からプロジェクトの電線品番表を引いて決まる。 <sub>`a_wire_takes_its_part_number_from_the_colour_and_gauge_table`</sub>
- 表に無い線色+線径の組み合わせは品番が空のままで、勝手に品番が作られることはない。 <sub>`an_unregistered_combination_stays_empty`</sub>
- ワイヤ自身に書かれた品番は表より優先されるので、手で決めた品番が表で上書きされることはない。 <sub>`a_part_number_written_on_the_wire_wins_over_the_table`</sub>
- 引き当ては線色の前後の空白と英字の大小を無視する。 <sub>`the_lookup_ignores_spaces_and_letter_case_in_the_colour`</sub>
- ワイヤの英語の色名と表の日本語の色名は同じ電線を指すので、日本語で書いた表がそのまま英語の色名の図面に効く。 <sub>`the_english_and_japanese_names_of_a_colour_mean_the_same_wire`</sub>
- 線色が空・線径が0のワイヤは引き当てない。 <sub>`a_wire_without_a_colour_or_a_gauge_is_not_looked_up`</sub>
- 同じ線色+線径の行が表に2つあるときは、先に書いた行が勝つ。 <sub>`the_first_row_wins_when_the_table_has_duplicates`</sub>
- 電線品番表はCSVで往復でき、線色・線径・品番・備考がそのまま戻る。 <sub>`the_wire_part_table_round_trips_through_csv`</sub>
- 見出し行の無いCSVもそのままデータとして読め、備考の列は省略できる。 <sub>`a_csv_without_a_header_row_and_without_the_note_column_is_read`</sub>
- 壊れたCSV (列数違い・線径が数値でない・品番が空) は拒否され、1行も取り込まれない。 <sub>`a_malformed_csv_is_refused`</sub>
- CSVの取り込みはCommandエンジンを通して表全体を置き換え、undo一発で元の表に戻る。 <sub>`importing_a_csv_replaces_the_table_and_undo_restores_it`</sub>
- 読めないCSVを取り込もうとしても、表は元のままである。 <sub>`a_csv_that_cannot_be_read_leaves_the_table_unchanged`</sub>
- 先頭にBOMが付くExcelの電線品番表CSVも、BOMが無いCSVと同じように読み込まれる。 <sub>`a_csv_starting_with_a_byte_order_mark_is_read_like_any_other`</sub>
- プロジェクトに未保存の行の一覧も、プロジェクトの表と同じ列のCSVに書き出せる。 <sub>`rows_that_are_not_in_a_project_are_written_as_the_same_csv`</sub>

### xref

- ゾーンアドレスは行の英字(上から)と列の数字(左から)を組み合わせた「B3」形式になる。 <sub>`zone_address_combines_row_letter_and_column_number`</sub>
- 図枠の外にある点は、無効なアドレスにはならず最も近いゾーンに丸められる。 <sub>`zone_address_clamps_points_outside_the_frame`</sub>
- 別々のシートに置かれた同名のネットラベルは、プロジェクト全体では1つのネットに統合される。 <sub>`same_named_labels_merge_into_one_project_net`</sub>
- ラベル名が違うネットは、シートを跨いでも統合されず別のネットのままになる。 <sub>`differently_named_labels_stay_separate_nets`</sub>
- 別々のシートにある接地の印 (ネット名を持つシンボル) は、プロジェクト全体でその名前の1つのネットになる。 <sub>`ground_marks_on_two_sheets_merge_into_one_project_net`</sub>
- あるシートの接地の印は、別のシートにある同じ名前の普通のネットラベルとつながる。 <sub>`a_ground_mark_joins_a_same_named_label_on_another_sheet`</sub>
- 別々のシートにある同じ値の電源の印は、その値の名前のプロジェクト全体の1つのネットになり、別のシートの同名のネットラベルともつながる。値が違えばつながらない。 <sub>`power_rails_join_across_sheets_by_value`</sub>
- ラベルの相手先は、他のシートにある同名ラベルの住所「/シート.ゾーン」になる。 <sub>`cross_reference_address_uses_slash_sheet_dot_zone`</sub>
- 相手側のシートのラベルからも元のシートが見えるので、双方に相手先が表示される。 <sub>`cross_reference_is_shown_on_both_sides`</sub>
- 同じネットが複数のシートに続くときは、相手先の住所が全て列挙される。 <sub>`multiple_counterparts_are_all_listed`</sub>
- 自分のシート内の所在は、同名ラベルが2つあっても相手先には出ない。 <sub>`own_sheet_is_excluded_from_counterparts`</sub>
- 他のシートに相手がいないラベルには、クロスリファレンスが一切表示されない。 <sub>`label_without_counterpart_shows_nothing`</sub>
- シートごとのクロスリファレンス表は、各ラベルのentity idを脇に描くテキストへ対応付ける。 <sub>`sheet_cross_reference_table_maps_labels_to_text`</sub>
- クロスリファレンスのテキストは、ラベル本文の右側に同じベースラインで並ぶ。 <sub>`cross_reference_text_sits_right_of_the_label`</sub>
- 注記文字高を小さくすると、クロスリファレンスも同じ比率でラベルに寄る。 <sub>`cross_reference_follows_the_annotation_text_height`</sub>
- クロスリファレンス表はプロジェクト全体のネット1本につき1行で、跨るシートとラベルの図面上の住所を並べる。 <sub>`cross_reference_table_lists_one_row_per_net_with_its_sites`</sub>
- クロスリファレンス表の列は ネット・線番・接続先・シート・所在 の5列。 <sub>`cross_reference_table_columns_are_net_wire_pins_sheets_sites`</sub>
- 2枚の違うシートに描かれた参照記号は相互に参照し合う: それぞれのインスタンスにもう一方のシートの住所が出る。 <sub>`a_designator_on_two_sheets_cross_references_each_other`</sub>
- 1枚のシートにしか描かれていない参照記号には、クロスリファレンスが一切付かない。 <sub>`a_designator_on_a_single_sheet_has_no_cross_reference`</sub>
- 接点を従えたリレーのコイルと、その接点は、デバイス単位のクロスリファレンスの対象から外れる(コイル⇔接点クロスリファレンスが既に互いの所在を書いているため)。 <sub>`a_relay_coil_and_its_contact_are_skipped_by_the_device_cross_reference`</sub>
- 接点をどこにも持たないコイルにはコイル⇔接点クロスリファレンスが何も描かないので、そういうコイルだけの参照記号には普通のデバイス単位クロスリファレンスが付く (G13)。 <sub>`a_contactless_coil_on_two_sheets_still_gets_a_device_cross_reference`</sub>
- シートごとのデバイスXRef表は、各シンボルのentity idを脇に描くテキストへ対応付ける。 <sub>`sheet_device_cross_reference_table_maps_symbols_to_text`</sub>
- 3枚のシートに跨る参照記号は、シート順で並んだ他シート全部の住所を1行に並べる。 <sub>`a_designator_on_three_sheets_lists_every_other_sheet`</sub>
- デバイスXRefのテキストはシンボル外形の右側、参照記号のラベルと同じ高さに置かれる。 <sub>`device_cross_reference_text_sits_right_of_the_outline`</sub>
- 参照記号のラベルがシンボルの外形より横に長いときは、デバイスXRefはその右まで下がるので、ラベルと重ならない。 <sub>`device_cross_reference_clears_a_designator_label_wider_than_the_symbol`</sub>
- 2枚のシートでラベル USB_MIC が付いたポートのネットは、シートを跨いで接点ごとに統合され、別の接点とは統合されない。3本目の配線の点付きラベル USB_MIC.D+ は D+ にだけ繋がる。 <sub>`port_nets_merge_contact_by_contact_across_sheets`</sub>
- 別々のシートの普通の配線に付けた J7.2 は1つのネットにまとまる。J7 というラベルのポートを持つ3枚目のシートがあり、その接点に2が無くても同じ。 <sub>`a_dotted_label_joins_across_sheets_when_the_prefix_port_has_no_such_contact`</sub>
- シート名の書き方では、タグ付きラベルの文字は同名ラベルを持つ他のシートの名前になる。1枚ならその名前、2枚なら「・」でつなぎ、3枚以上は先頭2枚のあとに「他」。 <sub>`sheet_name_destinations_list_up_to_two_then_other`</sub>
- 他のシートに同名ラベルが無いタグ付きラベルには行き先が無く、旗には名前だけが出る。 <sub>`a_tag_with_no_other_sheet_has_no_destination`</sub>
- 同名ラベルを2つ持つシートの名前は1回だけ並び、シート名が空ならシート番号を使う。 <sub>`a_sheet_is_named_once_and_a_blank_name_uses_its_number`</sub>
- ラベル自身の tag_dest は、どちらの書き方でも自動の行き先に代わって使われ (他のシートに同名が無くても)、空白なら自動になる。 <sub>`tag_dest_replaces_the_automatic_destination`</sub>
- タグの無いラベルは、どちらの書き方でもゾーン住所のままで、タグの無いラベルの tag_dest は無視される。 <sub>`untagged_labels_keep_the_zone_address`</sub>
- ゾーン住所の書き方は寸法計算へ自動の行き先を渡さず、シート名の書き方はラベル名ごとに渡す。 <sub>`automatic_destinations_for_measuring_follow_the_style`</sub>
- 相互参照を出さない設定のシートでは、他のシートに同名のラベルがあっても、どのラベルの脇にも住所が出ない。 <sub>`a_sheet_without_cross_references_shows_no_label_address`</sub>
- 相互参照を出さないシートでも、タグ付きラベルが自分の tag_dest に書いた行き先は出る。自動の行き先は出ない。 <sub>`no_cross_references_keeps_only_a_labels_own_destination`</sub>
- あるシートで相互参照を出さなくしても、他のシートはそのまま。他のシートからは、そのシートのラベルを行き先として数える。 <sub>`hiding_cross_references_on_one_sheet_leaves_the_others_alone`</sub>
- 相互参照を出さないシートでは、別のシートにもある参照記号に住所が付かない。もう一方のシートには従来どおり付く。 <sub>`a_sheet_without_cross_references_shows_no_device_address`</sub>
- 同じ参照記号の部分表示は、1つの部品を分けて描いたものであって参照記号の繰り返しではないので、お互いの場所の表記 (/2.B3 など) を出さない。 <sub>`views_show_no_location_text`</sub>
- プロジェクトのネットリストは、すべての部分表示のピンを共通の1つの参照記号の下に並べ、ラベルでシートをまたいでつながるネットは1つのままになる。 <sub>`the_project_netlist_joins_the_pins_of_all_views_under_one_reference`</sub>
- プロジェクト全体のネットリストには、配置比較用の複製シートは含まれない。 <sub>`the_project_netlist_skips_layout_comparison_copies`</sub>
- 複製シートのラベルは、同じラベルの所在として重ねて数えない。 <sub>`label_places_skip_layout_comparison_copies`</sub>
- 複製シートには元のシートと同じ相手先が表示され、元のシートは相手先にならない。 <sub>`a_copy_sheet_shows_the_cross_references_of_its_original`</sub>
- クロスリファレンス表では、端子番号を振り直した端子が新しい端子番号で書かれる。 <sub>`the_cross_reference_table_uses_renumbered_terminal_numbers`</sub>
- クロスリファレンス表の接続先と線番は、番号の順に並ぶ (R2はR10より前、2は10より前)。 <sub>`the_cross_reference_table_lists_pins_and_numbers_in_number_order`</sub>
- クロスリファレンス表の接続先には部品だけを並べ、参照記号の無い電源の印は載せない。 <sub>`the_cross_reference_table_leaves_out_power_rail_marks`</sub>
- ネット名を表す印には、同梱の電源の印とユーザーが作った接地の印が含まれ、ふつうの部品は含まれない。 <sub>`net_marks_include_marks_made_by_the_user`</sub>
- 同じラベルの所在は、ゾーンの列を数の大きさで比べて並ぶので、2列目は10列目より前になる。 <sub>`label_places_are_ordered_by_zone_number`</sub>
- 同じゾーンにある同じラベルの所在は、内部のidに関係なく、上から下、同じ高さなら左から右の順に並ぶ。 <sub>`label_places_in_one_zone_are_ordered_by_position`</sub>
- 同じ参照記号の機器の所在も同じ順に並ぶ。ゾーンの列は数の大きさで、同じゾーンの中では位置で比べる。 <sub>`device_places_are_ordered_by_zone_number_and_position`</sub>
- プロジェクト全体のネットリストでも、1つのネットのラベルの所在はゾーンの列を数の大きさで比べて並ぶ。ラベル名が複数あるネットでも同じ。 <sub>`net_places_are_ordered_by_zone_number_across_label_names`</sub>
- 尺度1:5の盤レイアウトシートでは、点のゾーンは実寸ではなく用紙上の位置で決まる。 <sub>`zones_follow_the_scale_of_a_panel_sheet`</sub>

### cable_across_sheets

- ほかのシートへ行く芯の両側の配線には、自動採番で同じ線番を付け、検証はそれを重複として指摘しません。 <sub>`numbering_follows_a_core_to_another_sheet`</sub>
- 追い番は、芯でつながるほかのシートの配線にある線番を使います。 <sub>`append_numbering_takes_the_number_of_the_other_sheet`</sub>
- 線番を手で付けると、芯でつながるほかのシートの配線にも付き、元に戻すと両方が戻ります。 <sub>`a_manual_number_reaches_the_other_sheet`</sub>
- 線番の無い配線には、芯でつながるほかのシートの配線の線番を表示します。 <sub>`a_blank_wire_prints_the_number_of_the_other_sheet`</sub>
- シミュレーションと検証は、どのシートを表示していても、芯をほかのシートの部品までたどります。 <sub>`the_calculation_follows_cores_to_another_sheet`</sub>
- 1枚のシートの検証でも、ほかのシートの芯がつながる端子を未接続として指摘しません。 <sub>`a_pin_reached_from_another_sheet_is_connected`</sub>
- 3枚目のシートに描いたケーブルは、ほかの2枚のシートの部品どうしをつなぎます。 <sub>`both_ends_may_be_on_other_sheets`</sub>
- ほかのシートの部品を削除すると、芯の行き先がないことを指摘し、元に戻すと図面は完全に戻ります。 <sub>`deleting_the_far_part_is_reported`</sub>
- ほかのシートの部品にないピンや接点を指す芯は、指摘して、何ともつなぎません。 <sub>`a_far_contact_that_does_not_exist_is_reported`</sub>
- 配置を比較しても、ほかのシートへ行く芯は残ります。複製のシートで指摘せず、採用しても行き先は変わりません。 <sub>`a_layout_proposal_keeps_cores_to_other_sheets`</sub>
- どの帳票でも、ほかのシートへ行く芯は1回だけ数えます。電線リストは芯1本につき1行で、端子の行き先も重なりません。 <sub>`reports_count_a_core_across_sheets_once`</sub>
- 1つの図の中で同じ芯を2本の配線に使うと、指摘します。 <sub>`a_core_used_twice_in_one_drawing_is_reported`</sub>
- ケーブルを複数の図で描いていても、ケーブル一覧の使用芯数は、配線が残っている芯だけを数えます。 <sub>`the_cable_list_counts_only_connected_cores`</sub>
- 芯がシートをまたいでも、プロジェクトのネットリストで同じ端子が2つのネットに入ることはありません。 <sub>`a_pin_is_in_one_net_only`</sub>
- 配線のない部品どうしを別のシートのケーブルだけでつないでも、検証は両方の端子を接続済みとします。 <sub>`unwired_parts_joined_from_a_third_sheet_are_connected`</sub>
- 交流の計算は、芯をほかのシートの負荷までたどり、芯ごとの太さで許容電流を判定します。 <sub>`the_ac_calculation_follows_cores_to_another_sheet`</sub>
- ケーブルの追加と芯の表の指定を1回の操作で行うと、元に戻す・やり直すも1回で済み、図面は完全に戻ります。 <sub>`adding_a_cable_with_its_core_table_is_one_step`</sub>
- シートを複製しても、写しのケーブルはほかのシートの部品へつながりません。つながっていない端は検証で指摘します。 <sub>`a_duplicated_sheet_does_not_reach_the_same_far_part`</sub>
- 複製したシートのケーブルは、ほかのシートへの端が未接続のままでも編集できます。 <sub>`the_cable_of_a_duplicated_sheet_stays_editable`</sub>
- ほかのシートの部品を含めずにケーブルを貼り付けると、その端は未接続になり、元の回路とはつながりません。 <sub>`a_pasted_cable_does_not_reach_the_same_far_part`</sub>

### cable_devices

- 参照記号のあるケーブルを追加すると、型番・芯数・長さを持つケーブルのデバイスができる。 <sub>`a_new_cable_gets_a_device`</sub>
- 参照記号の無いケーブルには、デバイスができない。 <sub>`a_cable_without_a_reference_has_no_device`</sub>
- 参照記号と内容が同じで、使う芯が違う2つの図は、1本のケーブルになる。 <sub>`drawings_with_different_cores_are_one_cable`</sub>
- 同じ芯を2回使う図は別のケーブルのままになり、検証はそれぞれの図に警告を出す。 <sub>`a_core_used_twice_is_never_merged_and_is_reported`</sub>
- 1つの図の型番を変えると、そのケーブルのすべての図が変わる。元に戻すと、すべて戻る。 <sub>`data_edits_reach_every_drawing_and_undo_exactly`</sub>
- ケーブルの図が1つだけのとき、参照記号を変えるとデバイスの参照記号が変わる。 <sub>`renaming_a_lone_drawing_renames_the_device`</sub>
- 2つある図の片方の参照記号を変えると別のケーブルになり、戻すとまた1本になる。 <sub>`renaming_one_drawing_splits_and_joins`</sub>
- 最後の図を削除するとケーブルのデバイスも削除され、元に戻すと元のとおりに戻る。 <sub>`the_device_goes_with_its_last_drawing`</sub>
- ケーブルのデバイスの参照記号を変えると、すべての図の参照記号が変わる。 <sub>`renaming_the_device_renames_the_drawings`</sub>
- 芯の表を設定すると、描いてある芯の色と線径、ケーブルの芯数が表のとおりになる。 <sub>`the_core_table_gives_the_colours`</sub>
- 空の芯の表を設定すると、描いてある芯を集めた表に戻る。 <sub>`an_empty_core_table_is_collected_from_the_drawings`</sub>
- 芯の表に無い芯は、図面に残したまま検証で指摘する。 <sub>`a_core_outside_the_table_is_reported_and_kept`</sub>
- 芯の呼びが空欄か重複している芯の表は、受け付けない。 <sub>`a_core_table_needs_unique_names`</sub>
- 1本線のケーブルの芯に行き先を設定でき、両端を省くと芯が空きになる。 <sub>`a_core_of_a_single_line_cable_is_assigned_and_freed`</sub>
- 既存のケーブルと同じ参照記号で追加すると、そのケーブルの続きになり、使っていない芯が割り当たる。 <sub>`adding_a_cable_with_an_existing_reference_takes_the_unused_cores`</sub>
- ドレイン線の芯は、芯数に数えない。 <sub>`the_drain_core_is_not_counted`</sub>
- シートを複製すると、同じ参照記号と芯の表を持つ、もう1本のケーブルになる。 <sub>`duplicating_a_sheet_copies_the_cable`</sub>
- 整え案のシートの図は同じケーブルを指し、内容を変えても元のケーブルは変わらない。 <sub>`a_variant_sheet_never_changes_the_cable`</sub>
- マクロにはケーブルのデバイスを保存せず、挿入すると新しい参照記号の新しいケーブルになる。 <sub>`a_macro_inserts_a_new_cable`</sub>
- 保存して開き直しても、ケーブルのデバイスは変わらない。 <sub>`a_reopened_drawing_keeps_the_devices`</sub>
- 以前の形式の図面を開くと、ケーブルの図は内容を変えずにデバイスへ結び付く。 <sub>`an_older_drawing_keeps_every_cable`</sub>
- 以前の図面を開くと、1本のケーブルの図はまとめ、同じ芯を使う図は分けたままにして、内容を知らせる。 <sub>`an_older_drawing_reports_what_was_merged`</sub>
- 1本線のケーブルの芯はほかのシートの部品へ行けて、両方のピンは同じネットになる。 <sub>`a_core_across_sheets_joins_the_two_pins_into_one_net`</sub>
- ほかのシートへ行く芯は、接続の一覧に1つの接続として出る。 <sub>`a_core_across_sheets_is_one_connection`</sub>
- ケーブル一覧はほかのシートの部品を行き先に挙げ、検証は外れた端や未接続のピンを指摘しない。 <sub>`a_core_across_sheets_is_not_reported_as_loose`</sub>
- 2つの図で描いたケーブルは、ケーブル一覧で1行になり、部品表の長さは1回だけ数える。 <sub>`a_cable_drawn_twice_is_one_report_row`</sub>
- 部品DBはケーブル部品の芯の表を保存する。表を指定せずに登録し直すと残り、空の表を指定すると削除される。 <sub>`a_cable_part_keeps_its_core_table`</sub>
- 芯の表ができる前の部品DBは、部品を保ったまま開ける。更新する前のデータベースの写しは、隣に残る。 <sub>`an_older_parts_database_gains_the_core_table`</sub>
- 同じ参照記号で貼り付けた図の写しは別のケーブルになり、芯の表を引き継ぐ。 <sub>`a_pasted_copy_is_another_cable`</sub>
- 同じ参照記号のケーブルがある以前の図面を開いても、ケーブルは無くならず、別のものがまとまることもありません。保存すると元のファイルの写しが残り、開き直しても変わりません。 <sub>`an_older_file_is_converted_safely`</sub>
- ケーブルと部品の参照記号が同じでも、盤の外形は部品のデバイスに結び付いたままです。 <sub>`a_cable_with_the_reference_of_a_part_keeps_the_panel_link`</sub>
- ケーブルをどう編集しても図とデバイスは一致し、すべて元に戻すと最初の状態に戻る。 <sub>`random_cable_edits_stay_consistent_and_undo_exactly`</sub>
- 芯の表で芯ごとの線径を指定すると、その芯の接続はその線径になる。 <sub>`a_core_size_reaches_its_connection`</sub>

### connection_data

- 接続1件に長さと端末処理を記録でき、元に戻すと取り消されます。 <sub>`length_and_treatment_are_recorded_per_connection`</sub>
- 部品を移動して配線を描き直しても、記録した内容は同じ接続に残ります。 <sub>`data_stays_when_a_part_moves_and_the_wire_is_redrawn`</sub>
- 配線を2本に分けても、記録した内容は同じ接続に残ります。 <sub>`data_stays_when_the_wire_is_split`</sub>
- 端子台の端子番号を振り直しても、記録した内容は同じ接続に残ります。 <sub>`data_stays_when_terminals_are_renumbered`</sub>
- デバイスの名前を変えてFromとToが入れ替わっても、端末処理は同じ端子に残ります。 <sub>`data_stays_with_its_terminals_when_a_device_is_renamed`</sub>
- 部品を配線と一緒に左右反転しても、記録した内容は同じ接続に残ります。 <sub>`data_stays_when_the_drawing_is_rotated`</sub>
- 接続がなくなると、データは接続がないデータとして残り、他の接続には移りません。 <sub>`data_of_a_removed_connection_is_kept_and_not_given_to_another`</sub>
- 同じ2つの端子をもう一度接続すると、記録した内容が再び表示されます。 <sub>`data_applies_again_when_the_same_terminals_are_connected_again`</sub>
- 接続がないデータの削除は、そのデータだけを削除し、元に戻すと復元されます。 <sub>`pruning_removes_only_the_data_without_a_connection`</sub>
- 接続がないデータがないときに削除しても何も変わらず、元に戻す操作も増えません。 <sub>`pruning_without_orphans_does_nothing`</sub>
- つながっていない2つの端子には、データを記録できません。 <sub>`data_for_terminals_without_a_connection_is_refused`</sub>
- 0以下の長さやストリップ長は受け付けず、何も変わりません。 <sub>`a_length_that_is_not_above_zero_is_refused`</sub>
- 接続の指定は端子の順が逆でもよく、端末処理はそれぞれの端子に付きます。 <sub>`a_key_given_in_the_other_order_keeps_each_treatment_on_its_terminal`</sub>
- 長さを書き込んでも、記録済みの端末処理は残ります。 <sub>`writing_lengths_keeps_the_treatments`</sub>
- シートを複製すると記録した内容も複製先に入り、元に戻すと複製先と一緒に削除されます。 <sub>`duplicating_a_sheet_copies_the_data`</sub>
- 接続した部品をコピーして貼り付けると、記録した内容も貼り付けた接続に入ります。 <sub>`pasting_copies_the_data_to_the_pasted_connection`</sub>
- 接続の片方だけを貼り付けたときは、データは貼り付けられません。 <sub>`pasting_one_end_of_a_connection_leaves_no_data_behind`</sub>
- 電線リストは記録した長さを印字し、1本の配線の接続では配線の長さも同じ値になります。 <sub>`a_single_wire_connection_and_its_wire_hold_the_same_length`</sub>
- 記録した長さを削除すると1本の配線の長さも削除され、元に戻すと両方が復元されます。 <sub>`removing_a_recorded_length_also_removes_it_from_the_wire`</sub>
- 接続の鍵を指定して長さを空で書き込むと、配線に入力した長さを削除します。 <sub>`an_empty_length_written_by_key_removes_the_wire_length`</sub>
- 端子台の段数を変更しても、記録した内容は同じ接続に残り、元に戻すと図面は完全に元どおりになります。 <sub>`changing_the_levels_of_a_strip_keeps_the_data`</sub>
- 記録した内容を削除しても、後から配線に入力した別の長さは削除されません。 <sub>`deleting_a_record_keeps_a_different_length_of_the_wire`</sub>
- 配線を別の端子へ移しながら長さを変更しても、元の接続のデータの長さは変わりません。 <sub>`a_wire_moved_to_another_terminal_does_not_change_the_old_record`</sub>
- 同じ端子を描いた別のシンボルを指定して書き込んでも、記録は増えず、その接続の内容を置き換えます。 <sub>`a_terminal_drawn_twice_keeps_one_record`</sub>
- 1本の配線が端子を通り抜けるとき、部品表は前後の接続に記録した長さを合計します。 <sub>`lengths_of_connections_that_share_a_wire_are_added`</sub>
- 1本の配線の一部にあたる接続に長さを記録しても、配線全体に入力した長さは部品表で変わりません。 <sub>`a_recorded_part_does_not_replace_the_length_of_the_whole_wire`</sub>
- 図面は、記録した長さを、その接続で一番長い配線に1回だけ書き、画面用の一覧も同じ配線を示します。 <sub>`the_drawing_prints_the_recorded_length_once`</sub>
- シートを複製しても、接続がないデータは複製されません。 <sub>`duplicating_a_sheet_leaves_data_without_a_connection_behind`</sub>
- 配線の長さを変更すると、接続の長さも同じ値に変わります。 <sub>`editing_the_wire_length_updates_the_connection`</sub>
- 接続のデータがない図面は、電線リストと部品表の長さがこれまでと変わりません。 <sub>`wire_lengths_of_a_drawing_without_data_are_unchanged`</sub>
- 2本の配線にまたがる接続の長さは、部品表の電線の長さに合計されます。 <sub>`the_parts_list_counts_a_recorded_length_over_two_wires`</sub>
- 端末処理があると、電線リストにFromとToの端末処理の列が追加されます。 <sub>`the_wire_list_shows_the_end_treatments`</sub>
- 線径と端子の種類に合う最初のルールが端末処理を提案し、記録した端末処理があればそちらを使います。 <sub>`a_rule_proposes_a_treatment_until_one_is_recorded`</sub>
- 線径のない配線には、線径を指定したルールを適用しません。 <sub>`a_rule_with_a_size_range_does_not_apply_to_a_wire_without_a_size`</sub>
- 線径の範囲が逆順や負の値のルールは受け付けません。 <sub>`a_rule_with_a_broken_size_range_is_refused`</sub>
- 1つの端子に配線を集めると、その端子の接続の本数を数えます。 <sub>`more_wires_than_the_part_allows_are_reported`</sub>
- 部品の端子に接続できる線径より太い配線は、指摘されます。 <sub>`a_thicker_wire_than_the_part_allows_is_reported`</sub>
- 本数の登録がない端子に3本接続すると、判定はせずにお知らせを表示します。 <sub>`three_wires_without_capacity_data_are_only_announced`</sub>
- 接続がないデータは、図面の検証が1件の指摘にまとめて知らせます。 <sub>`the_check_reports_data_without_a_connection`</sub>
- 保存した図面を開くと、接続のデータと端末処理のルールはそのままです。 <sub>`saving_and_opening_keeps_the_data`</sub>
- 前の形式の図面は、接続のデータがない状態で開き、電線リストは変わりません。 <sub>`an_older_drawing_opens_without_data`</sub>
- 図面と接続のデータの編集を自動で多数作っても、断った編集は何も変えず、元に戻す・やり直すは完全に一致し、保存して開いた図面は同じになります。 <sub>`generated_connection_edits_are_exact`</sub>
- 2本の配線にまたがる接続に記録した長さは、回路の計算に使います。 <sub>`the_calculation_uses_a_recorded_length_over_two_wires`</sub>

### derived_cost

- 計測用: 複数シートの大きい図面で、1回の編集のあとに作り直す値 (ネット、線番、帳票、検証) の時間を測る。 <sub>`measure_the_work_repeated_after_an_edit`</sub>

### device_aspects

- 既定の形式では、機能と位置を入力しても図面の参照記号は変わりません。 <sub>`plain_style_prints_the_reference_only`</sub>
- 「機能と位置を付ける」に変更すると参照記号が入力済みの機能と位置を付けた表示になり、元に戻すと元の内容になります。 <sub>`the_aspect_style_rewrites_every_reference_and_undoes`</sub>
- 「機能と位置を付ける」の形式で位置を変更すると、参照記号と計算ケースの指定も変わります。 <sub>`a_new_location_is_printed_and_followed_by_study_cases`</sub>
- 「機能と位置を付ける」の形式では、記号の無い参照記号で同じ参照記号のデバイスに入り、記号付きの文字は機能と位置に分けて読みます。 <sub>`typed_references_are_read_in_the_aspect_style`</sub>
- 新しい部品の番号は、機能と位置に関係なく、すべての参照記号の次の番号になります。 <sub>`numbering_counts_references_with_aspects`</sub>
- 位置が違えば同じ参照記号を使用でき、機能・位置・参照記号がすべて同じデバイスは作成できません。 <sub>`the_identity_of_a_device_is_the_triple`</sub>
- 機能と位置に =、+、- を含む文字は入力できません。 <sub>`signs_are_refused_in_function_and_location`</sub>
- 参照記号だけでは区別できないデバイスがある間は、「参照記号だけ」に変更できません。 <sub>`plain_style_is_refused_while_references_repeat`</sub>
- 位置の違う同じ参照記号のリレーは、接点表と部品表の台数が分かれ、重複の指摘も出ません。 <sub>`devices_in_two_locations_are_never_merged`</sub>
- 「日本の慣用」では、新しい電磁接触器・リレー・遮断器・表示灯の接頭文字が MC・CR・MCCB・PL になり、配置済みの部品は変わりません。 <sub>`the_japanese_prefix_set_numbers_new_parts_only`</sub>
- 複数のデバイスの位置をまとめて変更する操作は、1回で元に戻せます。 <sub>`several_devices_change_in_one_step`</sub>
- 「機能と位置を付ける」の図面は、保存した内容のまま開きます。 <sub>`an_aspect_project_reloads_unchanged`</sub>
- 参照記号がK1の部品が2つの位置にあるとき、K1と入力した新しい接点は、どちらにも黙って入らず、位置の無い別の部品になる。 <sub>`an_ambiguous_reference_never_joins_a_device_by_chance`</sub>
- 帳票に出る「+MP2-K1」をそのまま入力するとその部品に入り、図面の表示は参照記号だけのままになる。 <sub>`a_name_copied_from_a_report_finds_the_device`</sub>
- K1が2つの位置にあるときに接点だけをK1へ移すと、機能と位置の指定を求める。指定すると1回の操作で移る。 <sub>`moving_a_contact_to_an_ambiguous_reference_needs_the_location`</sub>
- 接点だけを、使われていない参照記号と位置へ移すと、その機能と位置を持つ部品が同じ操作で作られる。 <sub>`moving_a_contact_to_a_new_location_is_one_step`</sub>
- 複写したリレーは元の位置を引き継ぎ、位置の違うK1を2台まとめて複写しても2台のままになる。 <sub>`copies_keep_the_location_of_the_original`</sub>
- 別の位置に2台目のK1ができると、盤の部品、PLC割付、相手のコネクタ、計算ケースは、元のK1を「+MP1-K1」で指し続ける。1台に戻ると「K1」に戻る。 <sub>`what_points_at_a_device_by_name_keeps_pointing_at_it`</sub>
- 2台のK1の位置を1回の操作で入れ替えても、計算ケースと盤の部品は、それぞれ元のリレーを指す。 <sub>`swapping_two_locations_keeps_every_pointer_on_its_own_device`</sub>
- 参照記号が同じで位置の違う嵌合コネクタのあるシートを複製すると、複製したコネクタは、同じ位置の複製した相手と組になる。 <sub>`copied_connectors_pair_with_the_copied_partner`</sub>
- 位置の違う同じ参照記号の接点は、コイルが無くても、ほかの部品の追加や削除で1つのデバイスにまとまらない。 <sub>`contacts_in_two_locations_are_not_joined_by_later_edits`</sub>
- 2つのシンボルで描いた端子台の端子台表は、同じ参照記号の端子台が別の位置にあると、位置を付けた名前になる。 <sub>`a_strip_drawn_with_two_symbols_is_named_by_its_location`</sub>

### device_edit

- デバイスの参照記号を変えると、全シートのシンボルの参照記号が1回の操作で変わり、元に戻すと元の内容になります。 <sub>`renaming_a_device_rewrites_every_symbol`</sub>
- 参照記号の変更は、盤の部品、PLC割付、嵌合相手、計算ケースの指定にも反映します。 <sub>`a_rename_follows_the_references_elsewhere`</sub>
- ほかのデバイスが使う参照記号への変更は断り、何も変えません。 <sub>`a_used_reference_is_refused`</sub>
- 参照記号を空にする変更は断ります。 <sub>`an_empty_reference_is_refused`</sub>
- 型番を変えると、型番を持っていたシンボルの値が新しい型番になります。 <sub>`a_new_part_number_is_written_on_the_symbols`</sub>
- このシンボルだけを別のデバイスへ移すと、空いた接点と移った先の型番になり、ほかのシンボルは変わりません。 <sub>`a_contact_moves_to_another_device`</sub>
- 移った先に空いた接点が無いときは断り、何も変えません。 <sub>`a_full_device_refuses_the_contact`</sub>
- 使っていない参照記号へ移すと、新しいデバイスになります。 <sub>`moving_to_an_unused_reference_makes_a_device`</sub>
- 1つのデバイスを分け合えない部品は、使用中の参照記号へ移せません。 <sub>`a_part_cannot_move_onto_an_unrelated_device`</sub>
- 参照記号の無いシンボルを置くと、プロジェクト全体で次の番号が付きます。 <sub>`a_symbol_without_a_reference_is_numbered_over_the_project`</sub>
- 振り直しは上から下の順に番号を付け、確定した参照記号とその番号は使いません。元に戻すと全部戻ります。 <sub>`renumbering_skips_fixed_references`</sub>
- 振り直しでは、2つのデバイスの参照記号を入れ替えられます。 <sub>`renumbering_can_swap_references`</sub>
- 一覧は、確定した参照記号や別の行と重なる変更後を示し、そのままでは実行できません。 <sub>`a_colliding_override_is_marked_and_refused`</sub>
- 選んだ部品だけを振り直すと、ほかの部品は変わらず、その番号は使いません。 <sub>`renumbering_a_selection_avoids_the_other_numbers`</sub>
- 対象のシートに部品が無ければ、一覧は空です。 <sub>`a_sheet_without_parts_has_no_rows`</sub>
- 参照記号が重複した旧形式の図面は変えずに開き、検証で device.tag_duplicate を示し、どちらかを改名できます。 <sub>`an_old_duplicate_is_reported_and_can_be_renamed`</sub>
- エージェントの変更をまとめて戻すと、改名したデバイスは元の参照記号に戻ります。 <sub>`reverting_a_turn_restores_the_reference`</sub>
- 参照記号の無いシンボルに付ける番号は、同じ編集の後ろのコマンドが指定する参照記号とも重なりません。 <sub>`a_new_number_avoids_the_references_of_the_same_edit`</sub>
- 比較用のシートに参照記号の無いシンボルを続けて置くと、別々の番号が付きます。 <sub>`numbers_on_a_comparison_sheet_do_not_repeat`</sub>
- シートを複製すると、番号の無い参照記号と、同じ文字で始まる番号付きの参照記号の写しは、別々の参照記号になります。 <sub>`a_copied_sheet_keeps_bare_and_numbered_references_apart`</sub>
- 嵌合するコネクタの型番を変えても、相手側の別の型番は変わりません。 <sub>`a_new_part_number_keeps_a_different_value`</sub>
- 型番の無いデバイスへ接点を移しても、元のデバイスの型番は持ち込みません。 <sub>`a_moved_contact_leaves_the_old_part_number`</sub>
- 後の編集が元の参照記号を別のデバイスに使っていれば、エージェントの変更は戻さず、何も変えません。 <sub>`a_turn_is_not_reverted_onto_a_used_reference`</sub>
- 開始番号が上限でも、デバイスごとに別の番号が付きます。 <sub>`the_largest_start_number_does_not_repeat`</sub>
- 1つのデバイスを分け合える相手でも、使用中の参照記号への改名は断り、2つのデバイスをまとめません。 <sub>`a_rename_never_joins_two_devices`</sub>
- 比較用のシートだけで使う参照記号は、通常のシートの部品に付けられます。 <sub>`a_comparison_sheet_does_not_hold_a_reference`</sub>
- デバイスの型番を変えたときと、シンボルを別のデバイスへ移したときは、前の部品の定格を残しません。元に戻すと戻ります。 <sub>`ratings_of_the_old_part_do_not_stay_on_another_part`</sub>

### device_functions

- 前の形式の図面を開くと、接点表に出ていた番号が接点の端子番号になり、電線リストにも印字されます。 <sub>`a_drawing_of_the_previous_format_gets_the_numbers_of_its_contact_table`</sub>
- 開いたことで印字する番号が変わったリレーを、要確認の項目として知らせます。知らせは変換した1回だけです。 <sub>`opening_an_old_drawing_tells_which_numbers_changed`</sub>
- 印字する番号が変わるので、変換した図面の最初の保存で、前の形式のファイルを別の名前で残します。 <sub>`the_first_save_keeps_the_file_of_the_previous_format`</sub>
- 開いて保存して開き直しても、端子番号は毎回同じです。 <sub>`a_converted_drawing_reopens_unchanged`</sub>
- 接点構成のあるリレーが無い図面では、知らせは出ません。 <sub>`a_drawing_without_configured_relays_gives_no_notice`</sub>
- リレーを含むマクロを挿入すると、別のリレーとして端子番号が付きます。元のリレーの番号は変わりません。 <sub>`a_macro_inserts_a_relay_with_its_own_terminals`</sub>
- テンプレートのリレーにも端子番号が付き、空の図面に適用すると毎回同じ番号になります。 <sub>`a_template_draws_a_relay_with_terminals`</sub>
- リレーの参照記号を1つずつ変えても、最後は元と同じ端子番号になります。 <sub>`renaming_a_relay_symbol_by_symbol_keeps_the_terminals`</sub>
- コイルより先に描いた接点は、コイルを描くとその機器に入ります。抜けた接点の極は、次の接点が使えます。 <sub>`joining_and_leaving_a_relay_takes_and_frees_a_pole`</sub>
- KiCadへ書き出して読み込み直しても、どの接点の端子番号も同じです。 <sub>`a_kicad_round_trip_keeps_the_terminals`</sub>
- DXFへ書き出して読み込み直しても、どの接点の端子番号も同じです。 <sub>`a_dxf_round_trip_keeps_the_terminals`</sub>
- 記号だけが違う端子番号でも、KiCadのシンボルは別になり、接点ごとのピン番号が混ざりません。 <sub>`similar_terminals_do_not_share_a_kicad_symbol`</sub>
- 端子番号がシンボルのピン番号と同じなら、元のシンボルのまま書き出します。何度書き出しても同じ内容です。 <sub>`a_coil_with_plain_terminals_keeps_its_kicad_symbol`</sub>
- タイマと、サンプル回路用に追加した記号は、KiCadとDXFから読み込み直しても、同じ記号と端子番号になります。 <sub>`the_tutorial_symbols_survive_a_kicad_and_a_dxf_round_trip`</sub>

### device_kinds

- 電磁接触器の主接点、コイル、補助接点は1つのデバイスで、部品表では1台です。 <sub>`a_contactor_is_one_device`</sub>
- 遮断器と補助接点は1つのデバイスで、補助接点にコイルは必要ありません。 <sub>`a_breaker_with_an_auxiliary_contact_is_one_device`</sub>
- 押しボタンのシンボルは、接点構成のある部品なら1つのデバイスになり、接点構成が無ければ同じ参照記号を断ります。 <sub>`a_push_button_with_contact_blocks_is_one_device`</sub>
- 部品表は、デバイスを構成する部品を、数量と合わせてすべて表示します。 <sub>`every_part_of_a_device_is_listed`</sub>
- 旧形式の図面で同じ参照記号のコイルが2個あれば、部品表はリレーを2台と数えます。 <sub>`two_relays_with_one_reference_are_two_units`</sub>
- 旧形式の図面を開くと、電磁接触器のコイルと主接点は1つのデバイスになります。 <sub>`an_old_contactor_becomes_one_device`</sub>
- 旧形式の図面で参照記号が重複するスイッチと遮断器は、それぞれの型番で1台ずつ数えます。 <sub>`old_duplicates_are_counted_with_their_own_parts`</sub>
- 1個のシンボルで描くデバイスでも、2つ目以降の部品を表示し、主な部品の数量は1行にまとめます。 <sub>`the_parts_of_a_single_symbol_device_are_listed`</sub>
- 旧形式の図面で重複する押しボタンは、片方に接点構成を設定すると1つのデバイスになります。 <sub>`a_contact_configuration_joins_old_push_buttons`</sub>

### device_table

- 2シートに分かれた1つのリレーのコイル1個と接点3個は、コイルの部品を持つ1台のリレーの機器になる。 <sub>`migration_joins_a_coil_and_its_contacts_into_one_device`</sub>
- 同じ参照記号の無関係な抵抗2個は、同じタグの2台の機器のままになり、どちらの参照記号も変わらない。 <sub>`migration_keeps_unrelated_parts_that_share_a_reference_apart`</sub>
- 同じ参照記号のコイル2個は、別々の2台の機器になる。 <sub>`migration_keeps_two_coils_with_one_reference_apart`</sub>
- 整え案のシートは機器を増やさず、そのシンボルは複製元のシートの機器に入る。 <sub>`migration_puts_comparison_sheet_symbols_into_the_original_devices`</sub>
- かみ合わせるコネクタの両側は、プラグとソケットの2つの機能を持つ1台の機器になる。 <sub>`migration_makes_the_halves_of_a_mated_connector_two_functions_of_one_device`</sub>
- 1つのブロックの部分表示は1台の機器になる。 <sub>`migration_joins_the_views_of_a_block`</sub>
- 端子台は端子台の機器になり、端子番号はシンボルに残る。 <sub>`migration_keeps_the_terminal_numbers_of_a_terminal_block`</sub>
- 参照記号の無いシンボルと電源の印には、機器を作らない。 <sub>`migration_gives_no_device_to_empty_references_and_net_marks`</sub>
- 盤のフットプリントとPLC割付は、同じタグの機器が1台ならそのidを持ち、2台あるときは持たない。 <sub>`migration_links_footprints_and_plc_rows_to_the_only_device_with_the_tag`</sub>
- 同じ前の形式のファイルは何度開いても機器のidまで同じになり、保存したファイルは開き直して保存しても1バイトも変わらない。 <sub>`migration_is_the_same_every_time_and_a_saved_file_reopens_unchanged`</sub>
- 読み込みは、無い機器への参照を、参照記号から付け直す。 <sub>`loading_replaces_a_link_to_a_missing_device`</sub>
- スクリプトがファイルの参照記号だけを変更した図面を開くと、変更後の参照記号がそのまま残り、機器の名前がそれに合う (idと部品は変わらない)。 <sub>`loading_keeps_a_reference_changed_outside_and_renames_the_device`</sub>
- スクリプトがファイルでリレーの接点1個だけの参照記号を変更したときは、その接点だけがリレーの機器から外れる。 <sub>`loading_moves_only_the_contact_renamed_outside`</sub>
- ファイルで2つの参照記号を入れ替えた図面を開くと、2台の機器の名前が入れ替わり、部品はそれぞれの機器に残る。 <sub>`loading_two_references_swapped_outside_swaps_the_names`</sub>
- ファイルで参照記号を空にした図面を開くと、空のまま残り、ほかにシンボルの無い機器は取り除かれる。 <sub>`loading_keeps_a_reference_cleared_outside`</sub>
- スクリプトがファイルで変更した値は、読み込むと機器の部品になる。 <sub>`loading_follows_a_value_changed_outside`</sub>
- 無関係のランプに同じK1が書かれていても、リレーは分かれない。コイルと接点が1台、ランプが別の1台になる。 <sub>`migration_keeps_a_relay_together_beside_a_stray_symbol_with_its_reference`</sub>
- 電磁接触器の主接点・コイル・補助接点は1台の電磁接触器の機器に、遮断器と補助接点は1台の遮断器の機器になる。 <sub>`migration_joins_a_contactor_and_a_breaker_with_its_auxiliary_contact`</sub>
- リレーを1台にまとめられなくしていた重複のコイルを改名すると、残ったコイルと接点が1台の機器になる。元に戻すと1文字も違わず戻る。 <sub>`removing_the_conflict_joins_the_symbols_it_kept_apart`</sub>
- ほかのシンボルをまとめることになったエージェントの改名を巻き戻しても、そのあと利用者がそのシンボルを動かした分は残る。 <sub>`reverting_a_rename_that_joined_symbols_keeps_later_moves`</sub>
- 1回の編集で2つの参照記号を入れ替えても、シンボルは同じ機器のままで、部品もそのシンボルに付いたまま残る。 <sub>`swapping_two_references_in_one_edit_swaps_only_the_names`</sub>
- R1・R2・R3を1回の編集でR2・R3・R4に振り直しても、3台の機器と部品はそのまま残る。 <sub>`shifting_references_in_one_edit_keeps_every_device`</sub>
- リレーを、既にあるコイルの参照記号へ改名する編集は断る。 <sub>`renaming_a_relay_to_a_used_reference_is_refused`</sub>
- 削除した部品の参照記号へ改名しても、削除した部品の型番は付かない。 <sub>`renaming_to_the_reference_of_a_deleted_part_does_not_take_its_part_number`</sub>
- 接点を2つ目のコイルに変える編集は、1つの参照記号が2台を指すことになるので断り、何も変えない。 <sub>`a_contact_changed_into_a_second_coil_is_refused`</sub>
- 前後の空白だけが違う参照記号は同じタグとして扱い、図面の文字は入力したまま残る。大文字と小文字は別のタグになる。 <sub>`spaces_around_a_reference_are_ignored_and_case_is_not`</sub>
- 整え案に前の参照記号が残っているときに部品を改名しても、機器は元の図面の部品に付いたまま残る。案を破棄すると余分な機器は残らない。 <sub>`renaming_beside_a_comparison_sheet_keeps_the_device_and_leaves_nothing_behind`</sub>
- 途中で断られたまとめての編集は、図面も機器表も履歴も変えない。 <sub>`a_refused_batch_leaves_the_device_table_unchanged`</sub>
- 部品だけを残した機器は、部品表・機器ツリー・盤の未配置の一覧・検証のどれにも数えない。 <sub>`a_device_without_symbols_is_not_counted_anywhere`</sub>
- 前の形式のファイルに、ほかの形式の変更で増えた項目や機器表が既にあっても、機器はそのまま開く。 <sub>`migration_works_beside_the_fields_of_another_format_change`</sub>
- 参照記号だけのシンボルを置くと機器ができ、後から置いた接点は同じ参照記号のコイルの機器に入る。 <sub>`adding_by_reference_creates_a_device_and_contacts_join_the_coil`</sub>
- 使用中の参照記号の抵抗をもう1個置く操作は断り、参照記号を勝手に変えない。 <sub>`a_second_part_with_a_used_reference_is_refused`</sub>
- 電源の印は機器を持たない。部品のシンボルを置いた通知には、機器の追加とシンボルの機器idが入る。 <sub>`the_patch_carries_the_device_and_an_unnamed_symbol_has_none`</sub>
- 機器の唯一のシンボルの参照記号を変えると、機器の名前が変わり、idと部品はそのまま残る。 <sub>`renaming_the_only_symbol_renames_its_device`</sub>
- リレーのシンボルを1個ずつ改名すると、それぞれが新しい機器へ移り、空の機器は残らない。 <sub>`renaming_a_relay_symbol_by_symbol_ends_with_one_device`</sub>
- 機器のシンボルをまとめて1回で改名すると、機器のidはそのまま残る。 <sub>`renaming_all_symbols_of_a_device_at_once_keeps_the_device`</sub>
- 機器idを落として更新する利用側でも、シンボルは同じ機器のままになる。 <sub>`an_update_without_a_device_id_keeps_the_device`</sub>
- 参照記号を消すとシンボルは機器から外れ、空になった機器は取り除かれる。 <sub>`clearing_the_reference_removes_the_link_and_the_emptied_device`</sub>
- 最後のシンボルを消すと、部品のある機器は残り、無い機器は取り除かれる。元に戻すと1文字も違わず戻る。 <sub>`deleting_the_last_symbol_keeps_a_device_only_when_it_has_a_part`</sub>
- 削除した部品の参照記号を使って新しく置いた部品は、前の部品に入力した定格を引き継がない。元に戻すと、前の定格がそのまま戻る。 <sub>`a_new_part_does_not_take_over_the_ratings_of_a_deleted_one`</sub>
- 削除した部品を、同じ機器の指し先のまま置き直す (切り取りと貼り付け) と、入力した定格は残る。 <sub>`a_part_pasted_back_on_its_device_keeps_the_ratings`</sub>
- 接点の写しは同じリレーに入り、同じ参照記号の抵抗の写しは断られる。 <sub>`copies_join_only_where_a_device_can_be_shared`</sub>
- ほかの図面の機器idを持ったシンボル (マクロなど) は、参照記号で機器を付ける。 <sub>`foreign_device_ids_are_replaced_by_the_reference`</sub>
- シートを複製すると、複製のリレーは新しい1台の機器になり、元の機器は変わらない。 <sub>`duplicating_a_sheet_gives_the_copies_their_own_devices`</sub>
- 整え案は機器idを引き継ぎ、案を採用しても変わらない。 <sub>`comparison_variants_and_their_adoption_keep_the_devices`</sub>
- フットプリントは、同じタグの機器ができる・名前が変わる・無くなるのに合わせて指し直し、元に戻すと戻る。 <sub>`a_footprint_follows_the_device_with_its_tag`</sub>
- 機器表を戻すコマンドは、利用側から送ると断られる。 <sub>`restore_devices_is_refused_from_outside`</sub>
- エージェントの改名を巻き戻すと、後のユーザーの編集は残り、機器は元の名前とidに戻る。 <sub>`reverting_an_agent_edit_restores_the_device_and_keeps_later_edits`</sub>
- 新しい参照記号で写したリレーは分かれず、写しのコイルと接点が1台の新しい機器になる。 <sub>`a_relay_added_with_a_new_reference_stays_together`</sub>
- 取り込みで作った機器の無い図面をエンジンに渡すと、前の形式のファイルと同じまとめ方で機器ができる。 <sub>`a_replaced_drawing_without_devices_gets_them`</sub>
- シンボルを全部削除したリレーの未配置の接点を置いても、そのリレーに入力した定格は残る。 <sub>`placing_a_contact_keeps_the_ratings_of_its_relay`</sub>
- 新しく置いたスイッチは、同じ参照記号の削除したスイッチに入力した接点の定格を引き継がない。 <sub>`a_new_switch_drops_the_rating_of_a_deleted_one`</sub>
- 部品をほかのシートへ1回の編集 (削除と、機器の指定がない追加) で移すと、入力した定格は残る。別の型番の部品に置き換えたときは残らない。 <sub>`a_part_moved_to_another_sheet_in_one_edit_keeps_its_ratings`</sub>
- 部品を切り取ってほかのシートへ貼り付けても、入力した定格は残る。 <sub>`a_part_cut_and_pasted_keeps_its_ratings`</sub>

### device_table_user_symbols

- 利用者のシンボルで描いたコネクタの接点は、前の形式のファイルを開くと1台のコネクタの機器になる。 <sub>`contacts_drawn_with_a_user_symbol_are_one_device`</sub>
- 利用者のシンボルの無い端末で先に開いて保存したファイルでは接点が別々の機器になり、シンボルのある端末で開くと1台にまとまる。参照記号は変わらない。 <sub>`devices_split_without_the_user_symbols_join_where_the_symbols_exist`</sub>
- 利用者のシンボルで描いた接地の印は機器にならない。シンボルの無い端末で先に開いたファイルでも、ある端末で開くと機器が無くなる。 <sub>`a_user_ground_mark_has_no_device`</sub>

### engine_copy_cost

- 計測用: 図面全体のコピーを伴う編集と伴わない編集の所要時間を、小さい図面から非常に大きい図面まで測る。 <sub>`measure_the_cost_of_the_whole_project_copy`</sub>

### label_place

- 電動機の始動回路から空きのない図面まで、全ての見本の文字は、画面側も突き合わせる記録のとおりの場所に置かれる (MADAKE_UPDATE_GOLDEN=1 で書き直す)。 <sub>`every_sample_matches_the_places_shared_with_the_canvas`</sub>
- 動かした文字は、配線にも、動かしたほかの文字にも重ならない。 <sub>`a_moved_text_is_free_of_wires_and_of_other_moved_texts`</sub>
- 5mm間隔の三相の配線で描いた電動機の始動回路とスターデルタ始動の主回路では、配線に重なったままの線番と配線注記が残らない。 <sub>`main_circuits_have_no_wire_text_left_on_a_wire`</sub>
- 縦の配線の途中にある電磁接触器の参照記号・型番・機能ラベルは、まとまりごと左へ移り、同じ順で1行ずつ下へ並ぶ。 <sub>`the_text_block_of_a_vertical_part_moves_to_the_left_in_order`</sub>
- 部品の左側にも配線が通っているときは、文字のまとまりは右側へ移る。 <sub>`the_text_block_goes_to_the_right_when_the_left_is_taken`</sub>
- 横の配線の途中にある部品の文字は、反転していても、これまでどおり上に置かれる。 <sub>`parts_on_horizontal_wires_keep_their_text_above`</sub>
- 利用者が決めた文字の位置と、外形の中に書く設定の名前は、配線が横切っていても動かない。 <sub>`positions_set_by_the_user_always_win`</sub>
- 文字に重なるもののない図面では、全ての文字がこれまでの場所のまま変わらない。 <sub>`a_drawing_without_crossed_texts_does_not_change`</sub>
- どこにも空いた場所のない文字も省かれず、いつもの場所に描かれる。 <sub>`a_text_without_a_free_place_is_still_drawn`</sub>
- 文字の場所は、内部の識別番号にも、配線を引いた向きにもよらない。 <sub>`the_places_do_not_depend_on_ids_or_drawing_direction`</sub>
- 5mm間隔の縦の配線の間では、線番と配線注記は自分の配線に沿う向きに回り、線番は左、配線注記は右に付く。 <sub>`texts_between_close_vertical_wires_run_along_their_wire`</sub>
- 5mm間隔の3本の縦の配線に1文字の線番が付いているとき、0.75sqから100sqまでのどの配線注記も配線に重ならない場所に置かれ、移した文字はどれも、ほかの配線より自分の配線の近くにある。 <sub>`notes_beside_one_character_numbers_find_a_place_near_their_own_wire`</sub>
- 2.5mm間隔の配線の間には既定の高さの文字は入らないが、シートの注記文字高を小さくすると入る。 <sub>`a_smaller_annotation_text_height_fits_narrower_gaps`</sub>
- 線番と配線注記を表示しないシートでは、どちらも置かれず、ほかの文字の場所も塞がない。 <sub>`hidden_numbers_and_notes_are_not_placed`</sub>
- 部品の脇に余裕のないハーネスの囲みの中でも、文字のまとまりは囲みの線をまたいで、配線のない場所へ移る。 <sub>`a_harness_outline_does_not_keep_the_text_on_the_wires`</sub>
- 短い配線の注記に空いた場所がなく、隣の長い配線の線番に重なったままになるときは、線番のほうが自分の配線に沿って移り、2つの文字は重なって印刷されない。 <sub>`a_number_moves_away_from_a_note_that_has_to_stay`</sub>
- 移した文字は、表題欄・改訂欄・電線品番の凡例の中にも、ハーネスとケーブルの名前や、ネットの旗の行き先の文字の上にも置かれない。 <sub>`moved_texts_keep_off_tables_and_names_on_the_page`</sub>
- ケーブルの線・図形・図枠の線が通る線番と配線注記は、空いている場所へ移る。 <sub>`a_cable_line_or_a_shape_through_a_wire_text_moves_it`</sub>
- プロジェクトの書体で字が見積もりより広く描かれるときは、線番は描かれる幅で測られ、触れてしまう配線をよけて移る。 <sub>`a_text_is_measured_with_the_font_it_is_drawn_with`</sub>
- 配線のないシートでは全ての文字がそのままで、空のシートでは置くものがない。 <sub>`a_sheet_without_wires_changes_nothing`</sub>
- 点が1つだけの配線や、全ての点が同じ場所にある配線があっても、図面は描かれる。 <sub>`a_degenerate_wire_is_harmless`</sub>
- 機能ラベルが横へ移ったコイルでは、接点の表が外形のすぐ下に付き、ほかのシートの所在は参照記号の隣に付いたままになる。 <sub>`the_contact_table_and_the_sheet_reference_follow_the_moved_block`</sub>

### manual_junction

- 交差に接続点を置くと2つのネットがつながる。線番と長さは変わらず、線番が2つあることは検証で分かる。元に戻す1回で図面が元に戻る。 <sub>`a_junction_on_a_crossing_keeps_numbers_and_lengths_and_is_undone_at_once`</sub>
- すでに使われている名前のネットラベルを置いたときも、同じように2つのネットがつながる。 <sub>`a_label_with_a_used_name_keeps_numbers_and_lengths_and_is_undone_at_once`</sub>

### mech_links

- 部品のどのシンボルのidで対応付けても、デバイスに対して保存するので、1つの部品の対応付けは1つです。 <sub>`a_symbol_id_links_the_device`</sub>
- 対応付けは、デバイスのidでもシンボルのidでも外せて、元に戻すと戻ります。 <sub>`a_link_is_removed_by_either_id`</sub>
- 対応付けた部品のシンボルを1つ削除しても対応付けは残り、部品をすべて削除すると外れ、元に戻すと戻ります。 <sub>`the_link_goes_with_the_device`</sub>
- 対応付けた部品を別のデバイスに移すと、対応付けも移ります。 <sub>`the_link_follows_a_symbol_to_its_new_device`</sub>
- 形式43の図面はシンボルの対応付けをデバイスの対応付けに変え、デバイスごとに1つだけ残して、外した内容を知らせます。 <sub>`a_format_43_file_keys_part_links_by_device`</sub>
- 1回の操作で複数の対応付けが外れたり移ったりしても、元に戻すと並び順まで元どおりになり、やり直しもできます。 <sub>`many_links_changed_in_one_edit_are_undone_exactly`</sub>
- 形式43の図面を開くと、削除済みのシンボルへの対応付けと、デバイスの無いシンボルの対応付けはそのまま残ります。上書き保存すると、以前の形式のファイルの写しが残ります。 <sub>`a_format_43_file_keeps_links_without_a_device_and_leaves_a_copy`</sub>

### net_sequences

- 接続順を指定すると、並びの隣どうしが接続になり、先の端子がFromになります。 <sub>`a_specified_order_decides_the_connections`</sub>
- From-To電線リストは、指定した順の組をFromとToの向きも合わせて出力します。 <sub>`the_wire_list_follows_the_order`</sub>
- 図面の順に戻すと、電線リストは指定する前と同じになります。 <sub>`removing_the_order_restores_the_drawing_order`</sub>
- 接続順の指定は1回の操作で、元に戻す・やり直すは完全に一致します。 <sub>`undo_and_redo_of_an_order_are_exact`</sub>
- 端子が2個のネットと、端子の一部だけを指定した順は受け付けません。 <sub>`an_order_needs_every_terminal_of_a_net_of_three_or_more`</sub>
- ネットに端子が増えると図面の順に戻り、接続は欠けず、検証が知らせます。 <sub>`an_added_terminal_makes_the_order_stale`</sub>
- 端子が削除されると図面の順に戻って検証が知らせ、元に戻すと指定した順も戻ります。 <sub>`a_removed_terminal_makes_the_order_stale_until_it_returns`</sub>
- ネットが2つに分かれると、指定した順はどちらにも使わず、検証が1件知らせます。 <sub>`a_split_net_does_not_take_the_order`</sub>
- 順を指定した2つのネットをつなぐと、全部の端子が図面の順になります。 <sub>`joined_nets_use_the_drawing_order`</sub>
- 参照記号の変更、部品の移動、配線の引き直しをしても、指定した順は同じ端子に使います。 <sub>`the_order_survives_edits_that_keep_the_net`</sub>
- シートを複製すると、複製したネットにも同じ順が付きます。 <sub>`duplicating_a_sheet_copies_the_order`</sub>
- 部品と配線をマクロで貼り付けると、貼り付けたネットにも同じ順が付きます。 <sub>`pasting_copies_the_order`</sub>
- 順を変えて接続でなくなった組の長さと端末処理は残して知らせ、ほかの組には当てません。 <sub>`data_of_a_pair_that_is_no_longer_connected_is_kept`</sub>
- 配線に写した長さは、組がなくなると配線からも消え、図面の順に戻すと戻ります。 <sub>`a_mirrored_wire_length_follows_its_pair`</sub>
- 長さを入力した配線が直接つなぐ2つの端子は、順でも隣り合わせにします。 <sub>`a_wire_with_its_own_length_keeps_its_pair`</sub>
- 線色の異なる配線があるネットは順を変更できず、後から色を変えると指定した順を使いません。 <sub>`differing_wires_keep_the_drawing_order`</sub>
- 電線を1本だけ接続できる端子は、途中には指定できません。 <sub>`a_one_conductor_terminal_is_refused_in_the_middle`</sub>
- 順の指定がなくても、途中に描いた「1本だけ」の端子は、順の端へ移します。 <sub>`the_drawing_order_puts_a_one_conductor_terminal_at_an_end`</sub>
- 指定した端子が全部なくなった順は、不要なデータの削除で削除します。 <sub>`pruning_removes_an_order_without_terminals`</sub>
- 保存して開き直しても、指定した順は残ります。 <sub>`saving_and_opening_keeps_the_order`</sub>
- 接続順ができる前の図面は、指定なしで開き、電線リストは変わりません。 <sub>`an_older_drawing_opens_without_orders`</sub>
- 接続順の表示は、使っている順で端子を並べ、部品名とシート・位置を添えます。 <sub>`the_order_view_lists_the_terminals`</sub>
- 順の確認は、図面を変えずに、新しい順の接続と変わる本数を示します。 <sub>`previewing_an_order_changes_nothing`</sub>
- 使えない順の確認は、その順の接続と理由を示します。 <sub>`previewing_a_broken_order_names_the_reason`</sub>
- 使えなくなった順の表示は、追加された端子に印を付け、理由を示します。 <sub>`the_view_of_a_stale_order_marks_the_added_terminal`</sub>
- 順の指定と、新しい接続の長さの記録は、まとめて1回の操作にできます。 <sub>`an_order_and_its_data_are_one_step`</sub>
- 途中に描いた「1本だけ」の端子は、描いた組に長さの記録があれば移しません。記録は失われず、検証が本数の超過を知らせます。 <sub>`a_recorded_pair_keeps_a_one_conductor_terminal_in_place`</sub>
- 長さを入力した配線は、ネットラベルを通して端子に届く場合も、両端の端子を隣り合わせにします。 <sub>`a_wire_with_its_own_length_through_a_label_keeps_its_pair`</sub>
- ネットが2つに分かれて片方の順を指定し直しても、もう片方を指定し直すまで検証が知らせます。 <sub>`both_parts_of_a_split_net_are_reported_until_they_are_ordered`</sub>
- 配線が全部なくなったネットの使えない順も、検証結果から開いて削除できます。 <sub>`a_stale_order_without_wires_opens_from_the_finding`</sub>
- 使えなくなった順の検証結果から、追加された端子を含むネットを開いて指定し直せます。 <sub>`a_stale_order_opens_from_the_finding_and_is_confirmed`</sub>
- 端子台の端子は左右で別々に順を持ち、配線からはその側の順が開きます。 <sub>`the_sides_of_a_strip_are_ordered_separately`</sub>
- 端子台の段数を変えると、順は名前の変わった同じ端子を指し、元に戻すと完全に一致します。 <sub>`the_order_survives_a_change_of_strip_levels`</sub>
- ケーブルの芯の両端の端子は、順でも隣り合わせにします。 <sub>`a_cable_core_keeps_its_pair`</sub>
- 重ねて配置した端子は、順でも隣り合わせにします。 <sub>`stacked_terminals_keep_their_pair`</sub>
- 順は、ネットラベルで2枚のシートにまたがるネットにも使え、二重に描いた配線は電線リストに残ります。 <sub>`an_order_spans_sheets_and_keeps_a_parallel_wire`</sub>
- 整え案を作って1案を採用しても、元のネットの順は残ります。 <sub>`adopting_a_draft_keeps_the_order`</sub>
- 検証の計算の前提は、指定した接続順を計算に使わないことを、順を使っているときだけ示します。 <sub>`the_assumptions_say_that_the_order_is_not_calculated`</sub>

### screen47

- 画面47で追加した15個の記号が、承認した値と一致する (分類、接頭文字、参照記号の位置、接続点、計算の役割、図形)。 <sub>`the_fifteen_symbols_match_the_approved_screen`</sub>
- 15個の記号の接続点は、すべて2.5mmグリッドに乗る。 <sub>`the_pins_of_the_fifteen_symbols_are_on_the_grid`</sub>

### screen47_examples

- 画面47のタイマとランプの回路は、画面の表のとおりになります。限時接点は、コイルに電圧がかかっただけでは切り替わらず、タイマを操作すると切り替わります。 <sub>`the_timer_lamp_circuit`</sub>
- 限時復帰の接点はコイルに従います。電圧がない状態で操作すると、切り替わったままになります。 <sub>`an_off_delay_timer`</sub>
- 2つの限時動作タイマのフリッカ回路は、どの操作の組み合わせでも状態が定まります。 <sub>`a_flicker_circuit_settles`</sub>
- 画面47の始動回路は、サーマルリレーを操作すると95-96が開いてコイルが切れ、97-98が閉じて故障表示灯が点灯します。 <sub>`the_motor_starter_with_overload`</sub>
- 画面47のスターデルタ始動の回路は、設定時間の経過前と経過後で、画面の表のとおりになります。 <sub>`the_star_delta_circuit`</sub>
- 検出したPNPの近接スイッチは出力を+側の母線に、NPNは−側の母線につなぎます。 <sub>`the_proximity_inputs`</sub>
- リレー接点の電磁弁は、リレーを操作すると入力した電流が流れます。PLC出力の電磁弁の電流は計算しません。 <sub>`the_valve_outputs`</sub>
- スターデルタ始動の回路の6端子の電動機は直流の計算の対象外で、その理由を結果に示します。 <sub>`the_six_terminal_motor_is_left_out_of_the_direct_current`</sub>
- 6端子の電動機は、直流の計算でも、理由と一緒に「計算していない部品」の一覧に入ります。 <sub>`the_six_terminal_motor_is_listed_as_not_calculated`</sub>
- 操作したタイマの遅延のないb接点が自分のコイルを切る回路は状態が定まらず、指摘がそのタイマを示します。 <sub>`an_operated_timer_that_cuts_its_own_coil_is_named`</sub>
- 設定時間の経過前という知らせは、接点に応じて出ます。限時動作の接点を付けた電磁接触器には出て、遅延のない接点だけのタイマには出ません。 <sub>`the_notice_before_the_set_time_follows_the_contacts`</sub>
- スターデルタ始動の回路は、始動、停止、設定時間の経過、過負荷のどの組み合わせでも、スター用とデルタ用が同時に入らず、コイルの状態が期待どおりになります。 <sub>`the_star_delta_interlock_in_every_combination`</sub>

### terminal_strips

- 前の形式の図面を変換しても、端子台チャート、電線リスト、ネットの内容は変わらない。 <sub>`old_drawing_keeps_charts_wire_list_and_netlist`</sub>
- 変換した図面は、端子番号・ジャンパ・付属品・内外の向きを、シンボルではなく端子台の機器に保存する。 <sub>`saved_drawing_keeps_the_strip_content_on_the_device_only`</sub>
- 保存して開き直し、もう一度保存すると同じファイルになる。 <sub>`saving_twice_writes_the_same_file`</sub>
- 前の形式の図面を開くと、移した内容と、接続していなかったジャンパを知らせる。 <sub>`opening_an_old_drawing_reports_the_change`</sub>
- 端子台のシンボルを反転または回転しても、端子の内部側と外部側は入れ替わらない。 <sub>`mirroring_does_not_swap_inside_and_outside`</sub>
- 内部側にする側を変えると全端子の2つの列が入れ替わり、元に戻すと戻る。 <sub>`setting_the_internal_side_swaps_the_columns`</sub>
- 端子台に指定した端子番号はシンボルとチャートに表れ、元に戻すと完全に戻る。 <sub>`set_strip_terminals_has_an_exact_inverse`</sub>
- 重複した端子番号と空の端子番号は拒否し、何も変えない。 <sub>`set_strip_terminals_refuses_bad_numbers`</sub>
- 端子台でないデバイスや存在しないデバイスへの端子台のコマンドは拒否する。 <sub>`strip_commands_refuse_other_devices`</sub>
- 隣り合わない端子どうしもジャンパで接続でき、ネットは1つになる。 <sub>`a_jumper_joins_any_two_terminals`</sub>
- 端子台に指定したジャンパは種類を保ち、元に戻すと完全に戻る。 <sub>`set_strip_jumpers_has_an_exact_inverse`</sub>
- 端子台に無い端子を指すジャンパは指摘し、何も接続しない。 <sub>`a_jumper_to_an_unknown_terminal_is_reported`</sub>
- 端子台に指定した付属品はシンボルとチャートに表れ、元に戻すと戻る。 <sub>`set_strip_accessories_has_an_exact_inverse`</sub>
- 同じ参照記号で端子の範囲が重ならない2つのシンボルは、1台の端子台と1つのチャートになる。 <sub>`two_symbols_draw_one_strip`</sub>
- 別のシートにある同じ端子台のシンボル間のジャンパは、2つのネットを接続する。 <sub>`a_jumper_joins_terminals_on_different_sheets`</sub>
- 一方のシンボルに指定するジャンパは、もう一方のシンボルの端子を指定できる。 <sub>`a_symbol_jumper_may_reach_another_symbol`</sub>
- 端子台のシンボルを1つ削除するとその端子の内容だけが消え、元に戻すと復元する。 <sub>`deleting_a_symbol_drops_only_its_content`</sub>
- 端子の範囲が重なる2つ目のシンボルは、参照記号の重複として断る。 <sub>`overlapping_ranges_are_not_one_strip`</sub>
- MCP、Link API、CLIがシンボルの属性を書き換える編集は、端子台の内容を変える。 <sub>`writing_the_old_attributes_changes_the_device`</sub>
- 端子台の1つのシンボルで番号を振り直すと、端子台全体の番号が変わる。 <sub>`renumbering_covers_the_whole_strip`</sub>
- 端子台の先頭側のシンボルに予備端子を挿入すると、未使用の端子が増えて後ろの番号がずれる。 <sub>`inserting_a_spare_terminal_shifts_the_later_symbols`</sub>
- エージェントが端子台の内容を変えた一連の編集は、まとめて取り消せる。 <sub>`a_range_of_strip_edits_can_be_reverted`</sub>
- 分割した端子台のチェックは、未結線の端子ごとに、その端子を描くシンボルとシートを指す。 <sub>`check_messages_point_at_the_right_symbol`</sub>
- 端子台のシンボルを新しい参照記号で複製すると、端子番号・ジャンパ・付属品を引き継いだ別の端子台になり、元の端子台とは接続しない。 <sub>`a_copy_becomes_its_own_strip`</sub>
- 参照記号を削除したシンボルは端子台から外れ、ほかのシンボルへのジャンパは接続しない。 <sub>`a_symbol_without_a_reference_leaves_its_crossing_jumpers`</sub>
- 1つのシンボルのジャンパ指定を削除しても、別のシンボルの端子へのジャンパは残る。 <sub>`clearing_a_symbol_attribute_keeps_the_crossing_jumper`</sub>
- 端子台の1つのシンボルで段数を変えると全シンボルの段数が変わり、1回の操作で元に戻る。 <sub>`levels_cover_the_whole_strip`</sub>
- ジャンパと端子番号を1回の操作でまとめて指定すると、順序によらず両方が残り、1回で元に戻る。 <sub>`a_batch_keeps_both_the_strip_command_and_the_symbol_command`</sub>
- 端子台のほかの端子が使っている番号は、同じシンボルでも別のシンボルでも指定できない。 <sub>`a_number_used_by_another_terminal_is_refused`</sub>
- シンボルが描く端子の範囲を、同じ端子台の別のシンボルと重なる範囲へ変更する編集は拒否する。 <sub>`a_range_that_starts_to_overlap_is_refused`</sub>
- 参照記号が重複した前の版の2つの端子台は、それぞれのジャンパを持つ別の端子台のまま開き、範囲の重なりがなくなると1台になる。 <sub>`old_duplicates_join_when_their_ranges_stop_overlapping`</sub>
- シンボルが描く端子の範囲を変更すると、端子番号、ジャンパ、付属品も新しい端子へ移る。 <sub>`changing_the_range_moves_the_content`</sub>
- 新しい予備端子は、削除したシンボルの端子を指したまま残るジャンパにつながらない。 <sub>`a_new_terminal_does_not_inherit_a_leftover_jumper`</sub>
- 極数を減らして無くなった端子の付属品と内外の入れ替えは、隠さずに指摘する。 <sub>`content_of_vanished_terminals_is_reported`</sub>
- 比較用の複製シートを採用しても、端子台の末尾の付属品は残る。 <sub>`adopting_a_comparison_sheet_keeps_the_end_accessory`</sub>
- 別のシンボルへのジャンパを同じ指定で2回書いても、接続表にはジャンパとして載る。 <sub>`a_repeated_crossing_jumper_still_connects`</sub>
- 前の版で接続していなかったジャンパは、ほかのジャンパを編集しても残り、同じ端子を指定し直すと接続する。 <sub>`an_unconnected_old_jumper_stays_until_it_is_set_again`</sub>
- 参照記号の無い端子台でも、前の版で無効だった離れた端子のジャンパは接続せず、知らせる。 <sub>`an_old_strip_without_a_reference_gains_no_connection`</sub>
- シンボルを別の端子台へ移しても、ジャンパの種類は変わらない。 <sub>`a_symbol_moved_to_another_strip_keeps_the_jumper_kind`</sub>
- 端子台の全シンボルを新しい参照記号で複製すると、シンボル間のジャンパも複製する。 <sub>`copying_all_symbols_copies_the_crossing_jumper`</sub>
- 相手の端子を描くシンボルより先に指定したジャンパは、そのシンボルを配置すると接続する。 <sub>`a_jumper_connects_when_its_other_symbol_is_placed`</sub>
- アプリの外でシンボルの参照記号を書き換えたファイルを開いても、そのシンボルの端子番号は残る。 <sub>`a_reference_edited_in_the_file_keeps_the_numbers`</sub>
- 先頭の端子を後ろのシートに描いた端子台でも、一覧が示すシンボルに指定した並べ替えが端子台全体に反映される。 <sub>`the_listed_symbol_controls_the_row_order`</sub>
- 線番の自動採番は、別のシートへのジャンパでつながる両側の配線に同じ線番を付ける。 <sub>`wire_numbering_follows_a_crossing_jumper`</sub>
- 多段端子台の端子番号に段記号がなくても、ジャンパは2つの端子を接続する。 <sub>`a_multilevel_strip_with_plain_numbers_connects_its_jumpers`</sub>
- 段数を増やしても減らしても、内外を入れ替えた端子は入れ替わったまま変わらない。 <sub>`swapped_sides_follow_a_level_change`</sub>
- 端子台のシンボルがあるシートを削除するとその端子の内容も消え、元に戻すと復元する。 <sub>`removing_a_sheet_drops_the_content_of_its_symbol`</sub>
- 自動で作った多数の端子台の編集 (単独、まとめて) で、断った編集は何も変えず、元に戻す・やり直すは完全に一致し、保存して開いた図面は同じになり、チャートは端子台のジャンパをそのまま載せる。 <sub>`generated_strip_edits_are_exact`</sub>
- 1台の端子台の、別のシンボルへ渡るジャンパは、同じシートでもシートをまたいでも、計算で電流を流します。 <sub>`a_jumper_between_symbols_carries_current_in_the_calculation`</sub>
- 端子台の未接続のピンの指摘は、シンボルのピン番号ではなく、端子台の端子番号を挙げる。 <sub>`the_unconnected_pin_finding_names_the_terminals_of_the_strip`</sub>

### thermal_device

- 同じ参照記号のヒータと2つの接点は、置く順によらず1台です。参照記号の重複もコイルの無い接点も指摘せず、部品表は1行です。 <sub>`the_heater_and_its_contacts_are_one_device`</sub>
- 同じ参照記号のヒータは2個置けません。接点を置いたあとに取り消すと、1個ずつ取り消せます。 <sub>`a_second_heater_is_refused`</sub>
- ヒータの保護機器の種類は、入力しなくてもサーマルリレーになります。図面に属性は書き込みません。 <sub>`the_kind_of_protective_device_is_the_thermal_relay`</sub>
- サーマルリレーの接点はb接点とa接点が1個ずつなので、同じ種類の2個目はエラーになります。1個ずつなら指摘はありません。 <sub>`a_second_contact_of_one_kind_is_an_error`</sub>

### timer_device

- 接点構成のあるタイマは、限時接点に15-16/18、2組目に25-26/28の番号を付けます。同じ参照記号の遅延のない接点は、リレー接点の番号のままです。 <sub>`timed_and_immediate_contacts_are_numbered_separately`</sub>
- 限時のa接点は7と8、b接点は5と6で終わる番号になります。未使用の接点も限時の番号で接点表に出て、取り消すと番号が戻ります。 <sub>`timed_make_and_break_contacts_and_spares`</sub>
- 接点構成が無いタイマの接点表は、限時接点と遅延のない接点を、それぞれ読み順に1番から数えます。 <sub>`a_timer_without_a_configuration_counts_each_kind_from_one`</sub>
- 部品の端子の定義には、機能ごとの遅延の区分を書けます。限時接点のシンボルは、同じ区分の機能だけを使います。 <sub>`a_template_names_the_delay_of_each_function`</sub>
- 前の形式の図面は同じ端子番号で開き、最初の保存で、前の形式のファイルを版番号の付いた名前で残します。 <sub>`a_drawing_of_format_45_is_converted_and_kept`</sub>
- 接点構成のタイマを端子の定義のある部品に変更すると、定義の並びによらず、それぞれの接点が同じ遅延の区分の端子に移ります。 <sub>`a_definition_set_later_keeps_the_order_within_each_delay`</sub>

### arrange

- 重なる区間は1つの帯にまとまり、離れた区間は別の帯のまま順に並ぶ。 <sub>`overlapping_spans_merge_into_bands`</sub>
- 区間が無ければ帯も無い。 <sub>`an_empty_sheet_gives_no_bands`</sub>
- 通り道より狭い空きは、2.5mm刻みで通り道の幅以上に広がる。 <sub>`narrow_gaps_widen_to_the_channel`</sub>
- 上限より広い空きは詰まるが、上限より狭くはならない。 <sub>`wide_gaps_shrink_to_the_maximum`</sub>
- 写像は帯の中の点を帯と一緒に動かし、帯の間の空きは順序を保ったまま伸び縮みさせる。 <sub>`the_warp_is_monotone_and_follows_bands`</sub>
- ほぼ同じ座標は下側の中央値にそろい、離れた座標は動かない。 <sub>`nearly_aligned_keys_snap_to_the_median`</sub>
- 1つの部品だけにつながる電源マークは、その部品の衛星になり一緒に動く。 <sub>`a_mark_wired_to_one_part_is_its_satellite`</sub>
- 2つの部品のピンにつながるラベルは、それだけで1つの単位になる。 <sub>`a_label_between_two_symbols_is_its_own_unit`</sub>
- 部品から3mm以内の注記は部品と一緒に動き、遠い注記はどの単位にも入らない。 <sub>`nearby_notes_join_their_part`</sub>
- 範囲外の設定は、項目名を含むメッセージで断られる。 <sub>`bad_options_are_refused`</sub>
- 3mmしか離れていない2つの部品は通り道の幅以上に離され、つながり方は変わらない。 <sub>`squeezed_parts_get_a_channel_and_keep_their_wiring`</sub>
- 部品を並べ直しても、線番の固定の印は残る。印が元のどの配線に付いていても同じ。 <sub>`an_arranged_net_keeps_its_fixed_mark`</sub>
- 配線の代わりにラベルでつないだとき、短い配線には同じ線番の固定の印が残り、別の線番が固定されることはない。 <sub>`label_stubs_keep_the_fixed_mark_of_their_number`</sub>
- 部品の左右・上下の並び順は変わらない。 <sub>`order_is_kept_in_both_directions`</sub>
- 元の形のまま残すと図枠からはみ出す配線は、新しく引き直して、図面を並べ直す。 <sub>`a_kept_shape_never_leaves_the_frame`</sub>
- ピンの間隔が1.25mmのコネクタも、並べ直した後に配線でつながったままで、ラベルには置き換わらない。 <sub>`a_dense_connector_keeps_its_wires_when_arranged`</sub>
- 同じ列で原点の差が2.5mmの部品は、同じxにそろう。 <sub>`nearly_aligned_parts_line_up`</sub>
- ピンが重なる部品は1つの単位として動く。 <sub>`parts_joined_pin_to_pin_move_as_one_unit`</sub>
- 電源マーク・タグのラベル・近くの注記は、部品と一緒に動く。 <sub>`satellites_move_with_their_part`</sub>
- 2つの部品を囲む枠は、部品の間の空きに合わせて伸びる。 <sub>`an_enclosure_stretches_with_its_contents`</sub>
- 並べた図面が図枠に収まらないときは計画を作らず、理由に大きさを書く。 <sub>`a_drawing_that_would_not_fit_is_refused`</sub>
- 引けないかたまりは新しい名前のラベルでつながり、ピンのネットの分け方は変わらない。 <sub>`an_unroutable_cluster_is_joined_by_labels`</sub>
- 代わりの名前はプロジェクトで使われている名前を避けるので、関係ないネットがつながることはない。 <sub>`fallback_names_never_join_unrelated_nets`</sub>
- ケーブルのあるシートは断られ、計画は作られない。 <sub>`a_sheet_with_a_cable_is_refused`</sub>
- 1つの部品から出て先が浮いている線は、形を変えずに部品と一緒に動く。 <sub>`a_free_stub_moves_with_its_part`</sub>
- 配線と注記だけのシートでは何も変わらない。 <sub>`a_sheet_without_symbols_changes_nothing`</sub>
- 2.5mmグリッドから外れた部品も2.5mm刻みで動き、ずれを保ったまま接続も保つ。 <sub>`off_grid_symbols_keep_their_offset_and_stay_connected`</sub>
- 並べ直した後のシートをもう一度並べ直しても、それ以上は動かない。 <sub>`arranging_twice_does_not_move_more`</sub>
- 配線もつながるピンの上に置いたネットラベルは、部品が動いてもそのピンの上に残り、ネットの名前は変わらない。 <sub>`a_label_on_a_wired_pin_moves_with_the_part`</sub>
- 配線なしでピンの上に直接置いた接地の印は部品と一緒に動き、ネットの名前を保つ。 <sub>`a_ground_mark_on_a_pin_moves_with_the_part`</sub>
- 配線の無いピンの上のネットラベルは、部品と一緒に動く。 <sub>`a_label_on_a_bare_pin_moves_with_the_part`</sub>
- 引けないかたまりが名前の違う2つのラベルを持つときは、ネット名を挙げて断り、計画は作らない。 <sub>`an_unroutable_cluster_with_two_label_names_is_refused`</sub>
- 引けるかたまりでも、名前の違う2つのラベルを持てば、引き直す前に断る。 <sub>`a_routable_cluster_with_two_label_names_is_refused`</sub>
- 2つの部品がそれぞれ自分の接地の印を持つとき、同じネット名でも印はそれぞれの部品の衛星になる。 <sub>`ground_marks_of_two_parts_are_each_a_satellite`</sub>
- 2つの部品に同じ名前のタグのラベルがあっても、それぞれ自分の部品の衛星になる。 <sub>`same_named_tags_on_two_parts_are_each_a_satellite`</sub>
- 端が動かないかたまりは、引き直せない場合でも元の配線をそのまま残す。 <sub>`an_unmoved_cluster_keeps_its_wire`</sub>
- 検算は、ピンのつながりが同じでも、ネットがラベルの名前を失った結果を断る。 <sub>`the_self_check_refuses_a_lost_net_name`</sub>
- 検算が数えないのは計画が作った新しいARRの名前だけで、それ以外の名前がネットに増えれば断る。 <sub>`the_self_check_ignores_only_fresh_names`</sub>
- 検算は、ピンの上にあったラベルがピンから離れた結果を断る。 <sub>`the_self_check_refuses_a_label_moved_off_its_pin`</sub>
- ラベルでつなぐ短い線が他のネットの配線に触れれば断り、何にも触れなければ通す。 <sub>`a_label_stub_touching_another_wire_is_refused`</sub>
- 表題欄の範囲は図枠テンプレートの隅に従う。左上なら図枠の左上に、表題欄の幅と高さで置く。 <sub>`the_title_block_area_follows_the_template_corner`</sub>
- 表題欄の上に描く改訂欄の行も、避ける範囲に入る。 <sub>`the_title_block_area_includes_the_revision_rows`</sub>
- ずれたピン・印・ラベルのある生成した図面では、並べ直しはピンのつながりと全てのネットの名前を保つか、断るかのどちらかになる。 <sub>`generated_sheets_keep_connections_and_names_or_refuse`</sub>
- 関係のない2つの引けないかたまりは別々の新しい名前になり、ラベルで1つのネットにつながることはない。 <sub>`two_unroutable_clusters_get_different_names`</sub>
- ラベルでつなぐかたまりは自分のラベルの名前を使い、古いラベルは置き換わる。 <sub>`the_fallback_uses_the_cluster_label_name`</sub>
- ラベルでつなぐかたまりに接地の印があれば、その印のネット名を使い、印は図面に残る。 <sub>`the_fallback_uses_a_net_name_symbol`</sub>
- 整列の移動で、今まで重なっていなかった2つの単位が重なるなら、その移動はしない。 <sub>`an_alignment_that_would_overlap_is_skipped`</sub>
- 通常の空きの上限では図枠に収まらないときは、空きを通り道の幅まで詰めて並べ直す。 <sub>`a_tight_frame_reduces_the_gaps_and_fits`</sub>
- 元の図面が表題欄を避けていたのに、並べると表題欄に掛かるときは断る。 <sub>`a_layout_into_the_title_block_is_refused`</sub>
- 注記が指す配線や、FreeCADと対応付けた配線があれば、並べ直しはネット名を挙げて断る。 <sub>`pointed_wires_are_refused`</sub>
- 1つのかたまりの配線の長さの出所がまちまちなら、並べ直しは断る。 <sub>`mixed_length_sources_are_refused`</sub>
- 整列の組は整列の距離より広がらないので、近い座標が鎖のように続いても遠くへは動かさず、組を分ける。 <sub>`alignment_groups_do_not_chain`</sub>
- 2.5mmへの丸めで2つの部品の順が入れ替わる整列はしない。 <sub>`alignment_never_swaps_order`</sub>
- かたまりのために作る新しいラベルは、置き換えるラベルの向きと属性を引き継ぐ。 <sub>`new_labels_copy_the_old_label_style`</sub>
- 注記が指すラベルは、かたまりをラベルでつなぐときも消さず、ネットの名前も変わらない。 <sub>`a_label_pointed_at_by_a_note_is_kept`</sub>
- 配線を伸び縮みさせると、全ての点が列の写像で写り、曲がり角も列と一緒に動く。 <sub>`stretching_a_wire_maps_every_point_through_the_warp`</sub>
- 端子が横へずれると、端は端子の新しい位置へ行き、隣の点も一緒にずれて直角が保たれる。 <sub>`stretching_moves_the_neighbour_point_to_keep_right_angles`</sub>
- 2点だけの直線の配線は、端が動いて斜めになりそうなとき、中ほどで折れる。 <sub>`a_two_point_wire_that_would_turn_diagonal_gets_a_jog`</sub>
- 伸び縮みさせた配線が他の配線と交わるなら断る (その場合はラベルでつなぐ)。 <sub>`stretching_is_refused_when_it_would_cross_another_wire`</sub>
- 伸び縮みさせた配線が他のピンやラベルの上に乗るなら断る。 <sub>`stretching_is_refused_when_it_would_touch_a_pin_or_label`</sub>
- 伸び縮みさせた配線は、他の部品の外形を横切れないが、自分の端子の部品の中は通ってよい。 <sub>`stretching_does_not_cross_other_symbols_except_its_own`</sub>
- 引けないかたまりは元の配線の形のまま伸び縮みし、`kept_shape` に載る (ラベルでつながない)。 <sub>`an_unroutable_cluster_keeps_its_wire_shape`</sub>
- 半径1mm以下の円は接続点として数え、大きな円や他の図形は数えない。 <sub>`only_small_circles_are_dot_shapes`</sub>
- 点は配線の途中や端にあれば配線の上にあり、わきにあれば上にない。 <sub>`on_any_wire_follows_the_wire`</sub>
- 配線の上にあった小さな円は、引き直した配線がそこを通らなくなったら消える。 <sub>`a_dot_left_off_the_redrawn_wire_is_removed`</sub>
- 計画の後もまだ配線の上にある小さな円は残る。 <sub>`a_dot_still_on_the_wire_stays`</sub>
- もともと配線の上になかった小さな円には手を付けない。 <sub>`a_dot_that_was_not_on_a_wire_is_left_alone`</sub>
- 自分のラベルが無くても、同じネットの別のかたまりにラベルがあれば、そのラベルの名前でつなぎ、新しいARRの名前は使わない。 <sub>`the_fallback_uses_the_net_wide_label`</sub>
- ラベルでつなぐかたまりにつながる接地の印は消されず、印の名前 (GND) でほかの端とつながる。 <sub>`a_ground_mark_in_a_label_joined_cluster_is_never_deleted`</sub>
- 1つの部品にだけ配線された接地の印は、配線ごと図面に残り、部品と一緒に動く。 <sub>`a_ground_mark_wired_to_a_part_stays_with_its_wire`</sub>
- 印のピンと同じ単位のピンを直接結ぶ配線は残し、両端には短い線を出さない。 <sub>`a_wire_between_a_mark_and_a_pin_of_its_unit_is_kept`</sub>
- 残した配線は、端を持つ単位の移動量だけ動かした写しになる。 <sub>`a_kept_wire_is_copied_with_its_unit_movement`</sub>
- もともと重なっている (0.5mm以内に近い) 2つの単位は、互いの位置を変えない。 <sub>`units_that_already_overlap_keep_their_relative_position`</sub>
- 外接矩形が0.5mm以内に近づく移動は重なりとして断り、0.6mm離れるなら許す。 <sub>`closing_within_half_a_millimetre_counts_as_overlap`</sub>
- 何も邪魔が無いと、短い線はピンの向きへまっすぐ2.5mm出て、先に選んだ名前のラベルが付く。 <sub>`a_free_pin_gets_a_straight_stub_of_2_5_mm`</sub>
- 真っすぐな短い線がどれも他の線に当たるときは、曲げて、その線を避ける。 <sub>`a_blocked_pin_gets_a_bent_or_led_stub_that_stays_clear`</sub>
- どの候補もゆとりの距離以内に何かが来るときは、それでも電気的に触れない最初の候補を使う。 <sub>`a_crowded_pin_takes_the_first_stub_that_does_not_touch`</sub>
- 西向きのピンの、タグなしのラベルは、文字が自分の部品に重ならない。文字が収まる長さまで短い線を伸ばす。 <sub>`a_plain_label_on_a_west_pin_keeps_its_text_off_its_own_part`</sub>
- 2.5 mm 離れた2つのピンのラベルは、文字が互いに重ならない。 <sub>`labels_on_neighbouring_pins_do_not_overlap_their_texts`</sub>
- タグ付きの手本のラベルが西へ出る短い線に付くときは、旗の本体がピンと反対を向く側のタグになる。 <sub>`a_tagged_label_on_a_west_stub_gets_its_body_away_from_the_pin`</sub>
- どの短い線にも文字の置き場が無いときは、文字を調べずに選ぶ短い線と同じものになり、ピンからつながる。 <sub>`a_boxed_in_pin_keeps_the_stub_chosen_without_the_text_check`</sub>
- 文字の置き場のために伸ばす短い線は、そのために他の部品の外形を突き抜けない。 <sub>`a_stub_lengthened_for_its_text_does_not_run_through_another_part`</sub>
- 文字の置き場のために伸ばす短い線は図枠の内側にとどまり、図枠からはみ出して並べ直しが断られることはない。 <sub>`a_stub_lengthened_for_its_text_stays_inside_the_frame`</sub>
- 先に置いた短い線とその先は、次の短い線が避けるものに加わる。 <sub>`a_placed_stub_is_avoided_by_the_next`</sub>
- 端子が全て同じ単位にあるかたまりは、単位1つのかたまりと見なす。 <sub>`single_unit_detects_clusters_inside_one_unit`</sub>
- 部品とその部品の接地の印の間の配線は、元の形のまま部品と一緒に動き、引き直さない。 <sub>`a_wire_inside_one_unit_moves_rigidly_with_it`</sub>
- 検算の断り文は、つながり方が変わったピンを「参照記号.ピン番号」で、前と後に分けて書く。 <sub>`the_self_check_names_the_pins_whose_net_changed`</sub>
- 参照記号の無い部品のピンは、idの先頭の文字で書く。 <sub>`a_pin_without_a_reference_is_named_by_its_id`</sub>
- 短い線の検査は、触れたものを書く: 他の配線・ラベル・ジャンクション・部品のピン。 <sub>`the_stub_check_names_a_touched_label_and_pin`</sub>
- 短い線の上にジャンクションがあれば、検査は「ジャンクション」と書く。 <sub>`the_stub_check_names_a_touched_junction`</sub>
- ピンの上のラベルが離れて別のピンの上に乗ると、断り文は離れた組と新しく重なった組を書く。 <sub>`the_self_check_names_separated_and_new_pin_contacts`</sub>
- 引けないかたまりがあっても、引けるネットは引き直され、引けなかったかたまりは短い線とラベルでつながる。 <sub>`routing_goes_on_around_the_stubs_of_failed_clusters`</sub>
- 伸び縮みで、動いた線分から枝の線が外れる (T字のつなぎ目が離れる) なら断り、かたまりはラベルでつなぐ。 <sub>`stretching_is_refused_when_a_t_joint_would_come_loose`</sub>
- 伸び縮みで、線分の途中にあるピンが線から外れるなら断る。 <sub>`stretching_is_refused_when_a_mid_segment_terminal_would_come_off`</sub>
- 伸び縮みで、ジャンクションが動いた線分から外れるなら断る。 <sub>`stretching_is_refused_when_a_junction_would_come_off`</sub>
- 曲がり角から出る枝の線とそこのジャンクションは、曲がり角が動くと一緒に動き、かたまりはつながったまま。 <sub>`a_branch_at_a_bend_follows_the_bend`</sub>
- 引けないかたまりで、伸び縮みさせると線の途中のピン (整列で動く部品) が外れるなら、ラベルでつなぎ、並べ直し全体は断らない。 <sub>`a_stretch_that_would_drop_a_mid_wire_pin_falls_back_to_labels`</sub>
- 同じ回に置いたラベルの短い線と交わる経路は、次の回にその線を避けて引き直し、触れない経路はそのまま使う。 <sub>`a_route_crossed_by_a_new_stub_is_routed_again_next_round`</sub>
- 検算は、部品を消す計画を断る (ピンの無い部品でも)。 <sub>`the_self_check_refuses_a_deleted_part`</sub>
- 「BUS.VBUS」のようなポートの接点の名前は、代わりのラベル名に借りない (その文字のラベルは図面に無いため)。 <sub>`contact_net_names_are_not_borrowed_for_labels`</sub>
- 点の無い配線を残す線に指定しても、止まらずに飛ばす。 <sub>`a_kept_link_without_points_is_skipped`</sub>
- どの短い線の候補も何かに触れるときは 2.5 mm のまっすぐな線を使い、検算がそれを断る (短い線のことを挙げて)。 <sub>`a_stub_with_no_free_candidate_is_refused_by_the_stub_check`</sub>

### draft

- 下書きの元の図を読むとき、別のシートでネットラベルを置いただけのピンも、そのネットに入れます。 <sub>`the_source_nets_include_a_pin_that_only_has_a_label`</sub>
- 下書きの見本の元の図のファイルを作り直す。普段は走らせず、手で動かしたときだけ作り直す。 <sub>`write_the_draft_fixture`</sub>
- 空白だけの計画のシート名は断られる。 <sub>`a_blank_planned_name_is_refused`</sub>
- 同じ計画のシート名が2回 (前後の空白は無視) あると断られ、その名前が文に出る。 <sub>`a_duplicate_planned_name_is_refused`</sub>
- 見本として作った元の図は読み込めて、検証しても間違い(エラー)が1件も出ない。 <sub>`the_draft_fixture_loads_and_verifies_clean`</sub>
- 機器の箱が持つのは、ほかのピンと結ばれているネットのピンだけで、つながりのないピンは持たない。 <sub>`a_view_carries_only_the_pins_in_use`</sub>
- 相手のいない1本だけのネットのピンは外し、外した理由を残す。 <sub>`a_pin_on_a_one_pin_net_is_skipped_with_a_reason`</sub>
- どの配線にもつながっていないピンも外し、「つながっていない」という理由を残す。 <sub>`a_pin_on_no_net_is_skipped_with_a_reason`</sub>
- pins の指定があると、その機器は挙げたピンだけを持つ。 <sub>`the_pins_option_limits_a_view`</sub>
- 描くピンが1本もない機器はシートに置かず、そのピンは外したものとして残す。 <sub>`a_unit_without_a_drawable_pin_is_dropped`</sub>
- 機器には、並べて書いたとおりの列と行が付く。 <sub>`units_keep_their_column_and_row`</sub>
- ブロックの機器は箱にし、ライブラリの部品(抵抗)は部品のまま置く。 <sub>`a_library_symbol_stays_a_symbol`</sub>
- ネットの全てのピンがこのシートにあるなら、内部のネットになる。 <sub>`a_net_with_all_pins_on_the_sheet_is_internal`</sub>
- ネットのピンの一部がほかのシートにあるなら、シートから出ていくネットになる。 <sub>`a_net_with_pins_elsewhere_is_leaving`</sub>
- power_nets と ground_nets に挙げたネットは、電源・接地の種類になる。 <sub>`listed_power_and_ground_nets_get_their_class`</sub>
- ground_nets を省くと、印のあるネットは全て接地になる(電源に挙げたネットは除く)。元の図が使う印の種類も覚える。 <sub>`ground_nets_default_to_nets_with_a_mark`</sub>
- 印の付いたネットに自分のピンしかなくても、そのピンには印を描くので「使われている」として持つ。 <sub>`a_ground_pin_alone_on_its_net_is_in_use`</sub>
- 番号付きのピンが互いの名前や別のピンの番号と同じ名前を持つブロック (PX と PX_2 がどちらも名前 PX、GND と GND_2 がどちらも GND、1 と 2 がどちらも COM) は元の図で正しく、下書きはその全ての番号と名前を保ったビューを作る。 <sub>`numbered_pins_that_share_names_are_drafted_with_their_names`</sub>
- 番号と名前が同じピンは、同じ名前の別のピンがその機器に無ければ、これまでどおり番号なしで書かれ、ビューの見た目は変わらない。 <sub>`a_pin_named_like_its_number_alone_keeps_the_short_form`</sub>
- 1つの機器に同じ鍵のピンが2本あるとビューに描けず、断る文は機器とピンを挙げる。 <sub>`a_real_key_collision_is_refused_naming_the_unit_and_the_pin`</sub>
- destinations に書いた行き先は、名前を挙げたネットに付く。 <sub>`a_destination_is_kept_on_its_net`</sub>
- 名前(ネットラベル)のあるネットは、そのラベルの名前を使う。 <sub>`a_labelled_net_keeps_its_label_name`</sub>
- 名前のないネットは、元の図のネット全体の最初のピンで名前を決めるので、どのシートから下書きしても同じ名前になる。 <sub>`unlabelled_net_name_is_the_same_on_every_sheet`</sub>
- ピン番号の並びは数の大きさで決める。U2.9 は U2.10 の前、U2 は U10 の前に来る。 <sub>`natural_order_puts_nine_before_ten`</sub>
- 下書きの依頼はJSONから読め、省いた項目は既定値になり、知らない項目があれば読み込みを断る。 <sub>`a_request_reads_with_defaults_and_refuses_unknown_fields`</sub>
- 元の図にない参照記号を挙げると断り、その参照記号を文に入れる。 <sub>`an_unknown_reference_is_refused`</sub>
- 同じ参照記号を2回挙げると断る。 <sub>`a_reference_listed_twice_is_refused`</sub>
- columns に空白の参照記号があると、列の番号を挙げて断る。 <sub>`a_blank_reference_is_refused`</sub>
- 元の図で何個かのシンボルで描いたライブラリのシンボルの機器 (リレーのコイルと接点など) は、1つのシンボルとして置けないので断る。 <sub>`a_library_unit_drawn_by_several_symbols_is_refused`</sub>
- その機器にないピンの番号を pins に挙げると断る。 <sub>`an_unknown_pin_key_is_refused`</sub>
- columns にない参照記号を pins に挙げると断る。 <sub>`a_pins_entry_for_a_reference_not_in_columns_is_refused`</sub>
- 元の図にないネット名は、power_nets・ground_nets・destinations のどれに書いても断り、項目名とネット名を文に入れる。 <sub>`an_unknown_net_is_refused_in_each_option`</sub>
- 同じネットを電源と接地の両方に挙げると断る。 <sub>`a_net_in_both_power_and_ground_is_refused`</sub>
- 開いているプロジェクトにすでにあるシート名を付けると断る。 <sub>`a_sheet_name_in_use_is_refused`</sub>
- シート名が空(空白だけも同じ)だと断る。 <sub>`a_blank_name_is_refused`</sub>
- 列が0個、または9個以上だと断る。 <sub>`zero_or_nine_columns_are_refused`</sub>
- ピン間隔が 2.5 でも 5.0 でもないと断る。 <sub>`a_pitch_other_than_two_values_is_refused`</sub>
- 開いているプロジェクトの部分表示がすでに出しているピンを使うと断り、そのピンを文に入れる。 <sub>`a_pin_already_shown_by_a_view_is_refused`</sub>
- 同じ機器の部分表示でも、別のピンを出しているだけなら下書きを断らない。 <sub>`a_view_of_other_pins_does_not_stop_the_draft`</sub>
- 開いているプロジェクトにすでに同じ参照記号のライブラリの部品があると断る。 <sub>`a_library_symbol_already_on_a_function_sheet_is_refused`</sub>
- 描くピンがどの機器にも1本もないときは断る。 <sub>`no_carried_pin_is_refused`</sub>
- 描くピンが接点をもつポートのピンだと断る。 <sub>`a_port_with_contacts_is_refused`</sub>
- 描くピンのネットが多芯ケーブルの芯を通っていると断る。 <sub>`a_net_through_a_cable_core_is_refused`</sub>
- 箱は、運ぶことになったピンだけを持ち、部分表示の印が付き、ピンの文字は2.2mm以上の高さになる。 <sub>`a_box_carries_only_its_pins_and_is_a_view`</sub>
- 抵抗のようなライブラリのシンボルは箱にせず、元の参照記号・値・向きのまま同じシンボルを置く。 <sub>`a_library_symbol_is_placed_as_it_is`</sub>
- 相手のピンがすべて左の列にあるピンは、箱の左側に出る。 <sub>`a_pin_with_peers_on_the_left_goes_left`</sub>
- 相手のピンがすべて右の列にあるピンは、箱の右側に出る。 <sub>`a_pin_with_peers_on_the_right_goes_right`</sub>
- 相手が左右に同じ数あるときは、左側に出る。 <sub>`a_tie_goes_left`</sub>
- このシートに相手のいないピンは、最後の列の機器なら右側、それ以外は左側に出る。 <sub>`a_pin_with_no_peer_goes_right_only_in_the_last_column`</sub>
- 電源のピンは左側の最初の行、接地のピンは左側の最後の行に並び、信号のピンとは1行のすき間で区切られる。 <sub>`power_pins_come_first_and_ground_pins_last_on_the_left_side`</sub>
- 電源・接地のピンしか持たない機器も、印だけを付けた箱として描かれる。 <sub>`a_unit_with_only_power_pins_is_drawn_with_marks`</sub>
- 2つの箱のあいだの線が交差しないように、元の順序が逆でもピンの並びを入れ替える。 <sub>`straight_connections_do_not_cross`</sub>
- 同じ入力からは、いつも同じ配置ができる。 <sub>`the_same_request_gives_the_same_layout`</sub>
- 電源のピンには、ネット名を値にした電源の印が付く。短い線 (その辺のいちばん広い番号に合わせた長さ) の先から、引き出しがピン間隔ぶん上へ伸びて箱から離れる向きへ曲がり、その先に印が立つ。 <sub>`each_power_pin_gets_its_own_rail_mark_named_after_the_net`</sub>
- 接地の印は、モデルが示す元の図の印のシンボルを使う。値からネット名を取るシンボルなら、値にネット名を入れる。 <sub>`ground_uses_the_marks_symbol_of_the_source`</sub>
- 元の図に接地の印が無いときは、ライブラリの電源の印を下向き (180度回転) にして、ネット名を値にして置く。 <sub>`ground_falls_back_to_the_library_mark`</sub>
- 出ていくネットには札が1つだけ付き、列の順で最初のピンに下がる。このシートでも配線するネットなら、札はそのピンの短い線の先のさらに5mm先にあり、短い線の先と札のすべてが配線の端になる。 <sub>`a_leaving_net_gets_one_tag_at_the_first_pin_in_column_order`</sub>
- 持っているピンが1本だけの出ていくネットには、タグが付くが、配線の端は作らない。 <sub>`a_leaving_net_with_one_pin_has_no_terminal`</sub>
- 右側のピンのタグは外向き (tag_flow = out)、左側のピンのタグは本体が外側 (左) に伸びる向きで、out は付かない。 <sub>`a_tag_on_a_right_side_pin_points_outward`</sub>
- destinations に書いた行き先は、タグの行き先の文字になる。 <sub>`a_destination_option_becomes_the_tags_destination`</sub>
- 隣り合うピンのタグは、ピン間隔が5mmでも2.5mmでも、互いに触れない。 <sub>`tags_on_adjacent_pins_do_not_touch`</sub>
- 札は、後から中に書かれる他のシートの名前の場所を空けておく。配線が近づかない範囲は、10文字の行き先と、開いているプロジェクトの最も長いシート名を入れた旗を含む。 <sub>`a_tag_reserves_room_for_ten_characters_and_the_longest_sheet_name`</sub>
- 行き先の名前の集合から作る最も広い文字は、1つならその名前、2つならつないだもの、3つ以上なら広い2つに「他」を付けたものになる。 <sub>`the_widest_destination_text_follows_the_flag_rules`</sub>
- シートが最後にどの順に並んでも、旗に書かれる文字 (シート順で最初の2つの名前と、3つ以上なら「他」) は、確保した文字 (いちばん広い2つの名前をつないだもの) より広くならない。 <sub>`the_reserved_text_covers_every_order_the_export_can_print`</sub>
- 名前だけの計画のシートは、どの札の行き先にもなりうる。自分の名前は数えず、10文字の下限は付けない。 <sub>`name_only_entries_reserve_for_every_tag_and_the_own_name_is_left_out`</sub>
- 項目に機器とピンを書いた計画のシートは、そのピンを載せるネットの札だけの行き先になる。ネットAは他の1枚、Bは2枚、Cはどこへも行かない。 <sub>`an_object_entry_is_a_destination_only_for_the_nets_it_carries`</sub>
- 名前だけの項目と機器つきの項目を混ぜると、名前だけの項目は全ての札に、機器つきの項目はそのネットの札にだけ加わる。 <sub>`object_and_name_only_entries_mix`</sub>
- すでにあるシートと同じ名前の計画の項目は、計画ではなく、そのシートのラベルがあるかで数える。 <sub>`an_entry_that_already_exists_counts_by_its_labels`</sub>
- A4で、計画のシートを名前だけで渡すと、どの札も全部の名前の場所を空けるので幅が足りず断られる。同じシートを機器つきで渡すと、そのシートが載せるネットの札だけが場所を空けるので収まる。 <sub>`per_tag_room_lets_a_sheet_fit_that_the_worst_case_refuses`</sub>
- 計画のシートに書いた機器が元の図に無い、またはピンがその機器に無いときは、項目を挙げて断られる。 <sub>`planned_objects_with_unknown_units_or_pins_are_refused`</sub>
- planned_sheets の項目が名前でも {name, units, pins?} でもない (数、units の無い項目、知らない項目のある項目) と、planned_sheets と何番目の項目かを挙げた文で断られる。一覧でないものも planned_sheets を挙げて断られる。 <sub>`a_malformed_planned_entry_is_refused_naming_its_position`</sub>
- 計画のシートは、文字列でも、機器つきの項目でも書け、1つの一覧に混ぜてよい。知らない項目のある項目は断られる。 <sub>`planned_sheets_read_both_forms_from_json`</sub>
- 計画した名前を渡すと、いちばん広い旗が収まるように、渡さないときより1列目の位置が右になる。 <sub>`planned_names_push_the_first_column_right`</sub>
- 変わっていても正しい計画の一覧は受け付け、何度でも同じ幅になる: 50項目、機器の無い項目 (どの札の行き先にもならない)、下書きするシート自身を名前に持つ項目 (数えない)、すでにある名前で別の機器を書いた項目 (そのシートのラベルで数える)。 <sub>`odd_planned_lists_are_accepted_and_deterministic`</sub>
- planned_sheets の無い依頼は空の一覧として読まれ、空の一覧を明示した依頼とまったく同じ配置になる。 <sub>`a_request_without_planned_sheets_lays_out_as_before`</sub>
- 箱の原点・ピン・短い線の先・タグは、どちらのピン間隔でも2.5mmの格子の上にある。 <sub>`every_pin_and_origin_is_on_the_grid`</sub>
- 列は描画範囲の左から、指定した順に、通り道の最小幅以上のすき間をあけて詰めて並び、描画範囲からはみ出さない。 <sub>`columns_are_packed_from_the_left_of_the_drawing_area`</sub>
- 新しいシートの上のものは、何も表題欄に入らない。 <sub>`nothing_enters_the_title_block`</sub>
- 描画範囲より背の高い列は断られ、メッセージに列の番号と超えた量 (mm) が入る。 <sub>`a_column_taller_than_the_area_is_refused_with_the_excess`</sub>
- 列のあいだに配線の通り道をあけられないときは断られ、入りきらない列の番号と超えた量 (mm) が入る。 <sub>`columns_that_leave_no_channel_are_refused`</sub>
- 見て確かめるために、配置した見本のシートを MADAKE_DRAFT_SVG の場所へSVGで書き出す (--ignored で実行する)。 <sub>`write_the_laid_out_sheet_as_svg`</sub>
- 下書きのシートの内部のネットは配線でつながり、機器のピンのまとまりは元の図と全く同じになる。 <sub>`an_internal_net_is_wired_and_the_sheet_netlist_matches_the_source`</sub>
- 3本のピンをつなぐネットは、枝分かれのところに接点の丸がある木として描かれる。 <sub>`a_three_pin_net_gets_a_junction`</sub>
- 下書きのシートには、途中で宙に浮く配線も、使うはずなのに未接続のピンも無い。 <sub>`no_wire_is_dangling_and_no_pin_in_use_is_unconnected`</sub>
- 配線どうしは直角にしか交わらず、並んで重なることも、機器の本体を横切ることも無い。 <sub>`wires_cross_only_at_right_angles_and_stay_off_boxes`</sub>
- 配線を引けないネットは、各ピンに短い線と同じ名前のラベルを付けてつなぐ。引きかけの線は残らず、つながりは変わらない。 <sub>`a_net_the_router_cannot_place_is_joined_by_labels`</sub>
- 計画の数 (機器・ピン・配線したネット・印・タグ) は、シートの中身と一致する。 <sub>`the_plan_counts_match_the_sheet`</sub>
- 同じ依頼を2回計画すると、ランダムな id を出てくる順の番号に置き換えれば、全く同じシートになる。 <sub>`planning_twice_gives_the_same_sheet`</sub>
- シートの外へ出るネットはタグを持ち、そこへ行く配線はタグの短い線の先でちょうど止まるので、ピンとタグは1つのネットになる。 <sub>`a_leaving_net_with_two_pins_is_wired_to_its_tag`</sub>
- 機器つきで3枚を計画すると、SIG_Aの札は他の2枚、SIG_Bは1枚、M1.1はどれも無い分の場所を空ける。3枚を下書きし終えると、書き出しと同じ行き先で描いた旗がどれも空けた場所に収まり、枠からはみ出す札も無い。 <sub>`per_net_reserves_hold_the_real_flags_of_three_drafted_sheets`</sub>
- 計画した3枚をどの順で下書きしても (U2を1枚に載せても、pinsで2枚に分けても、1枚を名前だけで計画しても)、書き出しが描く旗はどれも、そのシートが空けた場所に収まり、検算も枠からはみ出す札を見つけない。 <sub>`every_drafting_order_keeps_each_flag_inside_its_reserve`</sub>
- 出ていくネットをこのシートでも配線するとき、札の旗の上や脇を通る配線は無い。旗に触れるのは、札の点で止まる札自身の線だけ。ピン間隔5mmではほかの線は経路探索のすき間を空け、隣の旗どうしが0.25mmしか離れない2.5mmでも旗に触れる線は無い。 <sub>`no_wire_runs_through_or_along_a_tag_flag`</sub>
- 札は線の行き止まりにある。札の点へ届く線はちょうど1本で、旗はほかの旗にも、機器の外形にも、印にも触れない。 <sub>`a_tag_hangs_at_a_free_end_clear_of_other_tags_boxes_and_marks`</sub>
- 3本以上の線が会う点には必ず接点の丸がある。札への枝と相手への線がピンの短い線の先で分かれるところも同じ。 <sub>`every_point_where_three_wires_meet_has_a_junction`</sub>
- 出ていくネットの配線を引けないときは、札のピンは札まで一直線の線でつなぎ、ほかのピンには同じ名前のラベルを付ける。ピンと札は1つのネットのままで、宙に浮く線も無い。 <sub>`a_tag_stays_joined_when_the_router_gives_up`</sub>
- 札の中に後から書かれる他のシートの名前の場所を空けておく。長い名前のシートを先に下書きしてから2枚目を下書きしても、どちらのシートの配線も広がった旗に近づかない。 <sub>`wires_keep_clear_of_the_sheet_names_that_tags_show_later`</sub>
- 電源・接地の印の図形と名前の文字には、その印自身の短い線を除き、どの配線も経路探索のすき間より近づかない。 <sub>`wires_keep_clear_of_marks_and_their_names`</sub>
- 仕上がったシートでは、機器の原点・ピン・短い線の先・札・印は2.5mmの格子の上にある。1.25mmの経路の格子に乗ってよいのは、引いた配線の曲がりだけ。 <sub>`everything_but_routed_bends_is_on_the_grid`</sub>
- 配線・札・印は図枠の内側から出ず、表題欄 (改訂欄の行を含む) にも入らない。既定の図枠の A3 と A4 でも、余白が広く表題欄の大きい図枠でも同じ。 <sub>`nothing_leaves_the_frame_or_enters_the_title_block`</sub>
- 経路探索は、配置の段から渡された表題欄の矩形に入らない。自由に引いた配線の途中に表題欄を置き直すと、配線はそれを避けて回る。 <sub>`the_router_keeps_out_of_the_title_block_the_layout_reports`</sub>
- 依頼に表題欄が無いとき、新しいシートの品名はシート名になり、他の欄は全て空のままになる。 <sub>`the_drawing_title_is_the_sheet_name_by_default`</sub>
- 依頼の title_block に書いた欄は、品名も含めて既定を置き換え、書かなかった欄は既定のままになる。 <sub>`title_block_fields_in_the_request_override_the_defaults`</sub>
- 下書きの表題欄は、開いているプロジェクトの会社名と共通の図番で始まる。計画の中での位置と、依頼に書いた表題欄はそれより優先する。 <sub>`a_draft_starts_with_the_project_wide_title_block_values`</sub>
- 表題欄に無い欄名を書いた依頼は断られ、その欄名が文に出る。 <sub>`an_unknown_title_block_field_is_refused`</sub>
- 表題欄の自由な欄の名前が a-z・0-9・_ の1〜32文字でなければ、set_title_block と同じく断られ、文に title_block.fields が出る。 <sub>`a_bad_free_field_name_in_title_block_is_refused`</sub>
- planned_sheets があると、図番は「k/n」(計画のn枚の中でこのシートが何番目か。名前は前後の空白を無視して比べ、文字列の項目でも詳しい項目でも同じ) になり、計画が1項目だけなら「1/1」になる。 <sub>`the_drawing_number_is_the_position_among_the_planned_sheets`</sub>
- このシートの名前が計画の項目に無いときは、図番は空のままになる。 <sub>`the_drawing_number_is_left_alone_when_the_sheet_is_not_planned`</sub>
- title_block に図番を書けば、計画の位置から決まる図番より優先され、空の図番を書いた場合も同じになる。 <sub>`a_drawing_number_in_the_request_is_not_replaced_by_the_planned_position`</sub>
- 下書きしたシートの絵には、図枠の表題欄の中にシート名が品名として印字される。 <sub>`the_drawn_sheet_prints_its_name_inside_the_title_block`</sub>
- 品名の欄に収まらない長いシート名は、文字を小さくして表題欄の中で終わるように印字され、短い名前はふつうの文字の大きさのままになる。 <sub>`a_long_sheet_name_is_shrunk_to_fit_the_title_block`</sub>
- 下書きのシートは、ゴールデンファイル (id は出てくる順の番号に置き換え) と全く同じ絵になる。ファイルを作り直すときは MADAKE_UPDATE_DRAFT_GOLDEN=1 を付ける。 <sub>`a_drafted_sheet_renders_like_the_golden_file`</sub>

### draft_channel_tests

- 1本だけのネットは、いちばん左の位置、つまり最初のトラックに置く。 <sub>`a_single_net_takes_the_first_track`</sub>
- 幹の範囲を両側に5mm広げても重ならない2本のネットは、1つのトラックを分け合える。 <sub>`nets_with_distant_spans_share_one_track`</sub>
- 範囲のあいだがちょうど10mm (広げた範囲が触れるだけ) なら相乗りでき、それより近いと相乗りできない。 <sub>`spans_closer_than_ten_millimetres_do_not_share_a_track`</sub>
- 全ての位置のうち、交差がいちばん少ない位置に置く。2本目は、2か所で交差する右ではなく、交差しない左に置く。 <sub>`the_position_with_the_fewest_crossings_wins`</sub>
- 入れ子の範囲は交差なしで引ける。範囲がいちばん広いネットは外側のトラックに行き、どの枝も他の幹を横切らない。 <sub>`nested_spans_are_assigned_without_a_crossing`</sub>
- 両側の同じ高さにある2つの端は1本の横線になり、トラックは要らない。 <sub>`two_terminals_at_one_height_need_no_track`</sub>
- ネットを渡す順に関わらず結果は同じで、同じネットを2回割り当てても同じ結果になる。 <sub>`the_assignment_does_not_depend_on_the_input_order`</sub>
- どの位置に置いても先に置いたネットに触れてしまうネットは割り当てずに残し、格子の経路探索に任せる。 <sub>`a_net_that_would_short_at_every_position_is_left_unplaced`</sub>
- 枝が別のネットの短い線の先を通ってしまうと短絡なので、そのネットは使えない。その短い線が無ければ使える。 <sub>`a_drop_through_a_foreign_stub_end_is_refused`</sub>
- 枝が動かない接点の丸を通る・札の枝を横切るときは使えない。別の配線の途中を直角に横切るだけなら使える。 <sub>`a_junction_or_a_tag_branch_on_the_way_is_refused_but_a_plain_crossing_is_not`</sub>
- 別のネットの配線と頂点や線の上で触れてしまうネットは使えない。直角に交わるだけなら使える。 <sub>`a_wire_touching_an_accepted_net_is_refused`</sub>
- 端が3つあるネットの配線は、幹1本と、端ごとに1本の枝と、3本以上の端が会う幹の点ごとの接点になる。 <sub>`a_trunk_with_three_drops_has_a_junction_at_the_middle_drop_only`</sub>
- 縦に積んだ2つの機器のあいだの3本のネットは、別々の3本のトラックに縦の幹を1本ずつ持つ。途中の折れは無く、シートの配線は全て2点の直線になる。 <sub>`three_nets_between_stacked_units_get_three_trunks_and_no_jog`</sub>
- トラックは2.5mm間隔で2.5mmの格子の上にあり、両側の列の張り出しから5mm以上離れている。 <sub>`tracks_are_on_the_grid_and_keep_their_distance_from_the_columns`</sub>
- 通り道の配線の頂点は全て2.5mmの格子の上にある。 <sub>`every_vertex_of_a_channel_wire_is_on_the_grid`</sub>
- 隣り合う2つの列の5つの機器にまたがる5ピンのネットは、幹1本と枝5本で描かれ、3本が会う枝ごとに接点の丸がある。通り道にそれ以外の線は無い。 <sub>`a_net_over_five_units_in_two_columns_is_one_trunk_with_five_drops`</sub>
- 1つのネットの5ピンが3つの機器にあるとき (2つの機器は2ピンずつで棒になる)、幹1本と枝3本で描かれる。 <sub>`bars_count_as_one_terminal_each`</sub>
- 両側の同じ高さにある2つの端は、短い線の先から先まで1本の横線になる。幹も接点も無い。 <sub>`terminals_at_one_height_are_one_straight_wire`</sub>
- 2つ先の列まで届くネットは、通り道の中で同じ高さを別のネットの枝が使っていると置ける位置が無い。格子の経路探索が引き、つながりは変わらない。 <sub>`a_net_reaching_two_columns_over_whose_row_is_taken_goes_to_the_grid_router`</sub>
- 組が2つの出ていくネットは、他のシートの名前の既定の余白があっても20mmの通り道で札を幹につける(旗は隣の列の空いた所にかかってよい)。シートに組が1つだけの出ていくネットは配線が無く、札は短い線の先に残る。 <sub>`a_tag_in_a_narrow_channel_moves_to_the_trunk_and_a_single_group_keeps_its_stub_tag`</sub>
- 通り道の幅は10mm + トラック1本につき2.5mmで、20mm以上。トラックは必ず収まる。 <sub>`the_channel_width_follows_the_track_count`</sub>
- 同じ依頼を2回計画すると、ランダムなidを除けば、全く同じ配線になる。 <sub>`planning_twice_gives_the_same_channel_wires`</sub>
- 通り道の配線がふさがれたネット (ここでは幹の上に立入禁止の領域を置く) は格子の経路探索に渡され、それでもつながり、つながりは変わらない。 <sub>`a_blocked_channel_net_is_taken_by_the_grid_router`</sub>
- 基本・棒・積んだ見本のどれでも、どちらのピン間隔でも、下書きのシートは元の図と同じつながりを持ち、札の旗・印・文字の枠・箱に触れる配線は無い。 <sub>`drafted_fixtures_keep_the_connections_and_wires_off_everything`</sub>
- 決まった種から作った200個のでたらめな元の図のどれでも、下書きのシートは元の図と同じつながりを持ち、札の旗に触れる配線は無く、通り道のトラックは全て通り道の中で列から5mm以上離れて格子の上にある。同じ依頼を2回計画すると同じ配線になる。 <sub>`random_sources_keep_the_connections_and_every_track_inside_its_channel`</sub>
- 格子の経路探索が引けないネットに後から付けた札のそばを通ってしまう通り道のネットは、格子の経路探索に渡される。トラックの上にはもう無いが配線はされ、旗に触れる配線は無く、つながりは変わらない。 <sub>`a_channel_net_near_a_later_fallback_tag_is_handed_to_the_grid_router`</sub>
- 1つの通り道の入れ子の40本のネットは、1本も残さず40本のトラックに1秒よりずっと短い時間で割り当てられる。端が30個のネットは幹1本で、内側の28本の枝ごとに接点がある。 <sub>`forty_nets_and_thirty_terminals_are_assigned_quickly`</sub>
- 同じ2本のトラックのあいだに何度も新しいトラックを開いても、トラックは1つの位置に重ならない。触れていないトラックのせいで短絡したり断られたりはしない。 <sub>`many_tracks_opened_in_one_gap_stay_apart`</sub>
- おかしな依頼でも止まらない: 1列だけ、機器1つだけ、機器の中のジャンパだけ、全てのネットが出ていくシートは、通り道が無くても計画できる。 <sub>`odd_requests_plan_without_a_channel`</sub>

### draft_check

- 1枚だけの照合は、そのシートに無い機器を比べないので、元の図の一部を描いたシートは一致する。 <sub>`checking_one_sheet_ignores_devices_that_are_not_on_it`</sub>
- 1枚だけの照合でも、そのシートから外したつながりは不一致として報告する。 <sub>`checking_one_sheet_reports_a_missing_connection`</sub>
- 存在しないシートを照合すると、結果は無い。 <sub>`checking_a_sheet_that_does_not_exist_gives_nothing`</sub>
- 呼び出し側がこれから下書きする全てのシートの名前を渡すと、1列目の左の札は後から足される名前の分の場所を空けておき、どの旗も図枠からはみ出さない。 <sub>`planned_sheets_keep_every_tag_inside_the_frame`</sub>
- 後のシートの名前を渡さないと、同じ左の札の旗は図枠の左端を越えて伸び、検算がそれを知らせる。つながりは合ったままである。 <sub>`without_planned_sheets_the_check_reports_the_flag_that_leaves_the_frame`</sub>
- 旗のはみ出しは `ok` を変えない。`ok` はつながりが同じかどうかだけを表す。 <sub>`layout_ok_false_does_not_change_ok`</sub>
- 既存の2枚の下書きでは、図枠の外へはみ出す札は無く、`layout_ok` は true になる。 <sub>`the_two_sheet_scenario_has_no_tag_outside_the_frame`</sub>
- 旗が図枠の内側の左・右・上・下の縁を越える札、表題欄の中にある札は、はみ出した量 (mm) と一緒に挙がる。描画範囲の中の札は挙がらない。並びはシート順、次にネット名の自然順 (N2 は N10 より先)。 <sub>`tags_outside_are_found_on_every_side_and_in_the_title_block`</sub>
- 枠からはみ出した札は、シートの並び順、次にネット名の自然順で並ぶ。 <sub>`tags_outside_are_sorted_by_sheet_then_net`</sub>
- 元の図を全部合わせて写した2枚の下書きは、検算に通り、数えたネットがすべて一致する。 <sub>`a_full_set_of_drafted_sheets_passes`</sub>
- どのシートにも描かれていないピンは、元のネットの名前つきで「足りない」と報告される。 <sub>`a_pin_on_no_sheet_is_missing`</sub>
- 開いた図にだけあって元の図に無いピンは、「余分」と報告される。 <sub>`a_pin_the_source_does_not_have_is_extra`</sub>
- 片方のシートでタグの名前を変えると、ネットが2つに割れる。検算は元のネットの名前と2つの組を示す。 <sub>`a_tag_renamed_on_one_sheet_splits_the_net`</sub>
- 元では別のネットだった2本が開いた図で1本につながると、「混ざった」と報告される。 <sub>`two_source_nets_joined_by_a_wire_are_merged`</sub>
- 無視する参照記号に挙げた機器は両側から除かれるので、描いていない機器でも「足りない」にならない。 <sub>`ignored_references_are_left_out`</sub>
- 3枚のシートにピンがあるネットは、どのシートにもタグがあり、1本のネットとして数えられる。 <sub>`a_net_over_three_sheets_is_one_net`</sub>
- 電源のネットの名前が別のシートでは普通のタグになっていても、同じ名前の印とタグは1本のネットになる。 <sub>`power_marks_and_tags_of_one_name_are_one_net`</sub>
- 検算は、元の図も開いたプロジェクトも書き換えない。 <sub>`the_check_changes_nothing`</sub>
- 一覧は自然順に並ぶ。U2 は U10 より前、ピン 9 は 10 より前。 <sub>`lists_are_in_natural_order`</sub>
- 描いてあるのにどこにもつながっていないピンは、「足りない」ではなく「割れた」に出る。 <sub>`an_unconnected_view_pin_is_split_not_missing`</sub>

### draft_look_tests

- 棒・長い番号の見本の元の図のファイルを作り直す。普段は走らせず、手で動かしたときだけ作り直す。 <sub>`write_the_bars_fixture`</sub>
- 1つの機器の3本の接地ピンは隣の行に番号順に並び、縦の棒でつながって、接地の印を1つだけ持つ。棒の下の端からピン間隔ぶん下へ伸び、箱から離れる向きへ曲がった先に印が下がる。 <sub>`three_ground_pins_of_one_unit_get_one_mark_at_the_lower_end_of_a_bar`</sub>
- 1つの機器の2本の電源ピンは、電源の印を1つだけ持つ。印は棒の上の端からピン間隔ぶん上へ伸びて箱から離れる向きへ曲がった先に立つ。 <sub>`two_power_pins_of_one_unit_get_one_mark_at_the_upper_end_of_a_bar`</sub>
- 棒には、3本の端が会う所 (真ん中のピンの短い線の先と、印の引き出しが出る端) に接点の丸が付き、反対の端には付かない。 <sub>`a_bar_has_a_junction_where_three_ends_meet`</sub>
- 1つの機器の2本のピンで運ぶ信号のネットは、同じ辺の隣の行に番号順に並ぶ。 <sub>`pins_of_a_signal_group_are_in_adjacent_rows_in_key_order`</sub>
- 1つの機器の中だけのジャンパ (同じネットの2本のピンだけ) は棒だけでつなぐ。配線は引かず、ラベルも付けないが、2本のピンは同じネットのまま。 <sub>`a_jumper_inside_one_unit_is_only_a_bar`</sub>
- 1つの機器の2本のピンで運ぶ出ていくネットは、札が1つだけで、棒の端に下がる。配線は引かない。 <sub>`a_leaving_net_carried_by_two_pins_of_one_unit_has_one_tag_on_the_bar`</sub>
- 2つの機器がそれぞれ棒でまとめたピンを持つネットは、2本の棒のあいだを配線1本でつなぐ。 <sub>`a_net_between_two_groups_is_one_routed_wire`</sub>
- 棒のまとまりの配線の端は、相手のピンにいちばん近い棒の端にある。 <sub>`the_terminal_of_a_group_is_the_bar_end_nearest_to_its_peers`</sub>
- 結果の marked は印の数であってピンの数ではない。3本の接地ピンを棒でまとめれば、接地の印は1つと数える。 <sub>`marked_counts_marks_not_pins`</sub>
- 印は、まわりの行のピン番号・短い線・文字に重ならない。 <sub>`marks_do_not_overlap_the_rows_around_them`</sub>
- 辺のすべてのピンの短い線は、その辺のいちばん広い番号に合わせた同じ長さになる (5mm以上、番号の幅+2.5mmを2.5mm刻みに切り上げ)。6文字の番号の辺は12.5mm、2桁の辺は7.5mm、1桁の辺は5mm。 <sub>`the_stub_length_follows_the_widest_number_of_a_side`</sub>
- 番号が1桁のときは、短い線は今までどおり5mmのまま。 <sub>`short_numbers_keep_the_five_millimetre_stub`</sub>
- 印・札・棒・配線のどれも、印字されたピン番号に重ならない。 <sub>`nothing_overlaps_a_printed_pin_number`</sub>
- 配線を引けないネットは、各端の短い線の先に札 (行き先なし、旗は箱から離れる向き) を付ける。ただのラベルは使わない。 <sub>`a_failed_net_gets_tags_at_the_stub_ends`</sub>
- 札は、同じネットがすでにある他のシートの名前を、旗に書かれるとおりにつないだ分の場所を空ける (2枚の名前と「他」)。 <sub>`a_tag_reserves_room_for_the_sheets_that_already_carry_the_net`</sub>
- 札の旗は、行き先の文字の場所を含めて、A3でもA4でも描画範囲の中に収まる。 <sub>`every_tag_flag_stays_inside_the_drawing_area`</sub>
- 同じネットをすでに持つ他のシートの名前まで含めると札が描画範囲の右の縁を越える依頼は、A4でもA3でも、列の番号と超えた量 (mm) を挙げて断る。 <sub>`tags_that_would_cross_the_edge_are_refused_with_column_and_excess`</sub>
- 行き先の文字が長すぎて収まらないときも、同じ形で断る。 <sub>`a_destination_too_long_for_the_sheet_is_refused`</sub>
- 列k+1は、列kの右の張り出しから通り道1つぶん (20mmと、10mm+トラック1本につき2.5mmの大きい方) あけて始まり、最初の列は描画範囲の左端から始まる。 <sub>`columns_are_packed_with_the_channel_rule`</sub>
- ネットが少ないときの通り道は20mmで、列が1つだけでも描画範囲の中央ではなく左端に置く。 <sub>`a_single_column_sits_at_the_left_edge`</sub>
- 機器の印は、その機器自身の参照記号の文字にも、下に積んだ次の機器の参照記号の文字にも触れず、すき間はピン間隔4つぶん以上ある。 <sub>`marks_keep_clear_of_the_captions_and_the_gap_stays_four_pitches`</sub>
- シートの上の相手が全て同じ列にあるピンは右の辺に置く。ただし最後の列では左の辺に置く。 <sub>`a_pin_with_peers_only_in_its_own_column_goes_right_except_in_the_last_column`</sub>
- 相手が混ざるときは、同じ列の相手は数えない。左に1つ・同じ列に2つの相手を持つピンは、最後の列でも左に置く。 <sub>`same_column_peers_do_not_vote_in_a_mixed_case`</sub>
- 積んだ列の右の通り道には、その列の機器どうしをつなぐネットのトラックが入るので、幅は必要なトラックの数に従う (離れたネットは1つのトラックを分け合う)。ネットの数ではない。 <sub>`the_channel_counts_the_nets_inside_a_column`</sub>
- 積んだ見本・基本の見本・棒の見本を下書きしても、つながりは変わらない。シートの機器のピンのまとまりは、どちらのピン間隔でも、経路をあきらめたときも、元の図と同じ。 <sub>`the_pin_groups_of_drafted_sheets_equal_the_source`</sub>
- 札の旗 (書き出しが書く行き先を入れたもの) を横切る配線も触れる配線も無い。1つの列に積んで互いに配線した機器と2枚のシート名を持つ札の見本でも、基本の見本でも、どちらのピン間隔でも、経路をあきらめたネットがあるとき (代わりの札も障害物) でも同じ。 <sub>`no_wire_crosses_or_touches_a_tag_flag`</sub>
- 経路をあきらめたネットの札は組の棒の上の端に下がるので、棒は札の点でしか旗に触れない。 <sub>`a_fallback_tag_hangs_at_the_upper_end_of_its_bar`</sub>
- どの組の配線の端も、相手にいちばん近い棒の端になる。相手が全て上か同じ高さなら上の端、全て下なら下の端、上にも下にもあれば真ん中 (格子の上)。 <sub>`every_group_terminal_is_the_bar_end_nearest_to_its_peers`</sub>
- どの印の文字も、全ての配線 (棒・短い線・印の引き出し・引いた配線) とピン番号にかからず、印どうしも触れない。電源の組でも接地の組でも、ピン間隔5.0でも2.5でも、1つの辺に電源と接地の組が2つずつあっても同じ。 <sub>`mark_texts_are_clear_of_wires_and_pin_numbers`</sub>
- 下書きのシートでは、印字されたピン番号が箱の外形にもピン名にも触れない。6文字の番号でも、ピン間隔2.5でも同じ (箱は番号を辺の外で終わらせる)。 <sub>`no_pin_number_touches_the_box_outline_or_a_pin_name`</sub>
- 左の列にも右の列にも相手がいるネットの、1つの機器にある2本のピンは、同じ辺の隣の行に並んで1本の棒でつながる。反対側の辺にそのネットのピンは出ない。 <sub>`pins_of_one_net_on_one_unit_share_one_side_and_one_bar`</sub>
- 相手がほかの列にいるときは、その相手だけで決める。全て左の列なら左、全て右の列なら右に置く。 <sub>`the_side_follows_the_peers_in_other_columns`</sub>
- 左右の両方に相手がいるときは、相手の多い側に置き、同数なら左に置く。 <sub>`the_side_with_more_peers_wins_and_a_tie_goes_left`</sub>
- 相手が全て同じ列の機器にあるピンは右に置く。最後の列では左に置く。 <sub>`peers_only_in_the_own_column_put_the_pin_right_or_left_in_the_last_column`</sub>
- 同じ列の相手の方が多くても、ほかの列の相手が決める。積んだ2つの機器のネットが左の列の機器にも届くなら、2つとも左の辺に置く。 <sub>`own_column_peers_do_not_vote_when_another_column_has_a_peer`</sub>
- 1つの機器の中だけのジャンパ (ネットのピンが全てその機器にある) は従来どおりの辺に置く。左で、最後の列では右。 <sub>`a_jumper_inside_one_unit_goes_left_or_right_in_the_last_column`</sub>
- 見て確かめるために、棒の見本を下書きしたシートを MADAKE_DRAFT_SVG の場所へSVGで書き出す (--ignored で実行する)。 <sub>`write_the_bars_sheet_as_svg`</sub>
- 見て確かめるために、積んだ見本を2通り (積んだ列がSYの前・最後の列) に下書きしたシートを、MADAKE_DRAFT_SVG_DIR のフォルダへSVGで書き出す (--ignored で実行する)。 <sub>`write_the_stacked_sheets_as_svg`</sub>
- 手元のファイルの依頼を順に下書きして、シートをSVGで書き出し、見て確かめる (--ignored で実行。環境変数 MADAKE_DRAFT_REQUESTS と MADAKE_DRAFT_OUT を指定する。無ければ何もしない)。 <sub>`draft_requests_from_a_file_for_looking`</sub>

### draft_span_tests

- 見て確かめるために、通り道の幹と札の見本を下書きしたシートを、MADAKE_DRAFT_SVG_DIR のフォルダへSVGで書き出す (--ignored で実行する)。 <sub>`write_the_span_sheets_as_svg`</sub>
- 3つの列に端があるバスは、列1と列2のあいだの通り道に幹1本で引かれ、端ごとに1本のまっすぐな横の枝が付く。どの箱の上も配線は通らない。 <sub>`a_bus_over_three_columns_is_one_trunk_with_straight_drops`</sub>
- 2列目の箱が枝の高さに立ちふさがるときは、バスは幹で引かれない。格子の経路探索が引き、箱の上は通らず、つながりは変わらない。 <sub>`a_box_in_the_row_of_a_drop_sends_the_bus_to_the_grid_router`</sub>
- 端が全て、通り道より前の列の機器の右辺か、後ろの列の機器の左辺にあるネットは、その通り道の候補になる。枝は間の通り道を通り抜ける。 <sub>`a_net_is_a_candidate_for_every_channel_that_all_its_terminals_face`</sub>
- 候補の通り道が複数あるときは、番号が小さい通り道ではなく、枝の合計がいちばん短い通り道を使う。最後の列に積んだ2つの機器は隣の通り道、最初の列に積んだ2つは、その隣の通り道を使う。 <sub>`the_channel_with_the_shortest_drops_wins`</sub>
- 枝の合計が同じなら小さい番号の通り道を選び、外された通り道は飛ばして次の通り道を選ぶ。 <sub>`equal_lengths_take_the_lower_channel_and_an_excluded_channel_is_skipped`</sub>
- 他の通り道を通り抜ける枝は、その通り道の幹を途中で直角に横切るだけで、幹の端には乗らない。その通り道の幅は、その通り道自身のトラックの数のままになる。 <sub>`a_drop_through_another_channel_crosses_its_trunk_at_a_right_angle`</sub>
- 通り道のトラックの割り当てでは、その通り道を通り抜ける枝は動かない線として数える。幹の端がその枝の高さになる位置は選べない。 <sub>`a_through_drop_is_a_fixed_line_in_the_track_assignment`</sub>
- 同じ依頼を2回計画すると配線は全く同じで、決まった配置も同じになる。 <sub>`the_bus_sheet_is_the_same_every_time`</sub>
- 出ていくネットが隣り合う列の2つの機器を結ぶとき、幹の端に札を付けて引く。ピンに札の枝は無く、旗は何にも触れず、シートのネットリストは両方のピンと札の名前をつなぐ。 <sub>`a_tagged_net_between_two_units_has_its_tag_at_the_end_of_the_trunk`</sub>
- 札の位置は決まった順に試す。長さは5・10・15…40mm、各長さで上の右・上の左・下の右・下の左。札が取った位置をふさぐと、より後ろの位置へだけ動き、10mmより長い位置も使われ、全部ふさぐと札は枝に残る。 <sub>`the_tag_positions_are_tried_in_a_fixed_order_over_lengths_up_to_forty_millimetres`</sub>
- 組のいちばん下のネットでは、空いているのは下の位置なので、最初に取る位置は下の位置で、順は前へだけ進む。 <sub>`the_tag_of_a_bottom_net_takes_a_bottom_position_first`</sub>
- 幹へ動かした札を、あとのネットは避ける。同じ2つの機器のあいだに、札付きのネット3本と普通のネット2本があっても、他のネットの配線は旗の0.5mm以内に近づかず、つながりは変わらない。 <sub>`later_nets_avoid_a_flag_that_moved_to_a_trunk`</sub>
- 3枚の計画に完全な planned_sheets を付けてどの順に下書きしても、開いたプロジェクトの旗は全て図枠の中にあり、検算は「はみ出す札なし」で、元の図と同じつながりを返す。 <sub>`three_planned_sheets_drafted_in_every_order_keep_every_flag_inside`</sub>
- 配線の記録は、ネットを邪魔したものを名前で挙げる。2列目の箱に枝が当たるバスは、候補の通り道が「どの高さで、どの箱に」と理由つきで外され、格子の経路探索が引いたと記録される。 <sub>`the_routing_log_names_the_box_that_blocked_a_drop`</sub>
- 配線の記録は、試した札の位置を並べる。幅を正確に確保したときは、最初の位置が使われ、記録にそう残る。 <sub>`the_routing_log_lists_the_tag_positions_that_were_tried`</sub>
- 通常の20mmの通り道で、他のシートの名前の既定の余白があっても、札付きのネットの札は、隣の列が空いている幹の端に付く。旗は隣の列の帯の上にかかっても、箱・文字・配線・印のどれにも触れず、つながりは変わらない。 <sub>`a_tag_in_a_narrow_channel_goes_where_the_next_column_is_empty`</sub>
- 図枠の上の縁がふさぐ位置は飛ばされ、記録は「図枠」と名前を挙げる。札は下の位置へ行く。 <sub>`a_position_cut_by_the_frame_is_skipped_and_named`</sub>
- 表題欄がふさぐ位置は飛ばされ、記録は「表題欄」と名前を挙げる。 <sub>`a_position_in_the_title_block_is_skipped_and_named`</sub>
- すでに動かした札の旗の上に重なる位置は飛ばされ、記録はその札のネットの名前を挙げる。 <sub>`a_position_on_another_moved_flag_is_named_by_its_net`</sub>
- 32の位置が全て立入禁止の領域でふさがれると、全て試し、どれも「何が邪魔か」の名前つきで外れ(「列の帯」という理由はもう無い)、札は従来どおり枝に残る。 <sub>`a_tag_with_no_free_position_lists_all_32_with_their_obstacles_and_stays_on_the_branch`</sub>
- 既定の余白でも、幹へ動かした旗から、あとのネット(格子の経路探索が引くものも)は0.5mm以上離れる(込み入った見本で)。 <sub>`with_the_default_room_later_nets_keep_clear_of_a_moved_flag`</sub>
- 完全な planned_sheets のある3枚の計画をどの順に下書きしても、旗は全て図枠の中で確保した幅に収まり、検算は「はみ出す札なし」で、つながりは元の図と同じ。 <sub>`planned_three_sheets_keep_every_flag_inside_the_frame_and_its_reserve`</sub>
- 列の先頭の隙間は、その列の最初の機器をちょうどその mm だけ下げる。他の列は動かず、全てが2.5mmの格子の上に残る。 <sub>`a_spacer_at_the_start_of_a_column_moves_the_first_unit_down_by_that_many_millimetres`</sub>
- 2つの機器のあいだの隙間は、普通のすき間に足される。後ろの機器だけが下がり、前の機器は動かない。 <sub>`a_spacer_between_two_units_moves_only_the_second_down`</sub>
- 続く隙間は足し合わされる。10と15は、25と同じだけ機器を下げる。 <sub>`consecutive_spacers_add_up`</sub>
- 列の末尾の隙間、2.5mmの格子に乗らない値、2.5〜200の外の値は、列の番号と項目の番号を挙げて断る。何も下書きされない。 <sub>`bad_spacers_are_refused_with_the_column_and_the_entry`</sub>
- 参照記号でも {"gap_mm": 数} でもない項目は、依頼を読むときに、columns[c][i] と列・項目の番号を挙げて断る。 <sub>`a_malformed_column_entry_is_refused_naming_its_place`</sub>
- 高さの断りは隙間も数える。収まる列も、隙間で描画範囲を越えれば断られる。 <sub>`the_height_refusal_counts_the_spacers`</sub>
- 隙間の無い依頼は従来どおりに読まれ、列は参照記号だけで、計画も従来の依頼と同じになる。 <sub>`a_request_without_spacers_plans_as_before`</sub>
- 2列目の箱が枝をふさいでいたバスは、隙間でその箱を高さからはずすと、幹1本とまっすぐな枝で引かれ、配線の記録にもそう出る。 <sub>`a_spacer_moves_the_blocking_box_out_of_the_row_and_the_bus_gets_its_trunk`</sub>
- 8列・40個の機器・120本のネット (幹へ動く札と、3つの列をまたぐ枝を含む) のシートは、ゆとりのある時間のうちに計画でき、元の図と同じつながりで、どの旗にも配線が触れず、2回計画しても同じになる。 <sub>`a_sheet_of_eight_columns_forty_units_and_120_nets_plans_quickly_and_soundly`</sub>
- 外した通り道のあとで作り直した配置が幅に収まらない (ネットが別の通り道を広げる) ときは、収まるシートを断らずに、1つ前の配置を使う。そこではそのネットは格子の経路探索が引いている。 <sub>`a_layout_made_again_that_does_not_fit_keeps_the_one_before_it`</sub>
- やり直しは必ず終わる。作り物のでたらめなシートで、配置を作る回数は (ネット, 通り道) の候補の数 + 1 を越えず、どのシートもつながりを保ち、旗に配線が触れず、2回計画しても同じになる。 <sub>`the_retry_loop_ends_within_its_bound_and_random_sheets_stay_sound`</sub>
- 外される機器 (描くピンが無い) の前の隙間は、その列の次の機器へ持ち越される。列の最後の外される機器の前の隙間は、何も下げない。 <sub>`a_spacer_before_a_dropped_unit_moves_on_to_the_next_unit`</sub>
- planned_sheets の項目の units に隙間のオブジェクトを書くと、その項目を挙げて断る。計画のシートは参照記号だけの並びのまま。 <sub>`a_spacer_in_planned_sheets_units_is_refused`</sub>
- 矩形が空いているかの検査は、矩形を外側の格子の線まで広げて調べるので、経路探索のすき間が周り全部で保たれる。旗の右の辺から0.3mm先にある箱は、その辺に最も近い格子の線が旗の内側にあっても、旗を「空いていない」にする。 <sub>`a_rectangle_is_not_free_when_a_box_is_within_the_clearance_of_its_edge`</sub>
- 札のために伸ばした幹は、いちばん上の端の高さを通り抜けるので、そこに接点が付く (枝と、上下の幹の3本が会う)。伸ばした先の札の位置には付かない。 <sub>`an_extended_trunk_gets_a_junction_where_it_passes_its_end_row`</sub>

### draft_summary

- 元の図の一覧は、機器を自然順に並べ、ピンの数を持つ。 <sub>`the_summary_lists_devices_in_natural_order`</sub>
- 一覧はネットの名前を持ち、印のあるネットはその一部である。 <sub>`the_summary_lists_net_names_and_marked_nets`</sub>
- 2個のライブラリのシンボルで描いた機器は、機能シートに置けない。 <sub>`a_device_drawn_by_two_symbols_is_not_placeable`</sub>
- 1つのシンボルで描いた端子台は、端子の数をピンの数として一覧に出て、機能シートに置ける。 <sub>`a_terminal_strip_is_listed_and_placeable`</sub>
- 配線の途中に描いたコネクタの接点は、コネクタごとに1回、専用の理由を付けて一覧に出る。選択できない理由が利用者に分かる。 <sub>`connector_contacts_are_listed_with_their_own_reason`</sub>
- ピンのない機器ブロックは一覧に出るが、描くものがないので置けない。 <sub>`a_device_without_pins_is_not_placeable`</sub>
- 空の図面の一覧は空である。 <sub>`an_empty_drawing_gives_empty_lists`</sub>

### draft_vertical_tests

- 3極の遮断器 (間隔5mmの上向きと下向きのピン) の名前は、全て読める。A3とA4、2つのピン間隔、どの向きでも、旗はほかの旗・配線・シンボルに重ならない。 <sub>`flags_of_close_vertical_pins_never_overlap`</sub>
- 間隔の狭いピンの線は、段をつけた高さで終わる。いちばん右は5mmで、左へ行くほど1段ずつ長く、先は右へ曲がって旗につながる。 <sub>`lines_of_close_vertical_pins_are_stepped`</sub>
- 上向き・下向きのピンが1本だけなら、線は短い5mmのまま。ほかの旗が邪魔をしないため。 <sub>`a_lone_vertical_pin_keeps_the_short_line`</sub>
- ピンを同じシートの中で配線し、そのうえ名前がほかのシートへ続くときも、配線と旗は重ならない。 <sub>`wired_vertical_pins_keep_clear_of_the_flags`</sub>
- 配線を引けないときは、上下のピンそれぞれに名前が付く。その名前どうしも重ならない。 <sub>`names_used_instead_of_wires_do_not_overlap`</sub>
- 間隔の狭い上下のピンに電源と接地の印が混ざっても、ほかのネットとつながらず、旗とも重ならない。 <sub>`marks_on_vertical_pins_join_no_other_net`</sub>
- 端子台は、参照記号と全ての端子を持ったまま1つで描かれる。どの向きでも、つながりは元の図と同じになる。 <sub>`a_terminal_strip_is_drafted_with_the_same_connections`</sub>
- 端子の線は、相手のある側から端子台の外へ出る。端子台の中は通らない。 <sub>`the_line_of_a_terminal_leaves_on_the_side_of_its_partners`</sub>
- 端子台のジャンパと変更した端子番号は、新しいシートに移る。ジャンパでつないだ端子の線は1本で、ジャンパと並ぶ余分な配線は引かれない。 <sub>`jumpers_and_terminal_numbers_are_kept`</sub>
- ジャンパだけでつながる端子には線を引かない。それでも照合では、つながっていると判定される。 <sub>`terminals_joined_only_by_a_jumper_get_no_line`</sub>
- 端子台の隣り合う端子が電源と接地でも、別のネットのまま。印の線が隣の端子に触れるときは、印を外側へ離す。 <sub>`power_and_ground_on_neighbouring_terminals_stay_apart`</sub>
- 1番が接地、2番が電源のコネクタ (間隔5mm) では、2つの印をピンと同じ高さに置く。互いの行へ曲げた線は、すれ違えないため。 <sub>`ground_above_power_on_a_connector_gets_level_marks`</sub>
- 片側に5mm間隔でピンが並ぶ近接スイッチの接地の印は、隣のピンに触れない。 <sub>`a_ground_mark_does_not_touch_the_next_pin_of_a_sensor`</sub>
- 元の図で2つのシンボルに分けて描いた端子台は、複数のシンボルで描いたほかの機器と同じように断る。 <sub>`a_strip_drawn_as_two_symbols_is_refused`</sub>
- 列にコネクタの接点を指定すると、配線の一部であることを伝える文で断る。 <sub>`a_connector_contact_cannot_be_placed`</sub>
- コネクタの接点を通ってつながる2つの機器は、下書きしたシートでもつながる。シートに接点は描かれない。 <sub>`a_connection_through_a_contact_is_kept_without_the_contact`</sub>

### route

- 向かい合ったピンが一直線上にあるときは、1本の直線の配線でつながる。 <sub>`facing_pins_on_one_line_get_a_straight_wire`</sub>
- 一直線上にないピンどうしは、曲がりが1回だけのL字の配線でつながる。 <sub>`pins_not_in_line_get_an_l_shaped_wire`</sub>
- 2つのピンの間にシンボルがあるときは、外形の中を通らずに迂回する。 <sub>`the_wire_goes_around_a_symbol_in_the_way`</sub>
- 途中に文字の注記があるときは、文字の枠を避けて迂回する。 <sub>`the_wire_goes_around_a_text_box_in_the_way`</sub>
- ピンが壁で完全に囲まれていて届かないときは、経路なしになる。 <sub>`a_pin_that_is_walled_in_has_no_route`</sub>
- 格子の上にないピンには、ピンの位置ぴったりから始まり格子の上で終わる短い引き出し線がつく。 <sub>`an_off_grid_pin_gets_a_lead_that_starts_exactly_at_the_pin`</sub>
- 遠回りしている2ピンのネットは、ピンぴったりに始まり終わる、直交する1本の新しい配線に置き換わる。 <sub>`a_two_pin_net_is_replaced_by_one_orthogonal_wire`</sub>
- 端子が3つのネットは、T字の分岐が1か所だけの木になり、分岐点にはジャンクションの点が付く。 <sub>`a_three_terminal_net_gets_one_t_and_a_junction`</sub>
- 1点のまわりに4つの端子があっても、4本が1点で出会う十字にはならず、ジャンクション付きのT字が2か所になる。 <sub>`four_terminals_around_one_point_never_make_a_four_way_point`</sub>
- 新しい配線は、別の部品のピンの上を通らない。通るとネットリスト上でそのピンが配線につながってしまうため。 <sub>`a_route_never_passes_over_another_nets_pin`</sub>
- 新しい配線は、ぽつんと置かれたネットラベルの上を通らない。通るとネットリスト上でラベルが配線につながってしまうため。 <sub>`a_route_never_passes_over_a_lone_net_label`</sub>
- 近くに描かれた2つのネットの新しい配線は、端点を共有しない。共有するとネットリスト上で1つに合体してしまうため。 <sub>`two_nets_never_share_a_wire_endpoint`</sub>
- 他のネットを横切るしかないときは、直角に横切るだけで、つながらない。 <sub>`a_perpendicular_crossing_is_used_when_it_cannot_be_avoided`</sub>
- 線の色がまちまちなネットは、そのまま残し、理由を知らせる。 <sub>`a_net_with_mixed_wire_colours_is_left_unchanged_with_a_reason`</sub>
- 引き直しても、線番の固定の印は残る。印が元のどの配線に付いていても同じ。 <sub>`a_rerouted_net_keeps_its_fixed_mark`</sub>
- ケーブルの区間が使っている配線のネットは、ケーブルが配線を失わないよう、そのまま残す。 <sub>`a_net_used_by_a_cable_run_is_left_unchanged`</sub>
- 経路が見つからないネットは、古い配線をそのまま残し、理由を知らせる。 <sub>`an_unroutable_net_keeps_its_old_wires`</sub>
- 同じ図面に2回かけても、同じ配線が同じ順序で得られる。 <sub>`the_result_is_deterministic`</sub>
- ネットの名前を指定すると、そのネットだけを引き直す。 <sub>`only_the_named_nets_are_rerouted`</sub>
- ネットの名前を指定すると、配線を持つほかのネットは「選ばれていない」と知らせる。 <sub>`nets_that_are_not_named_are_reported_as_not_selected`</sub>
- 指定したネットの名前がシートに無いときは「そのネットは無い」と知らせる。 <sub>`an_unknown_net_name_is_reported`</sub>
- 新しい配線には、古い配線の色・線径・品番・線番・破線・太さ・長さがそのまま引き継がれる。 <sub>`new_wires_keep_the_attributes_of_the_old_wires`</sub>
- 1つのネットが何本かの配線に引き直されたとき、元の長さは一番長い新しい配線だけが持ち、合計で二重に数えられない。 <sub>`only_the_longest_new_wire_keeps_the_old_length`</sub>
- 何にもつながっていない配線の端があるネットは、その端が何のためか分からないので、そのまま残す。 <sub>`a_net_with_a_free_wire_end_is_left_unchanged`</sub>
- ふつうのネットが何本あっても、引き直した後のピンのまとまりは元とまったく同じになる。 <sub>`plain_nets_keep_the_same_pin_groups`</sub>
- ネットラベルだけでつながったネットも、ピンのまとまりは変わらず、ラベルは配線の上に残る。 <sub>`nets_joined_by_net_labels_keep_their_pins_and_labels`</sub>
- 接地の印 (ネット名を持つシンボル) でつながったネットも、ピンのまとまりは変わらず、印は配線につながったままになる。 <sub>`nets_joined_by_ground_marks_keep_their_pins`</sub>
- 部品を格子に並べてランダムに配線した多数の図面で、引き直した後もネットのピンのまとまりは元と同じになる。 <sub>`generated_sheets_keep_the_same_pin_groups`</sub>
- 90度回した部品は、回したあとのピンの向きに配線を出す。下向きになったピンからは、まず下へ線が出る。 <sub>`a_rotated_part_sends_its_wire_out_in_the_turned_direction`</sub>
- 格子の上にないピンにも、ピンの位置ぴったりから始まる配線がつく。 <sub>`a_wire_at_an_off_grid_pin_starts_exactly_on_the_pin`</sub>
- グリッドから外れたピンへは短い引き出し線でつなぎ、新しい配線のそれ以外の点は2.5mmグリッドの上にある。 <sub>`only_the_lead_of_an_off_grid_pin_leaves_the_drawing_grid`</sub>
- 部品を突き抜けている真っすぐな配線は、曲がりが増えても、部品を避けて引き直される。 <sub>`a_wire_through_a_part_is_rerouted_although_it_gets_more_bends`</sub>
- 自分がつながる部品の本体を突き抜けている配線も、引き直される。 <sub>`a_wire_through_its_own_part_is_rerouted`</sub>
- 別のネットどうしが重なって描かれているときは、曲がりが増えても、重ならないように引き直される。 <sub>`wires_of_two_nets_on_top_of_each_other_are_pulled_apart`</sub>
- 別のネットの曲がり角どうしが触れていると、つながって見えるので、曲がりが増えても引き直される。 <sub>`touching_corners_of_two_nets_are_separated`</sub>
- 別のネットのピンに触れて見えるほど近くを通る配線は、曲がりが増えても引き直される。 <sub>`a_wire_that_grazes_a_foreign_pin_is_rerouted`</sub>
- 部品にもほかの配線にも触れていない配線は、引き直すと曲がりが増えるなら残し、その理由を返す。 <sub>`a_clean_wire_is_kept_when_the_new_route_has_more_bends`</sub>
- 選んだネットだけを引き直す。名前の無いネットの自動の名前が途中で入れ替わっても、ほかのネットは変えない。 <sub>`only_the_selected_net_is_rerouted`</sub>
- 部品を突き抜けている配線は、2.5mmグリッドの上に通り道がないとき、細かい格子で部品を避けて引き直される。 <sub>`a_wire_through_a_part_uses_the_finer_grid_when_nothing_else_is_clean`</sub>
- ピンの間隔が1.25mmのコネクタの配線は全て引け、ほかの部品の配線は2.5mmグリッドの上に残る。 <sub>`a_dense_connector_is_wired_and_the_other_wires_stay_on_the_grid`</sub>
- そのまま残すネットの配線は動かさず、ほかのネットはそれにつながらないように避けて引かれる。 <sub>`a_net_left_unchanged_is_avoided_by_the_other_nets`</sub>
- ピンの引き出し線が、引き直さないネットのジャンクションの上で終わってしまうときは、2つのネットはつながらず、ピンのネットはそのまま残る。 <sub>`a_lead_never_ends_on_a_fixed_junction_of_another_net`</sub>
- ピンの引き出し線が、引き直さないネットの配線の端の上を通ってしまうときは、ピンのネットはそのまま残る。 <sub>`a_lead_never_touches_a_fixed_wire_of_another_net`</sub>
- ピンの引き出し線が、後で経路が見つからず古い配線を残すことになったネットの配線に触れるときは、ピンのネットもそのまま残る。 <sub>`a_lead_never_touches_the_old_wire_of_a_net_that_keeps_its_wires`</sub>
- 2つのネットの引き出し線が同じ格子点で終わってしまうときは、先のネットだけを引き直し、後のネットは古い配線を残すので、ネットはつながらない。 <sub>`two_leads_never_end_on_the_same_grid_point`</sub>
- ネットラベルの引き出し線は、文字だけのラベルでも左向き・右向きのタグのラベルでも、そのラベル自身の文字の中を通らない。 <sub>`a_label_lead_does_not_run_through_its_own_text`</sub>
- 配線を指定すると、その配線とつながっている配線のまとまりだけを引き直す。 <sub>`only_the_selected_wires_group_is_rerouted`</sub>
- シートに無い配線を指定しても何も変わらず、対象の本数は0になる。 <sub>`selecting_an_unknown_wire_changes_nothing`</sub>
- 経路が見つからない配線は、経路が無い配線として数え、元のまま残す。 <sub>`a_wire_without_a_route_is_counted`</sub>
- 守る指定などで対象にしなかった配線は、経路が無い配線とは分けて数える。 <sub>`a_protected_wire_is_counted_as_kept`</sub>
- すでに整っている配線を引き直すと、変更した配線は0本になる。 <sub>`a_second_reroute_changes_no_wire`</sub>
- 同じ良さの経路が2通りある対称な交差でも、引き直しを繰り返して配線とそのidは変わらない。 <sub>`a_symmetric_crossing_stays_as_it_is_on_every_further_reroute`</sub>
- 引き直した交差を上下に裏返した図も同じ良さなので、すでにその形の図面は変更しない。 <sub>`an_equally_good_drawing_is_left_alone`</sub>
- 部品を突き抜けていない配線は、新しい経路では交差が増えてしまうなら元のまま残し、理由を返す。 <sub>`a_wire_that_would_add_a_crossing_is_kept`</sub>
- 部品を突き抜けている配線は、部品を避ける経路がほかの配線と交差するときも、引き直される。 <sub>`a_wire_through_a_part_is_rerouted_although_it_adds_a_crossing`</sub>
- かたまりの1本だけに付いたネットの名前は新しい配線に残し、違うネットの名前が付いたかたまりは引き直さない。 <sub>`a_net_name_on_one_wire_survives`</sub>
- 外形のまわりのすき間が0でも、格子の線から0.008mmだけずれたピンは線の上にあるものとして扱い、新しい配線がそのピンにつながるほど近くを通らない。 <sub>`a_pin_a_hair_off_a_grid_line_is_still_avoided`</sub>
- ケーブルの芯が割り当てられた配線 (定義線で描いたケーブル) は残し、ケーブルが配線を失わない。 <sub>`a_wire_assigned_to_a_cable_core_is_kept`</sub>
- 注記の引き出し線が指している配線は残し、引き出し線が行き先を失わない。 <sub>`a_wire_that_a_note_leader_points_at_is_kept`</sub>
- 外から守るよう渡された配線 (FreeCADのオブジェクトと対応付けた配線など) は残す。 <sub>`a_wire_in_the_protected_ids_is_kept`</sub>
- 格子の間隔が0のときは、落ちずにエラーで断る。 <sub>`a_zero_grid_is_refused`</sub>
- 費用が負のときは、その設定の名前を挙げてエラーで断る。 <sub>`a_negative_cost_is_refused`</sub>
- 古い配線の長さの出所がそろっている3端子のネットは、長さの合計を一番長い新しい配線に持たせる。 <sub>`the_sum_of_the_old_lengths_goes_on_the_longest_new_wire`</sub>
- 古い配線の長さの出所がまちまち (手入力とFreeCADの計測) なネットは、理由を付けてそのまま残す。 <sub>`a_net_with_lengths_from_different_sources_is_left_unchanged`</sub>
- 多くのネットが壁に囲まれて経路が見つからない大きなA0の図面でも、すぐに終わり、そのネットは全て古い配線を残す。 <sub>`a_large_sheet_with_many_unroutable_nets_finishes_quickly`</sub>
- 格子の外のピン・ネットラベル・選ばれていないネットを含む多数の生成した図面で、引き直した後もネットのピンのまとまりは元と同じで、ラベルは配線の上に残る。 <sub>`generated_sheets_with_off_grid_pins_labels_and_fixed_nets_keep_the_same_pin_groups`</sub>
- シートの配線を集めると、単純な2つのかたまりは引き直せる単位になり、残すものは無い。 <sub>`collecting_finds_simple_clusters_as_units`</sub>
- 端が浮いたかたまりは残され、残した記録にその配線と理由が入る。 <sub>`collecting_records_a_free_end_cluster`</sub>

### samples_tidy

- どの見本シートを引き直しても、配線の点と部品は2.5mmグリッドの上に残る。 <sub>`rerouting_a_sample_stays_on_the_grid`</sub>
- どの見本シートを引き直しても、どのネットの曲がりも交差も増えず、接続は変わらない。 <sub>`rerouting_a_sample_never_makes_it_worse`</sub>
- どの見本シートを並べ直しても、グリッドと接続は保たれ、文字の重なりは増えない。ケーブルのあるシートなどは断る。 <sub>`arranging_a_sample_keeps_the_grid_the_connections_and_readable_texts`</sub>
- リレーの見本を並べ直しても、配線に余分な段差はできない。 <sub>`arranging_the_relay_samples_adds_no_jog`</sub>
- 押しボタンの見本とスターデルタの見本を並べ直しても、配線の曲がりも交差も増えない。 <sub>`arranging_the_motor_and_button_samples_adds_no_bend_or_crossing`</sub>
- 引き直しの報告は図面と合っている: 残したと報告した配線は図面にあり、配線が変わったネットの名前は全て載る。 <sub>`the_report_of_a_reroute_matches_the_drawing`</sub>

### DXF連携 (AutoCAD Electrical / EPLAN)

- DXF書き出しのTERM属性は、接点の極の端子番号になる。 <sub>`the_dxf_terminals_are_the_numbers_of_the_contact_pole`</sub>
- DXF書き出しはリレーのコイルにTAG1、接点にTAG2を書き、読み込むとどちらも参照記号になる。 <sub>`contacts_are_written_with_tag2`</sub>
- 縦の配線の途中にある遮断器の参照記号と型番は、DXFでも左側に右揃えで書かれ、狭い配線の間の線番は配線に沿う向きに回る。 <sub>`dxf_moves_crossed_texts_like_the_drawing`</sub>
- 書き出したDXFはmm単位のAutoCAD 2000形式(AC1015)で、HEADER/TABLES/BLOCKS/ENTITIES/OBJECTSの各セクションと重複しないハンドルを持つ。 <sub>`export_writes_a_well_formed_ac1015_file`</sub>
- 配線はセグメントごとに1本のLINEとしてWIRESレイヤに書かれ、Y座標はDXFの上向き座標へ反転される。 <sub>`wires_become_lines_on_the_wires_layer_with_y_flipped`</sub>
- ブロックは形ごとに別のDXFブロックになる(見本はMDK_block、他はMDK_block_<ハッシュ>)。同じ形は1つを共有し、絵も入る。ピン表を読めないブロックは見本の箱にせず報告する。 <sub>`each_block_shape_is_its_own_dxf_block`</sub>
- DXFへ書き出したブロックの形は、ピン表をblock_pinsに戻した普通のブロックとして読み戻せる(大文字のBLOCK_PINSは残らない)。 <sub>`our_block_shapes_import_back_as_blocks_with_their_pin_table`</sub>
- 番号を内側に描く2.5mm間隔のブロックは、DXFへ書き出して読み戻しても間隔と番号の位置を保ち、ピンの位置も変わらない。 <sub>`a_fine_block_survives_a_dxf_round_trip`</sub>
- 図面の補助の記号 (トランジスタ・フォトカプラ・オペアンプ・TVS・電源の印・コネクタ接点) は、DXFへ書き出して読み戻すと、参照記号と値つきの同じシンボルに戻り、読み飛ばしは無い。 <sub>`drawing_aid_symbols_survive_a_dxf_round_trip`</sub>
- 間隔と番号の属性を持たないブロックのDXF書き出しには、その2つの属性は現れない。 <sub>`a_plain_block_dxf_export_does_not_mention_pitch_or_numbers`</sub>
- 読み戻すときにピン表が読めないブロックは、名前入りの警告つきで見本の箱になる。 <sub>`an_unreadable_block_pin_table_imports_as_the_template_with_a_warning`</sub>
- シンボルはMDK_<symbol_id>ブロック(1回だけ定義)のINSERTになり、ミラー(X倍率-1)・TAG1/CAT/DESC1/RATING1/TERMnnの属性を持つ。 <sub>`symbols_become_block_inserts_with_attributes`</sub>
- 線番はWIRENOレイヤ、ネットラベルはLABELS、注記はMISCに書かれ、ハーネス境界はHARNESSレイヤの閉じた破線多角形と名前になる。 <sub>`texts_and_harness_go_to_their_layers`</sub>
- 非ASCII文字は\U+XXXXで書かれ読み込み時に戻る。MTEXTの段落区切り(\P)や書式コードも読み込みで処理する。 <sub>`unicode_is_escaped_and_decoded`</sub>
- バックスラッシュや波かっこを含む注記は、逃がし文字なしの素のTEXTで書かれ (他のCADの表示どおり)、読み戻しても変わらない。 <sub>`plain_text_with_backslash_and_braces_is_written_as_is_and_read_back`</sub>
- シートをDXFへ書き出して読み戻すと、用紙・シンボル(種類・位置・回転・ミラー・参照記号・型番・属性)・配線・ジャンクション・線番・ラベル・注記・ハーネス名が保たれる。 <sub>`export_then_import_round_trips_the_sheet`</sub>
- AutoCAD Electrical流のDXFを読むと、配線レイヤ(WIRES・_MULTI_WIRE_*)の線分が配線になり、WIRENOの文字は最寄りの配線の線番になり、他の線分と未知のブロックはスキップ項目として報告され、文字はデコードされる。 <sub>`imports_acade_style_wires_and_reports_unknown_blocks`</sub>
- 読み込みオプションで配線レイヤを明示すると、そのレイヤだけが配線になる。 <sub>`explicit_wire_layers_limit_what_becomes_a_wire`</sub>
- 指定した配線レイヤに線分が1本も無いときは配線を1本も読まず、警告がそのDXFに実際にあるレイヤ名を挙げる(明示した絞り込みが「全ての線分を配線」に反転しない)。 <sub>`explicit_wire_layers_that_match_nothing_import_no_wire`</sub>
- 小さい円がジャンクションになるのは配線レイヤの上だけ。全線分を配線として読む救済の下では、他社図面のピン円はスキップされ、ネットが勝手に繋がらない。 <sub>`small_circles_become_junctions_only_on_wire_layers`</sub>
- 配線レイヤの無いDXFは全ての線分を配線として読み、その旨を警告する。近くに配線の無い線番の文字は注記になる。 <sub>`without_wire_layers_all_lines_become_wires`</sub>
- ヘッダの図面限界 ($LIMMIN/$LIMMAX、無ければ$EXTMIN/$EXTMAX) がある図面は用紙サイズと原点をそこから決めるので、内容が隅にしか無いA3図面もA3のまま同じ座標で読める。 <sub>`header_limits_decide_the_paper_and_origin`</sub>
- 揃え指定のあるTEXT(群72か73が0以外)は、読み捨てられる群10/20ではなく群11/21の揃え基準点に置かれる。 <sub>`justified_text_is_placed_at_its_alignment_point`</sub>
- インチ単位のDXFはmmへ換算され、用紙サイズは図面の外形が収まる最小のA判になる。 <sub>`inch_files_are_scaled_and_paper_fits_extents`</sub>
- 90度の倍数でない角度で置かれたブロックは0度で配置され、警告が出る。 <sub>`non_right_angle_rotation_is_rounded_with_a_warning`</sub>
- ENTITIESセクションの無いファイルはDXFではないとして拒否され、数値でないグループコードは行番号付きの構文エラーになる。 <sub>`rejects_non_dxf_and_reports_syntax_errors`</sub>
- シンボルブロックの図形はY反転したローカル座標で書かれ、弧は用紙座標の時計回りがDXFでは反時計回りになる分だけ角度を入れ替えて向きを保つ。 <sub>`block_graphics_are_y_flipped_and_arcs_keep_direction`</sub>
- 図枠はFRAMEレイヤに出る: 外枠・ゾーン目盛の英字と数字・バインドを解決した表題欄のセル(図番・品名・改訂)。 <sub>`the_frame_and_title_block_go_to_the_frame_layer`</sub>
- DXFの図枠の外枠は、辺ごとの余白に従う。 <sub>`the_dxf_border_follows_margins_per_side`</sub>
- 尺度1:5の盤レイアウトシートから書き出したDXFは実寸のままなので、読み込むと尺度のない回路図シートになり、図がA0より大きいことを警告する。 <sub>`a_dxf_of_a_scaled_panel_sheet_comes_back_at_real_size_without_a_scale`</sub>
- 図形・電線品番凡例・盤レイアウトのエンティティもそれぞれのレイヤ(SHAPES / ANNOTATION / PANEL)へ書き出され、書き出し結果の内訳が種別ごとの件数を返す。 <sub>`shapes_legends_and_panel_layout_are_exported_on_their_own_layers`</sub>
- DXFのDINレールは、載っている部品の外形で途切れる。レールの線が参照記号と型番に重ならない。 <sub>`a_rail_stops_at_the_outline_of_the_devices_on_it`</sub>
- 回転したブロックで左右のピン番号の文字が外形より下へはみ出すとき、DESC1 の属性は外形の下ではなく、いちばん下の番号の文字よりさらに下に置く。 <sub>`the_description_of_a_rotated_block_sits_below_its_pin_numbers`</sub>
- シンボル定義が見つからないシンボルは、黙って消えるのではなく書き出し結果の内訳で報告される。 <sub>`an_unresolvable_symbol_is_reported_as_skipped`</sub>
- 回転・ミラーしたシンボルのピンはモデルどおりの用紙座標に着地するので、書き出したDXFでもピンがそのピンへ引いた配線の端と一致し、読み戻すと同じ回転角・ミラーになる。 <sub>`rotated_symbol_pins_meet_their_wires_in_the_exported_dxf`</sub>
- 上辺にピンのあるブロックの TAG1/CAT 属性は右揃え (72 = 2) で、基準点は外形の左。上辺にピンの無いブロックは今まで通り中央揃え (72 = 1)。 <sub>`top_pin_block_tag_attributes_are_right_justified_left_of_the_box`</sub>
- 番号のないピン・すき間と見出しの行・文字の高さを持つブロックは、DXFへ書き出して読み戻しても、同じピン表・文字の高さ・絵に戻る。 <sub>`unnumbered_pins_and_pin_rows_survive_a_dxf_round_trip`</sub>
- 部分表示のブロックはDXFへ書き出して読み戻しても部分表示のままで、印の無い普通のブロックが部分表示になることはない。 <sub>`a_view_block_survives_a_dxf_round_trip`</sub>
- 線番の文字を取り込むと、一番近い配線だけでなく、そのネットのすべての配線に線番が付く。 <sub>`an_imported_wire_number_reaches_the_whole_net`</sub>
- 2つの線番があるネットを取り込むと、両方の番号が残り、番号の無い配線には番号を付けない。 <sub>`an_import_does_not_choose_between_two_numbers_of_a_net`</sub>
- 渡りで線番5と6の配線がつながっていても、DXFの線番レイヤには5と6の両方が書き出される。 <sub>`dxf_prints_both_wire_numbers_of_a_jumpered_net`</sub>
- つながっていない2本の配線がどちらも線番5のとき、DXFにはそれぞれの配線の5が書き出される。 <sub>`dxf_prints_the_same_wire_number_on_each_unconnected_net`</sub>
- 線番を描かない設定のシートをDXFに書き出すと、線番は出力されず、配線は出力される。 <sub>`dxf_leaves_out_hidden_wire_numbers`</sub>
- 文字コードにANSI_932を指定したShift_JISのDXFは、日本語が化けずに読み込まれる。 <sub>`a_shift_jis_dxf_keeps_its_japanese_text`</sub>
- UTF-8ではなく文字コードの指定もないDXFは、Shift_JISとして読み込まれる。 <sub>`a_dxf_without_a_code_page_falls_back_to_shift_jis`</sub>
- DXFのヘッダに書かれた日本語以外の文字コードも使われ、欧文のアクセント付き文字が化けない。 <sub>`a_western_code_page_is_honoured`</sub>
- 先頭にBOMが付いたUTF-8のDXFも読み込まれ、BOMは文字に混ざらない。 <sub>`a_utf8_dxf_with_a_bom_is_read`</sub>
- UTF-8のDXFは、ヘッダに古い文字コードの指定があってもそのまま読み込まれる。 <sub>`a_utf8_dxf_is_unchanged_whatever_the_header_says`</sub>
- 尺度1:5の盤レイアウトシートは、盤は実寸のまま、図枠と図面範囲が5倍になる。 <sub>`dxf_at_one_to_five_enlarges_the_border`</sub>
- DXFは隣の端子の太線と離れた端子の線の両方を、配線のレイヤの外に描く。 <sub>`dxf_draws_strip_jumpers`</sub>
- 書き出したシートを読み込むと、端子台のジャンパがあってもなくても、配線と接続は同じになる。 <sub>`strip_jumpers_do_not_become_wires_when_read_back`</sub>

### KiCadインポート / エクスポート

- KiCadの1つの部品のユニット (同じ参照記号でユニット番号が違うもの) は1つのデバイスになり、参照記号の重複にもならない。 <sub>`units_of_one_part_become_one_device`</sub>
- KiCadインポートは用紙サイズ・表題欄・配線・ジャンクション・ラベル(電源シンボルはネットラベル化)・テキストを変換する。 <sub>`imports_paper_title_block_and_geometry`</sub>
- 既知のlib_idは本ライブラリへ対応付けられ(Device:R→抵抗、Conn_01x03→connector_3p)、参照記号・値・回転・ミラーが保たれる。未知のシンボルはスキップされレポートに列挙される。 <sub>`maps_symbols_and_reports_skipped`</sub>
- kicad_sch文書でないファイルは明確なエラーで拒否される。 <sub>`rejects_non_schematic`</sub>
- S式パーサはアトム・クォート文字列・数値・入れ子リストを読み、型付きアクセサで取り出せる。 <sub>`parses_atoms_strings_numbers_and_nesting`</sub>
- 文字列内のエスケープ(引用符・改行)と日本語などのマルチバイト文字を正しく解釈する。 <sub>`parses_escaped_strings_and_multibyte`</sub>
- children(name)は指定した先頭シンボルを持つ子リストをすべて列挙する。 <sub>`children_iterates_all_matches`</sub>
- 括弧の不整合や閉じていない文字列は、位置付きの構文エラーとして報告される。 <sub>`syntax_errors_are_reported`</sub>
- KiCad書き出しは接点のピン番号を端子番号にし、読み戻すと同じシンボルになる。 <sub>`the_kicad_pins_are_the_numbers_of_the_contact_pole`</sub>
- コイルが別のシートにある接点のシートだけを書き出して読み戻しても、13・14などの端子番号は変わらない。 <sub>`contact_numbers_survive_a_round_trip_without_the_coil`</sub>
- 手で指定したリレーの端子番号は、KiCadへ書き出して読み戻しても変わらない。 <sub>`hand_typed_contact_numbers_survive_a_round_trip`</sub>
- KiCadで保存し直してピンの並びが変わったファイルでも、c接点の共通・a接点・b接点の端子番号は入れ替わらない。番号が空のファイルでは、リレーから決まる番号のままになる。 <sub>`a_changeover_contact_keeps_its_terminals_whatever_the_pin_order`</sub>
- リレーのコイルと同じ番号を付けた接点は、KiCadへ書き出して読み戻しても接点のままになる。 <sub>`a_contact_numbered_like_its_coil_stays_a_contact`</sub>
- 読み込みで外すのは端子番号のために付けた末尾だけで、利用者のシンボルの名前は変えない。 <sub>`a_user_symbol_name_is_not_cut`</sub>
- KiCad書き出しは、接地の印それぞれのピンの位置にシンボルのネット名のラベルを書くので、KiCadでも印どうしのつながりが残る。 <sub>`the_kicad_export_writes_a_label_at_each_ground_mark_pin`</sub>
- KiCad書き出しは、電源の印それぞれのピンの位置に値の名前のラベルを書くので、同じ値の印どうしのつながりがKiCadでも残る。値が空の印にはラベルを書かない。 <sub>`power_rails_are_written_as_labels_named_by_their_values`</sub>
- コネクタ接点は、同じ番号の左右2ピンつきで書き出され、読み戻すと参照記号と極の番号を持つ同じシンボルになり、極の番号はその後もピンの鍵のままである。 <sub>`a_connector_contact_round_trips_through_kicad`</sub>
- KiCad書き出しの内訳は、書いた電気要素の件数と、まったく書かない種別(図形・電線品番凡例・盤レイアウト)を挙げるので、黙って落ちるものが無い。 <sub>`the_kicad_export_report_names_the_kinds_it_cannot_write`</sub>
- シートを.kicad_schへ書き出して読み戻すと、用紙・表題欄・シンボル(種類・参照記号・型番・回転・ミラー)・配線・ジャンクション・ラベル・注記が保たれる。 <sub>`export_then_import_round_trips_the_sheet`</sub>
- 尺度1:5の盤レイアウトシートの注記は、用紙上の位置と用紙上の文字の高さで書き出され、KiCadのページに収まる。 <sub>`a_note_on_a_scaled_panel_sheet_lands_at_its_place_on_the_page`</sub>
- 尺度のある盤レイアウトシートからKiCadへ書き出すほかの要素 (配線・接続点・ラベル・線番・ハーネス境界・シンボル) も用紙上の位置になり、線番は配線の上に載る。 <sub>`every_exported_element_of_a_scaled_panel_sheet_is_placed_on_the_paper`</sub>
- 折れ線で描いた配線は、セグメントごとに2点のKiCad wireとして書き出される。 <sub>`polyline_wires_are_split_into_segments`</sub>
- シートで使うシンボルは図形とピンごとにlib_symbolsへ1回だけ埋め込まれ、KiCad側にライブラリが無くても開ける。 <sub>`used_symbols_are_embedded_in_lib_symbols`</sub>
- ブロックは形ごとに別のlib_symbolになる(見本はMadakeCAD:block、他はblock_<ハッシュ>)。ピン番号つきで、塗りはKiCadの塗りになり、同じ形は1つを共有する。ピン表を読めないブロックは見本の箱にせず書けなかったものとして報告する。 <sub>`each_block_shape_is_its_own_kicad_lib_symbol`</sub>
- 自前の形ごとのブロックlib_symbolは、スキップされずにピン表(block_pins)を保ったブロックとして読み戻せる。 <sub>`our_block_lib_symbols_import_back_as_blocks_with_their_pin_table`</sub>
- 番号を内側に描く2.5mm間隔のブロックは、KiCadへ書き出して読み戻しても間隔と番号の位置を保ち、ピンの位置も変わらない。 <sub>`a_fine_block_survives_a_kicad_round_trip`</sub>
- 貫通ピン (向かい合う辺に同じ番号) を持つブロックは、KiCadへ2本のピンとして書き出され、読み戻しても同じブロックに戻る。 <sub>`a_feedthrough_block_survives_a_kicad_round_trip`</sub>
- 間隔と番号の属性を持たないブロックのKiCad書き出しには、その2つの属性は現れない。 <sub>`a_plain_block_kicad_export_does_not_mention_pitch_or_numbers`</sub>
- 線番はそのネット上のKiCadラベルになり、KiCadでも再インポート後もネット名として残る。 <sub>`wire_numbers_become_labels`</sub>
- ラベルのタグの属性 (向き・行き先の文字・先端の置き方) はタグそのものと同じく書き出されないが、ラベルは名前のままKiCadに残る。 <sub>`tag_attributes_are_dropped_but_the_label_name_stays`</sub>
- ハーネス境界は破線の閉じた多角形と、その名前の注記として書き出される。 <sub>`harness_becomes_dashed_polyline_with_name`</sub>
- 注記内の引用符・バックスラッシュ・改行はエスケープされ、書き出したファイルは正しく解釈されて同じ文字列に戻る。 <sub>`strings_are_escaped_and_read_back`</sub>
- MadakeCADが書き出した回路図の"MadakeCAD:<id>"ライブラリidは、端子台・コネクタの動的シンボルも含めそのまま同じシンボルに戻る。 <sub>`madakecad_lib_ids_resolve_directly_on_import`</sub>
- 自分の太さを持つ破線の配線は、KiCadへその太さの破線として書き出され、読み戻しても破線・同じ太さになる。普通の配線は実線・太さなしのまま。 <sub>`a_dashed_wire_survives_a_kicad_round_trip`</sub>
- 番号のないピンだけのブロックは、ピン名を鍵にしてKiCadへ書き出される。見出し・すき間の行と文字の高さを持つブロックは、読み戻しても同じ絵・同じピン表に戻る。 <sub>`unnumbered_pins_and_pin_rows_survive_a_kicad_round_trip`</sub>
- 部分表示のブロックはKiCadへ書き出して読み戻しても部分表示のままで、印の無い普通のブロックが部分表示になることはない。 <sub>`a_view_block_survives_a_kicad_round_trip`</sub>
- 渡りで線番5と6の配線がつながっていても、KiCadには5と6の両方のラベルが書き出される。 <sub>`kicad_labels_both_wire_numbers_of_a_jumpered_net`</sub>
- つながっていない2本の配線がどちらも線番5のとき、KiCadにはそれぞれの配線に5のラベルが書き出される。 <sub>`kicad_labels_the_same_wire_number_on_each_unconnected_net`</sub>
- ネットラベルのあるネットの線番5は書き出されないが、別のネットの線番5はラベルとして書き出される。 <sub>`kicad_keeps_a_number_that_is_also_written_on_a_labelled_net`</sub>
- 縦の配線の途中にある遮断器の参照記号と型番は、KiCadでも左側に書かれ、線番は自分の配線の上に付いたままになる。 <sub>`kicad_moves_crossed_texts_like_the_drawing`</sub>
- 線番を描かない設定のシートでも、KiCadではネットの名前になるので、線番は書き出される。 <sub>`kicad_keeps_wire_numbers_of_a_sheet_that_hides_them`</sub>
- KiCadから読み込めない要素は、種類ごとに件数が一覧になる。 <sub>`import_counts_every_kind_it_leaves_out`</sub>
- 読み込まなかった要素は、日本語の名前と件数を並べた1件の警告でも知らされる。 <sub>`import_warns_about_the_elements_it_leaves_out`</sub>
- すべて読み込めるファイルでは、読み込まなかった要素の一覧は空で、警告も出ない。 <sub>`import_with_nothing_left_out_reports_an_empty_list`</sub>
- 縦の配線の線番は、KiCadでも図面と同じく配線の左に書かれ、右隣の配線に掛からない。横の配線のラベルは変わらない。 <sub>`the_label_of_a_vertical_wire_is_written_to_its_left`</sub>
- KiCadの回路図でも、回した部品や裏返した部品の参照記号は横書きで、部品から離れる側へ伸びる。KiCadは文字をシンボルと一緒に回して裏返すので、書き出す角度と寄せ方でそれを打ち消す (8通りの向きをKiCad 10の作図で確認した値)。 <sub>`captions_of_turned_and_mirrored_parts_stay_level_and_outside_the_part`</sub>
- 0度から270度まで回した部品は、反転の有無によらず、書き出したファイルをKiCadで開いてもピンが図面と同じ配線の端に付き、読み戻すと回転と反転が元のままになる (KiCadは反時計回りに回してから反転する。kicad-cli 10のネットリストで確認した決まり)。 <sub>`exported_parts_have_their_pins_on_their_wires_in_kicad`</sub>
- KiCadのライブラリの部品は、4つの角度と、反転なし・`mirror x`・`mirror y`の全てで、ピンがKiCadと同じ方を向いて読み込まれる。KiCadで縦の抵抗器は縦に、ダイオードはカソードが同じ側に置かれる。 <sub>`parts_saved_by_kicad_keep_their_direction`</sub>
- 以前のMadakeCADが書き出したファイルは、書き出したアプリの名前と版で見分けて、当時の角度の決まりで読み込まれる。同じ図面をKiCadで保存し直したファイルは、KiCadでの表示どおりに読み込まれる。 <sub>`files_of_earlier_versions_are_read_with_their_own_angles`</sub>
- 90度・180度・270度回した注記は、左からか下からだけ読める文字しか描けないKiCadでも、用紙の同じ範囲に書かれ、読み戻すと元の回転になる。 <sub>`turned_notes_keep_their_place_and_come_back`</sub>
- 上辺にピンのあるブロックでは、KiCad の Reference/Value・デバイスXRef・整理用の文字の箱も左上の角 (外形の左・右揃え) に従う。 <sub>`kicad_xref_and_tidy_follow_the_top_left_corner_captions`</sub>
- KiCadへの書き出しは端子台のジャンパを図形だけで描き、配線は増えない。 <sub>`kicad_draws_strip_jumpers_without_wires`</sub>

### 製造用の帳票の書き出し

- ハーネス表、マークチューブデータ、電線切断リストは、harness、mark-tubes、wire-cutという名前の帳票。 <sub>`the_manufacturing_outputs_are_report_kinds`</sub>
- 製造用の各帳票の図面ページは、帳票名と、右上に足りないものと含めていないものの注記を出す。 <sub>`every_sheet_page_shows_the_notes`</sub>
- CSVは行の後ろに注記を持ち、件数はデータの行数になる。 <sub>`the_count_leaves_out_the_notes`</sub>
- 製造用の帳票は選んだときにPDF一括出力へ綴じる。何も指定しないときの帳票には含まれない。 <sub>`the_manufacturing_outputs_are_bound_only_when_selected`</sub>
- 長い製造用の帳票は複数のページに分かれ、どのページにも列見出しと注記が帳票名と重ならずに出る。 <sub>`a_long_output_repeats_headings_and_notes_on_every_page`</sub>

### panel_wiring

- 盤内配線図は、盤に置いた部品ごとに、回路図でそのピンに繋がる電線を端子・線番・行き先・線色・線径で並べる。 <sub>`the_panel_wiring_lists_each_pin_wire_with_its_destination`</sub>
- 盤内配線図の線色の列と図面ページには、日本語の色名が出る。 <sub>`the_panel_wiring_prints_japanese_colour_names`</sub>
- ピンに着く区間ケーブルの分岐の配線は、空欄ではなく芯の線色とケーブルの線径で並ぶ。 <sub>`a_breakout_wire_is_listed_with_the_core_colour_and_cable_gauge`</sub>
- 盤内配線図の図面ページは部品ごとに端子の行を描き、盤に部品が無ければ見出しだけのページになる。 <sub>`the_panel_wiring_sheet_draws_parts_or_an_empty_page`</sub>
- ブロックの部品は、そのブロック自身の端子名と接続先が並ぶ。 <sub>`a_block_is_listed_under_its_own_pin_names`</sub>
- 端子番号を振り直した端子台は、新しい端子番号で並ぶ。 <sub>`a_renumbered_terminal_block_is_listed_with_its_new_numbers`</sub>
- ケーブルの芯だけでつながる部品にも、芯の行き先・線色・線径の行が出る。 <sub>`a_part_fed_only_by_a_cable_core_gets_a_row`</sub>
- 回路図や盤の配置比較用の複製シートがあっても、同じ配線が重ねて並ばない。 <sub>`layout_copies_do_not_double_the_panel_wiring`</sub>
- ケーブルの芯から分かれた配線が着く部品には、ケーブルの反対側の機器が行き先として並ぶ。 <sub>`a_part_on_a_breakout_wire_lists_the_other_end_of_the_cable`</sub>
- 端子の両側の接続点に触れる配線は1行だけ並び、その端子自身は行き先に出ない。 <sub>`a_wire_across_a_terminal_is_listed_once_without_the_terminal_itself`</sub>
- 他の部品の端子に直接重ねた端子は、その端子を行き先として並び、線番・線色・線径は空欄になる。 <sub>`a_stacked_pin_is_listed_without_a_wire`</sub>
- 2つの端子の間の配線で線色と線径が違うときは、線色の欄と線径の欄の両方に、すべての値を出力する。 <sub>`mixed_colours_and_sizes_are_all_printed`</sub>

### PDF出力

- PDFの文字はOSごとに日本語グリフを持つ標準書体へ割り当てる: macOS=Hiragino Sans/Menlo、Windows=Yu Gothic UI/Consolas、その他(Linux)=Noto Sans CJK JP/DejaVu Sans Mono。 <sub>`preferred_families_follow_the_operating_system`</sub>
- 標準書体が入っていないときは、入っている書体から選ぶ。日本語の書体、一般的な欧文の書体、その他の順に選ぶ。 <sub>`another_installed_font_is_chosen_when_the_preferred_one_is_missing`</sub>
- 標準書体が無いパソコンでも文字を描く。無い書体名をそのまま渡すと、文字がすべて消える。 <sub>`text_is_drawn_without_the_preferred_font`</sub>
- PDF出力は日本語を含む正しいPDF文書(%PDF-ヘッダ)を非自明なサイズで生成する。 <sub>`sheet_to_pdf_produces_pdf_bytes`</sub>
- PDFのページ寸法は用紙そのもの (A3横=420×297mm) になり、100%で印刷すると原寸になる。 <sub>`pdf_page_is_the_size_of_the_paper`</sub>
- PDF一括出力のページは 表紙 → 回路図の全シート → 選択した帳票 の順に並ぶ。 <sub>`pdf_book_is_cover_then_sheets_then_reports`</sub>
- PDF一括出力には端子接続図も入れられ、指定した順で帳票ページとして並ぶ。 <sub>`pdf_book_can_include_the_terminal_diagram`</sub>
- 帳票を選ばなければPDF一括出力は表紙と回路図シートだけになる。 <sub>`pdf_book_without_reports_is_cover_and_sheets_only`</sub>
- 表紙は外すことができ、その場合は回路図シートが先頭になる。 <sub>`pdf_book_can_omit_the_cover`</sub>
- 一括出力は全ページを1つのPDF文書にまとめ、回路図がA3でも帳票ページはA4になる。 <sub>`pdf_book_merges_every_page_into_one_document`</sub>
- シートが1枚も無いプロジェクトでも、表紙だけの正しい1ページPDFになる。 <sub>`pdf_book_of_an_empty_project_is_just_the_cover`</sub>
- 盤レイアウトシートも一括出力に含まれ、回路図シートに続けてPDFへ入る。 <sub>`the_pdf_book_includes_the_panel_sheet`</sub>
- 盤内部品配置表も他の帳票と同じようにPDF一括出力へ綴じられる。 <sub>`the_pdf_book_can_include_the_panel_placement_table`</sub>
- シートのSVGへdata URIで埋め込んだPNGは、PDFに画像オブジェクトとして書き出される。 <sub>`an_embedded_png_reaches_the_pdf`</sub>
- data URIで埋め込んだSVG画像も変換される。PDFができ、画像の無い同じページより大きい。 <sub>`an_embedded_svg_image_reaches_the_pdf`</sub>
- ストロークフォントを選ぶと、PDF一括出力の全ページ (表紙・全シート・全種類の帳票) の文字が線で描かれ、text要素は1つも残らない。 <sub>`every_page_of_the_pdf_book_uses_the_stroke_font`</sub>
- ストロークフォントのプロジェクトを一括出力した後でも、書体の無いプロジェクトの一括出力は単独で書いたときと1バイトも変わらない。 <sub>`the_stroke_font_of_one_book_does_not_leak_into_the_next`</sub>
- 配置比較用の複製シートがあってもPDF一括出力のページは増えず、表紙のシート一覧・帳票の数量・各ページの内容は複製が無いときと同じになる。 <sub>`the_pdf_book_ignores_layout_comparison_copies`</sub>
- 実際のPNGファイルから読み込んだロゴを持つテンプレートで描いた図面は、その画像を含むPDFとして書き出される。 <sub>`a_loaded_logo_reaches_the_pdf`</sub>
- 画像の拡張子を持つが画像として読めないロゴファイルがあっても、書き出しは止まらない。図面はPDFになる。 <sub>`a_broken_logo_image_does_not_stop_the_pdf_export`</sub>

### protection_sheets

- 負荷・電圧降下一覧と保護機器一覧は、載せるものがなくても、見出しだけのCSVと図枠付きのページで書き出せる。 <sub>`the_protection_reports_have_csv_and_pages`</sub>
- 2つの帳票は、依頼では load-table と protection-table と指定する。PDF一括出力には、選んだときだけ付く。 <sub>`the_protection_reports_are_requested_by_name`</sub>
- 図面シートでは、長い理由は下の行に続けて全文を載せる。列の見出しも省略しない。 <sub>`long_reasons_continue_on_the_rows_below`</sub>
- 英語の長い理由は語の区切りで次の行に続け、保護機器の種類は省略せずに表示する。 <sub>`english_text_breaks_between_words`</sub>

### raster

- シートは用紙寸法×指定した1mmあたりのピクセル数の大きさのPNGになる。 <sub>`a_sheet_becomes_a_png_of_the_paper_size`</sub>
- mm で指定した範囲で切り抜けるので、エージェントはシートの一部を拡大して見られる。 <sub>`a_region_crops_the_image`</sub>
- 上限より大きい画像は収まるように縮め、実際に使った倍率を返す。 <sub>`a_large_image_is_scaled_down_to_the_limit`</sub>
- 用紙の外や面積の無い範囲は断る。 <sub>`an_empty_region_is_refused`</sub>

### 帳票の図面シート化

- 端子台1台の端子台チャート (CSVと図面) と端子接続図は、別のシートとラベルだけでつながる相手の端子を出す。 <sub>`one_strip_reports_follow_labels_to_other_sheets`</sub>
- 帳票ページはA4横で、JIS図枠・帳票名・プロジェクト名/日付/ページ番号入りの表題欄を持つ。 <sub>`report_page_has_frame_title_and_title_block`</sub>
- 列見出しと全データ行のセルがページに描かれる。 <sub>`report_page_draws_headers_and_all_cells`</sub>
- 行が0件でも列見出しだけのページを1枚出す。 <sub>`report_page_with_no_rows_still_shows_headers`</sub>
- 1ページに収まらない行は次ページへ続き、各ページに列見出しを再掲してページ番号 n/N を振る。 <sub>`report_pages_split_and_repeat_headers`</sub>
- 列幅より長いセルは途中で切られ末尾が省略記号になる(文字が列からはみ出さない)。 <sub>`report_page_truncates_cells_wider_than_the_column`</sub>
- 列幅は指定した相対比に従い、指定が無ければ等分になる。 <sub>`report_page_column_widths_follow_ratios`</sub>
- データ中のXML特殊文字はエスケープされ、ページは正しいSVGのままになる。 <sub>`report_page_escapes_xml_special_characters`</sub>
- 端子台チャートのシートは帳票名に参照記号を含み、チャートのデータと同じ行を端子ごとに並べる。 <sub>`terminal_chart_sheet_matches_chart_rows`</sub>
- 図枠付きの端子台チャートシートは、チャートと同じ行順でセルを描く。`row_order`を変えると図面シート上の行の位置そのものが動く (見出しだけ変わるのではない)。 <sub>`the_terminal_chart_sheet_draws_the_rows_in_the_chart_row_order`</sub>
- 端子台でないエンティティのチャートシートは1ページも出ない。 <sub>`terminal_chart_sheet_is_none_for_other_entities`</sub>
- From-To電線リストのシートはCSV帳票と同じ列・同じ行を使う。 <sub>`wire_list_sheet_matches_report_rows`</sub>
- 部品表のシートは部品グループごとに参照記号と数量を並べる。 <sub>`bom_sheet_lists_parts_with_quantity`</sub>
- 部品カタログを渡して部品表を書き出すと、CSVでもPDFでもカタログ由来の欄が埋まり、CSVの件数には合計行も含まれる。 <sub>`exporting_the_bom_with_a_catalog_fills_the_catalog_columns`</sub>
- クロスリファレンス表のシートはネットごとに接続先ピンと現れるシートを並べる。 <sub>`xref_table_sheet_lists_nets_and_pins`</sub>
- 表紙にはプロジェクト名・全シートと図番・プロジェクト全体で最新の改訂が出る。 <sub>`cover_page_shows_project_sheets_and_latest_revision`</sub>
- 改訂が1件も無いプロジェクトの表紙は空欄ではなく「なし」と記す。 <sub>`cover_page_states_when_there_is_no_revision`</sub>
- 帳票をCSVで書き出すと図面シートと同じ表が返り、書き出した本文の行数も分かる。 <sub>`a_csv_export_returns_the_table_and_its_row_count`</sub>
- 対象を絞らずに端子台チャートを出すと、どの端子台の行かが分かるよう先頭列に参照記号が入る。 <sub>`a_project_wide_terminal_chart_names_the_terminal_block_in_each_row`</sub>
- 帳票をPDFで書き出すと図枠付きの図面ページが1つのPDFにまとまり、ページ数が分かる。 <sub>`a_pdf_export_binds_the_framed_pages_into_one_file`</sub>
- 端子接続図は図面なのでCSVでは出せず、その旨を返す。 <sub>`the_terminal_connection_diagram_has_no_csv_form`</sub>
- 端子台ではないものを対象にすると、空のファイルを書かずにエラーになる。 <sub>`a_terminal_report_of_an_unknown_block_fails`</sub>
- 端子台以外の帳票は端子台の指定を無視し、常にプロジェクト全体を対象にする。 <sub>`other_reports_always_cover_the_whole_project`</sub>
- クロスリファレンス表のCSVの見出しは、図面シート版の列見出しと同じ。 <sub>`the_cross_reference_csv_has_the_same_columns_as_its_sheet`</sub>
- PLC I/Oレポートは割付済みの点ごとに1行で、CSVでも図枠付きの図面シートでも出せる。 <sub>`the_plc_io_report_has_one_row_per_assigned_point`</sub>
- 帳票の種類はCLI・Link APIと同じケバブケース表記でJSONへ入る。 <sub>`report_kind_json_names_match_cli_spelling`</sub>
- 盤内部品配置表はCSVで出せる。フットプリント1つにつき1行で、アイテム番号・位置・レールが並ぶ。 <sub>`the_panel_placement_table_is_available_as_csv`</sub>
- 盤内部品配置表は図枠付きのA4図面ページとしても出せるので、図面と一緒に綴じられる。 <sub>`the_panel_placement_table_is_available_as_a_drawing_sheet`</sub>
- 盤シートが1枚も無いプロジェクトでも配置表は出る(列見出しだけで本文が空になる)。 <sub>`the_panel_placement_table_of_a_project_without_panels_is_empty`</sub>
- ストロークフォントを選ぶと、どの種類の帳票ページも文字が線で描かれ、text要素は1つも残らない。 <sub>`every_report_page_uses_the_stroke_font`</sub>
- ストロークフォントのプロジェクトの帳票を書いた後でも、書体の無いプロジェクトの帳票は単独で書いたときと1バイトも変わらない。 <sub>`the_stroke_font_of_one_project_does_not_leak_into_the_next_reports`</sub>
- CSVで保存する帳票は先頭にBOMが付き、プログラムに渡すCSVの文字列には付かない。 <sub>`only_the_saved_csv_has_a_byte_order_mark`</sub>
- 表紙のシート一覧に配置比較用の複製シートは出ず、複製にだけ書いた改訂は最新改訂にならない。 <sub>`the_cover_page_ignores_layout_comparison_copies`</sub>
- 表紙のシート番号はプロジェクトの並びの番号で、途中に複製シートがあっても図面上の住所のシート番号と一致する。 <sub>`the_cover_page_keeps_the_project_sheet_numbers`</sub>
- 選んだPLCモジュールの割付表はCSVファイルに書き出せて、読み込み直すと同じ値になる。 <sub>`an_exported_assignment_table_imports_back`</sub>
- PLCモジュールが1つだけなら、モジュールを指定しなくても割付表を書き出せる。 <sub>`the_only_plc_module_needs_no_choice`</sub>
- PLCモジュールが2つ以上あるのに指定せず割付表を書き出そうとすると、エラーになる。 <sub>`several_plc_modules_need_a_choice`</sub>
- ケーブル一覧は、ケーブルごとに型番・芯数・線径・長さ・配線両端の機器・使用芯/予備芯・シールド・シートを並べる。 <sub>`the_cable_list_shows_ends_used_and_spare_cores`</sub>

### 端子接続図

- 端子ストリップは端子1個につき1つの番号入りの箱として、端子番号の順に上から下へ縦に積まれる。 <sub>`the_strip_stacks_one_numbered_box_per_terminal`</sub>
- 端子接続図はチャート(エディタ)と同じ並び順に従う: `row_order`でジャンパの掛かった極をまとめると、ストリップの箱もその順に積まれ、単純な端子番号順にはならない。 <sub>`the_strip_follows_the_chart_row_order_not_plain_terminal_order`</sub>
- 盤外 (外部側) はストリップの左、盤内 (内部側) は右に描かれ、それぞれ見出しが付く。 <sub>`the_outside_is_on_the_left_and_the_inside_on_the_right`</sub>
- 何も繋がっていない端子は、薄く塗った箱に予備の注記を付けてストリップに残る。 <sub>`a_spare_terminal_stays_in_the_strip_lightly_filled`</sub>
- ケーブルの芯だけがつながる端子は、予備ではなく結線済みの端子として描かれる。 <sub>`a_cable_fed_terminal_is_not_drawn_as_a_spare`</sub>
- 同じハーネスに属する電線は引出線の外端で1つのブラケットにまとめられ、ハーネス名が添えられる。 <sub>`wires_of_one_harness_are_gathered_into_a_bracket`</sub>
- どのハーネスにも属さない電線にはブラケットが付かない。 <sub>`a_wire_without_a_harness_gets_no_bracket`</sub>
- 隣り合う端子のサドルジャンパは、端子箱の内部側の縁に縦の連結線として描かれる。 <sub>`a_jumper_is_drawn_on_the_inside_edge_of_the_boxes`</sub>
- 各引出線には、その電線の線色・線径sq・品番が線の下に小さく書かれる。 <sub>`each_lead_line_carries_the_wire_specification`</sub>
- 内外をスワップした端子は、2本の電線が反対側に描かれる。ほかの端子は元の側のまま。 <sub>`a_swapped_terminal_draws_its_wires_on_the_opposite_sides`</sub>
- 多段端子台の接続図は、各箱に段記号付きの完全な端子番号(1a,1b,2a,2b,…)を書くので、2つの段が同じ端子として描かれることはない。 <sub>`a_multilevel_terminal_block_labels_boxes_with_the_level_letter`</sub>
- 多段端子台の接続図は段を列で表す。端子ストリップが段の数だけの列に分かれ(段aが左)、各端子の箱は自分の段の列に置かれる。 <sub>`a_multilevel_terminal_diagram_draws_each_level_as_a_column`</sub>
- 多段端子台の接続図は、段の列それぞれの上に段記号を書くので、箱の番号を読まなくてもどの列がどの段か分かる。 <sub>`a_multilevel_terminal_diagram_heads_each_level_column_with_its_letter`</sub>
- 同じ段の2極を繋ぐジャンパ("1a-2a")は、間に挟まる別の段の行("1b")を飛び越えるので、どの行の引出線よりも外側のレーンを通る — 間に挟まる行自身の引出線が走る帯を横切らない。 <sub>`a_same_level_jumper_that_skips_a_row_never_crosses_the_skipped_rows_lead_line`</sub>
- 1つの極の2つの段を繋ぐジャンパ("1a-1b")は、必ず物理的に隣り合う行を繋ぐ (段はクラスタでまとまる) ので、単段の端子台と同じ、箱のすぐそばの近いレーンを使う。 <sub>`a_cross_level_jumper_between_adjacent_rows_uses_the_same_near_lane_as_single_level`</sub>
- 段の違う2つの同段ジャンパ("1a-2a"と"1b-2b")はそれぞれ別の段の行を飛び越えるので、それぞれ専用のレーンを使う: 2つのレーンは別のXになり、どちらもどこかの行の引出線が走る帯には入らない。 <sub>`each_level_gets_its_own_distinct_jumper_lane`</sub>
- 段ごとのジャンパレーンはどれも、ブラケットとハーネス名が入る20mmの帯の外側で、かつ印刷できる紙の内側に収まる (2段でも3段でも) ので、レーンがハーネス名の上を走ることも紙からはみ出すこともない。 <sub>`every_jumper_lane_clears_the_harness_zone_and_stays_inside_the_page`</sub>
- 内部側の接続先表記は段レーンの帯の幅だけ短く収められるので、文字がレーンに届くことはない。単段の端子台では帯は0で、表記の幅は変わらない。 <sub>`the_inside_label_width_reserves_the_lane_band`</sub>
- 行を飛び越える同段ジャンパがあっても、千鳥配置 (行ごとに1箱、段は列) の外部側左・内部側右は崩れない: 箱の列や引出線の向きは、ジャンパ線がどのレーンを使うかに影響されない。 <sub>`the_staggered_layout_keeps_outside_left_and_inside_right_with_skipping_jumpers`</sub>
- 単段の端子台の接続図には段の見出しが付かない (端子の列が1本しかないため)。 <sub>`a_single_level_terminal_diagram_has_no_level_heading`</sub>
- 1ページに収まらない端子は次のページへ続き、各ページの表題にそのページの端子の範囲が入る。 <sub>`terminals_that_do_not_fit_continue_on_the_next_page`</sub>
- ページ表題の端子の範囲は、そのページに載る端子の最小と最大を書く。ジャンパ順のように行が端子番号順に並んでいない並べ替えでも、範囲として読める表記のままになる。 <sub>`the_page_title_range_names_the_smallest_and_largest_terminal_on_the_page`</sub>
- 端子台1つにつき1ページが出て、端子台でないものには1ページも出ない。 <sub>`one_page_per_terminal_block_and_none_for_anything_else`</sub>
- 端子接続図のページはA4横で、JIS図枠と、端子台の参照記号が入った表題欄を持つ。 <sub>`the_page_has_the_frame_and_a_title_block`</sub>
- 端子接続図はterminal-diagramという名前の帳票として選べ、CLI・Link API・MCPで同じ綴りになる。 <sub>`the_terminal_diagram_is_a_report_named_terminal_diagram`</sub>
- 端子台が1つも無いプロジェクトでも1ページは出るので、帳票が空になることはない。 <sub>`a_project_without_terminal_blocks_still_yields_one_page`</sub>

### demo_seed

- デモプロジェクトのシートは順に「制御回路」「入出力」「盤レイアウト」で、すべてA3横、3枚目だけが盤のシートです。 <sub>`the_demo_has_three_sheets_in_order`</sub>
- プロジェクト情報は、プロジェクト名が搬送コンベヤ制御盤、工事番号がDEMO-001、会社名がサンプル電機、図番がSD-0001です。 <sub>`the_demo_carries_the_project_information`</sub>
- 「制御回路」シートには、BT1、F1、PB1、PB2、K1のコイルと接点、L1、M1、端子台X1が、指定の値で配置されています。 <sub>`the_control_sheet_has_the_listed_devices`</sub>
- X1には端子1と2の間にジャンパが1本あり、配線があるのは端子3と4だけで、端子5と6は予備です。 <sub>`the_terminal_block_has_one_jumper_and_two_wired_terminals`</sub>
- 制御回路の接続は定義どおりで、K1の接点がPB1に並列、L1がコイルに並列、M1は端子3と4を通して電源につながります。 <sub>`the_control_circuit_is_wired_as_described`</sub>
- K1の接点は運転中の状態(操作あり)で保存されているので、計算するとL1に電流が流れます。 <sub>`the_k1_contact_is_saved_as_running`</sub>
- 「制御回路」シートにはネットラベルP24とN24があり、クロスリファレンス表に両方が出ます。 <sub>`the_demo_has_the_p24_and_n24_nets`</sub>
- 回路図の電線には1から始まる線番が振ってあり、もう一度採番しても何も変わりません。 <sub>`wire_numbers_start_at_one_and_are_complete`</sub>
- 「入出力」シートはPLC1(入力8点)の点1にPB3、点2にPB4、PLC2(出力8点)の点1にL2がつながります。 <sub>`the_io_sheet_connects_the_listed_points`</sub>
- 盤のシートは幅300mm・高さ200mmの外形とDINレール1本で、K1がF1の左に乗り、バルーンはまだありません。 <sub>`the_panel_sheet_has_k1_and_f1_on_one_rail`</sub>
- デバイスF1には配置の情報を持つFreeCADとのリンクが1件あり、FreeCADで計測した長さを持つ電線は1本です。 <sub>`the_demo_has_one_freecad_link_and_one_measured_length`</sub>
- 計算ケース「通常運転」「PB2を開く」「P24地絡」が保存されていて、P24地絡はP24の電線の短絡です。 <sub>`the_demo_saves_three_calculation_cases`</sub>
- デモプロジェクトを検証すると、エラーは0件です。 <sub>`verifying_the_demo_reports_no_errors`</sub>
- シードを実行すると、デモのページの9個のファイルができ、2つのプロジェクトは同じ内容で読み直せます。 <sub>`the_seed_writes_every_file_and_the_projects_load_again`</sub>
- シードを2回実行しても、ファイルの内容は1バイトも変わりません。 <sub>`the_seed_is_deterministic`</sub>
- demo-commands.jsonを実行すると、デモプロジェクトの「制御回路」シートに直流電源BT2が1つ追加されます。 <sub>`the_command_file_adds_bt2_to_the_control_sheet`</sub>
- 電線品番のファイルを実行すると、赤の0.75sqの品番としてSAMPLE0001が登録されます。 <sub>`the_wire_part_file_registers_the_sample_wire`</sub>
- PLCのCSVは、X0「手動送り」と、X1「リセット」コメント「盤面」の2件として読み込めます。 <sub>`the_plc_csv_reads_as_two_assignments`</sub>
- KiCadのファイルを読み込むと、配線でつながった抵抗器R1とR2の2個になります。 <sub>`the_kicad_file_imports_two_joined_resistors`</sub>
- demo-import.dxfを読み込むと、WIRESレイヤーの線が配線になり、日本語の文字も残ります。 <sub>`the_dxf_file_imports_wires_and_text`</sub>
- demo-import-nolayer.dxfはWIREを含むレイヤーがないので全ての線分が配線になり、LINESだけを選ぶこともできます。 <sub>`the_dxf_without_a_wire_layer_imports_every_line`</sub>
- 説明書の下書きの依頼は空のプロジェクトにシートを作成でき、その1枚だけを元の図と比べると足りないピンが出ます。 <sub>`the_draft_request_drafts_into_the_empty_project`</sub>
- デモプロジェクトをそのファイル自身と比べると、つながりは一致します。 <sub>`the_demo_matches_itself_in_the_draft_check`</sub>
- アプリのデータを登録するとデモの部品3件が部品DBに入り、「DEMO」の検索で見つかるのはその3件だけです。 <sub>`app_data_registers_the_three_demo_parts`</sub>
- アプリのデータを登録するとマクロ「自己保持回路」がカテゴリ「デモ」で保存され、挿入するとK2、PB5、PB6になります。 <sub>`app_data_saves_the_self_holding_macro`</sub>
- 利用者が変更した部品やマクロは上書きせず、その旨を知らせて、残りは登録します。 <sub>`app_data_never_overwrites_a_different_entry`</sub>

### english_output

- 英語で求めた検証、端子台チェック、シミュレーションの結果には、見本図面とそれを壊した図面のどちらでも日本語が残りません。 <sub>`verification_and_simulation_texts_have_no_japanese`</sub>
- 英語で出力した帳票 (CSVとページ)、表紙、図面のSVGとDXFには、見本図面とそれを壊した図面のどちらでも、利用者が入力した文字のほかに日本語が残りません。 <sub>`reports_and_drawings_have_no_japanese`</sub>
- 英語の帳票のページと表紙では、端末処理の列があるときも、列見出しが省略されません。 <sub>`english_headings_are_not_cut`</sub>

### japanese_output_golden

- 言語を指定せずに出力した見本図面の帳票と図面は、日本語の出力が1バイトも変わりません。 <sub>`japanese_output_of_the_samples_does_not_change`</sub>

### migration

- テスト用に置いているすべてのプロジェクトファイルは、形式の変更の表を使う前と同じ内容で開く。 <sub>`the_fixture_files_open_with_the_same_contents_as_before`</sub>
- これまでのどの版のファイルも以前と同じ内容で開き、線番の無い配線に残った固定の印は外れる。 <sub>`a_file_of_every_format_version_opens_with_the_same_contents_as_before`</sub>

### number_connection

- 単位をネットに戻しても、次に採番するまで、接続の番号は図面と帳票に残ります。 <sub>`switching_back_to_nets_keeps_the_numbers_until_a_run`</sub>
- 単位をネットに戻して採番すると、ネットの番号は1つになり、前の番号は残りません。元に戻すと接続の番号に戻ります。 <sub>`a_net_run_after_switching_back_leaves_one_number`</sub>
- 確定した接続の番号は、単位をネットに戻して「すべて」を採番しても残り、ネットの番号になります。 <sub>`an_issued_connection_number_survives_a_net_run`</sub>
- 単位をネットに戻して一部だけを採番するとき、ほかのネットの接続に残る番号は使いません。 <sub>`a_partial_net_run_skips_numbers_of_other_connections`</sub>
- 単位をネットに戻してすべてを採番すると、ケーブルの芯だけの接続に付けた番号も残りません。 <sub>`a_net_run_clears_the_number_of_a_core_only_connection`</sub>
- 旧形式のコマンドや配線の編集で書いた番号も、図面と帳票に同じように出ます。 <sub>`numbers_written_directly_agree_on_drawing_and_reports`</sub>
- 端子台で番号を変える設定では、片側の番号は、反対側の配線の番号として電線リストに出ません。 <sub>`a_number_is_not_lent_across_a_terminal`</sub>
- 端子台で番号を変える設定では、シート1枚の検証でも、両側の番号の違いを指摘しません。 <sub>`verifying_one_sheet_accepts_different_numbers_across_a_terminal`</sub>
- シート1枚の検証でも、2つの接続に使われた番号を見つけます。 <sub>`verifying_one_sheet_finds_a_repeated_connection_number`</sub>
- 選んだ配線だけの採番では、対象の外の接続が使う自動の番号と重ならない番号が付き、元に戻すと完全に戻ります。 <sub>`numbering_a_selected_wire_does_not_share_a_number`</sub>
- シート1枚の採番は、そのシートの接続だけに、ほかのシートと重ならない番号を付けます。元に戻す・やり直しも正確です。 <sub>`numbering_one_sheet_leaves_the_other_alone`</sub>
- 接続の番号の入力は、どの状態でも1回で元に戻り、元に戻す・やり直しで図面が正確に戻ります。 <sub>`typing_a_connection_number_undoes_exactly`</sub>
- 接続の番号のラベルには配線と番号のidがあり、図面から確定できます。確定した番号は「すべて」の採番でも変わりません。 <sub>`a_connection_number_can_be_fixed_from_its_label`</sub>
- 別々のネットの配線や、無い配線を指定した番号の入力は拒否され、図面は変わりません。 <sub>`a_number_for_unrelated_wires_is_refused`</sub>
- 端子に届かない配線にも、接続が使っている番号は付けられません。 <sub>`an_open_wire_cannot_repeat_a_connection_number`</sub>
- 接続を1つ削除しても、その番号はネットの残りへ移りません。手入力の番号は、つなぎ直すと戻り、ほかの接続には付きません。 <sub>`a_removed_connection_keeps_its_typed_number_for_itself`</sub>
- PLCの入出力表、盤内配線表、ハーネス表にも、接続ごとの線番が出ます。 <sub>`other_tables_show_the_number_of_each_connection`</sub>
- 接続の番号で指定した地絡は、その接続のネットに適用されます。 <sub>`a_short_can_be_given_by_a_connection_number`</sub>
- 編集・採番・設定の切り替えをどの順に行っても、図面と帳票の番号は一致し、拒否された編集は何も変えず、元に戻す・やり直しは正確です。 <sub>`random_edits_keep_drawing_reports_and_undo_in_step`</sub>

### number_potential

- 電位名の要素は、ネットの電位を指定したラベルの名前を書きます。 <sub>`potential_name_is_the_name_of_the_defining_label`</sub>
- 電位名の無いネットは、電位名とその区切りを除いた番号になります。 <sub>`a_net_without_a_potential_name_leaves_the_element_out`</sub>
- ヒューズの先のネットは手前の電位名を引き継ぎ、連番は電位ごとに続きます。 <sub>`a_potential_followed_through_a_fuse_keeps_its_name`</sub>
- 1つのネットに電位名がいくつもあるときは、名前順で最初のものを使います。描いた順では変わりません。 <sub>`the_first_of_several_potential_names_is_used`</sub>
- 電源・接地のネットは、どちらの単位でも線番を付けず、番号の代わりに名前が出ます。 <sub>`supply_nets_stay_unnumbered_in_both_scopes`</sub>
- 既定では、端子台の端子の両側は同じ線番です。 <sub>`both_sides_of_a_strip_terminal_share_a_number_by_default`</sub>
- 端子台で番号を変える設定では、端子の両側が別の番号になります。設定を保存しただけでは番号は変わりません。 <sub>`a_strip_terminal_starts_a_new_number_when_asked`</sub>
- 端子台で番号を変える設定では、片側に入力した線番は反対側に付きません。 <sub>`a_typed_number_stays_on_its_side_of_the_terminal`</sub>
- 接続ごとの設定を保存しただけでは、図面も帳票も変わりません。 <sub>`saving_the_connection_setting_changes_nothing`</sub>
- 接続ごとの採番では、分岐のあるネットの接続それぞれに番号が付き、電線リストと図面に出ます。 <sub>`each_connection_of_a_branch_gets_its_own_number`</sub>
- 接続ごとの採番は元に戻すと図面が完全に元どおりになり、続けて採番しても何も変わりません。 <sub>`a_connection_run_undoes_exactly_and_is_stable`</sub>
- 2つの接続が持つ自動の番号は、最初の接続に残り、もう一方は新しい番号になります。 <sub>`a_shared_automatic_number_stays_on_the_first_connection`</sub>
- ネットの接続が持つ手動の番号は「すべて」の採番まで残り、確定の番号は変わりません。 <sub>`typed_and_issued_numbers_follow_the_mode_table`</sub>
- 分岐の配線に入力した番号はその接続だけに付き、別の接続が使う番号は拒否されます。 <sub>`a_typed_number_goes_to_the_connection_of_the_wire`</sub>
- 接続の長さを入力しても、その接続の番号は残ります。 <sub>`a_connection_length_keeps_the_number`</sub>
- 分岐を削除して採番し直すと、使われなくなった自動の番号は残りません。 <sub>`a_run_drops_numbers_of_removed_connections`</sub>
- 採番の件数と書式の例は接続ごとに数え、選んだ配線の状況はその接続の番号を返します。 <sub>`queries_count_and_preview_per_connection`</sub>
- 接続ごとの番号を持つ図面は、保存して開いても同じ番号です。 <sub>`connection_numbers_survive_saving`</sub>
- 形式43の図面は線番を変えずに開き、既定のネットごとの書式は以前と同じ番号を付けます。 <sub>`a_format_43_drawing_keeps_its_numbers`</sub>
- 接続ごとの採番では、電線リスト・端子台チャート・マークチューブ・電線切断表に、電線ごとの線番が出ます。 <sub>`reports_show_the_number_of_each_connection`</sub>
- 検索は接続の番号を見つけ、KiCadの書き出しは接続の番号を省いたことを知らせ、ネットリストには電位名が付きます。 <sub>`search_kicad_and_netlist_handle_the_new_data`</sub>

### number_query

- 配線の情報は、ネットにある線番を表示する順に並べ、ネットの配線の本数を返します。 <sub>`a_wire_reports_the_numbers_of_its_net_and_the_wire_count`</sub>
- ほかのネットで使っている番号を指定すると重複と答え、そのネット自身の番号は重複ではありません。 <sub>`a_number_used_elsewhere_is_a_duplicate`</sub>
- つながっていない2つのネットが同じ番号を持つと、どちらの配線でも共有と答えます。 <sub>`a_number_on_two_nets_is_reported_as_shared`</sub>
- 番号の無い電源のネットは名前を返し、配線でないidには情報がありません。 <sub>`a_supply_net_reports_its_name`</sub>
- 件数は対象のネットを状態ごとに数え、電源のネットは数えません。信号の名前のラベルが付いたネットは、ほかのネットと同じように数えます。 <sub>`counts_are_per_state_and_skip_nets_a_run_leaves_alone`</sub>
- 選んだ配線だけの採番は、その配線のネットに番号を付け、ほかのネットは変えません。 <sub>`a_run_on_chosen_wires_touches_only_their_nets`</sub>
- 同じ自動の番号を持つ2つのネットの片方を配線で選んで振り直すと、そのネットだけに新しい番号が付きます。 <sub>`renumbering_one_of_two_nets_sharing_a_number_gives_it_a_new_one`</sub>
- 確定した線番の変更と削除は、確定の変更を認める指定がなければ、線番を示して断ります。認めた変更は、元に戻すと確定した線番に戻ります。 <sub>`an_issued_number_changes_only_with_permission`</sub>
- 2つの線番があるネットでは、自動の線番の配線から変更しても、確定した線番を黙って削除しません。 <sub>`an_issued_number_elsewhere_on_the_net_is_protected`</sub>
- 「採番するものがある」の答えは、図面全体・シート・選んだ配線のどれでも、実際の採番で変わるかどうかと同じです。自動の線番が2つ残るネットを1つにそろえるだけのときも同じです。 <sub>`the_count_says_whether_a_run_changes_anything`</sub>

### number_sheets

- ラベルで別のシートへ続くネットは、追い番で両方のシートに同じ1つの線番が付き、各シートに1回ずつ印字されます。 <sub>`a_net_over_two_sheets_gets_one_number_printed_once_per_sheet`</sub>
- すべて振り直すと、2枚のシートにまたがるネットには新しい番号が1つだけ付きます。 <sub>`renumbering_all_gives_a_net_over_two_sheets_one_number`</sub>
- 1枚のシートだけを採番しても、別のシートへ続くネットにはそのシートにも同じ番号が付き、プロジェクトで使っている番号は避け、プレビューと一致します。 <sub>`numbering_one_sheet_covers_the_whole_net_and_matches_the_preview`</sub>
- 1枚のシートの同じ名前のラベル2か所は1つのネットなので、そのシートに番号を1回だけ印字します。 <sub>`one_net_is_printed_once_on_a_sheet`</sub>
- 違う番号を手で入力した2枚のシートをラベルでつないでも番号は変わらず、検証が両方の番号とシート名を知らせます。 <sub>`joining_two_numbers_changes_nothing_and_names_both`</sub>
- ネットの別のシートに違う番号があっても、固定した番号と手入力の番号は、追い番でも手入力を除く振り直しでも変わりません。 <sub>`numbering_never_unifies_against_a_manual_or_issued_number`</sub>
- 自動の番号が2つあるネットは、追い番で先に発行した番号にそろい、元に戻すと2つの番号に戻ります。 <sub>`append_unifies_two_automatic_numbers`</sub>
- ラベルでつないだ手入力の番号と自動の番号は手入力が勝ち、追い番で自動の番号が置き換わります。 <sub>`a_typed_number_wins_over_an_automatic_one`</sub>
- 手入力を除く振り直しは、自動の番号だけを振り直します。手入力と固定の番号は残り、ほかのネットには使いません。 <sub>`except_manual_replaces_only_automatic_numbers`</sub>
- 採番の方式は、new (追い番)、all (すべて振り直し)、except_manual (手入力を除く) とも書けます。 <sub>`the_new_mode_names_are_accepted`</sub>
- 自分の番号を持たない配線は、同じネットの別のシートの番号が図面、ネットリスト、配線表に出ます。配線のデータは変わりません。 <sub>`a_number_is_borrowed_from_another_sheet`</sub>
- 配置比較用の複製シートは、番号を貸すことも借りることもなく、プロジェクト全体の採番でも変わりません。 <sub>`comparison_sheets_neither_lend_nor_borrow_numbers`</sub>
- シートをつなぐラベルを消すと番号は両方に残って報告され、追い番では切り離された側だけに新しい番号が付きます。 <sub>`a_split_across_sheets_keeps_the_first_part_and_renumbers_the_other`</sub>
- 手入力の番号は、ラベルを消してネットが分かれても、追い番では変わりません。 <sub>`a_split_typed_number_is_left_for_the_user`</sub>
- シートを削除しても残りのシートの番号は変わらず、元に戻すと削除したシートも同じ番号で戻ります。 <sub>`removing_a_sheet_keeps_the_number_on_the_others`</sub>
- 複製したシートの配線には番号が無く、ラベルで続くネットは元の番号を表示し、ほかのネットは採番で新しい番号になります。 <sub>`a_duplicated_sheet_shows_the_continued_number`</sub>
- ネットの別のシートに同じ番号の文字を持つ配線を追加すると、同じ1つの番号になります。 <sub>`a_written_number_on_another_sheet_joins_the_same_entry`</sub>
- 選んだ線番の状態をまとめて変えられます。ネットの配線すべてに反映し、元に戻せて、無いidは断ります。 <sub>`the_state_of_chosen_numbers_can_be_set`</sub>
- 2枚のシートの採番は1回で元に戻り、ラベルの追加を元に戻すと、借りて表示した番号も消えます。 <sub>`undo_takes_back_numbering_and_joining_over_sheets`</sub>
- 貼り付け・回路マクロ・下書きのように線番なしで入る配線は、続くネットの番号を表示し、追い番の採番でその番号が配線に入ります。 <sub>`a_wire_that_arrives_without_a_number_shows_and_then_takes_the_number_of_its_net`</sub>
- 採番の結果は、どの方式でも、付いていた番号のうち変えたものを前後の番号で知らせます。番号を追加しただけなら何も知らせません。 <sub>`numbering_reports_the_numbers_it_changed`</sub>
- 1枚のシートの採番は、ネットの続きとして番号を書いたほかのシートの名前を知らせます。 <sub>`numbering_one_sheet_names_the_other_sheets_it_wrote_on`</sub>
- 別のシートの番号を表示している配線で番号を入力し直すと、ネットに別の番号があっても、表示していた番号の配線がすべて変わります。 <sub>`editing_a_number_shown_from_another_sheet_changes_that_number`</sub>
- すべて振り直すとき、固定した番号が2つあるネットの番号の無い配線には、文字の順ではなく先に発行した番号が付きます。 <sub>`renumbering_all_prefers_the_number_issued_first`</sub>
- 開始番号に指定できる最大の値から採番しても、ネットごとに違う番号が付きます。 <sub>`numbering_from_the_largest_start_number_ends`</sub>
- 番号が書いてある配線やシートを削除しても、その番号を表示していた残りの配線には番号が残ります。1回で元に戻せます。 <sub>`deleting_the_wire_that_carries_a_number_keeps_it_on_the_wires_that_showed_it`</sub>
- 同じ番号の配線がほかに残るときや、配線を1回の編集で引き直したときは、番号を表示しているだけの配線には何も書き込みません。 <sub>`a_shown_number_is_written_only_when_its_last_wire_goes`</sub>
- ほかの2枚をつなぐだけのシートを削除しても、残りのシートに表示している番号は消えません。 <sub>`removing_the_sheet_in_between_keeps_the_shown_number`</sub>
- 古い形式のファイルを開くと、線番の無い配線にほかのシートの線番を印字するようになったシートを、番号とともに知らせます。無ければ何も知らせません。 <sub>`opening_an_older_file_names_the_sheets_that_print_borrowed_numbers`</sub>
- 線番で検索すると、別の配線や別のシートの番号を表示している配線も見つかります。 <sub>`searching_finds_a_number_shown_from_another_sheet`</sub>
- 端子に置いたラベルだけでつながる2つの端子は、電線リストにラベルの名前ではなくネットの線番が載ります。 <sub>`terminals_joined_only_by_labels_are_listed_with_the_number_of_the_net`</sub>
- 複数のシートにまたがるネットを持つ図面を自動で編集し続けても、画面、図面、DXF、ネットリスト、電線リスト、端子台チャート、盤内配線図、検証の線番は常に一致し、編集していないネットの番号は変わりません。 <sub>`every_output_shows_the_same_number_and_untouched_nets_keep_theirs`</sub>

### numbering_rule

- 新しいプロジェクトの書式は、1から始まる連番です。 <sub>`a_new_project_numbers_sequentially_from_one`</sub>
- 「シートと行」の書式は、シート番号、行の記号、シートごとに戻る連番を並べます。 <sub>`sheet_and_line_restarts_the_counter_on_each_sheet`</sub>
- 固定の文字と列の要素はそのまま並び、連番は桁数まで0で埋めます。 <sub>`text_and_column_are_written_and_the_counter_is_padded`</sub>
- 開始番号から増分ずつ進み、除外した番号と範囲は飛ばします。 <sub>`start_step_and_exclusions_are_applied`</sub>
- 採番で指定した開始番号は、書式の開始番号より優先します。 <sub>`a_run_can_override_the_start_number`</sub>
- 重複の禁止をシートごとにすると、別のシートは同じ番号を使えます。 <sub>`per_sheet_uniqueness_lets_sheets_repeat_a_number`</sub>
- 重複の禁止がプロジェクト全体なら、シートごとに番号を戻しても同じ番号は付きません。 <sub>`project_uniqueness_holds_when_the_counter_restarts`</sub>
- 書式を保存しても既存の線番は変わらず、元に戻すと前の書式になります。 <sub>`saving_a_format_keeps_numbers_and_can_be_undone`</sub>
- 連番が1つでない、増分や開始番号が0、桁数が範囲外、文字が空、範囲が逆の書式は拒否します。 <sub>`invalid_formats_are_refused`</sub>
- プレビューは、採番で付く順に最大5件の番号をシートと位置と一緒に返し、図面は変えません。 <sub>`the_preview_shows_numbers_without_changing_the_drawing`</sub>
- 2枚のシートの同じ線番は、重複の禁止がプロジェクト全体のときだけ検証のエラーになります。 <sub>`verification_follows_the_uniqueness_scope`</sub>
- 1つ前のファイル形式の図面は、連番の書式で開き、線番は変わりません。 <sub>`a_drawing_of_the_previous_format_gets_the_sequential_rule`</sub>
- 図面への表示を「すべての配線」にすると、SVGとDXFは、ネットの配線ごとに線番を書きます。 <sub>`every_wire_prints_the_number_beside_each_wire`</sub>

### power_symbols

- 三相交流電源は、SVG・DXF・KiCadに「3~」の記号で書き出され、KiCadから読み込むと同じシンボルと端子に戻ります。 <sub>`the_three_phase_source_is_exported`</sub>

### supply_nets

- 電源や接地の名前のラベルが付いたネットには、どの方式の採番でも番号を付けません (1枚でも複数シートでも)。ほかのネットには付けます。 <sub>`a_run_gives_no_number_to_a_supply_or_ground_net`</sub>
- 信号のラベルで別のシートへ続くネットには、電源の名前に似ていても、今までどおり番号を付けます。 <sub>`a_signal_label_across_sheets_is_still_numbered`</sub>
- 電源の印 (電源レール) が付いたネットは、印の名前が何であっても電源のネットとして、番号を付けません。 <sub>`a_power_mark_makes_a_supply_net`</sub>
- 図面・DXF・配線表は、電源のネットには番号の代わりに名前を書きます。配線に番号は保存しません。 <sub>`drawings_and_reports_print_the_supply_name`</sub>
- 線番が1つも無い図面には電源の名前を書かず、番号を付けるまで今までと同じ見た目です。 <sub>`an_unnumbered_drawing_prints_no_supply_name`</sub>
- 電源のネットに人が入力した番号は、どの方式の採番でも残り、名前の代わりにその番号を書きます。 <sub>`a_typed_number_on_a_supply_net_stays_and_is_printed`</sub>
- 古い図面の電源のネットに付いている自動の番号も、振り直しで残ります。 <sub>`an_automatic_number_already_on_a_supply_net_stays`</sub>
- 「すべて」の採番は、数字でないものも含めて手入力の番号を置き換え、確定の番号は変えません。 <sub>`renumber_all_replaces_typed_numbers_and_keeps_fixed_ones`</sub>
- 「すべて」の採番では、新しい番号がたまたま手入力の番号と同じでも、状態は「自動」になります。保持すると指定した番号は「手動」のままで、1回の「元に戻す」で状態も戻ります。 <sub>`renumber_all_makes_a_number_automatic_even_when_its_text_stays`</sub>
- 1枚で閉じるラベル付きのネットに手で入力した番号も、「すべて」の採番で置き換わります。 <sub>`renumber_all_replaces_a_typed_number_on_a_one_sheet_labelled_net`</sub>
- 1枚で閉じる信号のラベル付きのネットには、どの方式でも、対象が図面全体・シート・選んだ配線のどれでも番号が付きます。 <sub>`a_one_sheet_signal_label_is_numbered_in_every_mode_and_scope`</sub>
- 未採番だけの採番では、ラベル付きのネットにすでにある番号は、どの状態でも変わりません。 <sub>`append_keeps_existing_numbers_on_labelled_nets`</sub>
- 電源の名前は、端子台のジャンパの先の配線にも書きます。番号も名前もない配線は残りません。 <sub>`the_supply_name_is_printed_behind_a_terminal_jumper`</sub>
- 別のシートの電源の印と同じ名前のラベルが付いた配線にも、そのシートで名前を書きます。 <sub>`a_label_named_by_a_mark_on_another_sheet_prints_the_name`</sub>

### tutorial_pages

- チュートリアルの表のとおりに作図すると、10種類の見本と同じ図面になる。 <sub>`pages_lead_to_the_finished_samples`</sub>

### tutorial_samples

- 保存してある見本のファイルは、生成した内容と一致する。 <sub>`stored_files_match_generator`</sub>
- 見本は何度作っても同じ内容になる。 <sub>`generation_is_deterministic`</sub>
- どの見本も読み込み直すことができ、表題欄に使うプロジェクト情報を持つ。 <sub>`samples_reopen_with_title_block`</sub>
- 見本のフォルダには、生成したファイルだけがある (保存の控えなどを含めない)。 <sub>`sample_folder_holds_only_the_samples`</sub>
- crossings are the ones circuit 3 and the phase swap of circuit 5 need. <sub>`drawings_are_tidy`</sub>
- there is still no error or warning, and the nets and the simulation are the same. <sub>`drawings_made_by_hand_give_the_same_results`</sub>
- 図面の文字は2.5mmのグリッドに乗る。画面ではカーソルがグリッドに吸着するので、ページの位置のとおりに配置できる。 <sub>`notes_are_on_the_grid`</sub>
- 制御電源PS1には、ページの説明のとおりに直流24Vを入力してある。 <sub>`control_supplies_are_entered_as_direct_current`</sub>
- 回路10のランプにはすべて定格電流を入力してあり、電流の計算から除外されない。 <sub>`every_lamp_of_the_conveyor_panel_has_a_rated_current`</sub>
- 回路5は、2台の電磁接触器の番号を確定してあるので、参照記号を振り直しても入れ替わらない。 <sub>`forward_and_reverse_contactors_keep_their_numbers`</sub>
- the size and colour of a wire do not run into its neighbours. <sub>`star_delta_control_wires_have_room_for_their_notes`</sub>
- 回路1は、ANDの表示灯は両方のボタン、ORの表示灯はどちらかのボタンで点灯する。 <sub>`push_button_and_lamp`</sub>
- 回路2は、起動ボタンでリレーが動作し、停止ボタンを押すと起動ボタンを押しても動作しない。 <sub>`self_holding_relay`</sub>
- 回路3は、2枚のシートが直流のネットを共有し、整流器より後の直流側は判定していないと示される。 <sub>`control_power_supply`</sub>
- 回路3は、主な部品どうしがまっすぐな配線でつながり、直流の+と−の母線は水平で平行に通る。 <sub>`control_power_supply_wires_run_straight`</sub>
- 回路8は、非常停止と断線でリレーが復帰し、リセットで再び動作する。 <sub>`emergency_stop_and_reset`</sub>
- releases it. The overload lamp lights only when the thermal relay has tripped. <sub>`direct_on_line_motor_starter`</sub>
- The stop button and the thermal relay release both. <sub>`forward_and_reverse_with_interlock`</sub>
- through the break contact of the other. <sub>`forward_and_reverse_never_close_together`</sub>
- references puts the lamps in the order of the drawing and changes nothing else. <sub>`renumbering_puts_the_lamps_in_drawing_order`</sub>
- elapsed (simulated by operating the timer), and both lamps of the contact are off while the switch is open. <sub>`on_delay_timer_changes_over_after_the_time`</sub>
- K3 then releases K2. <sub>`flicker_runs_through_its_three_steps`</sub>
- and the stop button or the thermal relay releases every contactor. <sub>`star_delta_start`</sub>
- 回路7は、何を操作しても、スターとデルタの電磁接触器が同時には動作しない。 <sub>`star_and_delta_never_close_together`</sub>
- thermal relay is ahead of both the motor and the delta contactor. <sub>`star_delta_main_circuit_connections`</sub>
- drawing puts the motor in the middle; returning to the drawing order brings that list back. <sub>`star_delta_wire_list_follows_the_connection_order`</sub>
- through its load to the PLC point, and no spare point is wired to a bus. <sub>`plc_inputs_and_outputs`</sub>
- connected to each used point. <sub>`plc_assignment_table_matches_the_csv_files`</sub>
- 回路10は、コンベヤ制御盤の接続、電線一覧、部品表が想定のとおりで、制御電源はDC24Vである。 <sub>`conveyor_panel_connections`</sub>
- the DC power supply goes through a pole of CB1 and then a pole of CB2, so switching CB1 off removes the supply. <sub>`conveyor_control_supply_is_taken_after_the_main_breaker`</sub>
- 回路10は、リセットの後だけ起動でき、運転を自己保持して、停止、非常停止、過負荷で停止する。 <sub>`conveyor_starts_only_after_reset_and_stops`</sub>
- 回路10の割付表は、2つのCSVの内容と同じで、使っている点には接続した機器が表示される。 <sub>`conveyor_assignment_table_matches_the_csv_files`</sub>
- devices are left unplaced. <sub>`conveyor_panel_layout_holds_every_panel_part`</sub>
- ducts, of the other parts and of the other balloons, inside the mounting plate. <sub>`conveyor_panel_layout_texts_and_balloons_do_not_overlap`</sub>

### wire_follow

- スターデルタ始動の主回路で遮断器を横へ動かすと、3相の配線は1本ずつ違う高さで曲がり、別の相の線に重ならない。 <sub>`the_phases_of_a_moved_breaker_turn_at_different_heights`</sub>
- 見本図面・デモ・同梱テンプレートのどの部品を移動・回転・反転しても、接続は変わらず、配線は水平か垂直のままで、別のネットの配線の上に重ならない。元に戻すと完全に元どおりになる。接続が変わるのは、ピンをわざと別のネットの上に置いたときだけ。 <sub>`transforming_any_part_keeps_connections_and_separates_wires`</sub>
- 2つの部品を一緒に動かしても、接続は変わらず、別のネットの配線は重ならない。 <sub>`moving_two_parts_together_keeps_connections`</sub>
- 部品を動かして元の位置へ戻すと、接続は変わらず、10回のうち9回以上は配線の形も完全に元へ戻る。残りは、形は違うが同じ接続の経路になる。 <sub>`moving_a_part_back_restores_its_wires`</sub>
- 部品を5回に分けて少しずつ動かしても、接続は変わらず、1回で動かしたときに比べて曲がりが増え続けることはない。 <sub>`moving_in_steps_does_not_pile_up_bends`</sub>
- 見本図面・デモ・同梱テンプレートには、別のネットの配線の重なりは無く、検証でも指摘されない。 <sub>`the_sample_drawings_have_no_overlapping_wires`</sub>
- 画面での操作とコマンド (MCP・Link API・madakeコマンド) で、追従する配線の形は同じになる。両方を1つの一覧と比べて確かめる。 <sub>`the_shared_cases_match`</sub>

### wire_number

- 線番の表が無かった形式の図面を開くと、食い違いや電源名の線番、番号の無い配線も含め、すべての配線の線番の文字と確定の印が変わらない。 <sub>`migration_keeps_every_printed_number`</sub>
- 端子の渡りで線番5と6の配線がつながる旧図面を開くと、それぞれの配線の番号は変わらず、1つのネットに2つの番号があると報告する。 <sub>`migration_keeps_both_numbers_across_a_jumper`</sub>
- 移行した図面は線番の表を持ち、配線ごとの線番の文字を書かずに保存し、開き直すと同じ図面になる。 <sub>`a_saved_drawing_holds_numbers_only_in_the_table`</sub>
- 1本の配線に線番を付けるとネット全体に付き、元に戻すとネット全体から消える。 <sub>`a_number_belongs_to_the_whole_net`</sub>
- ほかのネットで使っている線番は、重複を許さない限り断り、許して付けると検証が報告する。 <sub>`a_number_used_on_another_net_needs_permission`</sub>
- 線番のあるネットを2つに分けると両方が番号を持ち続け、検証は1つの線番が2つのネットにあると報告する。 <sub>`a_split_net_keeps_the_number_and_is_reported`</sub>
- 線番のある2つのネットをつなぐと両方の番号が残り、検証は1つのネットに線番が2つあると報告する。片方を消すとその番号は表から消え、元に戻すと戻る。 <sub>`a_joined_net_keeps_both_numbers_and_is_reported`</sub>
- 番号を持たない配線は、配線表と画面向けの線番で、ネットの番号を表示する。 <sub>`an_unnumbered_wire_shows_the_number_of_its_net`</sub>
- 配線の要素に線番の文字を直接書くクライアントの変更は表に取り込み、エージェントのまとめた編集は1回で元に戻る。 <sub>`a_number_written_on_a_wire_goes_into_the_table`</sub>
- シートを複製しても線番は写らず、元の線番は残る。 <sub>`a_duplicated_sheet_starts_without_numbers`</sub>
- 線番のある配線の写しを離れた場所に貼り付けると、写しは線番の文字を持ち、検証が報告する。 <sub>`a_pasted_wire_keeps_the_number_and_is_reported`</sub>
- 表に無い線番を指す配線があるファイルは、線番が知らないうちに消えないよう、理由を示して開くのを断る。 <sub>`a_file_with_a_missing_number_is_refused`</sub>
- 保存したファイルの配線に手で書いた線番の文字はそのまま残り、元の線番のほかの配線の番号も変わらない。 <sub>`a_number_written_by_hand_into_a_file_is_kept`</sub>
- 表の1件の中のidが違う、文字の前後に空白がある、発行順が最大の値、というファイルも開け、新しい線番を付けられる。 <sub>`a_damaged_table_entry_is_repaired`</sub>
- 旧図面の線番の前後の空白は開いたときに落とし、保存して開き直しても同じ図面になる。 <sub>`spaces_around_an_old_number_do_not_change_the_reopened_drawing`</sub>
- 2つの名前を持っていたネットの名前は、旧図面を開いた後も変わらない。 <sub>`migration_keeps_the_name_of_a_net_with_two_names`</sub>
- 線番の表を知らないクライアントが配線の色を変えても、線番の状態・発行順・ネットの名前は変わらない。 <sub>`an_older_client_updating_a_wire_keeps_its_number`</sub>
- 線番から写したネットの名前は、配線に別の線番を書くと消える。 <sub>`a_name_copied_from_the_number_follows_the_number`</sub>
- 線番を書いた配線の追加と自動採番を1回にまとめても、自動の番号になるのは採番が付けた番号だけ。 <sub>`a_typed_number_stays_manual_in_a_batch_with_a_numbering_run`</sub>
- すべて振り直すと、手で入力した番号が2つある (片方は数字でない) ネットは、新しい1つの番号になる。 <sub>`numbering_everything_replaces_both_typed_numbers_of_a_net`</sub>
- 線番の表を書き戻すコマンドは元に戻す操作だけが使い、外からの指定は断る。 <sub>`the_restore_command_is_refused_from_outside`</sub>
- 2つの線番があるネットで、自分の番号を持たない配線に表示された線番を変更すると、その線番だけが変わり、もう一方は残る。 <sub>`changing_a_borrowed_number_changes_the_number_that_was_shown`</sub>
- 旧形式の1つのコマンドが同じネットの2本の配線に別々の線番を指定すると、それぞれ指定した番号になる。 <sub>`each_wire_named_in_one_command_gets_its_own_number`</sub>
- 旧形式と新形式の線番のコマンド、配線の更新と削除を1回にまとめても、表と配線は一致し、1回で元に戻る。 <sub>`a_batch_mixing_old_and_new_commands_stays_consistent`</sub>
- 配線を短くして、切り離した部分を写しとして追加すると、両方が同じ1件の線番を持つ。 <sub>`a_trimmed_wire_keeps_its_number_on_both_pieces`</sub>
- 配線の引き直しと部品の並べ直しで、線番・確定の印・表の1件は変わらず、1回で元に戻る。 <sub>`rerouting_and_arranging_keep_the_number`</sub>
- 線番のある図面から機能シートを下書きしても、開いている図面の線番は変わらない。 <sub>`drafting_a_sheet_keeps_the_numbers_of_the_drawing`</sub>
- 番号を借りる配線の線番は、配線表・端子台の表・ネットリスト・画面の線番で同じになる。 <sub>`every_output_shows_the_same_borrowed_number`</sub>
- 1回にまとめた編集の中でも、直前に配線へ書いた線番は使用中として扱い、別のネットへの同じ番号は断る。書き換えて無くなった番号は使える。 <sub>`a_number_typed_earlier_in_the_batch_counts_as_used`</sub>
- 自動で作った多数の配線の編集 (まとめた編集・断られた編集・元に戻す・やり直し・エージェントの編集の巻き戻しを含む) のあいだ、配線の線番は常に表と一致し、使わない番号は残らず、保存したファイルは同じ図面として開く。 <sub>`the_table_and_the_wires_never_drift_apart`</sub>


## 自動化API (MCP / REST)


### エージェントRESTエンドポイント

- POST /agent/send はアシスタントのターンを実行し、会話一覧に新しいメッセージが反映される。 <sub>`send_runs_a_turn_and_conversations_reflects_it`</sub>
- 存在しない会話IDへの送信は400を返し、不正なデータを作らない。 <sub>`send_to_unknown_conversation_is_400`</sub>
- キャンセルとターン巻き戻しのエンドポイントはターン安定IDを受け取り、戻せる編集が無いターンは拒否する。 <sub>`cancel_and_undo_turn_respond`</sub>
- ターンの編集を通常の［元に戻す］で戻したあと、チャットからそのターンを取り消しても、新しいターンの編集は残る。 <sub>`undoing_an_old_turn_does_not_touch_a_newer_turn`</sub>
- 一部を戻してあった古いターンを取り消しても、図面に編集が残る新しいターンは、取り消し済みにならない。 <sub>`undoing_an_old_turn_keeps_a_newer_turn_undoable`</sub>
- アプリを再起動して図面を開き直すと、以前の会話のターンは取り消せなくなる。開いたあとの編集が、代わりに戻ることはない。 <sub>`turns_of_an_earlier_session_cannot_be_undone_after_reopening`</sub>
- 応答の途中でAIが別の図面を読み込んだ場合、そのターンを取り消すと、読み込んだあとのAIの編集がすべて戻る。 <sub>`a_turn_that_imported_a_drawing_is_undone_completely`</sub>
- 応答の途中で、それより前の編集を［元に戻す］で戻しても、そのターンを取り消すと、そのターンの編集がすべて戻る。 <sub>`a_turn_during_which_older_edits_were_undone_is_undone_completely`</sub>
- 以前の編集をやり直しただけのターンには、取り消す編集が無い。取り消せるのは、その編集を行ったターンになる。 <sub>`a_turn_that_only_redid_older_edits_has_nothing_to_undo`</sub>
- 通常の［元に戻す］で戻したターンは適用済みではなくなり、その前のターンは適用済みのまま残る。やり直すと、そのターンをまた取り消せる。 <sub>`the_normal_undo_and_redo_change_which_turns_are_applied`</sub>
- ターンの取り消しを［元に戻す］で取り消すと、そのターンはまた適用済みになり、もう一度取り消せる。やり直すと、取り消し済みに戻る。 <sub>`undoing_the_undo_of_a_turn_makes_it_undoable_again`</sub>
- 2つの会話の期間が重なったとき、一方のターンで取り消した編集を、もう一方のターンの取り消しで重ねて戻すことはない。後の手作業の編集は残る。 <sub>`an_edit_shared_by_two_turns_is_taken_back_only_once`</sub>
- GET /agent/live-turns は、図面に編集が残っているターンだけを、残っている数とともに返す。元に戻す・やり直すと変わる。 <sub>`live_turns_follow_the_drawing`</sub>
- ターンの編集が、元に戻せる200回分より古くなると、そのターンは適用済みのまま残り、取り消しは図面を変えずに断られる。 <sub>`a_turn_older_than_the_undo_limit_is_refused`</sub>
- ターンの巻き戻しはCommandエンジン経由でエージェントの編集だけを戻し、ターン中にユーザーが手で入れた編集は残す。 <sub>`undo_turn_rolls_back_agent_edits_and_keeps_the_manual_edit`</sub>
- ターンが触った要素を手編集で消していた場合、巻き戻しは衝突エラーで拒否され、図面は一切変更されない。 <sub>`undo_turn_refuses_a_conflicting_rollback`</sub>
- GET /agent/events は会話イベントをTauriのagent:eventと同じ形でSSE配信する。 <sub>`events_endpoint_streams_agent_events`</sub>
- プロジェクトの保存・読込はチャット履歴(.chat.json)を一緒に運ぶ。 <sub>`save_and_load_carry_the_chat_history`</sub>
- プロジェクト読込は実行中のターンを先に中断し、エージェントが古い図面を編集し続けないようにする。 <sub>`load_cancels_a_running_turn`</sub>
- 外部Webオリジンからのリクエストは拒否され、ローカルオリジンとブラウザ以外(Originヘッダなし)は通る。 <sub>`external_origins_are_rejected_but_local_and_originless_pass`</sub>
- オリジンガードはループバックホスト(localhost/127.0.0.1)のみをローカル扱いする。 <sub>`local_origin_predicate_matches_only_loopback_hosts`</sub>
- エージェントへ渡す図面コンテキストはアクティブシートの要約(名前・ネット数・要素数)を含む。 <sub>`drawing_context_summarizes_the_active_sheet`</sub>
- エージェントは画面に表示しているシートを対象にする。指定が無いときや、もう無いシートのときは先頭のシートになる。 <sub>`drawing_context_uses_the_sheet_on_screen`</sub>
- 図面コンテキストは盤レイアウトシートの尺度を伝え、回路図シートには尺度を書かない。 <sub>`drawing_context_states_the_scale_of_a_panel_sheet`</sub>
- 指摘の無い図面では、図面コンテキストの検証サマリがエラー0・警告0になる。 <sub>`drawing_context_reports_a_clean_drawing_as_no_diagnostics`</sub>
- 図面コンテキストは検証サマリ(重要度ごとの件数と先頭数件のcode・メッセージ)を含む。 <sub>`drawing_context_summarizes_the_verification_result`</sub>
- AI設定のエンドポイントは変更を永続化し、エージェントマネージャへ適用する。 <sub>`settings_endpoints_persist_and_apply`</sub>
- DELETE /agent/conversations/{id} は、保存したプロジェクトの会話1件を一覧と履歴ファイルから削除する。プロジェクトの保存は不要。 <sub>`delete_one_conversation_updates_the_history_file`</sub>
- 開いたプロジェクトの会話をすべて削除すると、保存して開き直しても会話は戻らない。 <sub>`deleted_conversations_stay_deleted_after_save_and_reopen`</sub>
- 自動保存やバックアップから図面を復元したあとに会話を削除すると、元のファイルの隣の履歴ファイルからも消える。 <sub>`deleting_after_a_restore_reaches_the_history_file_of_the_original`</sub>
- 一度も保存していない図面を復元すると会話は空で始まり、前のプロジェクトの履歴ファイルは変わらない。 <sub>`restoring_an_unsaved_drawing_starts_without_conversations`</sub>
- 削除より前に作ったコピーへ会話が0件の状態で保存しても、削除した会話はコピーに残らない。 <sub>`saving_with_no_conversation_drops_deleted_ones_from_an_existing_history`</sub>
- ほかのオリジンのWebページからは会話を削除できない。 <sub>`delete_from_a_foreign_origin_is_403`</sub>

### arrange_api

- 並べ直しのツールが公開され、説明にundo一発で戻ることが書いてある。 <sub>`the_arrange_tool_is_advertised`</sub>
- MCPで詰まった2つの部品を並べ直すと離れて配線が引き直され、undo一発で全てのエンティティが元に戻る。 <sub>`arranging_over_mcp_moves_reroutes_and_undoes_in_one_step`</sub>
- Link APIの並べ直しは同じ形の返り値を返し、使えない設定は400で断って何も変えない。 <sub>`the_link_api_arranges_and_refuses_bad_options`</sub>
- 返り値は元の形のまま伸び縮みさせたネットを `kept_shape` に並べ、全て引き直せたときは空の配列になる。 <sub>`the_reply_has_an_empty_kept_shape_when_everything_is_routed`</sub>
- ツールの説明は、引けないかたまりが元の形のまま伸び縮みして `kept_shape` で返ることを書く。 <sub>`the_arrange_tool_description_mentions_kept_shape`</sub>
- ケーブルのあるシートはMCPでもLink APIでも断られ、図面も版番号も変わらない。 <sub>`a_refused_arrange_changes_nothing`</sub>
- 並べ直し済みのシートをもう一度並べ直しても編集は1つも当てず、undoの履歴も版番号も増えない。 <sub>`arranging_an_arranged_sheet_applies_no_edit`</sub>
- 計画と適用の間に図面が1度変わると、並べ直しは計画を作り直し、新しい図面に1回の編集として当てる。 <sub>`arrange_plans_again_after_one_concurrent_edit`</sub>
- 図面が変わり続けると、並べ直しは3回で諦めてメッセージを返し、自分の変更は何も当てない。 <sub>`arrange_gives_up_when_the_drawing_keeps_changing`</sub>
- 並べ直しの計算中に別の図面を開くと、同じidのシートがあっても何も変更せず、置き換わったことを伝える。 <sub>`arrange_never_touches_a_drawing_opened_meanwhile`</sub>
- 並べ直しの計算中にAIの応答を中断すると、そのあと図面は変更されない。応答とは別に頼んだ並べ直しは影響を受けない。 <sub>`an_arrange_of_a_cancelled_answer_changes_nothing`</sub>

### auto_draw_api

- 元の図を読むと、機器とネットの一覧と、開いている図面かどうかを返す。 <sub>`the_source_endpoint_lists_devices_and_nets`</sub>
- 開いている図面のファイルを元の図に指定すると、そのことが分かる。 <sub>`the_source_endpoint_recognises_the_open_file`</sub>
- 無いファイルや壊れたファイルは、400で断る。 <sub>`the_source_endpoint_refuses_a_missing_or_broken_file`</sub>
- 作ったシートだけの照合は、元の図にほかの機器があっても一致し、何も変えない。 <sub>`the_sheet_check_passes_for_a_partial_draft`</sub>
- 配線を指定した引き直しは、対象の本数と変えた本数を返す。 <sub>`rerouting_selected_wires_reports_the_counts`</sub>
- 元の図の場所の先頭の ~/ は、一覧、下書き、照合のどの入口でもホームフォルダとして読む。 <sub>`a_tilde_in_the_source_path_means_the_home_folder`</sub>

### auto_draw_samples

- 同梱の見本、デモ、テンプレートのどのシートを引き直しても、ネット、ラベル、線番は変わらず、1回の「元に戻す」で元の図面に戻る。 <sub>`rerouting_any_bundled_sheet_keeps_every_net_and_number`</sub>
- アプリの操作の引き直しは、部品やほかのネットに触れていない配線の交差が増える所と、交差が減らずに曲がりが増える所では、今の形を残す。 <sub>`a_reroute_through_the_application_keeps_the_simpler_shapes`</sub>
- 同梱のどのシートも、2回目の引き直しでは配線が1本も変わらず、編集も発生しない。 <sub>`a_second_reroute_of_any_bundled_sheet_makes_no_edit`</sub>
- 接続に記録した長さと備考は、引き直したあとも、どれも接続に当たったままになる。 <sub>`records_of_connections_survive_a_reroute`</sub>
- 同梱のどのシートの部品を並べ直しても、ネットごとのピンの組は変わらず、1回の「元に戻す」で元の図面に戻る。ケーブルのあるシートは断り、図面は変わらない。 <sub>`arranging_any_bundled_sheet_keeps_every_net`</sub>
- 部品の並べ直しで記録した長さが接続に当たらなくなる場合は、接続を挙げて断る。それ以外では、記録は全て残る。 <sub>`arranging_never_loses_records_of_connections`</sub>
- シミュレーションのケースで断線にした配線は残し、ケースが指す配線を失わない。 <sub>`a_wire_with_a_simulated_fault_is_kept`</sub>
- 部品を並べ直すと、シミュレーションのケースの地絡と断線は、同じネットまたは同じ端子の新しい配線に移り、1回の「元に戻す」で元の配線に戻る。 <sub>`arranging_moves_simulated_faults_to_the_new_wires`</sub>

### connections_api

- GET /api/v1/connections は接続の一覧を返し、接続の鍵を指定して書き込んだ長さを読み出せる。 <sub>`a_length_written_by_key_is_read_back`</sub>
- GET /api/v1/connections は機器・ケーブル・ネットで一覧を絞り込む。 <sub>`the_list_is_narrowed_by_device_cable_and_net`</sub>
- エージェントは接続の一覧を読み、鍵を指定して長さと端末処理を記録でき、元に戻す1回で両方が戻る。 <sub>`the_agent_tools_read_and_record_connection_data`</sub>
- 接続のない2つの端子を指定したエージェントにはエラーを返し、図面は変わらない。 <sub>`the_agent_tool_refuses_terminals_without_a_connection`</sub>
- POST /api/v1/net-order はネットの端子を返し、図面を変えずに順を確かめ、指定した後はその順を返す。 <sub>`the_order_route_reads_and_previews_an_order`</sub>
- エージェントはネットの接続順を読んで指定でき、端子の足りない順には理由が返る。 <sub>`the_agent_tools_read_and_set_an_order`</sub>

### derived_api

- Link APIで問い合わせたシートの線番には別のシートから借りる番号が入り、そのシートを編集すると答えも変わります。 <sub>`borrowed_wire_numbers_follow_edits_on_the_other_sheet`</sub>

### derived_cost

- 計測用: 48シート・配線43,000本の図面で、読み取りと編集にかかる時間を表示します。 <sub>`measure_reads_and_edits_of_a_large_drawing`</sub>
- 計測用: 電源のラベルが全シートへ続く、番号を付けた48シートの図面で、編集1回と画面の線番の問い合わせにかかる時間を表示します。 <sub>`measure_wire_numbers_across_sheets`</sub>
- 計測用: 電源1つと、シートにまたがる12個のリレーの連鎖がある48シートの図面で、直流の計算にかかる時間を表示します。 <sub>`measure_the_project_wide_simulation`</sub>

### draft_api

- 下書きの2つのツールが公開され、下書きの説明にはundo一発、両方の説明に元のファイルは読むだけと書いてある。 <sub>`the_draft_tools_are_advertised`</sub>
- 下書きは1回の編集でシートを1枚だけ足し、undo一発でそのシートが消える。 <sub>`a_draft_adds_one_sheet_and_one_undo_removes_it`</sub>
- 下書きの後にundoを1回すると、表題欄を埋めた下書きでも、プロジェクトは下書きの前とバイト単位で同じに戻る。 <sub>`undo_after_a_draft_restores_the_project_bytes`</sub>
- 同じ依頼を2回続けると、2回目はシート名が使用中で断られ、何も変わらない。 <sub>`drafting_the_same_request_twice_is_refused`</sub>
- 元のファイルが無いと、メッセージに場所を入れて断り、何も変わらない。 <sub>`a_missing_source_file_is_refused_and_nothing_changes`</sub>
- 下書きと検算は元のファイルを読むだけで、中身も更新時刻も変わらない。 <sub>`the_source_file_is_not_modified`</sub>
- 計画が断る依頼 (元の図にない機器) はエラーになり、何も変わらない。 <sub>`a_refused_plan_changes_nothing`</sub>
- 計画と適用の間に図面が1度変わると、下書きは計画を作り直し、1回の編集でシートを1枚足す。 <sub>`a_draft_plans_again_after_one_concurrent_edit`</sub>
- 下書きの計算中に別の図面を開くと、その図面にはシートを足さず、置き換わったことを伝える。 <sub>`a_draft_is_never_added_to_a_drawing_opened_meanwhile`</sub>
- 図面が変わり続けると、下書きは3回で諦めてメッセージを返し、シートを足さない。 <sub>`a_draft_gives_up_when_the_drawing_keeps_changing`</sub>
- MCPで下書きすると、検算は1枚だけの間は「合っていない」、2枚そろうと「合っている」と返す。 <sub>`the_mcp_tools_draft_and_check`</sub>
- Link APIの下書きは、計画の要約と新しいシートのidを返し、使えない本文は400で断って何も変えない。 <sub>`the_link_api_drafts_and_refuses_bad_bodies`</sub>
- 元の図を2枚で覆う下書きの依頼を2つ送り、続けて検算を送ると、すべてLink API経由で「合っている」と返る。 <sub>`two_drafts_and_a_check_through_the_link_api`</sub>
- 下書きした2枚をSVGに書き出す (目で見るための手動の試験。--ignored を付けて実行する)。 <sub>`export_the_drafted_sheets_as_svg`</sub>
- planned_sheets はMCPの引数の型 (手書きの読み取りを含む) で読まれ、型が違えば断られる。 <sub>`planned_sheets_round_trips_through_the_mcp_params`</sub>
- 下書きツールの説明は、札が場所を空けるように全てのシートの名前を渡すよう伝えている。 <sub>`the_draft_tool_description_mentions_planned_sheets`</sub>
- Link API経由で planned_sheets は計画まで届く。空白の項目は、項目名を挙げた400で断られ、何も変わらない。 <sub>`the_link_api_reads_planned_sheets`</sub>
- Link API経由で、planned_sheets を付けて3枚を下書きすると枠からはみ出す札は無く、付けないと検算がその札を挙げて layout_ok が false になるが ok は true のまま。 <sub>`the_check_reports_tags_outside_the_frame_through_the_link_api`</sub>
- 計画のシートの機器つきの形 (name・units・pins) も文字列の形も、MCPの引数の型を通り、計画は機器つきの項目の機器を読む。 <sub>`planned_objects_round_trip_through_the_mcp_params`</sub>
- planned_sheets の形の違う項目は、Link API (400) でも MCP のツールでも、planned_sheets と何番目の項目かを挙げた文で断られ、何も変わらない。 <sub>`a_malformed_planned_entry_is_refused_naming_its_position`</sub>
- Link API経由で、機器つきの項目は計画まで届く。元の図に無い機器は項目を挙げて断られ、正しい項目ならシートが作られる。 <sub>`the_link_api_reads_planned_objects`</sub>
- MCPツール経由で、title_block の無い下書きはシート名が品名になり、planned_sheets と title_block の欄を付けると計画の位置の図番と書いた欄が入る。 <sub>`the_mcp_tool_fills_the_title_block`</sub>
- MCPの引数の型は title_block を読み、知らない欄を書けばその欄名と title_block を挙げて断る。 <sub>`the_mcp_params_read_title_block_and_refuse_unknown_fields`</sub>
- Link API経由で、title_block は既定の品名を置き換え、知らない欄はその欄名と title_block を挙げて400で断られ、何も変わらない。 <sub>`the_link_api_reads_title_block`</sub>
- MCPのツール経由でも、title_block の知らない欄はその欄名と title_block を挙げて断られ、何も変わらない。 <sub>`the_mcp_tool_refuses_an_unknown_title_block_field`</sub>
- MCPの引数の型は、列の中の隙間の項目を読み、形の違う項目は列と項目の番号を挙げて断る。 <sub>`spacers_round_trip_through_the_mcp_params`</sub>
- 下書きツールの説明は、列に {"gap_mm": n} の隙間を書けることを伝えている。 <sub>`the_draft_tool_description_mentions_spacers`</sub>
- MCPツールでもLink APIでも、隙間は機器をちょうどその mm だけ下げ、どちらの返事にも内部の配線の記録は出ない。列の末尾の隙間は、列と項目を挙げた400で断られ、何も変わらない。 <sub>`spacers_reach_the_planner_through_the_mcp_tool_and_the_link_api`</sub>

### drawing_tools

- place_symbol は置いた部品のピンを用紙上の位置つきで返すので、エージェントは座標を計算せずに配線できる。 <sub>`place_symbol_returns_the_pins_of_the_new_part`</sub>
- get_pins は参照記号か entity id で部品を探し、ピンと外形を返す。 <sub>`get_pins_finds_parts_by_reference_or_entity_id`</sub>
- ピン操作ツールの説明には、ピン座標を計算せずピン名で配線するよう書かれている。 <sub>`the_pin_tools_tell_the_agent_not_to_compute_coordinates`</sub>
- connect_pins はピン名を指定した2本のピンを直角の線分で結び、その後の検証で未接続ピンが出ない。 <sub>`connect_pins_wires_two_pins_by_name`</sub>
- connect_pins は渡した経由点を順に通る。 <sub>`connect_pins_passes_via_points`</sub>
- connect_pins は不明な部品・不明なピン・どれか決まらない参照記号・同じピンどうしを断り、何も作らない。 <sub>`connect_pins_refuses_bad_specifiers_and_creates_nothing`</sub>
- place_mate はプラグとソケットの組を1回で置き、両方に参照記号が付いて参照記号の警告は出ず、外側の2つの接続点を返し、1回の取り消しで組ごと消える。 <sub>`place_mate_puts_a_pair_that_one_undo_removes`</sub>
- connect_pins は別のピンの上を通る経路を断って何も作らないので、ピンが誤って回路に入ることがない。 <sub>`connect_pins_refuses_a_route_over_another_pin`</sub>
- connect_pins は配線のリストを受け取って1回で全部引き、1回の取り消しで全部消えるので、エージェントは配線1本ごとに呼ばずにシートを配線できる。 <sub>`connect_pins_draws_a_list_of_connections_in_one_edit`</sub>
- リストの配線のどれか1本でも誤っていれば、connect_pins はその番号を知らせて1本も作らない。 <sub>`connect_pins_list_is_all_or_nothing`</sub>
- place_mate は組のリストを受け取って1回で全部置き、1回の取り消しで全部消える。 <sub>`place_mate_places_a_list_of_pairs_in_one_edit`</sub>
- place_mate のリストで、極番号なしで同じ参照記号を繰り返す組は並び順に 1, 2, 3 と番号が付き、明示した極番号が優先され、1組だけの参照記号には付かず、プラグとソケットの両方が pole 属性を持つ。 <sub>`place_mate_list_numbers_the_poles`</sub>
- place_mate の番号振りは、同じ参照記号で明示された極番号を飛ばし、空白だけの極番号は無指定として数える。[X, X 極1, X] は 2, 1, 3 になる。 <sub>`place_mate_numbering_skips_explicit_poles`</sub>
- connect_cable は LTE ハーネスを1回で描く: 基板側の配線4本と分岐、USBプラグまでの1本線、ピン順の芯の対応。ネットリストは4ネット、ERC は未接続ピンを出さず、undo 1回で全部消える。 <sub>`connect_cable_draws_a_breakout_harness_in_one_edit`</sub>
- connect_cable で参照記号を省くと、ほかのシートのハーネスが使っている番号は付けない。 <sub>`connect_cable_names_are_free_in_the_whole_project`</sub>
- 基板側にlabelsを指定した connect_cable は、芯ごとにラベル付きの配線を1回の編集で描き、芯の端としてラベル名を返し、芯ごとにそのラベルのネットへ繋ぎ、single との併用や数違いは断り、説明にlabelsを載せる。 <sub>`connect_cable_labels_end_the_breakout_wires_at_net_labels`</sub>
- リストのケーブルのどれか1本でも誤っていれば、connect_cable はその番号を知らせて1本も描かない。正しいリストは1回の編集で描く。 <sub>`connect_cable_list_is_all_or_nothing`</sub>
- connect_cable の説明は、芯がピン順に対応することと、偽の分岐ブロックの代わりに使うことをエージェントに伝える。 <sub>`connect_cable_is_described_for_the_agent`</sub>
- Tasks 1-8 の挙動の回帰テスト (最初から通る): place_symbol と get_pins はポートのピンの接点を返し、2つのポートを connect_pins で結ぶと get_netlist は接点ごとに1ネットを返す。 <sub>`two_ports_wired_by_connect_pins_give_one_net_per_contact`</sub>
- Tasks 1-8 の挙動の回帰テスト (最初から通る): connect_cable はハーネスをポートのピン1本 ("39.U3") に着ける。芯は同じ名前の接点に対応し、芯ごとに別のネットになる。 <sub>`connect_cable_lands_on_a_port_pin`</sub>
- ツールの説明は、USB のようなコネクタを接点付きのブロックのピン1本で描くことと、そこへのケーブルの着け方をエージェントに伝える。 <sub>`the_tools_describe_port_contacts`</sub>
- エージェントが受け取る execute_commands のスキーマはピンの contacts を含むが、ファイル専用の種類 "port_block" は含まない (PortBlock の schemars skip が効いている)。 <sub>`the_agent_schema_hides_port_block`</sub>
- Tasks 1-8 の挙動の回帰テスト (最初から通る): ブロックのピンに connector を付けた place_symbol は、そのピンを外形から5mmの位置で返し、そのブロックのシート画像も描ける。 <sub>`a_connector_pin_is_placed_five_millimetres_from_the_box`</sub>
- Tasks 1-8 の挙動の回帰テスト (最初から通る): place_symbol は知らないコネクタの種類と、USB の口に付けたコネクタの名前を理由付きで断る。 <sub>`place_symbol_refuses_a_bad_connector`</sub>
- place_symbol は説明と attrs のスキーマの両方で、コネクタの種類、端子台・JST を connector_ref でまとめること、ピンの位置を get_pins で読むことをエージェントに伝える。 <sub>`place_symbol_describes_connectors`</sub>
- 番号のあるピンが無いブロックは、どこでもピン名が鍵になる: place_symbol と get_pins は名前を鍵として返し、すき間と見出しの行は返さず、connect_pins は名前で配線でき、検証は未接続ピンを出さず、ネットリストもピン名で並ぶ。 <sub>`a_block_of_unnumbered_pins_is_keyed_by_name_in_every_pin_tool`</sub>
- place_symbol の説明には、番号なしのピン・すき間と見出しの行・block_pin_text が書かれている。 <sub>`place_symbol_describes_unnumbered_pins_spacers_captions_and_the_text_size`</sub>
- place_symbolは、参照記号を省いて置いた部品に付いた参照記号を返す。 <sub>`place_symbol_returns_the_given_reference`</sub>
- 部品DBに芯の表がある型番で connect_cable を呼ぶと、同じ1回の編集で、ケーブルの芯が表の線色になる。 <sub>`connect_cable_takes_the_core_table_of_the_part`</sub>

### 図枠テンプレート (REST)

- GET /frame-templates は同梱の図枠テンプレートを英日の名前つきで返し、ユーザーが自分の図枠を置くフォルダの場所も添える。 <sub>`the_link_api_lists_the_bundled_frame_templates`</sub>
- 一覧には図枠の定義一式(用紙・マージン・ゾーン・表題欄のセル・改訂欄の列幅)が入っているので、クライアントはファイルを読まずにプレビューできる。 <sub>`a_listed_frame_template_carries_its_whole_definition`</sub>
- POST /commands の set_frame_template でプロジェクト全体の図枠が切り替わり、undo一発で元の図枠へ戻る。 <sub>`setting_the_frame_template_over_the_link_api_is_one_undo_step`</sub>
- 書き出したSVGはプロジェクトの図枠テンプレートに従う: A4縦へ切り替えると表題欄が120mmではなく110mm幅で描かれる。 <sub>`the_exported_svg_follows_the_projects_frame_template`</sub>
- 新規プロジェクトは、アプリ設定で「グローバル既定」に選んだ図枠テンプレートで始まる。 <sub>`a_new_project_starts_with_the_default_frame_template_from_the_settings`</sub>
- 設定にグローバル既定が無ければ、新規プロジェクトの図枠は未指定のまま(同梱のJIS A3図枠で描かれる)。 <sub>`a_new_project_without_a_default_setting_keeps_the_frame_unset`</sub>
- 設定の既定図枠が空欄のときは、未知のidではなく「既定なし」として扱う。 <sub>`a_blank_default_frame_template_setting_is_ignored`</sub>
- POST /frame-templates/save は同梱の図枠と同じidや、ファイル名にできないidの図枠を400で拒否して何も書かない(エディタは別名を求める)。 <sub>`the_link_api_refuses_to_save_over_a_bundled_frame`</sub>

### frame_templates_logo_api

- キャンバスへ送る図枠テンプレートの一覧は、ユーザーの図枠のロゴ画像をdata URIで運ぶ。 <sub>`the_template_list_carries_the_logo_image_of_a_user_template`</sub>

### instance_guard

- 別の起動のインスタンスidを持つリクエストは図面に届く前に断られるので、落ちた・再起動したアプリから残ったエージェントCLIは新しいセッションを編集できない。 <sub>`a_request_from_an_earlier_app_run_is_refused`</sub>
- この起動のidを持つエージェント自身のリクエストと、ヘッダの無い外部クライアントは今までどおり通る。 <sub>`this_run_and_external_clients_are_served`</sub>
- アプリを起動するたびに別のインスタンスidになる。 <sub>`each_app_run_gets_its_own_instance_id`</sub>
- ほかのサイトのWebページは /mcp から図面に触れない。リクエストは断られる。 <sub>`mcp_refuses_a_web_page_from_another_origin`</sub>
- このパソコンから開いたページは、Link APIと同じように /mcp を使える。 <sub>`mcp_serves_a_page_from_this_computer`</sub>
- アプリ内アシスタントの CLI も /mcp につなぐが、内容が AI サービスへ送られるため、保存先の有無だけを返す。外部のクライアントにはパスを返す。 <sub>`the_assistants_command_line_tool_does_not_get_the_path`</sub>
- 自分のドメイン名をこのパソコンへ向けたWebページ (DNSリバインディング) は、Originが付かなくても Link API と /mcp で断られる。 <sub>`a_request_for_another_host_name_is_refused`</sub>
- このパソコン宛てのリクエストは、ポート番号によらず通る。Hostを付けない単純なクライアントも通る。 <sub>`a_request_for_this_computer_is_served`</sub>

### it

- このフォルダのテストファイルは必ず実行される。まとめた実行ファイルのモジュールか、Cargo.tomlに書いた単独のテストのどちらかになっている。 <sub>`every_test_file_is_registered`</sub>

### REST Link API

- RESTの部品エンドポイントは検索(サンプル含む)・登録更新・カテゴリ絞り込み・削除・電線品番一覧に対応し、読み取れない定格を持つ部品の登録は断る。 <sub>`parts_endpoints_search_upsert_delete`</sub>
- GET /api/v1/verify は図面の診断(空参照・未接続ピンなど)をJSONで返す。 <sub>`verify_returns_diagnostics`</sub>
- GET /api/v1/verify/report は指摘と一緒に、回路計算の状態、計算の前提、計算したときの図面のrevisionを返す。 <sub>`verify_report_returns_the_state_and_assumptions`</sub>
- POST /api/v1/import/kicad は開いているプロジェクトを変換結果で置き換え、patchとインポートレポートを返す。 <sub>`import_kicad_replaces_project_and_reports`</sub>
- POST /api/v1/simulate/op はDC動作点を解き、ネット電圧・部品電流・定格超過を返す。本文の属性の置き換えと短絡はその1回だけに効き、保存した計算ケースは case_id で指定できる (無い id は断る)(ngspice必須。未導入時はスキップ)。 <sub>`simulate_op_returns_result`</sub>
- POST /api/v1/export/pdf は指定パスへ正しいPDFファイルを書き出す。 <sub>`export_pdf_writes_pdf_file`</sub>
- POST /api/v1/export/dxf と /export/kicad はシートをDXFと.kicad_schへ書き出し、POST /api/v1/import/dxf はそのDXFをインポートレポート付きでプロジェクトへ読み戻す。 <sub>`export_dxf_kicad_and_import_dxf_round_trip`</sub>
- POST /api/v1/variants/start はシートを案の数だけ複製し(undo1回)、案ごとのid対応表を返す。/variants/finish は選んだ案を元idのまま元シートへ写し戻して複製を消し、nullなら複製を消すだけ。1〜4以外の数は拒否される。 <sub>`variants_start_and_finish_round_trip`</sub>
- POST /api/v1/variants/finish は、複製がもう無い実行・案に含まれない採用先・比較中に元シートを手編集した後の採用を断る。破棄はそれでも通り、開始の案の数0も拒否される。 <sub>`variants_finish_refuses_a_run_that_no_longer_matches_the_drawing`</sub>
- POST /api/v1/export/pdf-book は表紙・全シート・指定した帳票を1つのPDFにまとめて書き出す。 <sub>`export_pdf_book_writes_cover_sheets_and_reports`</sub>
- 端子台エンドポイントは図面の端子台を一覧し、1台のチャートとチェック結果を返す。 <sub>`terminal_endpoints_list_chart_and_check`</sub>
- POST /api/v1/export/report は帳票1種をCSVまたは図枠付きPDFで書き出し、図面である端子接続図のCSVは拒否する。 <sub>`export_report_writes_csv_and_pdf_per_report`</sub>
- POST /api/v1/export/report の部品表は、部品DBからメーカ・品名・単価・金額・購入先の欄を埋め、部品DBに無い型番ではそれらを空欄にする。 <sub>`export_report_bom_looks_part_numbers_up_in_the_parts_database`</sub>
- include_reports を省くと一括PDFに全部の帳票が付き、空の配列にすると帳票は付かない。 <sub>`export_pdf_book_attaches_every_report_unless_told_otherwise`</sub>
- POST /api/v1/simulate/op は本文の操作する機器を受け取り、結果に並べます (ngspice必須。未導入時はスキップ)。 <sub>`simulate_op_takes_operated_devices`</sub>
- POST /api/v1/simulate/voltage-drops は限度と、負荷ごとの電源電圧と電圧降下を返します (ngspice必須。未導入時はスキップ)。 <sub>`voltage_drops_returns_the_limit_and_the_loads`</sub>
- POST /api/v1/import/dxf はShift_JISのDXFファイルを読み込み、日本語の文字をそのまま保つ。 <sub>`import_dxf_reads_a_shift_jis_file`</sub>
- RESTでは型番を指定して部品を1件読み、3Dモデルのパスだけを変更できます。登録のない型番は拒否します。 <sub>`one_part_is_read_and_its_3d_model_is_set`</sub>
- sheet_id の無い POST /api/v1/simulate/op は全シートの部品を返し、sheet_id を指定すると、別のシートの電源で計算したそのシートの部品を返します (ngspice必須。未導入時はスキップ)。 <sub>`simulate_op_filters_the_project_result_by_sheet`</sub>
- POST /api/v1/export/report はハーネス表、マークチューブデータ、電線切断リストを書き出し、件数は注記を除いた行数になる。 <sub>`export_report_writes_the_manufacturing_outputs`</sub>
- GET /api/v1/verify は lang=en を指定すると指摘の文章を英語で返し、指定がなければ日本語で返します。コードは同じです。 <sub>`verify_returns_english_messages_when_asked`</sub>
- POST /api/v1/export/report は lang=en を指定するとCSVの見出しを英語で書き出し、指定がなければ日本語で書き出します。先に日本語で書き出した後でも英語になります。 <sub>`export_report_writes_english_headings_when_asked`</sub>
- POST /api/v1/export/kicad と /export/dxf は、書き出さなかったものの説明を、lang=en を指定すると英語で、指定がなければ日本語で返します。 <sub>`export_kicad_and_dxf_explain_skipped_items_in_the_language`</sub>

### 回路マクロ (REST)

- POST /macros/save は選択したエンティティをユーザーのマクロフォルダのファイルにし、GET /macros がそれを基準点つきで一覧に返す。 <sub>`saving_a_selection_over_the_link_api_stores_a_macro_in_the_user_folder`</sub>
- POST /macros/apply はマクロを指定位置へ1回の編集として入れ(undo一発で戻る)、参照記号は衝突しないよう振り直される。 <sub>`applying_a_macro_over_the_link_api_is_one_undo_step`</sub>
- プレースホルダと値セットを付けて保存したマクロは、Link APIから値セットを選んで挿入でき、値も同じ1回の編集で図面へ入る。 <sub>`applying_a_macro_with_a_value_set_over_the_link_api_fills_in_the_values`</sub>
- POST /macros/build は選択範囲をファイルに書かずにマクロへ組み立てる(保存ダイアログのプレビューと⌘Cの無名マクロが使う)。 <sub>`building_a_macro_does_not_write_a_file`</sub>
- POST /macros/apply-inline は値で渡したマクロ(⌘Cのクリップボード)を1回の編集として入れ、参照記号も保存済みマクロと同じように振り直す。 <sub>`applying_an_inline_macro_behaves_like_a_stored_one`</sub>
- 知らないマクロid・知らないバリアントキー・空の選択はいずれも400で拒否され、図面は変わらない。 <sub>`the_link_api_refuses_unknown_macros_variants_and_empty_selections`</sub>

### 編集origin (ユーザー/エージェント/MCP)

- 編集は入口ごとに由来が残る: UIはユーザー編集、エージェントのターン中はエージェント編集、外部クライアントはmcp編集。 <sub>`every_edit_path_records_who_made_the_change`</sub>
- ターン実行中の印は入れ子でも数えられ、必ず解除されるため、ターン後の編集はまたユーザー編集になる。 <sub>`the_agent_turn_marker_nests_and_always_clears`</sub>
- エージェントマネージャが使う窓口はエージェント編集だけを巻き戻し、戻した件数を報告する。 <sub>`the_agent_bridge_reverts_only_agent_edits`</sub>

### PLC I/O (MCPツール / REST)

- PUT /plc/assignments はI/O割付表を丸ごと置き換え、GETはモジュールごとの表として読み出す。 <sub>`the_assignment_table_can_be_written_and_read_over_the_link_api`</sub>
- POST /plc/assignments/import はアドレス・信号名・コメントのCSVを1モジュールぶん取り込み、undo一発で取り込み前へ戻る。 <sub>`a_csv_of_signal_names_can_be_imported_and_undone`</sub>
- 3列に足りない行のあるCSVは400で断られ、割付表は元のまま変わらない。 <sub>`a_malformed_csv_import_is_refused_with_a_bad_request`</sub>
- POST /plc/generate はI/Oラダーページを1回の編集で作り、新しいシートにはモジュールのシンボルと点数ぶんのラングが載る。GET /plc/modules はその置かれたモジュールを一覧に返す。 <sub>`generating_an_io_page_over_the_link_api_is_one_undo_step`</sub>
- 図面にできない生成設定 (分割の単位0点) は400で断られ、図面には何も起きない。 <sub>`an_impossible_generation_setting_is_refused_with_a_bad_request`</sub>
- PLC I/Oレポートは他の帳票と同じ書き出し口から`plc-io`として出力され、割付済みの点ごとに1行が並ぶ。 <sub>`the_plc_io_report_is_exported_like_any_other_report`</sub>
- PLCのMCPツールの説明には、割付表が何のためのものか・ページ生成がundo一発であることが書かれている。 <sub>`the_plc_tools_explain_the_assignment_table_and_the_generated_page`</sub>

### potential_list_api

- GET /api/v1/potentials/list は、ネットごとのシート、配線、図面で選択する対象を返します。 <sub>`the_potential_list_gives_what_the_screen_selects`</sub>

### project_tools

- save_project で保存したプロジェクトは open_project で開き直せ、開いていた図面と置き換わる。 <sub>`a_saved_project_opens_again_and_replaces_the_open_drawing`</sub>
- 古い形式の図面を開くと、変換の知らせを結果に添える。保存し直した図面では知らせは出ない。 <sub>`opening_an_old_drawing_returns_the_conversion_notices`</sub>
- 無いファイルや MadakeCAD のプロジェクトでないファイルを開こうとすると理由つきで失敗し、開いている図面はそのまま残る。 <sub>`opening_a_missing_or_foreign_file_fails_and_keeps_the_drawing`</sub>
- アプリ内エージェント用のツール窓口 (エージェント管理が付いていない) からはプロジェクトを開けない。自分の応答中に図面が差し替わってしまうため。 <sub>`the_in_app_tool_window_cannot_open_a_project`</sub>
- エージェントの応答中は、open_project はそのターンを中断せずに断る。MCP でつながったエージェントが自分の応答を断ち切らないようにするため。 <sub>`opening_is_refused_while_an_agent_turn_is_running`</sub>
- アプリ内のツール窓口から保存すると図面だけを書く。チャット履歴はエージェント管理が付いているときだけ保存する。 <sub>`saving_without_the_agent_manager_writes_the_drawing_only`</sub>
- MCP サーバーは open_project と save_project を公開し、説明には扱うファイルの種類と「開くと図面が置き換わる」ことが書かれている。 <sub>`the_server_offers_open_and_save_with_clear_descriptions`</sub>
- 編集中に同じ図面の保存がいくつも重なっても、最後にファイルに残るのは最新の図面で、バックアップのファイルも開ける。 <sub>`overlapping_saves_leave_the_newest_drawing_in_the_file`</sub>

### provider_api

- 設定画面は「どのプロバイダか」「キーが保存済みか」を知るが、キーそのものは受け取らない。 <sub>`the_settings_screen_never_receives_the_api_key`</sub>
- 保存済みのキーを削除すると「保存済み」表示が戻る(設定画面から消えたことが分かる)。 <sub>`removing_the_saved_key_flips_the_saved_flag_back`</sub>
- キー欄が空のまま保存しようとするとエラーになる(役に立たない空の登録を作らない)。 <sub>`an_empty_key_box_is_refused`</sub>
- 接続テストはリクエスト自体を失敗させず、読める理由を答えとして返す。 <sub>`the_connection_test_answers_with_a_readable_reason`</sub>
- 設定エンドポイントでAnthropic APIを選ぶと、プロバイダの状態にも反映される。 <sub>`choosing_the_anthropic_api_is_reflected_in_the_provider_status`</sub>
- OSキーチェーンが返事をしないときも設定画面は開き、理由を表示する(固まらない)。 <sub>`a_keychain_that_never_answers_does_not_freeze_the_settings_screen`</sub>

### reroute_api

- 引き直しのツール説明には、接続が変わらないこと・undo一発で戻ること・返り値の項目が書かれている。 <sub>`the_reroute_tool_is_advertised_with_its_promises`</sub>
- 引き直しのツールは変更を1回の編集として適用し、undo一発で元のエンティティがidまで含めてそのまま戻る。 <sub>`the_tool_applies_one_batch_and_one_undo_restores_the_original`</sub>
- 存在しないネットを指定しても何も変わらず、undoの履歴も増えず、返事でそのことが分かる。 <sub>`naming_an_unknown_net_changes_nothing`</sub>
- 配線の無いシートには空の返事を返し、空のバッチも実行しない。 <sub>`a_sheet_without_wires_gives_an_empty_reply_and_no_edit`</sub>
- POST /api/v1/route/reroute はツールと同じ形の返事を返し、1回の編集として適用し、undo一発で元のエンティティに戻る。 <sub>`the_endpoint_applies_one_batch_and_one_undo_restores_the_original`</sub>
- 存在しないシートidを渡すと、エンドポイントは400を返す。 <sub>`the_endpoint_rejects_an_unknown_sheet`</sub>
- 引き直しのツールは格子の間隔0をエラーで断り、何も変えない。 <sub>`the_tool_refuses_a_zero_grid_and_changes_nothing`</sub>
- POST /api/v1/route/reroute は、費用が負のとき、その設定の名前を挙げて400を返す。 <sub>`the_endpoint_refuses_a_negative_cost`</sub>
- FreeCADのオブジェクトと対応付けた配線は引き直さずに残し、対応付けが配線を失わない。 <sub>`a_wire_linked_to_freecad_is_kept`</sub>

### rules_settings_api

- RESTで登録済みの部品の端子の容量を保存できます。誤った値は拒否し、電気の設定の表と初期値を読めます。 <sub>`terminal_capacity_and_electrical_reference_over_rest`</sub>

### search_api

- GET /search はプロジェクト全体から全種別を探し、ジャンプ先のシートとゾーンつきで各ヒットを返す。 <sub>`searching_over_the_link_api_returns_located_hits`</sub>
- kindsパラメータは選んだフィルタチップだけに絞る。未知のフィルタ名は推測せずエラーにする。 <sub>`the_kinds_parameter_narrows_the_search`</sub>
- 空のクエリは1件も返さないので、検索バーが図面全体を並べてしまうことはない。 <sub>`an_empty_query_returns_nothing`</sub>
- GET /devices はデバイスナビゲータが描く参照記号ツリーを、機能ごとの端子と所在つきで返す。 <sub>`the_device_tree_comes_back_over_the_link_api`</sub>
- 何も置いていない図面のデバイスツリーは、エラーではなく空になる。 <sub>`an_empty_drawing_has_an_empty_device_tree`</sub>

### session_state

- 起動時の図面は保存先が無く、未保存の変更もない。 <sub>`the_drawing_at_startup_has_no_path_and_nothing_unsaved`</sub>
- 編集すると未保存になり、元に戻して保存時と同じ内容になると未保存ではなくなる。 <sub>`undoing_back_to_the_saved_content_clears_unsaved`</sub>
- 追加してから元に戻した場合も、未保存の変更なしに戻る。 <sub>`undoing_an_addition_clears_unsaved`</sub>
- 画面の「開く」でも Link API (madake open) でも、開いたファイルが保存先になる。 <sub>`opening_sets_the_path_of_the_opened_file`</sub>
- MCP の open_project で開くと、そのファイルが保存先になる。 <sub>`opening_with_the_mcp_tool_sets_the_path`</sub>
- 画面で KiCad や DXF を読み込むと、保存先は無く、未保存になる。 <sub>`importing_from_the_window_leaves_no_path`</sub>
- Link API (madake open で KiCad や DXF を指定) で読み込んでも、保存先は残らない。 <sub>`importing_through_the_link_api_leaves_no_path`</sub>
- エージェントや MCP クライアントが読み込みで図面を置き換えると保存先は無くなり、前のファイルは上書きされない。 <sub>`importing_with_the_mcp_tools_leaves_no_path`</sub>
- 新規作成した図面は保存先が無く、未保存の変更もない。 <sub>`a_new_project_has_no_path`</sub>
- 画面・Link API・MCP のどれで保存しても、書いたファイルが保存先になり、未保存ではなくなる。 <sub>`every_way_of_saving_sets_the_path`</sub>
- 保存に失敗したときは、保存先と未保存の状態が保存前のまま残る。 <sub>`a_failed_save_keeps_the_state`</sub>
- 保存の対象にした図面がすでに別の図面に置き換わっていたら、何も書かない。 <sub>`saving_a_replaced_drawing_to_its_old_path_is_refused`</sub>
- 保存先を更新しない経路で図面が置き換わっても、前の保存先は引き継がない。 <sub>`a_replacement_that_skips_the_session_has_no_path`</sub>
- 開いた図面ごとに別の id が付き、編集と保存では変わらない。 <sub>`each_document_has_its_own_recovery_id`</sub>
- 自動保存から復元した図面は元の保存先を持ち、未保存の扱いで、そのファイルには書き込まない。 <sub>`restoring_keeps_the_original_path_and_leaves_the_file_alone`</sub>
- 相対パスで保存しても絶対パスとして覚えるので、次の保存は同じファイルへ行く。 <sub>`a_relative_path_is_remembered_as_absolute`</sub>
- Link API の状態の入口と MCP の get_status は、保存先と未保存の有無を返す。 <sub>`status_reports_path_and_unsaved`</sub>
- 自動保存には、いま開いている図面の保存先が使われる (画面が覚えている前の保存先は使わない)。 <sub>`an_autosave_snapshot_carries_the_path_of_the_open_drawing`</sub>
- ファイルの状態は、保存・置き換えの後と、編集がひと区切りしたときに通知される。 <sub>`state_changes_are_announced`</sub>
- KiCad や DXF の拡張子では保存できないので、読み込み元のファイルをプロジェクトの内容で上書きしない。 <sub>`saving_to_a_kicad_or_dxf_name_is_refused`</sub>
- 開けないファイルを開こうとしても、保存先・未保存の状態・図面の id は変わらない。 <sub>`a_failed_open_keeps_the_state`</sub>
- 保存先を更新しない経路で置き換わった図面も、名前を付けて保存できる。 <sub>`a_replacement_that_skips_the_session_can_be_saved`</sub>
- Link API の保存では対象の図面の id を指定でき、別の図面に置き換わっていれば何も書かない。 <sub>`a_link_api_save_can_name_the_drawing`</sub>
- 編集が続いている間も、保存と図面の置き換えはすぐに通知される。 <sub>`a_save_is_announced_while_edits_keep_arriving`</sub>
- MCP クライアントが読み込みで図面を置き換えると、前の図面の会話は閉じ、その履歴ファイルにはもう書き込まない。 <sub>`an_import_over_mcp_leaves_the_previous_chat_history_alone`</sub>
- アシスタントの応答中は、外部の MCP クライアントの読み込みを断り、応答はそのまま続く。 <sub>`an_outside_import_is_refused_while_a_turn_is_running`</sub>
- アシスタント自身が読み込んだときは、その応答を続けて新しい図面へ引き継ぎ、前の図面の履歴ファイルはそのまま残る。 <sub>`an_import_by_the_assistant_keeps_its_own_turn_only`</sub>
- アプリ内アシスタントの読み込みツールも前の図面の会話を閉じるので、あとで会話を削除しても前の履歴ファイルは書き換わらない。 <sub>`the_in_app_import_tool_closes_the_previous_chat`</sub>

### sheet_image

- シート画像は既定で 4 px/mm のシート全体のPNGで、mm で範囲を指定すると一部を拡大できる。 <sub>`the_sheet_image_is_a_png_of_the_sheet_or_a_region`</sub>
- シート画像は既定では日本語で、英語を指定すると英語で描く。SVG出力と同じ見た目になる。 <sub>`the_sheet_image_follows_the_language`</sub>
- ツール結果の画像を表示できない経路 (ツール窓口を通るAPI系) には、巨大なbase64の代わりに短い説明を返す。 <sub>`the_bridge_replaces_the_image_with_a_short_note`</sub>
- ツールの説明には、編集した後に図面を目で確かめるよう書かれている。 <sub>`the_image_tool_tells_the_agent_to_look_after_editing`</sub>

### split_devices_api

- 図面に参照記号だけを表示する設定でも、すべての帳票は、参照記号が同じ2つの部品を位置を付けて区別する。 <sub>`every_report_tells_two_parts_with_the_same_reference_apart`</sub>
- アプリ、コマンド、ほかのプログラムが読むネットリスト、一覧、検索、検証も、部品を位置を付けて区別する。 <sub>`every_answer_for_other_programs_tells_the_parts_apart`</sub>
- 書き出した図面 (SVG、DXF、KiCad) にも位置が付き、紙の図面やほかのソフトでも部品を区別できる。 <sub>`exported_drawings_tell_the_parts_apart`</sub>
- 図面そのものの参照記号は変わらず、機能と位置を使わない図面の出力は、図面の参照記号のままになる。 <sub>`the_stored_drawing_and_drawings_without_locations_stay_as_they_are`</sub>
- 書き出したDXFとKiCadを読み込み直しても、2つの盤のリレーは別の部品のままになる。 <sub>`a_round_trip_keeps_the_parts_apart`</sub>
- 部品を置くツールとピンを調べるツールは位置を付けた名前を返し、その名前で配線できる。2つの部品に当たる参照記号は断る。 <sub>`tools_take_the_names_they_print`</sub>

### stroke_fonts_api

- Link APIは同梱ストロークフォントの字形をidで返し、同梱していないフォントには404を返す。 <sub>`stroke_fonts_are_served_by_id`</sub>
- POST /commands の set_text_font で同梱のストロークフォントをプロジェクトの書体に選べ、応答に text_font_changed のパッチが返る。 <sub>`set_text_font_runs_through_the_commands_endpoint`</sub>
- POST /commands の set_text_font に同梱していない書体を渡すと拒否され、プロジェクトはシステムの書体のまま。 <sub>`set_text_font_with_an_unknown_id_is_refused_through_the_commands_endpoint`</sub>

### ユーザーシンボルライブラリ (REST)

- GET /symbols は同梱ライブラリとユーザーが作ったシンボルをまとめて返す。ユーザーのシンボルは最後に並び、分類は常に「user」になる。 <sub>`the_link_api_lists_bundled_and_user_symbols_together`</sub>
- GET /symbols/user はユーザーのシンボルだけを返し、置き場のパスも添える(クライアントが「シンボルのフォルダを開く」を出せるように)。 <sub>`the_link_api_lists_the_user_symbols_with_their_folder`</sub>
- Link APIで保存したユーザーシンボルは、すぐに図面へ配置でき、そのピンも同梱シンボルと同じように検証の対象になる。 <sub>`a_saved_user_symbol_can_be_placed_like_a_bundled_one`</sub>
- ユーザーシンボルを編集すると、すでに図面に置いてある部品も変わる。図面はシンボル定義のスナップショットを持たず、シンボルidだけを持っているため。 <sub>`editing_a_user_symbol_changes_the_parts_already_placed`</sub>
- おかしなシンボルの保存は理由を一度に全部返し、ファイルは書かない。直しかけの定義がライブラリに残らないようにするため。 <sub>`saving_an_invalid_user_symbol_returns_every_reason_and_writes_nothing`</sub>
- 同梱シンボルと同じidのシンボルは保存を拒否する。ファイルを置いただけで、そのシンボルを使っている図面が黙って変わることが起きないようにするため。 <sub>`a_user_symbol_may_not_take_a_bundled_symbol_id`</sub>
- シンボルライブラリはundo履歴の外にある。保存したあとにundoすると、戻るのは直前の図面の編集で、保存したシンボルは消えない。 <sub>`the_symbol_library_is_outside_the_undo_history`</sub>
- まだ図面で使われているユーザーシンボルの削除は、使用数を添えて拒否される(強制指定したときだけ消える)。 <sub>`deleting_a_user_symbol_in_use_is_refused_unless_forced`</sub>
- 使われていないユーザーシンボルはそのまま削除できる。 <sub>`deleting_an_unused_user_symbol_succeeds`</sub>
- シンボルの複製は、空いているidと「コピー」の名前を持った下書きを返すだけで、保存するまでファイルは書かれない。 <sub>`duplicating_a_symbol_returns_a_draft_that_is_not_saved_yet`</sub>
- 存在しないシンボルの複製は、空のシンボルではなくエラーを返す。 <sub>`duplicating_an_unknown_symbol_is_an_error`</sub>
- シンボルのフォルダに壊れたファイルがあっても一覧は止まらない。正しいシンボルは読み込まれ、壊れたファイルはパスと理由つきで報告される。 <sub>`a_broken_file_in_the_symbols_folder_is_reported_by_the_api`</sub>
- アプリの外でユーザーシンボルのファイルを直すと、図面が変わっていなくても次のネットリストに反映されます。 <sub>`editing_a_symbol_file_is_not_hidden_by_remembered_results`</sub>
- 計算の途中でシンボルのファイルが書き換わり、その後で元へ戻っても、途中の内容で作った表を次の帳票に使いません。 <sub>`a_symbol_file_changed_during_a_calculation_leaves_nothing_behind`</sub>

### 開始テンプレート (REST)

- GET /templates は同梱の開始テンプレートを英日の名前つきで返す。 <sub>`the_link_api_lists_the_bundled_templates`</sub>
- POST /templates/apply はテンプレートを1回の編集としてシートへ入れ、undo一発で戻せる。 <sub>`applying_a_template_over_the_link_api_is_one_undo_step`</sub>
- シートidを省くと先頭シートが対象になり、知らないテンプレートidは400で拒否される。 <sub>`the_link_api_defaults_to_the_first_sheet_and_refuses_unknown_templates`</sub>

### 整えメトリクス (MCPツール / REST)

- 整えメトリクスのツール説明には「整えループの目標値として使う」ことと、数える3つの対象が書かれている。 <sub>`the_tidy_metrics_tool_is_advertised_as_the_tidy_loop_target`</sub>
- GET /api/v1/tidy-metrics はシートの交差数・ラベル重なり数・シンボル重なり数・グリッド外数をJSONで返す。 <sub>`tidy_metrics_endpoint_returns_the_four_counts`</sub>
- 整えメトリクスは数えた問題を1件ずつ (種類・エンティティ・文字・場所) 並べるので、エージェントは直す場所を見つけられる。一覧には上限があり、省いた件数も返す。 <sub>`tidy_metrics_list_each_problem_with_its_place`</sub>
- ほかのシートから表示している線番も、印字する文字として測る。よける場所がないほど大きい文字が重なっていれば、整えメトリクスと引き直しの前後の数値の両方で重なりに数える。 <sub>`a_number_shown_from_another_sheet_counts_as_an_overlapping_text`</sub>

### tool_bridge

- API経由で見えるツールはCLI経由とまったく同じ顔ぶれで、片方だけ機能が欠けることがない。 <sub>`the_api_route_sees_the_same_tools_as_the_cli_route`</sub>
- 窓口から見えるツールには全て説明が付き、入力スキーマはオブジェクト型になっている。 <sub>`every_bridged_tool_has_a_description_and_an_object_schema`</sub>
- 窓口経由の編集は図面に入り、他の編集と同じように元に戻せる(Commandエンジンを通っている)。 <sub>`an_edit_through_the_bridge_lands_in_the_document_and_can_be_undone`</sub>
- 名前付きピンを持つ多ピン機器は、ピン表をattrsで渡すだけの1回の呼び出しで配置できる。 <sub>`a_block_with_named_pins_is_placed_in_one_call`</sub>
- ピン表が壊れているブロックは、図面に空の箱が置かれるのではなくエラーとして返る。 <sub>`a_block_with_a_broken_pin_table_is_refused`</sub>
- 読み取り系のツールも窓口経由で動く(エージェントは編集の前に図面を見られる)。 <sub>`reading_tools_work_through_the_bridge`</sub>
- 存在しないツール名は、ターンを落とさずにエラーの結果として返る(モデルが言い直せる)。 <sub>`an_unknown_tool_name_comes_back_as_an_error_result`</sub>
- 引数が間違っているときも理由つきのエラーの結果として返り、モデルが自分で直せる。 <sub>`bad_arguments_come_back_with_a_reason`</sub>
- execute_commands の入力スキーマに run_cable の種類が載り、エージェントが区間のあるケーブルの書き方を知れる。 <sub>`execute_commands_schema_lists_the_run_cable_kind`</sub>

### tools

- 部品検索ツールの説明には選定・比較・代替品の用途が書かれており、「これの代替は?」と聞かれたエージェントがこれを使う。 <sub>`the_parts_search_tool_advertises_selection_and_comparison`</sub>
- テンプレートのツール説明には「作図の雛形であること」「ERC指摘ゼロで入ること」「undo一発で戻せること」が書かれている。 <sub>`the_template_tools_explain_what_a_template_is`</sub>
- 公開ツールには全て説明文が付いており、説明の無いツールをエージェントへ見せない。 <sub>`every_published_tool_has_a_description`</sub>
- 編集ツールの説明には多段端子台のジャンパの書き方 (段記号つき) が書かれているので、エージェントが拒否される数字だけの指定を送らずに済む。 <sub>`the_edit_tool_explains_the_multilevel_jumper_form`</sub>
- 配置ツールの説明は接点の決まり (1ピンに2〜32個、前後の空白は除き、ピンの中で重ならない) を書き、ケーブルのツールの説明はポートへの並び順の対応は数が同じときだけで、名前の一部だけの一致と style multi は断ると書く。 <sub>`the_port_tools_state_the_contact_rules`</sub>
- export_reportとexport_pdf_bookの説明は全部の帳票の種類を挙げ、export_reportは電線リストの備考の印をすべて説明する。 <sub>`report_tool_descriptions_cover_every_kind_and_remark`</sub>
- generate_plc_sheetの説明は、このツールが作る形式と、ほかの形式を指定できる入口を示す。 <sub>`the_plc_sheet_tool_says_where_the_other_layouts_are_chosen`</sub>

### transform_api

- Link APIから部品を移動しても配線は付いたままになり、元に戻す1回で両方が戻る。 <sub>`a_part_moved_through_the_link_api_keeps_its_wire`</sub>
- AIのツールで部品を配線ごと移動・回転でき、配線を残す指定もできる。 <sub>`the_transform_tool_drags_wires_by_default`</sub>
- Link APIから回路マクロを反転して挿入でき、指定しなければ反転しない。 <sub>`a_macro_can_be_inserted_mirrored_through_the_link_api`</sub>

### wire_number_api

- Link APIは、配線1本の線番の状況、対象の件数、書式の例を返し、idでない配線の指定は断ります。 <sub>`the_link_api_answers_the_questions_of_the_screens`</sub>
- Link APIとMCPのツールは、確定した線番の変更を、コマンドで認めるまで断ります。断ったときの図面は変わりません。 <sub>`the_link_api_and_the_mcp_tool_protect_an_issued_number`</sub>

### 電線品番・コマンドエラー (REST)

- エンジンが拒否したコマンドは、黙って200で返るのではなく、理由と何番目のコマンドが落ちたかを添えたHTTP 400で返る。 <sub>`a_refused_command_returns_400_with_the_reason_and_the_command_index`</sub>
- 極数の上限を超えた極数可変シンボルも同じように拒否され、使える範囲がメッセージに書かれる。 <sub>`a_pole_count_beyond_the_limit_is_refused_over_the_api`</sub>
- 正しいコマンド列はこれまでどおり200で、コマンドごとのpatchが返る。 <sub>`a_valid_command_list_still_succeeds`</sub>
- 一括実行(`?batch=true`)を指定すると、コマンド列全体が1回の編集になる。patchは1件返り、undo一発で全部が元に戻る。 <sub>`a_batch_command_list_is_one_undo_step`</sub>
- 一括実行の最後のコマンドが拒否されると何も適用されない。図面は手つかずで、返答は適用0件と伝える。 <sub>`a_refused_batch_applies_nothing`</sub>
- 電線品番表のCSVを投げるとプロジェクトの線色+線径の表が埋まり、品番を持たないワイヤでも電線リストに品番が出る。 <sub>`importing_a_wire_part_csv_fills_the_part_number_column_of_the_wire_list`</sub>
- 読めないCSVは400で拒否され、表は元のままになる。 <sub>`a_malformed_wire_part_csv_is_refused_and_changes_nothing`</sub>
- 電線品番表のCSVを適用せずに読むと行の一覧が返り、プロジェクトの表と履歴は変わらない。 <sub>`parsing_a_wire_part_csv_returns_the_rows_without_changing_the_project`</sub>
- 読めないCSVは400で拒否され、理由に行番号が入る。 <sub>`parsing_a_malformed_wire_part_csv_reports_the_line`</sub>
- 電線品番表の書き出しは、保存済みの表ではなく送った行をExcelで開けるCSVに書き、プロジェクトは変更しない。 <sub>`exporting_wire_parts_writes_the_rows_that_were_sent`</sub>


## AIアシスタント (madake-agent)


### anthropic_api

- APIから届いた本文はそのまま文字の差分として流れ、ターンの終わりに組み立てた返答とトークン使用量が付く。 <sub>`streamed_text_becomes_deltas_and_a_completed_turn`</sub>
- APIへ送るリクエストには設定したモデル・ストリーミング指定・システムプロンプト・ユーザーの発言が載る。 <sub>`the_request_carries_the_model_system_prompt_and_user_message`</sub>
- ブリッジしたMCPツールは毎回のリクエストでAPIへ渡る(エージェントが図面を編集できる)。 <sub>`the_bridged_mcp_tools_are_offered_to_the_api`</sub>
- APIが送ってくる思考は、返答の本文とは別の思考イベントとして順に届く (空の差分と署名は飛ばす)。 <sub>`streamed_thinking_becomes_thinking_events`</sub>
- モデルが要求したツールはその場で実行され、結果を返して会話を続ける(1ターンで完結する)。完了イベントにはツールの結果が載る。 <sub>`a_requested_tool_is_executed_and_its_result_is_sent_back`</sub>
- 失敗したツールはターンを中断せず、エラーとしてモデルへ返す(モデルが直せる)。 <sub>`a_failing_tool_is_reported_to_the_model_as_an_error_result`</sub>
- ツール実行の往復には上限があり、堂々巡りになったモデルが延々と動き続けない。 <sub>`the_tool_loop_stops_after_a_bounded_number_of_rounds`</sub>
- APIキーが弾かれたときは、生のHTTPコードではなく「キーの問題」と分かる文言を表示する。 <sub>`a_rejected_api_key_is_explained_as_a_key_problem`</sub>
- APIが混み合っているときは「混雑しているので時間をおいて」と読める文言を表示する。 <sub>`an_overloaded_api_is_explained_as_a_busy_service`</sub>
- ストリームの途中で届いたエラーもユーザーへ伝える(黙って途切れさせない)。 <sub>`an_error_event_inside_the_stream_is_surfaced`</sub>
- 会話の前のやりとりも一緒に送るので、モデルは前に話した内容を覚えている。 <sub>`earlier_turns_of_the_conversation_are_replayed`</sub>
- 接続テストは、使えるキーなら成功を、駄目なキーなら読める理由を返す。 <sub>`the_connection_test_reports_success_or_a_readable_reason`</sub>
- 発言に付けた画像とPDFは、画像ブロックと文書ブロックとして本文の前に載ってAPIへ届く。 <sub>`attachments_reach_the_api_as_image_and_document_blocks`</sub>

### Claude CLIバックエンド

- Claude CLIは必須フラグ(-p・stream-json出力・部分メッセージ・strict MCP設定)付きでヘッドレス起動される。 <sub>`args_contain_required_flags`</sub>
- 同梱ドキュメントのフォルダは読み取り可能なディレクトリとしてエージェントへ開かれ、マニュアルを引用できる。 <sub>`args_open_the_bundled_documentation_for_reading`</sub>
- セッション再開ID・モデル指定・追加システムプロンプトは、指定時にCLIへ引き渡される。 <sub>`args_include_resume_model_and_system_prompt_when_given`</sub>
- エージェントのMCP設定はMadakeCAD自身のローカルMCPサーバーを指し、他クライアントと同じツールを使う。 <sub>`mcp_config_points_at_local_mcp_server`</sub>
- エージェントのMCP設定にはこの起動のインスタンスidがヘッダで入るので、前の起動から残ったCLIはサーバーに断られる。idが無ければヘッダは送らない。 <sub>`mcp_config_carries_the_instance_header`</sub>
- ターンはCLIのstream-json出力から解釈したイベント(思考・テキスト差分・ツール実行・完了)を流す。 <sub>`send_streams_events_from_fake_cli`</sub>
- CLIが非ゼロ終了した場合はハングせずエラーイベントとして報告される。 <sub>`send_reports_nonzero_exit_as_error_event`</sub>
- CLIが理由(利用上限など)をstdoutの素のテキストで出して異常終了したとき、その理由がチャットのエラーに載る。 <sub>`a_plain_stdout_reason_reaches_the_error_message`</sub>
- プロンプトはargvではなくstdin経由で渡される(OSの引数長・クォート問題を避ける)。 <sub>`prompt_is_passed_through_stdin_not_argv`</sub>
- イベント受信側が消えてもターンは永久にブロックせず速やかに終了する。 <sub>`send_returns_promptly_when_receiver_is_dropped`</sub>
- 未知の行しか流れない出力でもターンは速やかに終了する。 <sub>`send_returns_promptly_when_only_non_event_lines_flow`</sub>
- CLI出力読み取り中のI/Oエラーはエラーイベントになる。 <sub>`io_error_while_reading_is_reported_as_error_event`</sub>
- Claude CLI検出は設定された実行ファイルからバージョンを読む。 <sub>`detect_reads_version_from_configured_executable`</sub>
- 実行ファイルが存在しない場合、検出は明確に失敗する。 <sub>`detect_fails_for_missing_executable`</sub>
- 検出は候補パスを順に試し、動くものが見つかるまでフォールバックする。 <sub>`detect_falls_back_to_later_candidates`</sub>
- どの候補も動かない場合、試した内容が分かるエラーを報告する。 <sub>`detect_from_reports_error_when_no_candidate_works`</sub>
- 既定の候補にはClaude CLIの既知のインストール先が含まれる。 <sub>`default_candidates_include_known_install_paths`</sub>
- 添付があるとCLIをstream-json入力で起動し、画像・PDFのブロックを本文より前に並べたユーザーメッセージを1行で渡す。 <sub>`attachments_reach_the_cli_as_stream_json_content_blocks`</sub>
- 添付が無ければ引数は従来どおり (stream-json入力にしない) で、ふつうのターンは何も変わらない。 <sub>`plain_turns_keep_the_text_input`</sub>
- Windowsでは、名前と、公式インストーラが.exeを置く場所を探す。npmが作る.cmdファイルは、指示の送信が必ず失敗するため候補にしない。 <sub>`windows_candidates_are_the_name_and_the_installer_exe`</sub>
- Windowsのフォルダを示す環境変数が無いときは、名前だけを試す。 <sub>`windows_candidates_without_any_variable_are_just_the_name`</sub>
- macOSとLinuxの候補は、名前、HOMEの下のフォルダ、よくあるインストール先2か所の順になる。 <sub>`unix_candidates_are_unchanged`</sub>

### 会話・履歴

- 各ターンは跨いだエンジンrevision範囲を記録する(表示・デバッグ用)。 <sub>`turn_records_engine_revision_range`</sub>
- ターンのundo回数はrevision差分ではなくundoスタック深さの増分で数える(undo/redoでもrevisionは進むため)。 <sub>`undo_count_uses_undo_stack_depth_not_revision_delta`</sub>
- ターン中に編集がすべてundoされた場合、そのターンは編集なしとして扱われる。 <sub>`turn_whose_edits_were_all_undone_has_no_edits`</sub>
- 巻き戻しを記録するとターンの適用範囲が畳まれ、以降は「元に戻す」の対象にならない。 <sub>`record_reverted_clears_the_applied_range`</sub>
- テキストのみのターン(図面編集なし)のundo回数はゼロ。 <sub>`turn_without_edits_has_zero_undo_count`</sub>
- ターンはストリームされたテキスト・ツール実行・CLIセッションIDを収集する。 <sub>`turn_collects_text_tool_calls_and_session`</sub>
- 2回目のターンは会話に追記され、同じCLIセッションを再開する。 <sub>`second_turn_appends_messages_and_reuses_session`</sub>
- エラーイベントは現在ターンのメッセージに記録される。 <sub>`error_event_is_recorded_on_current_turn`</sub>
- チャット履歴は整形JSONで保存され、同一内容で読み戻せる。 <sub>`chat_file_roundtrip_is_pretty_json`</sub>
- 新しいformat_versionのチャットファイルは黙って壊さず拒否する。 <sub>`load_chat_rejects_newer_format_version`</sub>
- チャット保存はアトミック(一時ファイル+リネーム)で、一時ファイルを残さない。 <sub>`save_chat_writes_atomically_and_leaves_no_temp_file`</sub>
- チャットファイルが無い場合は空の履歴として読み込まれる。 <sub>`load_chat_of_missing_file_is_empty`</sub>
- 会話は作成時にupdated_atを持ち、ターンごとに進む。 <sub>`updated_at_is_set_on_creation_and_advances_with_the_turn`</sub>
- updated_atの無い旧チャットファイルは妥当な既定値で読み込まれる。 <sub>`load_chat_defaults_updated_at_for_legacy_files`</sub>
- 1ターンのユーザー発話とエージェント応答には同じターンID(巻き戻しの目印)が付く。 <sub>`the_two_messages_of_a_turn_share_one_turn_id`</sub>
- ターンごとに別のターンIDが振られ、後続ターンが積まれても対象を指定できる。 <sub>`each_turn_gets_its_own_turn_id`</sub>
- 旧フォーマット(ターンID無し)のチャット履歴は、ターン境界からIDを採番して読み込まれる。 <sub>`load_chat_migrates_legacy_files_by_assigning_turn_ids`</sub>
- チャット履歴の保存は現在のフォーマット版を記録する(移行済みファイルを再移行しない)。 <sub>`save_chat_stamps_the_current_format_version`</sub>
- チャットファイルはプロジェクトの隣に<名前>.chat.jsonとして置かれる。 <sub>`chat_path_sits_next_to_project_file`</sub>
- 応答は起きた順のブロックとして記録される。同じ種類が続く間は1つのブロックにまとまり、種類が変わると新しいブロックになる。本文とツールの一覧も今までどおり埋まる。 <sub>`replies_are_recorded_as_blocks_in_the_order_they_happened`</sub>
- 8 KBより長いツールの結果は先頭だけを残し、上限をまたぐ文字の手前で切る。省いた量を画面が示せるよう、全体の大きさも残す。 <sub>`a_long_tool_result_is_cut_on_a_character_boundary`</sub>
- idの無いツール完了 (Copilotの一部の行) でも、今までどおり同じツールの未完了の呼び出しに結果が付く。 <sub>`a_finish_without_an_id_puts_the_result_on_the_open_call_of_that_tool`</sub>
- ブロックとツールの結果が無かった頃に保存した会話ファイルも読み込め、メッセージのブロックは空になる。保存し直しても空のブロックや結果は書き出さない。 <sub>`an_old_chat_file_without_blocks_still_loads`</sub>
- このビルドが知らない種類のブロックを含む会話ファイルも読み込める。知らないブロックは「不明」として受け止め、残りの履歴はそのまま残る。 <sub>`a_chat_file_with_an_unknown_block_kind_still_loads`</sub>
- 履歴ファイルには、残っている編集の数を書かない。すべて元に戻したターンは範囲を空にして書くので、以前の版で開いても「元に戻す」の対象にならない。 <sub>`the_history_file_leaves_out_the_number_of_edits_left`</sub>

### copilot_cli

- Copilot CLIは、人が見ていなくても働ける設定(JSONL出力・ツール自動許可・質問しない)で非対話起動される。 <sub>`args_contain_required_flags`</sub>
- 会話の最初のターンは新しいセッションIDを固定し、以降のターンが同じセッションを続けられるようにする。 <sub>`the_first_turn_pins_a_new_session_id`</sub>
- 2ターン目以降は新しいセッションを作らず同じCopilotセッションを再開するので、エージェントは会話を覚えている。 <sub>`a_follow_up_turn_resumes_the_same_session`</sub>
- 設定したCopilotのモデルはCLIへ渡される(`auto`ならCopilotが自動で選ぶ)。 <sub>`the_configured_model_is_passed_to_the_cli`</sub>
- CopilotにはMadakeCAD自身のMCPサーバーを渡すので、他のクライアントと同じコマンド経由で図面を編集する。 <sub>`the_mcp_config_points_at_the_local_madakecad_server`</sub>
- CopilotのMCP設定にもこの起動のインスタンスidがヘッダで入るので、前の起動から残ったCopilotは断られる。 <sub>`the_mcp_config_carries_the_instance_header`</sub>
- Copilot CLIにはシステムプロンプト用のフラグが無いため、MadakeCADの作図ルールは見出し付きでプロンプトの先頭へ前置される。 <sub>`the_system_prompt_is_prepended_to_the_user_prompt`</sub>
- ターンはCopilotのJSONLから解釈したイベント(セッション・本文・ツール実行・完了)を流す。 <sub>`a_turn_streams_events_from_the_fake_cli`</sub>
- MadakeCADが決めたセッションIDはCLIがそのまま返してくるので、通知は一度だけになる。 <sub>`the_pinned_session_id_is_announced_once`</sub>
- 合成したプロンプトは実際に-p引数としてCLIへ届く。 <sub>`the_composed_prompt_reaches_the_cli`</sub>
- Copilotへ渡すMCP設定ファイルはターン実行中に実在し、MadakeCADのサーバーを指している。 <sub>`the_mcp_config_file_exists_while_the_turn_runs`</sub>
- GitHubへサインインしていない場合、チャットにその旨とサインイン手順が表示される。 <sub>`a_signed_out_cli_is_reported_with_login_guidance`</sub>
- 実機CLIの未認証メッセージは、どこに出ても未認証として認識される。 <sub>`the_real_unauthenticated_message_is_recognised`</sub>
- Copilotが理由(クレジット切れなど)を素のテキストで出して異常終了したとき、その理由がチャットのエラーに載る。 <sub>`a_plain_stdout_reason_reaches_the_error_message`</sub>
- イベント受信側が消えた(ユーザーが中断した)場合、ターンは永久にブロックせず速やかに終わる。 <sub>`a_cancelled_turn_stops_promptly`</sub>
- Copilot CLIの検出は、設定された実行ファイルからバージョンを読む。 <sub>`detect_reads_the_version_from_the_configured_executable`</sub>
- Copilotの実行ファイルが入っていない場合、検出は明確に失敗する。 <sub>`detect_fails_when_copilot_is_not_installed`</sub>
- 検出はPATHと、npmの一般的なインストール先からcopilotを探す。 <sub>`default_candidates_include_the_known_install_paths`</sub>
- 接続テストは、CLIが応答すれば成功を、サインインしていなければサインイン案内を返す。 <sub>`the_connection_test_distinguishes_success_from_being_signed_out`</sub>
- Copilotへは添付を読める場所 (--add-dir) のフォルダへ保存し、本文の後ろにパスを並べて渡す。フォルダはターンの後に消す。 <sub>`copilot_reads_attachments_from_a_temporary_allowed_folder`</sub>
- Copilot CLI向けにターンのフォルダへ保存するのは画像とPDFだけ。表計算は本文にテキストで入るので保存せず、保存するものが無ければフォルダも作らない。 <sub>`only_images_and_pdfs_are_saved_for_the_copilot_cli`</sub>

### copilot_events

- アシスタントの回答は差分(message_delta)で届き、書かれるそばからチャットに表示される。 <sub>`assistant_message_deltas_are_shown_as_they_arrive`</sub>
- モデルの思考(reasoning)は回答と同じ形で流れてくるが、チャットには表示しない。 <sub>`reasoning_deltas_are_not_shown_in_the_chat`</sub>
- 完成したアシスタントメッセージには、モデルが頼んだツール呼び出しと引数が入っている。 <sub>`a_completed_message_carries_the_requested_tool_calls`</sub>
- ツールの実行開始はツール名と引数を伝えるので、チャットには今なにをしているかが出る。 <sub>`a_tool_execution_start_reports_the_tool_and_its_arguments`</sub>
- ツールの実行完了は対応する呼び出しを閉じ、成功したかどうかと、CLIが出した結果の文字を伝える。 <sub>`a_tool_execution_complete_closes_the_call_with_its_outcome`</sub>
- 最終行はターンを終わらせ、そのターンが使ったCopilotのプレミアムリクエスト数を伝える。 <sub>`the_final_line_completes_the_turn_with_the_premium_requests_used`</sub>
- 最終行の終了コードが0でなければ、通常の回答ではなくエラーとしてチャットに出る。 <sub>`a_failed_final_line_becomes_an_error`</sub>
- CLIが実際に使ったセッションIDが伝わるので、次のターンは同じ会話を再開できる。 <sub>`the_session_line_reports_the_id_to_resume`</sub>
- 準備や記録のための行(MCPの状態・スキル一覧・ここまでの消費・ターンの区切り)はチャットに出ない。 <sub>`setup_and_bookkeeping_lines_are_ignored`</sub>
- 解釈できない行はターンを壊さず黙って無視される。 <sub>`unknown_and_broken_lines_are_ignored`</sub>
- ツール名は呼び出しから結果へ補完され、チャットには何が終わったのかが表示される。 <sub>`the_tool_name_is_carried_from_the_call_to_its_result`</sub>
- 同じツール呼び出しはメッセージと実行開始の両方に現れるが、チャットには一度だけ表示される。 <sub>`a_tool_call_announced_twice_is_shown_only_once`</sub>
- ターンの回答はアシスタントの最後のメッセージになる(最終行には回答が載らないため)。 <sub>`the_turn_result_comes_from_the_last_assistant_message`</sub>
- 差分では届かず完成メッセージにだけ載った本文も、取りこぼさずチャットに表示される。 <sub>`text_missing_from_the_deltas_is_still_delivered`</sub>
- 差分が一切来ない場合は、完成した回答がまるごと一度だけ届く。 <sub>`the_whole_answer_is_delivered_when_no_deltas_arrive`</sub>
- MadakeCADが決めたセッションIDが最終行で返ってきただけのときは、二重に通知しない。 <sub>`a_confirmed_session_id_is_not_announced_twice`</sub>
- CLIが別のセッションIDで答えた場合はそのIDが通知され、次のターンは正しい会話を再開する。 <sub>`a_different_session_id_from_the_cli_wins`</sub>
- アシスタントの本文は、CLIがどのフィールド名で出してもチャットへ届く。 <sub>`assistant_text_is_delivered_under_any_of_the_known_field_names`</sub>
- ツール呼び出しは別のフィールド名(tool/input、function/parameters)でも認識される。 <sub>`tool_calls_are_recognised_under_alternative_field_names`</sub>
- ツールの失敗は、知られているどの言い方でも失敗として認識される。 <sub>`a_failed_tool_result_is_recognised_under_any_wording`</sub>
- トークン使用量はOpenAI流のフィールド名(prompt/completion tokens)でも読み取れる。 <sub>`token_usage_is_also_read_from_openai_style_names`</sub>
- CLIのエラー行は、チャットにエラーとして表示される。 <sub>`an_error_line_becomes_an_error_event`</sub>
- エラー扱いのresult行は、通常の完了ではなくエラーになる。 <sub>`a_failed_result_line_becomes_an_error`</sub>

### gemini

- Geminiから届いた本文はそのまま文字の差分として流れ、ターンの終わりに組み立てた返答とトークン使用量が付く。 <sub>`streamed_text_becomes_deltas_and_a_completed_turn`</sub>
- Geminiが毎チャンクに載せてくる累計の使用量を二重に足し込まない。 <sub>`repeated_running_token_totals_are_not_counted_twice`</sub>
- リクエストは設定したモデルのストリーミング用エンドポイントへ行き、システム指示とユーザーの発言を載せる。 <sub>`the_request_goes_to_the_streaming_endpoint_with_the_system_instruction_and_message`</sub>
- ブリッジしたMCPツールはGeminiのfunctionDeclarations形式で渡る(エージェントが図面を編集できる)。 <sub>`the_bridged_mcp_tools_are_offered_as_function_declarations`</sub>
- Geminiが受け付けないスキーマの項目はツール定義から落とし、型が無くなったプロパティにも型を補う。 <sub>`schema_keywords_gemini_rejects_are_dropped_from_tool_definitions`</sub>
- Geminiには思考を求めないので、返答から思考イベントは出ない。 <sub>`gemini_replies_produce_no_thinking_events`</sub>
- モデルが要求したツールはその場で実行され、結果をfunctionResponseとして返して会話を続ける(1ターンで完結する)。完了イベントにはツールの結果が載る。 <sub>`a_requested_tool_is_executed_and_its_result_is_sent_back`</sub>
- 呼び出しIDを付けてこないモデルにも、関数名で対応づけて結果を返す。 <sub>`a_call_without_an_id_is_answered_by_function_name`</sub>
- 失敗したツールはターンを中断せず、エラーの欄に理由を入れてモデルへ返す(モデルが直せる)。 <sub>`a_failing_tool_is_reported_to_the_model_as_an_error_result`</sub>
- 関数呼び出しの往復には上限があり、堂々巡りになったモデルが延々と動き続けない。 <sub>`the_tool_loop_stops_after_a_bounded_number_of_rounds`</sub>
- APIキーはx-goog-api-keyヘッダだけで送られ、URLにも本文にもユーザーに見える文言にも現れない。 <sub>`the_api_key_travels_only_in_the_header`</sub>
- APIキーが弾かれたときは、生のHTTPコードではなく「キーの問題」と分かる文言を表示する。 <sub>`a_rejected_api_key_is_explained_as_a_key_problem`</sub>
- Geminiの利用上限に当たったときは「利用上限に達したので時間をおいて」と読める文言を表示する。 <sub>`a_rate_limited_service_is_explained_as_a_usage_limit`</sub>
- モデル名が見つからないときは「モデル名の問題」と分かる文言で、試したモデル名を添えて表示する。 <sub>`an_unknown_model_name_is_explained_as_a_model_problem`</sub>
- サーバーへ接続できないときは、黙って失敗せずに試したURLを示す。 <sub>`an_unreachable_server_names_the_url_that_was_tried`</sub>
- 会話の前のやりとりも一緒に送るので、モデルは前に話した内容を覚えている。 <sub>`earlier_turns_of_the_conversation_are_replayed`</sub>
- 接続テストは、使える設定なら成功を、駄目な設定なら区分つきの読める理由を返す。 <sub>`the_connection_test_reports_success_or_a_readable_reason`</sub>
- 接続テストは設定したモデルの通常(非ストリーミング)エンドポイントを叩く。 <sub>`the_connection_test_uses_the_non_streaming_endpoint`</sub>
- 接続先と既定のモデル名はGoogleが公開しているGemini APIのものになっている。 <sub>`the_defaults_match_the_published_gemini_api`</sub>
- 「models/」付きで貼り付けたモデル名でも、正しいエンドポイントへ1回だけつながる。 <sub>`a_model_name_with_the_models_prefix_still_works`</sub>
- モデル名が無いときは通信する前にターンを止め、どこを埋めればよいかを伝える。 <sub>`an_empty_model_name_stops_before_any_request`</sub>
- 発言に付けた画像とPDFは、inline_dataの部品として本文の部品の前に載ってGeminiへ届く。 <sub>`attachments_reach_gemini_as_inline_data_parts`</sub>

### it

- このフォルダのテストファイルは必ず実行される。まとめた実行ファイルのモジュールか、Cargo.tomlに書いた単独のテストのどちらかになっている。 <sub>`every_test_file_is_registered`</sub>

### 規格知識の注入

- 同梱の規格知識には図記号・参照記号・線色/sq・線番・配置の決まりが書かれている。 <sub>`bundled_standards_cover_the_drawing_conventions`</sub>
- システムプロンプトには同梱の規格知識と検証ループの指示が載る。 <sub>`system_prompt_carries_the_standards_and_the_verification_loop`</sub>
- システムプロンプトは、白紙から作り始めるときはまず開始テンプレートを使うよう指示する。 <sub>`system_prompt_points_at_the_start_templates`</sub>
- システムプロンプトは、シェルが使えないこととエンティティidを自分で書くことを伝える。 <sub>`system_prompt_tells_the_agent_no_shell_is_available`</sub>
- システムプロンプトは図面コンテキストが先頭で、規格知識はその後ろに続く。 <sub>`system_prompt_puts_the_drawing_context_first`</sub>
- 設定の知識ファイルは同梱ノートの後ろへ追記される。 <sub>`user_knowledge_file_is_appended_to_the_prompt`</sub>
- 知識ファイル未設定なら、プロンプトには同梱ノートだけが載る。 <sub>`without_a_knowledge_file_only_the_bundled_note_is_used`</sub>
- プロンプトには同梱マニュアル(01〜13)の目次が載り、操作方法の質問へ出典つきで答えられる。 <sub>`system_prompt_lists_the_bundled_documentation`</sub>
- 未対応機能の質問には、ロードマップと機能インベントリを見てマイルストーンを答える。 <sub>`system_prompt_points_unsupported_features_at_the_roadmap`</sub>
- ドキュメントが同梱されていない環境では、存在しないファイルを案内せずガイドごと省く。 <sub>`the_documentation_guide_is_dropped_when_the_docs_are_missing`</sub>
- レビュー依頼ではまず`run_verification`を実行し、その後で慣行の5観点を点検する。 <sub>`system_prompt_carries_the_review_checklist`</sub>
- レビューの指摘は「重要度|対象|指摘|提案」で並べ、修正はユーザー承認を待つ。 <sub>`review_findings_use_the_severity_table_and_wait_for_approval`</sub>
- 動作確認手順の依頼には「手順|操作|期待結果」の表で答え、図面へ勝手に注記を書き込まない。 <sub>`system_prompt_carries_the_test_plan_table`</sub>
- 部品選定では部品DBを検索し、比較表で答える。 <sub>`system_prompt_carries_the_parts_comparison_table`</sub>
- 読めない知識ファイルは読み飛ばされ、同梱ノートは失われない。 <sub>`an_unreadable_knowledge_file_is_skipped`</sub>
- システムプロンプトは、整えるときは`get_tidy_metrics`で数値を測り、改善が止まったらやめるよう指示する。 <sub>`system_prompt_carries_the_tidy_loop`</sub>
- システムプロンプトは、配線図はピン操作ツールでピン名を指定し、まとめて1回で描き、ピン座標を手で計算しないよう指示する。 <sub>`system_prompt_tells_the_agent_to_wire_by_pin_name`</sub>
- システムプロンプトは、描いた後にシート画像を見て確かめるよう指示する(数値だけで見た目を判断しない)。 <sub>`system_prompt_tells_the_agent_to_look_at_the_sheet`</sub>
- システムプロンプトは、複数の導体を運ぶコネクタ (USB) を接点付きのブロックのピン1本で描くようエージェントに伝える。 <sub>`system_prompt_explains_port_contacts`</sub>
- システムプロンプトは接点の決まり (1ピンに2〜32個、前後の空白は除き、重ならない) と、ポートへの connect_cable は数が同じときだけ並び順で、名前の一部だけの一致と style multi は断られることを伝える。 <sub>`system_prompt_states_the_contact_rules`</sub>
- システムプロンプトは、実物のコネクタのピンに connector の種類を付け、端子台・JST は1つの connector_ref でまとめ、導体は contacts に書き、付けた後にピンの位置を読み直すようエージェントに伝える。 <sub>`system_prompt_explains_connector_pictures`</sub>

### knowledge_docs

- エージェントにはアプリが解決したドキュメントの場所が伝わり、どこにインストールされていてもマニュアルを読める。 <sub>`the_documentation_folder_of_the_installed_app_is_handed_to_the_agent`</sub>

### 規格知識 (リソースファイル)

- 同梱の規格知識は、実ファイル(Tauriのリソース・開発時のパス)があればそちらから読む。 <sub>`the_standards_note_is_read_from_the_resource_file_when_present`</sub>

### エージェントマネージャ (ターン)

- 会話IDなしの送信は会話を新規作成し、そのイベントを配信する。 <sub>`send_creates_conversation_and_broadcasts_events`</sub>
- 図面を編集したターンは適用revisionを記録し、undo深さ付きのターン適用イベントを発行する。 <sub>`turn_records_applied_revisions_and_emits_turn_applied`</sub>
- 別の図面を読み込むなどして、始めより履歴が短くなったターンも、編集が図面に適用されたことを知らせ、取り消せる。 <sub>`a_turn_that_shortened_the_history_still_announces_its_edits`</sub>
- 以前の編集をやり直しただけのターンは、図面を編集したことを知らせない。 <sub>`a_turn_that_only_redid_an_edit_announces_nothing`</sub>
- ターン実行中に入った編集はエージェント編集として記録され、ターン外の編集はユーザー編集のままになる。 <sub>`edits_during_a_turn_are_recorded_as_agent_edits`</sub>
- ターンの巻き戻しはエージェントの編集だけを戻し、ターン中に入れたものも含めてユーザーの手編集は残す。 <sub>`undo_turn_reverts_only_the_agent_edits_of_the_turn`</sub>
- 古いターンも後から巻き戻せて、そのあとに入った編集は保持される。 <sub>`undo_turn_can_revert_an_older_turn_and_keeps_later_edits`</sub>
- 手編集と衝突する巻き戻しは拒否され、ターンは適用済みのまま残るので、後から再試行できる。 <sub>`undo_turn_reports_a_conflict_and_keeps_the_turn_rollbackable`</sub>
- ターンIDは後続ターンが積まれても同じターンを指し続ける(添字と違いズレない)。 <sub>`a_turn_id_keeps_addressing_the_same_turn_after_more_turns`</sub>
- 既に巻き戻したターンは二重に巻き戻せない(明示エラー)。 <sub>`undo_turn_rejects_an_already_undone_turn`</sub>
- 実行中のターンは巻き戻せない。 <sub>`undo_turn_rejects_a_running_turn`</sub>
- ドキュメントエラーと不明なターン指定は区別されたエラーとして報告される。 <sub>`undo_turn_reports_doc_errors_and_unknown_targets`</sub>
- 配信される全イベントに、それを生んだターンの通し番号が付き、送信のたびに増える。 <sub>`turn_events_carry_a_monotonic_turn_seq`</sub>
- キャンセルは中断したターンの通し番号を伝え、次のターンはより大きい番号になるため、遅れて届くイベントを見分けられる。 <sub>`cancel_reports_the_cancelled_turn_seq`</sub>
- ターン実行中の会話への追加送信は拒否される。 <sub>`second_send_while_running_is_rejected`</sub>
- キャンセルは、まず図面側へ中断を知らせ、そのあとで編集の範囲を読む。計算中の編集が、中断したターンの範囲の外に残ることはない。 <sub>`cancel_tells_the_document_before_recording_the_edits`</sub>
- キャンセルはCLIプロセスを停止し、メッセージをキャンセル済みにする。 <sub>`cancel_stops_the_turn_and_marks_the_message`</sub>
- 不明な会話IDへの送信は明確に失敗する。 <sub>`send_to_unknown_conversation_fails`</sub>
- 図面コンテキストと選択モデルはCLI起動へ引き渡される。 <sub>`context_and_model_are_forwarded_to_the_cli`</sub>
- 送信のたびに、同梱の規格知識と検証ループの指示がシステムプロンプトへ載る。 <sub>`every_turn_injects_the_standards_knowledge`</sub>
- 設定の知識ファイルの内容もCLIへ渡る。 <sub>`the_knowledge_file_setting_reaches_the_cli`</sub>
- 図面自動読み取りをオフにすると図面コンテキストは付かないが、規格知識は残る。 <sub>`auto_read_drawing_off_suppresses_the_drawing_context`</sub>
- claude実行ファイルパス設定がバックエンドの実行ファイルを上書きする。 <sub>`claude_path_setting_becomes_the_backend_executable`</sub>
- 会話履歴の置き換え(プロジェクト読込)は実行中ターンを先にキャンセルする。 <sub>`set_conversations_replaces_history_and_cancels_running_turn`</sub>
- 別々の会話のターンは順番待ちにならず、同時に走る。 <sub>`turns_in_two_conversations_run_at_the_same_time`</sub>
- 2つの会話が同時に入れた編集は、どれも失われずrevisionの順に図面へ収まる。 <sub>`parallel_turns_keep_every_edit_in_revision_order`</sub>
- ターン通し番号は会話ごとに独立しているので、片方を中断してももう片方のイベントは捨てられない。 <sub>`each_conversation_keeps_its_own_turn_seq`</sub>
- 並行していたターンの編集ごと巻き戻したときは、そのターンも巻き戻し済みになる(適用済みのまま残らない)。 <sub>`undo_turn_marks_the_parallel_turn_whose_edits_it_swept`</sub>
- 添付つきの発言は会話に名前・種類・大きさだけを残し (中身は残さない)、ターンには添付が渡る。 <sub>`a_message_keeps_the_attachment_names_but_not_their_content`</sub>
- 添付が条件 (種類・大きさ・件数) から外れた発言は、会話に何も積まずに断る。 <sub>`invalid_attachments_are_refused_before_the_turn_starts`</sub>
- 会話を削除すると、アプリと履歴ファイルの両方から消え、ほかの会話は残る。 <sub>`delete_removes_one_conversation_from_memory_and_the_history_file`</sub>
- 削除では、まだ保存していない会話を履歴ファイルに書き足さない。 <sub>`delete_does_not_write_unsaved_conversations`</sub>
- 削除で履歴ファイルが新しく作られることはない。 <sub>`delete_never_creates_a_history_file`</sub>
- 別のプロジェクトを開くか作成すると、削除は以前の履歴ファイルを書き換えない。 <sub>`replacing_the_conversations_forgets_the_history_file`</sub>
- 新しい形式の履歴ファイルは上書きせず、削除は失敗して何も消えない。 <sub>`delete_fails_and_keeps_everything_when_the_history_file_is_newer`</sub>
- 履歴ファイルに書き込めないとき、削除は失敗し、会話は1件も消えない。 <sub>`delete_fails_and_keeps_everything_when_the_history_file_cannot_be_written`</sub>
- 存在しない会話の削除はエラーになる。 <sub>`delete_of_an_unknown_conversation_is_an_error`</sub>
- 応答中の会話は削除できず、すべての削除でも残る。 <sub>`a_running_conversation_is_never_deleted`</sub>

### manager_api_provider

- Anthropic APIを選んでおけば、Claude Code CLIが入っていない環境でもチャットのやりとりができる。 <sub>`a_turn_runs_on_the_api_without_any_claude_cli`</sub>
- APIを選んだのにキーを保存していないと、設定画面へ促す文言で送信を断る。 <sub>`sending_without_a_saved_key_points_at_the_settings_screen`</sub>
- キーを保存すればプロバイダは「使える」状態になり、消せば「使えない」状態に戻る(バッジ表示用)。 <sub>`the_provider_is_ready_only_while_a_key_is_saved`</sub>
- 接続テストはキーを保存する前は実行せず、「キーが無い」ことを理由として返す。 <sub>`the_connection_test_refuses_before_a_key_is_saved`</sub>
- APIキーはUIへ流れるイベントに一切載らない。 <sub>`the_api_key_never_appears_in_the_event_stream`</sub>

### manager_copilot_provider

- GitHub Copilotを選んでおけば、Anthropicのキーが無くてもCopilot CLI経由でチャットのやりとりができる。 <sub>`a_turn_runs_through_the_copilot_cli`</sub>
- 最初のターンで決めたセッションIDは記憶され、次のターンは同じCopilotセッションの続きになる。 <sub>`the_session_is_remembered_for_the_next_turn`</sub>
- プロバイダのバッジは、Copilot CLIが実際に見つかるときだけ「使える」状態になる。 <sub>`the_provider_is_ready_only_while_copilot_is_found`</sub>
- 設定したCopilotの実行ファイルが無い場合、黙って失敗せず理由がチャットに表示される。 <sub>`a_missing_copilot_executable_is_explained_in_the_chat`</sub>
- Copilotを選んでいる間、接続テストはAnthropic APIではなくCopilotへ行く。 <sub>`the_connection_test_follows_the_chosen_provider`</sub>

### manager_gemini_provider

- Google Geminiを選んでおけば、Claude Code CLIが入っていない環境でもチャットのやりとりができる。 <sub>`a_turn_runs_on_google_gemini`</sub>
- Geminiを選んだのにキーを保存していないと、設定画面へ促す文言で送信を断る。 <sub>`sending_without_a_key_points_at_the_settings_screen`</sub>
- GeminiのキーはAnthropic・OpenAI互換とは別の入れ物に入るため、他社のキーがあってもGeminiは「使える」にならない。 <sub>`the_gemini_key_is_stored_separately_from_the_other_providers`</sub>
- モデル欄を空にすると推奨の既定モデルへ戻るため、そのまま使える状態が保たれる。 <sub>`a_blank_model_box_falls_back_to_the_default_model`</sub>
- Geminiを選んでいる間、接続テストはAnthropic APIではなくGeminiへ行く。 <sub>`the_connection_test_follows_the_chosen_provider`</sub>
- GeminiのAPIキーはUIへ流れるイベントにも会話履歴にも一切載らない。 <sub>`the_api_key_never_appears_in_the_event_stream`</sub>

### プロバイダ: OpenAI互換 / Ollama

- OpenAI互換APIを選んでおけば、Claude Code CLIが入っていない環境でもチャットのやりとりができる。 <sub>`a_turn_runs_on_an_openai_compatible_endpoint`</sub>
- ローカルのOllamaのURLならAPIキーは要らず、キーチェーンに何も保存していなくてもやりとりできる。 <sub>`a_local_ollama_url_needs_no_api_key`</sub>
- 社外のOpenAI互換APIを選んだのにキーを保存していないと、設定画面へ促す文言で送信を断る。 <sub>`sending_to_a_remote_endpoint_without_a_key_points_at_the_settings_screen`</sub>
- モデル名を空のままにしていると送信を断り、どこを埋めればよいかを伝える。 <sub>`sending_without_a_model_name_says_which_box_to_fill_in`</sub>
- プロバイダのバッジは、キーを保存済み(またはURLがローカル)でモデル名が入っているときだけ「使える」状態になる。 <sub>`the_provider_is_ready_with_a_key_or_a_local_url_and_a_model`</sub>
- OpenAI互換APIを選んでいる間、接続テストはAnthropic APIではなくそのURLへ行く。 <sub>`the_connection_test_follows_the_chosen_provider`</sub>
- OpenAI互換APIのキーはUIへ流れるイベントにも会話履歴にも一切載らない。 <sub>`the_api_key_never_appears_in_the_event_stream`</sub>

### OpenAI互換バックエンド

- OpenAI互換サーバーから届いた本文はそのまま文字の差分として流れ、ターンの終わりに組み立てた返答とトークン使用量が付く。 <sub>`streamed_text_becomes_deltas_and_a_completed_turn`</sub>
- リクエストは設定したベースURL配下の /chat/completions へ行き、モデル・ストリーミング指定・システムプロンプト・ユーザーの発言を載せる。 <sub>`the_request_goes_to_chat_completions_with_the_model_system_prompt_and_message`</sub>
- ブリッジしたMCPツールはOpenAIのfunction形式で渡る(エージェントが図面を編集できる)。 <sub>`the_bridged_mcp_tools_are_offered_as_openai_functions`</sub>
- モデルがreasoning_contentかreasoningで送ってくる思考 (Ollama・DeepSeekなど) は、返答の本文とは別の思考イベントとして届く。空の差分は飛ばす。 <sub>`streamed_reasoning_becomes_thinking_events`</sub>
- 同じ思考をreasoning_contentとreasoningの両方に載せる差分 (ミラーするプロキシがある) は、思考イベントを2回ではなく1回だけ出す。 <sub>`mirrored_reasoning_fields_are_not_doubled`</sub>
- モデルが要求したツールはその場で実行され、結果をツールメッセージとして返して会話を続ける(1ターンで完結する)。完了イベントにはツールの結果が載る。 <sub>`a_requested_tool_is_executed_and_its_result_is_sent_back`</sub>
- 失敗したツールはターンを中断せず、エラーと分かる印をつけてモデルへ返す(モデルが直せる)。 <sub>`a_failing_tool_is_reported_to_the_model_as_an_error_result`</sub>
- ツール実行の往復には上限があり、堂々巡りになったモデルが延々と動き続けない。 <sub>`the_tool_loop_stops_after_a_bounded_number_of_rounds`</sub>
- 保存したキーはBearerトークンとして送られ、ユーザーに見える文言には一切現れない。 <sub>`a_saved_key_is_sent_as_a_bearer_token`</sub>
- Ollamaのようなローカルサーバーは、キーを保存していなくてもAuthorizationヘッダ無しでそのまま呼べる。 <sub>`a_local_server_is_called_without_an_authorization_header`</sub>
- APIキーが弾かれたときは、生のHTTPコードではなく「キーの問題」と分かる文言を表示する。 <sub>`a_rejected_api_key_is_explained_as_a_key_problem`</sub>
- レート制限に当たったときは「利用上限に達したので時間をおいて」と読める文言を表示する。 <sub>`a_rate_limited_service_is_explained_as_a_usage_limit`</sub>
- モデル名が見つからないときは「モデル名の問題」と分かる文言で、試したモデル名を添えて表示する。 <sub>`an_unknown_model_name_is_explained_as_a_model_problem`</sub>
- サーバーへ接続できないときは試したURLを示し、ローカルURLならOllamaの起動を促す。 <sub>`an_unreachable_server_names_the_url_and_suggests_starting_ollama`</sub>
- 会話の前のやりとりも一緒に送るので、モデルは前に話した内容を覚えている。 <sub>`earlier_turns_of_the_conversation_are_replayed`</sub>
- 接続テストは、使える設定なら成功を、駄目な設定なら区分つきの読める理由を返す。 <sub>`the_connection_test_reports_success_or_a_readable_reason`</sub>
- Ollamaプリセットはローカルのollamaが持つOpenAI互換エンドポイントを指し、既定の接続先はOpenAI本体である。 <sub>`the_ollama_preset_points_at_the_local_ollama_server`</sub>
- 末尾に「/」を付けて貼り付けたベースURLでも、/chat/completions へ正しく1回だけつながる。 <sub>`a_base_url_with_a_trailing_slash_still_works`</sub>
- 添付した画像は、OpenAI互換サーバーへdata URLの部品として本文の前に載って届く。 <sub>`an_attached_image_reaches_the_server_as_a_data_url`</sub>
- OpenAI互換のモデルはPDFを読めないので、PDFを添付すると何も送らずに理由つきで断る。 <sub>`an_attached_pdf_is_refused_before_sending`</sub>

### stream-jsonパーサ

- CLIのsystem/init行はセッションIDを載せたセッション開始イベントになる。 <sub>`init_line_yields_session_started`</sub>
- テキスト差分はテキストイベント、thinking差分は思考イベントになり、それぞれ順につながる。signature差分は無視される。 <sub>`text_and_thinking_deltas_become_their_own_events`</sub>
- ツールの完了には、ツールが返した内容が載る。CLIが文字列で送っても、テキストブロックの配列で送っても同じ。 <sub>`a_tool_result_carries_what_the_tool_returned`</sub>
- assistantのtool_useブロック(完全な入力付き)がツール実行開始イベントになる。 <sub>`assistant_tool_use_block_yields_tool_use_started`</sub>
- userのtool_result行が対応するツール実行を完了させ、エラーフラグを伝える。 <sub>`tool_result_yields_tool_use_finished`</sub>
- result行はトークン使用量付きでターンを完了させる。 <sub>`result_line_yields_turn_completed_with_usage`</sub>
- 未知のメッセージ種別やノイズ行はイベントを生まない(前方互換)。 <sub>`unknown_and_noise_lines_are_none`</sub>
- エラーのresultはメッセージ付きのエラーイベントになる。 <sub>`error_result_yields_error_event`</sub>
- 実際に採取したストリームが期待どおりの完全なイベント列に解釈される。 <sub>`full_event_sequence_of_tooluse_fixture`</sub>
- パーサはツール実行の完了時にツール名を補完する。 <sub>`stream_parser_fills_tool_name_on_finish`</sub>
- 同じIDの重複したツール開始イベントは破棄される。 <sub>`stream_parser_drops_duplicate_tool_use_started`</sub>

### secrets

- 保存したAPIキーは読み戻せて、削除すると消える。 <sub>`a_saved_api_key_can_be_read_back_and_deleted`</sub>
- 保存していないキーを削除してもエラーにしない(UIの「削除」がいつでも押せる)。 <sub>`deleting_a_key_that_was_never_stored_is_not_an_error`</sub>
- 空の入力は保存せずに断る(空のキーを持って後から分かりにくい失敗をしないため)。 <sub>`a_blank_api_key_is_refused`</sub>
- 前後の空白は取り除いて保存する(改行ごと貼り付けたキーでも使える)。 <sub>`a_pasted_key_is_trimmed_before_it_is_stored`</sub>
- 保存したキーは設定ファイルに一切現れない(設定ファイルに秘密は書かない)。 <sub>`the_settings_file_never_contains_the_api_key`</sub>
- 何らかの理由でAPIキーが書かれた設定ファイルを読んでも、次の保存でその項目は消える。 <sub>`an_api_key_smuggled_into_the_settings_file_is_dropped_on_save`</sub>
- キーチェーンの保管先はアプリ名と決まった名前で、次に起動しても同じキーが見つかる。 <sub>`the_keychain_entry_is_addressed_by_the_app_name`</sub>
- 実際のOSキーチェーンでも、キーは保存して読み戻して削除できる(環境変数で明示的に有効化したときだけ実行)。 <sub>`the_real_os_keychain_round_trips_a_key`</sub>
- キーチェーンを読むのはアプリ起動につき1回だけで、OSの許可確認が何度も出ることがない。 <sub>`the_keychain_is_read_only_once_per_app_run`</sub>
- OSキーチェーンが読めないときは、黙って「キー未設定」にせず理由を伝える。 <sub>`a_keychain_that_cannot_be_read_reports_the_reason`</sub>
- OpenAI互換APIのキーはキーチェーンの別の名前で保管され、片方を保存してももう片方のキーは影響を受けない。 <sub>`the_openai_key_is_stored_beside_the_anthropic_one_without_disturbing_it`</sub>
- 貼り付けたOpenAIのキーは前後の空白を落として保存し、空の入力は保存せずに断る。 <sub>`a_pasted_openai_key_is_trimmed_and_a_blank_one_is_refused`</sub>
- OpenAI互換APIのキーは設定ファイルに一切現れない(設定ファイルに残るのはURLとモデル名だけ)。 <sub>`the_settings_file_never_contains_the_openai_key`</sub>

### AI設定

- AI設定の既定は自動適用と図面自動読み取りが有効。 <sub>`default_settings_are_auto_apply_and_auto_read`</sub>
- 設定ファイルが無ければ既定値になる。 <sub>`missing_file_yields_defaults`</sub>
- 保存した設定は同一内容で読み戻せる。 <sub>`saved_settings_round_trip`</sub>
- 設定ファイルに無い項目は既定値へフォールバックする(前方互換)。 <sub>`missing_fields_fall_back_to_defaults`</sub>
- 保存時に設定ディレクトリが無ければ作成される。 <sub>`save_creates_the_settings_directory`</sub>
- 空白の実行ファイルパスは保存されず正規化で除去される。 <sub>`normalized_drops_blank_paths`</sub>
- 設定ファイルパスは環境変数の上書きに従う。 <sub>`settings_path_honors_the_env_override`</sub>
- 利用者が言語を選ぶまでは言語を保存せず、画面はシステムの言語で表示される。 <sub>`default_language_is_unset_so_the_system_language_is_used`</sub>
- 言語フィールド追加前に保存された設定ファイルは、言語を選んでいない状態として読み込まれる。 <sub>`old_settings_file_without_language_loads_with_no_language_chosen`</sub>
- 言語タグは正規化で小文字になり、空白だけの入力は「言語を選んでいない」状態に戻る。 <sub>`language_is_normalized_to_lowercase_and_blank_becomes_unset`</sub>
- 言語の選択は保存して読み直しても保持される。 <sub>`language_round_trips_through_save_and_load`</sub>
- 既定では追加の知識ファイルは未設定(同梱の規格ノートだけを使う)。 <sub>`default_knowledge_path_is_unset`</sub>
- 知識ファイルの項目が無い旧い設定ファイルは、未設定として読み込まれる。 <sub>`old_settings_file_without_knowledge_path_loads_unset`</sub>
- 空白だけの知識ファイルパスは正規化で未設定になり、前後の空白は取り除かれる。 <sub>`normalized_drops_a_blank_knowledge_path`</sub>
- 既定のエージェントはClaude Code CLI経由で、API経由に切り替えたときのモデルはClaude Sonnet 5。 <sub>`the_default_provider_is_the_claude_code_cli`</sub>
- Anthropic APIを選んだ設定は、モデル名と一緒に保存して読み直しても保持される。 <sub>`the_anthropic_api_choice_round_trips_through_save_and_load`</sub>
- プロバイダは読める名前で保存される(設定ファイルを手で書き換えられる)。 <sub>`the_provider_is_stored_under_a_readable_name`</sub>
- プロバイダの項目が無い旧い設定ファイルもそのまま動き、Claude Code CLIのままになる。 <sub>`an_old_settings_file_without_a_provider_stays_on_the_cli`</sub>
- このビルドが知らないプロバイダ名は、設定ファイル全体を読めなくせずにCLIへ戻す。 <sub>`an_unknown_provider_name_falls_back_to_the_cli`</sub>
- モデル名を空にすると既定のモデルへ戻り、前後の空白は取り除かれる。 <sub>`a_blank_api_model_falls_back_to_the_default`</sub>
- GitHub Copilotの既定はモデルをCopilotに選ばせる設定で、実行ファイルはPATHから探す。 <sub>`the_copilot_defaults_let_copilot_pick_the_model`</sub>
- GitHub Copilotを選んだ設定は、パスとモデルと一緒に保存して読み直しても保持される。 <sub>`the_copilot_choice_round_trips_through_save_and_load`</sub>
- GitHub Copilotの項目が無い旧い設定ファイルもそのまま動き、Copilotの項目は既定値になる。 <sub>`an_old_settings_file_without_copilot_fields_keeps_working`</sub>
- Copilotのモデル欄を空にすると`auto`へ戻り、パス欄を空にすると自動検出へ戻る。 <sub>`blank_copilot_boxes_return_to_the_defaults`</sub>
- GitHubの資格情報は設定ファイルへ一切書かれない(Copilotは自身のサインインを使う)。 <sub>`no_github_credential_is_written_to_the_settings_file`</sub>
- OpenAI互換APIの既定の接続先はOpenAI本体で、モデル名はあえて空(利用者が必ず選ぶ項目)。 <sub>`the_openai_defaults_point_at_openai_and_ask_for_a_model`</sub>
- OpenAI互換APIを選んだ設定は、URLとモデル名と一緒に保存して読み直しても保持される。 <sub>`the_openai_choice_round_trips_through_save_and_load`</sub>
- OpenAI互換APIの項目が無い旧い設定ファイルもそのまま動き、その項目は既定値になる。 <sub>`an_old_settings_file_without_openai_fields_keeps_working`</sub>
- URL欄を空にするとOpenAI本体へ戻り、末尾の「/」は取り除かれ、モデル名は入力どおり(前後の空白だけ除去)保たれる。 <sub>`blank_openai_boxes_return_to_the_defaults`</sub>
- OpenAI互換APIのキーは設定ファイルへ一切書かれない(そこに置くのはURLとモデル名だけ)。 <sub>`no_openai_key_is_written_to_the_settings_file`</sub>
- Geminiの経路は、はじめから推奨の高速モデルが入った状態になっている。 <sub>`the_gemini_default_model_is_the_recommended_fast_one`</sub>
- Geminiを選んだ設定は、モデル名と一緒に保存して読み直しても保持される。 <sub>`the_gemini_choice_round_trips_through_save_and_load`</sub>
- Geminiの項目が無い旧い設定ファイルもそのまま動き、その項目は既定値になる。 <sub>`an_old_settings_file_without_gemini_fields_keeps_working`</sub>
- Geminiのモデル欄を空にすると既定モデルへ戻り、前後の余分な空白は取り除かれる。 <sub>`a_blank_gemini_model_box_returns_to_the_default`</sub>
- GeminiのAPIキーは設定ファイルへ一切書かれない(そこに置くのはモデル名だけ)。 <sub>`no_gemini_key_is_written_to_the_settings_file`</sub>
- 既定では「グローバル既定の図枠テンプレート」は未設定で、新しい図面は同梱のJIS A3図枠で始まる。 <sub>`default_frame_template_is_unset`</sub>
- 既定図枠の項目が無かった頃の設定ファイルもそのまま読め、「既定なし」として扱われる。 <sub>`old_settings_file_without_default_frame_template_loads_as_unset`</sub>
- 既定図枠のidは前後の空白が取り除かれ、空欄は空のidではなく「既定なし」になる。 <sub>`default_frame_template_is_trimmed_and_blank_means_unset`</sub>
- 選んだ既定の図枠テンプレートは、設定を保存して読み直しても残っている。 <sub>`default_frame_template_round_trips_through_save_and_load`</sub>
- 既定では起動時に新しい版を確認する。この項目が無かった頃の設定ファイルも「確認する」として読む。 <sub>`update_checks_are_on_by_default_and_for_old_settings_files`</sub>
- 既定では5分ごとに自動保存する。この項目が無かった頃の設定ファイルも同じになる。 <sub>`autosave_is_on_every_five_minutes_by_default_and_for_old_settings_files`</sub>
- 自動保存の間隔が1〜60分の外なら、範囲の端に直される。 <sub>`autosave_interval_is_kept_between_1_and_60_minutes`</sub>

### tool_bridge

- MCPツール1つがAPIのツール1つになり、名前・説明・入力スキーマがそのまま引き継がれる。 <sub>`every_mcp_tool_becomes_one_api_tool`</sub>
- JSON Schemaの`$schema`宣言は落とす(APIが必要とするのは形そのものだけ)。 <sub>`the_schema_marker_is_dropped_from_the_input_schema`</sub>
- スキーマの無いツールにも空のオブジェクトスキーマを与える(APIが受け付ける形にする)。 <sub>`a_tool_without_a_schema_gets_an_empty_object_schema`</sub>
- `"type": "object"`が抜けたスキーマは、そのまま送らずに補って直す。 <sub>`a_schema_missing_its_object_type_is_repaired`</sub>
- ブリッジしたツール名は全てAPIが許す文字種・長さに収まる(ツールが弾かれない)。 <sub>`bridged_tool_names_fit_the_api_name_rules`</sub>
- 説明が空のツールには説明の代わりを入れる(説明無しのツールをAPIへ渡さない)。 <sub>`a_tool_without_a_description_still_carries_some_text`</sub>

### attachments

- Excelのブックはテキストになる: シートごとに見出しを付けて順に並べ、1行1行・列はタブ区切り。空の行は省き、整数は「.0」を付けず、日付のセルは日付で書く。 <sub>`an_excel_workbook_becomes_tab_separated_text_per_sheet`</sub>
- 長すぎて全部は送れないブックは行の切れ目で切り、省いた行数を書き添える。 <sub>`a_long_workbook_is_cut_and_says_how_many_rows_were_left_out`</sub>
- ブックとして読めないファイルはファイル名を添えて断り、何も送らない。 <sub>`a_broken_workbook_is_refused_with_its_name`</sub>
- CSVは先頭のBOMを除いた本文をそのまま送る。UTF-8でないCSV (Shift_JISなど) は「UTF-8で保存し直す」案内を付けて断る。 <sub>`a_csv_is_sent_as_text_and_must_be_utf8`</sub>
- 表計算はどのプロバイダにも本文より前のテキストとして渡す: Anthropic・Claude Code CLIはテキストブロック、Gemini・OpenAI互換はテキスト部品 (PDFを読めないモデルでもExcelは読める)、Copilot CLIは本文に直接入れる。 <sub>`every_provider_gets_a_spreadsheet_as_text_before_the_message`</sub>
- 画像 (PNG/JPEG/GIF/WebP)・PDF・Excel (.xlsx)・CSVは添付でき、それ以外の種類・6件以上・20MBを超えるファイルは全体を断る。 <sub>`only_images_pdfs_and_spreadsheets_within_the_limits_are_accepted`</sub>
- 選んだファイルの種類は拡張子 (大文字小文字は問わない) で決まり、知らない拡張子は添付できない。 <sub>`the_kind_of_a_picked_file_comes_from_its_extension`</sub>
- Anthropic APIへは画像を画像ブロック、PDFを文書ブロックにして、本文より前に置く。 <sub>`anthropic_gets_image_and_document_blocks_before_the_text`</sub>
- Geminiへは添付をinline_dataの部品にして、本文の部品の前に置く。 <sub>`gemini_gets_inline_data_parts`</sub>
- OpenAI互換のモデルへは画像をdata URLで渡し、PDFは何も送る前に断る。 <sub>`openai_gets_data_url_images_and_refuses_pdfs`</sub>
- Claude Code CLIへは同じ内容ブロックを持つstream-jsonのユーザーメッセージを1行で渡す。 <sub>`claude_cli_gets_one_stream_json_line`</sub>
- CLI向けの保存はファイル名を保ち、区切り文字を無害にし、同名には番号を足す。保存先のパスは本文の後ろに並ぶ。 <sub>`saving_for_a_cli_keeps_safe_unique_names`</sub>
- 選んだファイルは拡張子の種類で読み込み、貼り付けのbase64は復号する。壊れたbase64は断る。 <sub>`files_and_pasted_content_become_attachments`</sub>
- 選んだファイルの下見は名前・種類・大きさを返し、添付できないとき (種類違い・ファイルが無い) はその理由を返す。 <sub>`previewing_a_file_reports_its_kind_size_and_problems`</sub>
- 画面から届く添付はファイルのパスから読むかbase64を復号し、1件でも読めなければ発言全体を断る。 <sub>`inputs_from_the_screen_resolve_from_a_path_or_base64`</sub>


## madake CLI


### 引数解釈・ディスパッチ

- `madake --version` は、このビルドのバージョンを表示する(インストーラーに同梱したものはアプリのリリースと同じ版)。 <sub>`version_flag_shows_the_build_version`</sub>
- madake save・open・export は、相対パスをコマンドを実行したフォルダからの絶対パスにして送る。 <sub>`file_commands_send_relative_paths_as_absolute_paths`</sub>
- 既定ポートは9310で、--jsonは指定しない限り無効。 <sub>`default_port_is_9310_and_json_is_off`</sub>
- --portと--jsonはグローバルオプションで、サブコマンドの後にも書ける。 <sub>`port_and_json_are_global_options_after_subcommand`</sub>
- エクスポート種別はドキュメント表記どおりの'wire-list'を受け付ける。 <sub>`export_kind_accepts_wire_list_spelling`</sub>
- madake export pdf-book は --reports に並べた帳票をその順で送り、既定では表紙付きで依頼する。 <sub>`export_pdf_book_sends_the_requested_reports_in_order`</sub>
- --no-cover を付けると一括PDFから表紙が外れる。 <sub>`export_pdf_book_can_drop_the_cover`</sub>
- --reports を省くと、madake export pdf-book はアプリのダイアログと同じ順で、最初に選ばれている9種の帳票を付ける。 <sub>`export_pdf_book_attaches_the_default_reports`</sub>
- `madake export load-table` と `protection-table` は、保護の確認の2つの帳票を書き出す。 <sub>`export_writes_the_load_and_protection_tables`</sub>
- --reports の none を帳票名と一緒に指定すると、何も書き出さずに断る。 <sub>`export_pdf_book_refuses_none_mixed_with_reports`</sub>
- madake terminalsは図面全体の端子台を一覧し、--sheetでシートを絞れる。 <sub>`terminals_lists_blocks_and_forwards_sheet`</sub>
- madake export terminal-chart は図面全体のチャートを、拡張子.csvからCSVと判断して書き出す。 <sub>`export_terminal_chart_defaults_to_csv_for_the_whole_project`</sub>
- 出力先が.pdfなら--format無しでも帳票のPDF(図枠付き図面シート)形式になる。 <sub>`export_report_picks_pdf_from_the_extension`</sub>
- `madake export cable-list` はケーブル一覧の帳票を書き出す (既定はCSV)。 <sub>`export_cable_list_writes_the_cable_list_report`</sub>
- `madake export harness`、`mark-tubes`、`wire-cut` は製造用の3帳票を書き出す。 <sub>`export_writes_the_manufacturing_outputs`</sub>
- madake export pdf-book の --reports には、保護の確認の2帳票と製造用の3帳票も指定できる。 <sub>`export_pdf_book_binds_the_other_reports_on_request`</sub>
- `madake export panel-wiring` は盤内配線図の帳票を書き出す。 <sub>`export_panel_wiring_writes_the_panel_wiring_report`</sub>
- --formatは拡張子より優先される。 <sub>`export_report_format_option_overrides_the_extension`</sub>
- --terminalは参照記号(TB1)を受け取り、端子台一覧からentity idを引く。 <sub>`export_terminal_diagram_resolves_a_reference_designator`</sub>
- --terminalにentity idを渡した場合は一覧を引かずそのまま送る。 <sub>`export_terminal_chart_accepts_an_entity_id_directly`</sub>
- 存在しない端子台を指定した場合は、図面にある端子台の一覧を添えて中断する。 <sub>`export_reports_unknown_terminal_with_candidates`</sub>
- 図面全体が対象の帳票に--terminalを付けると拒否する。 <sub>`export_rejects_terminal_option_on_other_reports`</sub>
- 帳票は常に図面全体が対象のため、--sheetだけの指定は--terminalを案内して拒否する。 <sub>`export_rejects_sheet_only_narrowing_for_reports`</sub>
- 帳票ではない回路図の出力(svg/pdf/pdf-book)に--formatを付けると拒否する。 <sub>`export_rejects_format_option_on_schematic_exports`</sub>
- madake statusはヘルスチェックとプロジェクト概要を取得する。 <sub>`status_queries_health_and_project`</sub>
- --jsonはjq等へ渡せる整形JSONをそのまま出力する。 <sub>`json_flag_emits_raw_json`</sub>
- madake net-orderの--orderは、表示の番号を端子に直して、接続順の指定コマンドを1件送ります。 <sub>`net_order_sends_the_terminals_in_the_new_order`</sub>
- madake net-orderの--orderに一覧にない番号を指定すると、図面を編集せずにエラーになります。 <sub>`net_order_refuses_a_number_outside_the_list`</sub>
- madake connectionsは指定した絞り込みだけをAPIへ渡し、接続ごとの長さと端末処理を表示する。 <sub>`connections_forwards_the_filters_and_prints_a_table`</sub>
- madake netlistは--sheetオプションをAPIへ引き渡す。 <sub>`netlist_forwards_sheet_option`</sub>
- madake sim --case は計算ケースの名前か id を受けて id を送る。無いケースは、あるケースの名前を添えて断る。 <sub>`sim_resolves_a_case_name_to_its_id`</sub>
- madake sim は、開路のスイッチ、--set 参照記号.属性=値 の置き換え、--short の短絡ネットを1回の依頼にまとめて送る。 <sub>`sim_forwards_overrides_and_shorts`</sub>
- madake sim --operate に並べた機器は、操作する機器として送られる。 <sub>`sim_forwards_operated_devices`</sub>
- 参照記号.属性=値 の形でない --set は、正しい形の例を添えて断られ、何も送られない。 <sub>`sim_refuses_a_malformed_set`</sub>
- madake exportは種別・出力パス・シート指定をAPIへ引き渡す。 <sub>`export_forwards_kind_path_and_sheet`</sub>
- madake export dxf / kicadはDXF・KiCadのエンドポイントでシート1枚を書き出し(シート指定可)、書き出した種別の件数と出せなかったものを表示する。 <sub>`export_dxf_and_kicad_forward_to_their_endpoints`</sub>
- madake openに.dxfを渡すと/import/dxfで読み込み(--wire-layerを引き渡す)、変換結果の要約を表示する。拡張子の大文字小文字はKiCadでも区別しない。他のファイルで--wire-layerを付けるとエラー。 <sub>`open_dxf_imports_with_wire_layers`</sub>
- madake execはCommand配列のJSONファイルを読み、/commandsへ送信する。 <sub>`exec_posts_command_array_from_file`</sub>
- madake execは配列でないJSONを明確なメッセージで拒否する。 <sub>`exec_rejects_non_array_json`</sub>
- 入力ファイルが無い場合はパニックせずファイルエラーとして報告する。 <sub>`exec_reports_missing_file`</sub>
- madake renumberは既定でプロジェクト全体を1から追い番で採番する。 <sub>`renumber_defaults_to_whole_project_append_from_one`</sub>
- madake renumberは対象シート・採番方式・開始番号をそのままコマンドへ載せる。 <sub>`renumber_forwards_sheet_mode_and_start`</sub>
- madake renumberは--fixedに空白かカンマで区切って指定した線番を、変えない線番としてコマンドへ載せる。 <sub>`renumber_forwards_the_fixed_numbers`</sub>
- madake renumberは全ネットが採番済みで変更が無かったことを伝える。 <sub>`renumber_reports_when_nothing_changed`</sub>
- madake rerouteは指定が無ければシートもネット名も送らず、アプリが先頭シートの全ネットを引き直す。 <sub>`reroute_defaults_to_no_sheet_and_no_nets`</sub>
- madake rerouteは--sheetと、繰り返し指定した--netを順番どおりに送る。 <sub>`reroute_forwards_the_sheet_and_repeated_nets`</sub>
- madake reroute --json は返事をそのまま出し、通常の出力は引き直さなかったネットを理由つきで並べる。 <sub>`reroute_prints_json_or_a_human_summary`</sub>
- madake arrangeは、シートと通り道の幅を指定されたときだけ送る。 <sub>`arrange_sends_only_what_was_given`</sub>
- madake draftは依頼のJSONを読み、相対の元の図の場所を依頼のファイルの隣からの絶対パスにして送り、要約か生の返り値を出す。 <sub>`draft_sends_the_request_with_an_absolute_source_path`</sub>
- madake draftは、依頼のファイルの列にある隙間の項目をそのままアプリへ送る。 <sub>`draft_sends_the_column_spacers_on`</sub>
- madake draftは、依頼のファイルにある title_block をそのままアプリへ送る。 <sub>`draft_sends_the_title_block_on`</sub>
- madake draftは、依頼のファイルが無い・JSONでない・元の図の場所が無いときは、アプリを呼ばずに断る。 <sub>`draft_refuses_a_bad_request_file`</sub>
- madake draft-checkは絶対パスと繰り返した--ignoreの参照記号を送り、合っていれば成功で終わる。 <sub>`draft_check_sends_the_path_and_the_ignored_references`</sub>
- madake draft-checkは、合っていないと失敗 (終了コード0以外) になり、エラーに問題のピンを書いた結果を持つ。 <sub>`draft_check_fails_when_the_sheets_do_not_match`</sub>
- madake draft-checkは、つながりが合っていても札の旗が図枠からはみ出していると失敗になり、結果にシート・ネット・はみ出し量を書く。 <sub>`draft_check_fails_when_a_tag_leaves_the_frame`</sub>
- madake draftは、依頼のファイルにある planned_sheets をそのまま送る。 <sub>`draft_sends_planned_sheets`</sub>
- madake draftは、依頼のファイルにある planned_sheets の機器つきの形 (name・units・pins) を、名前だけの項目と並べたままそのまま送る。 <sub>`draft_sends_planned_sheet_objects`</sub>
- madake undoは戻す操作が無いことをユーザーに伝える。 <sub>`undo_reports_empty_history`</sub>
- madake redoは成功時に新しいドキュメントrevisionを報告する。 <sub>`redo_reports_revision`</sub>
- madake save/openは対象のファイルパスを報告する。 <sub>`save_and_open_report_path`</sub>
- madake renumberの--modeは、except-manual・new・allをそれぞれの採番方式としてコマンドへ載せる。 <sub>`renumber_accepts_the_new_mode_names`</sub>
- madake potentialsはネットごとの電位と供給元を並べ、続けて電位の食い違いを出す。 <sub>`potentials_are_listed_with_conflicts`</sub>
- madake potential-setはset_potentialコマンドを1つ送り、--clearは指定を消す内容を送る。 <sub>`potential_set_sends_the_command`</sub>
- madake wire-numberingは、型を指定すると保存済みの書式に型を反映して送り、指定が無ければ表示だけにする。 <sub>`wire_numbering_sends_the_rule`</sub>
- --jsonでは、表示する内容がないときもJSONで返す。接続のない配線はnull、既定の線番の書式は{}になる。 <sub>`json_output_stays_json_when_there_is_nothing_to_show`</sub>
- madake wire-numbersは、接続が持つ番号の接続の件数も表示する。 <sub>`wire_numbers_count_connections`</sub>
- madake wire-numbersは線番を数の順に状態と配線の本数を添えて並べ、--duplicatesは同じ文字が2つ以上あるものだけにする。 <sub>`wire_numbers_are_listed_with_states`</sub>
- madake wire-number-stateは指定した線番 (--allですべて) の状態を変え、無い線番は断る。 <sub>`wire_number_state_sends_the_chosen_ids`</sub>
- madake renumberは、付いていた番号のうち変えたものと、番号を書いたほかのシートを表示する。番号を追加しただけなら、どちらも表示しない。 <sub>`renumber_lists_the_changed_numbers`</sub>
- madake renumberは、接続ごとに採番したとき、線番を書いた配線を0本とは表示しない。 <sub>`renumber_does_not_report_zero_wires_for_connections`</sub>
- madake wire-number-stateは、選んだ件数ではなく、状態が変わった線番の件数を表示する。 <sub>`wire_number_state_counts_only_the_changed_numbers`</sub>
- --lang を省くと日本語で、--lang en はサブコマンドの前にも後にも書ける。 <sub>`lang_is_a_global_option`</sub>
- --json では、どちらの言語でもアプリへの依頼は同じで、--lang を指定してもJSONは変わらない。 <sub>`json_output_does_not_depend_on_the_language`</sub>
- --lang en では、madakeコマンド自身が出すエラーと返事が英語になる。 <sub>`own_errors_and_replies_are_in_english`</sub>

### Link APIクライアント

- 並べ直しの本文は通り道の幅があるときだけ設定を送り、幅が既定の20mmを超えれば空きの上限もその幅に広げる。 <sub>`arrange_body_widens_the_maximum_gap_for_wide_channels`</sub>
- CLIは http://127.0.0.1:<ポート>/api/v1(ループバックのみ)へ接続する。 <sub>`base_url_uses_loopback_and_api_v1`</sub>
- 言語は英語のときだけリクエストに付き、日本語ではこれまでと同じ内容を送る。 <sub>`language_is_sent_only_for_english`</sub>
- endpoint()はベースURLに相対パスを連結する。 <sub>`endpoint_appends_path`</sub>
- シート未指定のときnetlist URLにクエリは付かない。 <sub>`netlist_url_omits_query_without_sheet`</sub>
- シート指定はサーバー側と同じsheet_idクエリ名を使う。 <sub>`netlist_url_uses_sheet_id_query_name`</sub>
- 回路図の出力(svg/pdf/pdf-book)は専用ルートを持ち、帳票は共通の/export/reportへまとまる。 <sub>`export_kind_paths_match_link_api_routes`</sub>
- 帳票5種はLink APIの帳票名へ対応付き、回路図の出力は帳票ではない。 <sub>`export_kinds_map_to_the_five_reports`</sub>
- 対象を1つの端子台に絞れるのは端子台チャートと端子接続図だけ。 <sub>`only_terminal_reports_take_a_terminal_option`</sub>
- --format省略時は出力先の拡張子に従い、.pdfならPDF、それ以外はCSVになる。 <sub>`report_format_defaults_to_the_file_extension`</sub>
- Link APIへ送る出力形式の綴りは "csv" と "pdf"。 <sub>`report_format_json_names`</sub>
- 端子台一覧のURLも他のエンドポイントと同じsheet_idクエリ名を使う。 <sub>`terminals_url_uses_sheet_id_query_name`</sub>
- --terminalの値はUUID表記のときだけentity idとして扱い、それ以外は参照記号とみなす。 <sub>`uuid_shaped_values_are_recognized`</sub>
- PDF一括出力で送る帳票名の綴りは、Link API・MCPのJSON表記と同じになる。 <sub>`report_kind_json_names_match_the_link_api`</sub>
- アプリ未起動時は不可解なエラーではなく、ポート付きの明快なメッセージを出す。 <sub>`not_running_error_is_explicit`</sub>
- 書き出しは、--lang en を指定するとどの種類でも英語を頼み、指定しなければ言語を付けない。 <sub>`exports_send_the_chosen_language`</sub>

### 人間向け整形出力

- 並べ直しの要約は、ラベルでつないだかたまりと前後の大きさを書く。 <sub>`arrange_summary_lists_labels_and_size`</sub>
- 並べ直しの要約は、元の形のまま伸び縮みさせたネットを1行で書き、無ければその行は出さない。 <sub>`arrange_summary_lists_nets_kept_in_shape`</sub>
- 表示幅は全角文字を2桁として数え、表の桁揃えを正しくする。 <sub>`disp_width_counts_fullwidth_as_two`</sub>
- パディングは表示幅基準で、日本語とASCIIのセルが揃う。 <sub>`pad_uses_display_width`</sub>
- 表は最も広いセルに合わせて列を揃える。 <sub>`table_aligns_columns`</sub>
- madake statusは、開いている図面のファイルと未保存の変更があるかを表示する。 <sub>`status_shows_the_file_and_unsaved_changes`</sub>
- madake statusの出力は接続先とドキュメント(シート・要素数)を要約する。 <sub>`status_summarizes_connection_and_document`</sub>
- madake projectは各シートを要素数付きで一覧する。 <sub>`project_lists_sheets_with_entity_counts`</sub>
- madake netlistはネットの表をピン参照(K1:2形式)付きで描画する。 <sub>`netlist_renders_table_with_pin_references`</sub>
- madake netlistは、リレーの接点をシンボルのピン番号ではなく端子番号で表示する。 <sub>`netlist_prints_the_terminal_number`</sub>
- ネットが無い場合は空の表ではなく分かりやすいメッセージを出す。 <sub>`netlist_handles_empty`</sub>
- madake execは実行したコマンド数と結果のrevisionを報告する。 <sub>`exec_result_reports_revision_and_op_count`</sub>
- undo/redoの整形は「対象なし」(nullパッチ)の場合を扱う。 <sub>`history_result_handles_null_patch`</sub>
- undo/redoの整形はrevisionと変更件数を報告する。 <sub>`history_result_reports_revision`</sub>
- 保存・エクスポートのメッセージには書き出したパスが含まれる。 <sub>`saved_and_exported_report_written_path`</sub>
- 帳票の書き出しメッセージは帳票名・形式・分量(CSVは行数、PDFはページ数)を伝える。 <sub>`exported_report_reports_format_and_count`</sub>
- madake terminalsは端子台を極数・ジャンパ・シート・entity id付きで一覧する。 <sub>`terminals_lists_blocks_with_poles_and_jumpers`</sub>
- madake terminalsは多段端子台を極数で数えて段数を併記するので、4極2段の端子台が8極の端子台に見えることはない。 <sub>`terminals_shows_a_multilevel_block_as_poles_and_levels`</sub>
- 端子台が無い場合は空の表ではなく分かりやすいメッセージを出す。 <sub>`terminals_handles_empty`</sub>
- openのメッセージには読み込んだパスと結果のrevisionが含まれる。 <sub>`opened_reports_path_and_revision`</sub>
- madake open は、古い形式のファイルを変換したときの知らせを結果の下に表示する。 <sub>`opened_lists_the_conversion_notices`</sub>
- madake netlist はポートのピンを接点付き (39:U3/VBUS) で書く。 <sub>`netlist_shows_port_contacts`</sub>
- シミュレーションの要約は、電圧と電流の後に定格超過を並べ、エラー・警告・情報を別の印で示す。 <sub>`sim_summary_lists_findings`</sub>
- シミュレーションの要約は、計算していないネットと部品を「なし」とし、0V のネットは 0.00 V と示す。 <sub>`sim_summary_shows_no_value_for_uncalculated_nets`</sub>
- シミュレーションの要約は、操作した機器を並べ、そのうちコイルの通電で動いたものを示す。 <sub>`sim_summary_lists_operated_devices`</sub>
- 操作した機器がすべて手で指定したものなら、要約はコイルによる動作を書かない。 <sub>`sim_summary_omits_the_coil_note_without_coil_driven_devices`</sub>
- シミュレーションの要約の最後には、見出しを付けて、計算の前提を1行ずつ示す。 <sub>`sim_summary_lists_assumptions`</sub>
- 指摘がなく回路計算ができた図面では、問題がないことと計算済みであることを表示します。 <sub>`verify_says_no_problems_when_calculated`</sub>
- 情報の指摘は一覧に出しますが、問題には数えません。 <sub>`verify_does_not_count_notes_as_problems`</sub>
- エラーや警告があるときは件数と内容を表示し、問題がないとは表示しません。 <sub>`verify_lists_problems`</sub>
- 回路計算に失敗したときやngspiceがないときは、問題がないとは表示しません。 <sub>`verify_claims_no_pass_without_a_calculation`</sub>
- 計算するものがない図面では、電気検証を評価していない理由を表示します。 <sub>`verify_says_why_it_was_not_evaluated`</sub>
- 判定できなかった指摘があるときは、その件数を表示し、問題がないとは表示しません。 <sub>`verify_counts_unevaluated_items_instead_of_a_pass`</sub>
- エラーがあるときも、判定できなかった項目の件数を表示します。 <sub>`verify_counts_unevaluated_items_beside_errors`</sub>
- 読み取れない値は、未評価の件数ではなくエラーとして表示します。 <sub>`verify_shows_an_unreadable_value_as_an_error`</sub>
- 食い違いのあるネットは、不明ではなく不一致と表示します。 <sub>`a_conflicted_net_reads_as_mismatch`</sub>
- 交流の結果は交流の計算として表示し、部品ごとの電流、電圧、電圧降下を並べます。 <sub>`an_ac_result_lists_the_parts`</sub>
- 計算できた負荷がない交流の結果は、未評価と理由を表示します。 <sub>`an_ac_result_without_a_load_reads_as_not_evaluated`</sub>
- --lang en ではすべての要約・表・注意が英語になり、日本語は利用者が入力した名前だけになる。 <sub>`every_summary_is_in_english`</sub>
- --lang を指定しないと、要約は日本語のまま。 <sub>`every_summary_is_japanese_by_default`</sub>
- 英語の出力は、アプリと同じ用語 (Electrical check) を使い、数と単位の間を空ける。 <sub>`english_output_uses_the_terms_of_the_app`</sub>
- 英語の文の数え方は、1件は単数形、それ以外は複数形にする。 <sub>`english_counts_use_singular_and_plural`</sub>

### help

- --lang en では、コマンド全体とすべてのサブコマンドのヘルプに日本語が出ない。 <sub>`every_help_screen_has_english_text`</sub>
- 英語のコマンド定義は日本語と同じ引数を受け付け、違うのは説明の文だけになる。 <sub>`english_help_keeps_the_arguments`</sub>
- 日本語の説明があるサブコマンドとオプションには、必ず英語の説明がある。オプションを追加して訳を忘れると分かる。 <sub>`every_option_has_its_own_english_help`</sub>
- 英語の説明の文に選べる値を書くオプションでは、受け付ける値がすべて文に書いてある。 <sub>`english_help_names_every_accepted_value`</sub>
- 英語の説明も日本語と同じく、一括PDFの帳票は並べた順に付くと書く。 <sub>`english_help_says_reports_follow_the_given_order`</sub>
- --lang en か --lang=en と指定したときだけ、ヘルプが英語になる。 <sub>`help_language_is_read_before_parsing`</sub>


## フロントエンド (エディタUI)


### agentOverlay

- place_symbolのx/yからシンボル概寸の領域を作る <sub>`toolBox`</sub>
- GitHub Copilotが付ける「サーバー名-」の接頭辞でも同じ領域が光る <sub>`toolBox`</sub>
- draw_wireのpoints列のバウンディングボックスを作る <sub>`toolBox`</sub>
- execute_commands内のadd_entityを合成した領域になる <sub>`toolBox`</sub>
- 座標を持たないツールや不正なinputは領域を作らない <sub>`toolBox`</sub>
- ワイヤは頂点列のbbox、シンボルは基準点±概寸で領域を作る <sub>`entityBox`</sub>
- ジャンクション・テキスト・ネットラベルも領域を持つ <sub>`entityBox`</sub>
- 尺度1:5の盤レイアウトシートでは、文字の領域も描画と同じ5倍の大きさになる <sub>`entityBox`</sub>
- ツール開始でマージン込みの領域が表示される <sub>`AgentOverlay`</sub>
- 領域を作らないツールは無視される <sub>`AgentOverlay`</sub>
- 同一idの再通知では領域が重複しない <sub>`AgentOverlay`</sub>
- 完了していないツールの領域は残り続ける <sub>`AgentOverlay`</sub>
- 完了後HOLD_MS経過で領域は消える <sub>`AgentOverlay`</sub>
- idの無い完了通知はツール名で対応付けて畳む <sub>`AgentOverlay`</sub>
- エンティティのupsertから領域を作り、HOLD_MSで消える <sub>`AgentOverlay`</sub>
- 同一エンティティの再upsertで表示期限が延びる <sub>`AgentOverlay`</sub>
- finishAllで進行中の領域も期限切れになる <sub>`AgentOverlay`</sub>
- clearで全領域が消える <sub>`AgentOverlay`</sub>
- パルスの透明度は常に0.1〜0.25のsin波に収まる <sub>`pulseAlpha`</sub>
- 元の矩形を変更せずマージンを足す <sub>`expandBox`</sub>
- 会話の色を指定すると、その会話の編集領域はその色で描かれる <sub>`並列エージェント: 会話ごとの色`</sub>
- 色を指定しない編集領域は既定色(会話1本目の色)になる <sub>`並列エージェント: 会話ごとの色`</sub>
- 同時に走る2会話の編集領域は、それぞれの色を保ったまま並ぶ <sub>`並列エージェント: 会話ごとの色`</sub>
- 会話の色は開始順(0始まり)で決まり、5本目からは先頭の色へ戻る <sub>`並列エージェント: 会話ごとの色`</sub>
- 表示中のシート以外の編集は拾わない(案ごとに別シートを整える整えバリアントで、他の案の編集が表示中のシートへ幽霊のように出るのを防ぐ) <sub>`patchOverlayTargets`</sub>
- 走っている会話が1本だけならその会話の色、2本以上あってどの会話の編集か分からなければ既定色 <sub>`patchOverlayTargets`</sub>
- 表示中のシートが整え案の複製なら、並列に何本走っていてもその案の会話色で描く(どの会話の編集かがシートで分かるため) <sub>`patchOverlayTargets`</sub>

### annotationText

- 注記文字高を設定していないシートは既定の2.0mmで、注記の大きさはこれまでと変わらない <sub>`annotationText`</sub>
- 注記文字高1.4mmのシートでは、注記の層がまとめて0.7倍の大きさになる <sub>`annotationText`</sub>
- 壊れた値 (0・負・数値でない) が入っていても既定に落ちるので、図面が消えることはない <sub>`annotationText`</sub>
- 設定できる注記文字高は1.0〜3.5mmで、その外はエンジンが受け付けない <sub>`annotationText`</sub>

### blockEditor

- 新しいブロックの下書きは左右に1本ずつピンがあり、番号は1と2で外形は自動 <sub>`block pin table draft`</sub>
- ピンを追加すると、いま使っている一番大きい番号の次の番号が振られる <sub>`block pin table draft`</sub>
- 番号が数字でないピンばかりのときは、ピンの本数+1を新しい番号にする <sub>`block pin table draft`</sub>
- ピンを削除すると、その行だけが表から消える <sub>`block pin table draft`</sub>
- ピンを上下に動かすと隣の行と入れ替わり、端の行はそれ以上動かない <sub>`block pin table draft`</sub>
- 配置に使う属性はピンのある辺だけを書き、ピン名が空の行は番号だけを書く <sub>`block attributes built from the draft`</sub>
- 番号もピン名も空の行は書き出さない(表の空行はピンにならない) <sub>`block attributes built from the draft`</sub>
- 外形を手動にしたときだけ、寸法が属性に書かれる <sub>`block attributes built from the draft`</sub>
- 配置済みブロックの属性を読み戻すと、同じピン表と外形の下書きに戻る <sub>`block attributes built from the draft`</sub>
- 読めない属性のブロックは空のピン表として開く(その場で作り直せる) <sub>`block attributes built from the draft`</sub>
- 外形が自動のときの寸法はピンの数で決まり、5mm刻みに丸められる <sub>`block attributes built from the draft`</sub>
- 手動の外形でも、左右のまとまりの名前が同じ行に並んで広がった幅を表示する (44 の 20 x 20 指定はプレビューと同じ幅になる) <sub>`block attributes built from the draft`</sub>
- プレビューは実際に描かれるシンボル定義そのもの(ピンの数だけ接続点がある) <sub>`block attributes built from the draft`</sub>
- 正しく埋めたピン表には指摘が出ない <sub>`checks on the pin table`</sub>
- 同じ辺に同じピン番号が2つあると指摘される <sub>`checks on the pin table`</sub>
- 向かい合う辺に1回ずつ (名前が同じ) なら貫通ピンとして指摘されない <sub>`checks on the pin table`</sub>
- 隣り合う辺に同じ番号を置いたとき、貫通ピンの組が3本になったときは重複として指摘される <sub>`checks on the pin table`</sub>
- 貫通ピンの両側で名前が違うと指摘される <sub>`checks on the pin table`</sub>
- 貫通ピンに接点やコネクタの絵を付けると指摘される <sub>`checks on the pin table`</sub>
- ピン名があって番号が空の行は、名前が鍵の番号なしのピンとして通る <sub>`checks on the pin table`</sub>
- 番号もピン名も空で接点だけある行は指摘される <sub>`checks on the pin table`</sub>
- 番号なしのピンの名前が他のピンの鍵と重なると、貫通ピンにはならず重複と指摘される <sub>`checks on the pin table`</sub>
- 番号なしのピンの名前が番号付きのピンの名前と同じなら重複と指摘される (保存すると断られる組み合わせ) <sub>`checks on the pin table`</sub>
- 手動の外形がピンの並びより小さいと指摘される(必要な寸法つき) <sub>`checks on the pin table`</sub>
- ピンが多すぎる(200本超)ブロックは指摘される <sub>`checks on the pin table`</sub>
- 配線が接続点に届いているピンは「配線済み」として拾われる <sub>`pins that are already wired`</sub>
- 回転して置いたブロックでも、回転後の接続点で配線済みかを見る <sub>`pins that are already wired`</sub>
- 配線が1本も届いていないブロックには配線済みピンが無い <sub>`pins that are already wired`</sub>
- 配線済みのピンを消す・番号を変えると、そのピンが「接続が外れる」として挙がる <sub>`pins that are already wired`</sub>
- 配線済みのピンをそのまま残す編集では警告は出ない <sub>`pins that are already wired`</sub>
- 貫通ピンは配線のある側ごとに辺つきで挙がり、両側に配線があって片側の行を消すと接続が外れるピンとして1回だけ警告される <sub>`pins that are already wired`</sub>
- 貫通ピンの片側だけに配線があるとき、その側の行を消す・番号を変えると警告され、配線の無い側の行を消しても警告されない <sub>`pins that are already wired`</sub>
- 接点はカンマ (半角・読点・全角) で区切り、前後の空白を落として空のものを捨てる <sub>`pins that are already wired`</sub>
- 接点を書いた行は block_pins に contacts として入り、読み戻すとカンマ区切りの文字に戻る。接点の無い行の書き出しは今までと同じ <sub>`pins that are already wired`</sub>
- 接点が1つだけ・同じ接点が2つ・32を超える行は指摘になる <sub>`pins that are already wired`</sub>
- コネクタとまとめ名を書いた行は block_pins に connector / connector_ref として入り、読み戻すと同じ属性に戻る <sub>`connector columns`</sub>
- コネクタだけを選んだ行も書き出す行として数える (番号が空なら指摘が出る) <sub>`connector columns`</sub>
- 端子台・JST 以外のまとめ名と、2つのコネクタに分かれたまとめ名は指摘になる <sub>`connector columns`</sub>
- 空白だけのまとめ名は書き出さず、指摘にもならない <sub>`connector columns`</sub>
- 2.5mm間隔・番号内側のブロックを編集して書き戻しても、2つの属性は残る <sub>`block pin pitch and number placement in the editor`</sub>
- 属性の無いブロックを編集して書き戻しても、2つの属性は増えない <sub>`block pin pitch and number placement in the editor`</sub>
- 2.5mm間隔のブロックでピンが収まらないとき、必要な大きさは2.5mm間隔の規則で出る (左に3本なら高さ10mm) <sub>`block pin pitch and number placement in the editor`</sub>
- 2.5mm間隔の下書きのプレビューは、配置後に描かれるシンボルと同じ (左2本・大きさ自動) <sub>`block pin pitch and number placement in the editor`</sub>
- 2.5mm間隔のブロックでピンにコネクタの絵を付けると指摘される (間隔が5mmのブロックでは指摘されない) <sub>`connector pictures on a fine block and size snapping`</sub>
- 番号を内側に描くブロックでピンにコネクタの絵を付けると、5mm間隔でも指摘される (番号が外側のブロックでは指摘されない) <sub>`connector pictures on a fine block and size snapping`</sub>
- 2.5mm間隔のブロックの大きさは2.5mm刻みに丸められ、5mm未満にはならない <sub>`connector pictures on a fine block and size snapping`</sub>
- 5mm間隔のブロックの大きさは5mm刻みに丸められ、5mm未満にはならない <sub>`connector pictures on a fine block and size snapping`</sub>
- リード線なし・参照記号を中に書くブロックを編集して書き戻しても、2つの属性は残り、プレビューも同じ形で描く。属性の無いブロックには増えない <sub>`leadless and caption attributes in the editor draft`</sub>
- すき間・見出しの行と番号なしのピンは、開いて保存し直しても属性の JSON が1文字も変わらない <sub>`spacer and caption rows, unnumbered pins and the text size in the editor`</sub>
- すき間・見出しの行も並べ替えと削除ができ、行数や文字を書き換えられる (行は消えず、ピンの指摘も出ない) <sub>`spacer and caption rows, unnumbered pins and the text size in the editor`</sub>
- すき間の行数が範囲外・見出しが空・行が多すぎるときは指摘される <sub>`spacer and caption rows, unnumbered pins and the text size in the editor`</sub>
- すき間は箱の大きさに数えるので、手動の外形が小さいと指摘され、プレビューは配置後と同じ形になる <sub>`spacer and caption rows, unnumbered pins and the text size in the editor`</sub>
- ピンの数・次の番号にすき間と見出しの行は数えない <sub>`spacer and caption rows, unnumbered pins and the text size in the editor`</sub>
- 番号なしのピンに配線があれば名前で鍵が決まるので、名前が変わると「接続が外れる」警告になり、残れば出ない <sub>`spacer and caption rows, unnumbered pins and the text size in the editor`</sub>
- 読めない属性でも block_pin_text は範囲内なら残る。範囲外の値は下書きに持たない <sub>`spacer and caption rows, unnumbered pins and the text size in the editor`</sub>
- 部品挿入で「ブロック(汎用)」を選ぶと、左右1本ずつのピン表が開く <sub>`starting a new block from the insert dialog`</sub>
- 編集したピン表はそのまま配置に使う属性になる(配置後もこの形で描かれる) <sub>`starting a new block from the insert dialog`</sub>
- 「手動」に切り替えると、そのときの自動寸法が編集できる初期値として入る <sub>`starting a new block from the insert dialog`</sub>
- 同じ辺でピン番号が重なっているあいだは配置できない(指摘が出る) <sub>`starting a new block from the insert dialog`</sub>
- プロパティの「ピン表を編集…」は、そのブロックのピン表を読み込んで開く <sub>`editing a block that is already on the drawing`</sub>
- 適用するとupdate_entityコマンドが1回だけ実行され、参照記号・型番・位置は変わらない <sub>`editing a block that is already on the drawing`</sub>
- すき間・見出しの行・番号なしのピン・文字の高さを持つブロックは、ピンを足して適用しても、それらの行と属性が残る <sub>`editing a block that is already on the drawing`</sub>
- ブロック以外の属性(定格など)は編集しても残る <sub>`editing a block that is already on the drawing`</sub>
- 2.5mm間隔のブロックにコネクタの絵を付けると、適用できなくなる <sub>`editing a block that is already on the drawing`</sub>
- 番号を内側に描くブロックにコネクタの絵を付けると、5mm間隔でも適用できなくなる <sub>`editing a block that is already on the drawing`</sub>
- 2.5mm間隔・番号内側のブロックを編集して適用しても、2つの属性は残り、間隔は2.5mmと読まれる <sub>`editing a block that is already on the drawing`</sub>
- 外形を自動へ戻して適用すると、手動寸法の属性が消える <sub>`editing a block that is already on the drawing`</sub>
- 何も変えずに適用したときはコマンドを送らない(履歴を汚さない) <sub>`editing a block that is already on the drawing`</sub>
- 閉じると下書きを捨てる(図面は変わらない) <sub>`editing a block that is already on the drawing`</sub>
- 配線済みのピンの番号を変えると「接続が外れる」警告が出る <sub>`warning about wired pins`</sub>
- 配線済みのピンを消しても同じ警告が出る <sub>`warning about wired pins`</sub>
- 配線されていないピンを消しても警告は出ない <sub>`warning about wired pins`</sub>
- 警告が出ていても適用はできる(承知のうえで直せる) <sub>`warning about wired pins`</sub>
- コネクタを「なし」かまとめない種類に変えるとまとめ名は消え、端子台・JST のあいだで変えるだけなら残る <sub>`connector columns in the pin table`</sub>

### cable

- ケーブルの注記は参照記号・型番・芯数×線径・長さの順に並び、空の項は飛ばす (Rust側と同じ) <sub>`多芯ケーブル`</sub>
- シールドの楕円は定義線の中点を中心に、定義線より少し長く囲む <sub>`多芯ケーブル`</sub>
- 新しいケーブルの参照記号は、シート上のケーブルとハーネスのW番号の続きになる <sub>`多芯ケーブル`</sub>
- ほかのシートのケーブルで使っているW番号は、次の参照記号に使わない <sub>`多芯ケーブル`</sub>
- 定義線のドラッグは、芯数0 (横切った本数にする) のadd_cableコマンドになり、クリックしただけでは何も作らない <sub>`多芯ケーブル`</sub>
- 定義線の近くをクリックするとケーブルを掴める <sub>`多芯ケーブル`</sub>
- isCable は区間の有無にかかわらずケーブル (cable と run_cable) を見分け、cablePoints は定義線と区間の点を両方返す <sub>`多芯ケーブル`</sub>
- 芯の行き先がピンなら「参照記号.ピン」(部品が消えていれば「?.ピン」)、分岐の配線ならnull <sub>`多芯ケーブル`</sub>
- 芯の行き先の部品がほかのシートにあるときは、そのシートの部品の参照記号で表示する (配置比較用の複製は探さない) <sub>`多芯ケーブル`</sub>
- 芯の行き先がリレーの接点なら、ピン番号ではなく端子番号で表示する <sub>`多芯ケーブル`</sub>
- 区間ケーブルの印は区間のいちばん長い線分の中点を通る45度の斜線で、芯数の文字・注記・シールドの楕円もそこを基準にする (Rust側と同じ) <sub>`多芯ケーブル`</sub>
- 部品に着く端は着いたピンの先を結ぶ棒、分岐の端は区間の端から各芯の配線の端への扇になる <sub>`多芯ケーブル`</sub>
- 区間ケーブルは区間の線の近くをクリックすると掴める <sub>`多芯ケーブル`</sub>
- 区間の片側の芯が全部1つのポートのピンに着くと、その側には横棒を描かない (Rust の run_bars と同じ) <sub>`多芯ケーブル`</sub>
- 芯の端がコネクタ接点を指すときは、極の番号で接点のピンを探す (定義のピン番号 1 ではない) <sub>`pinEndPosition`</sub>
- 極の無い接点は、これまでどおりピン 1 で探せる <sub>`pinEndPosition`</sub>

### caption

- caption_layout の無い (または空の) シンボルには置き場所の指定が無い <sub>`caption layout`</sub>
- 行の指定は、配置点からのずれ・文字サイズ・寄せ・非表示を持つ。省いたものは既定になる (ずれ0、いつもの大きさ、中央寄せ、表示) <sub>`caption layout`</sub>
- 壊れた JSON・知らないキー・0.5〜20mm の外の文字サイズ・数でないずれは断り、メッセージに属性名を出す。描画は壊れた属性を無いものとして扱う <sub>`caption layout`</sub>

### deviceTag

- 参照記号だけの形式では参照記号、機能と位置を付ける形式では入力した項目を付けた表示になる <sub>`device tag`</sub>
- 記号付きの参照記号は機能、位置、参照記号に分けて読み、記号の無い文字は参照記号にする <sub>`device tag`</sub>
- 日本の慣用では電磁接触器がMC、補助リレーがCR、配線用遮断器がMCCB、表示灯がPLになる <sub>`device tag`</sub>
- 日本の慣用ではタイマがTLR、サーマルリレーがTHRになり、電磁弁はどちらもSV <sub>`device tag`</sub>
- 参照記号だけでは区別できない組は、機能と位置を付けた表示で返す <sub>`device tag`</sub>
- 区別できないデバイスがあるときだけ、参照記号の文字でまとめる処理が読む図面の参照記号を機能と位置付きにする <sub>`device tag`</sub>
- 計算ケースの右クリックメニューは、同じ参照記号の2台のうち、右クリックした1台だけを指す <sub>`device tag`</sub>
- ケーブルの芯の行き先は、同じ参照記号の部品が2つあると位置を付けて示す <sub>`device tag`</sub>
- 盤の銘板の説明は、同じ参照記号でも位置ごとの部品の説明になる <sub>`device tag`</sub>
- 参照記号が同じで位置の違うコネクタが2つあっても、嵌合の破線は指定した位置の相手へ引く <sub>`device tag`</sub>

### deviceTree

- 展開中のデバイスは、見出しの下に機能の行が続く <sub>`デバイスツリーの整形`</sub>
- 折りたたんだデバイスは見出しだけになり、他のデバイスの展開には影響しない <sub>`デバイスツリーの整形`</sub>
- デバイスの並びも機能の並びもRust側が決めた順のまま変えない <sub>`デバイスツリーの整形`</sub>
- 空のプロジェクトのツリーは1行も出ない <sub>`デバイスツリーの整形`</sub>
- 多段端子台は端子の数ではなく「何極何段」で呼ぶ <sub>`見出しの文言`</sub>
- リレーは種別と型番で呼ぶ(型番が無ければ種別だけ) <sub>`見出しの文言`</sub>
- 端子台は極数つきで呼ぶ <sub>`見出しの文言`</sub>
- その他の部品はシンボルの名前で呼び、UI言語に合わせて英語名と日本語名を使い分ける <sub>`見出しの文言`</sub>
- 機能の行の名前と所在バッジは「接点 13-14」「/2.B3」の形になる <sub>`見出しの文言`</sub>
- 機能の行をクリックすると、その機能のシートへ切り替えてエンティティを選ぶ <sub>`ツリーからの操作`</sub>
- デバイスの削除は、その参照記号の全機能のエンティティを重複なく消す <sub>`ツリーからの操作`</sub>
- 未配置の接点は、配置済みの機能の後ろに1行ずつ続く <sub>`未配置機能 (予約接点)`</sub>
- 折りたたんだデバイスは未配置行も出さない <sub>`未配置機能 (予約接点)`</sub>
- 絞り込み「未配置あり」は未配置機能のあるデバイスだけ、「配置済み」は未配置機能の無いデバイスだけを出す <sub>`未配置機能 (予約接点)`</sub>
- 未配置行の名前は接点の種別と端子番号で読める (例「接点 23-24 NO」) <sub>`未配置機能 (予約接点)`</sub>

### drawingLang

- 表示言語が日本語なら、図枠の見出しと線色の名前は日本語のままです。 <sub>`drawing language`</sub>
- 英語では、同梱の図枠の見出し、線色の名前、凡例の列見出しを英語で描きます。 <sub>`drawing language`</sub>
- 利用者が作った図枠の文字と、対訳のない語は、英語でも変えません。 <sub>`drawing language`</sub>
- 利用者が入力した線色は、固定の語 (青、記号、他) と同じ文字でも訳しません。 <sub>`drawing language`</sub>
- 英語の凡例では、標準の線色はどの行でも英語の名前で、利用者が入力した線色は入力のまま表示します。 <sub>`drawing language`</sub>
- 画面の図面で使う対訳は、SVG、PDF、DXFの出力で使う対訳と同じです。 <sub>`drawing language`</sub>
- 帳票の英語の題名は、［帳票の生成］の画面に表示する帳票名と同じです。 <sub>`drawing language`</sub>
- 図面を描く画面とプレビューは、表示言語を変えると描き直します。 <sub>`drawing language`</sub>

### dynamicSymbol

- connector_2pは旧静的定義と同一のピン座標を持つ <sub>`dynamicSymbol`</sub>
- terminal_block_3pは3端子×左右2接続点で、中央揃え・2.5mmグリッド上にある <sub>`dynamicSymbol`</sub>
- PLC入力モジュールは点数ぶんの接続点が左側に5mmピッチで並ぶ縦長の箱になる <sub>`dynamicSymbol`</sub>
- PLCモジュールには入力用と出力用があり、名前で見分けられる <sub>`dynamicSymbol`</sub>
- 不正な動的IDはnullになる <sub>`dynamicSymbol`</sub>
- PLCモジュールのシンボルは1〜64点までで、その外の点数は存在しない <sub>`dynamicSymbol`</sub>
- PLCモジュールの分割片 plc_di_{n}p_s{start} は点番号を開始点から振り、形は同じ点数のモジュールと同じ (Rust側と一致) <sub>`dynamicSymbol`</sub>
- 多段端子台(4極2段)は段記号付きのピン番号(1a,1b,…4b)を持ち、1端子=左右2接続点になる <sub>`dynamicSymbol`</sub>
- 多段端子台は段ごとに1列の端子が横に並び、同じ極の端子(1aと1b)は同じ行に載る(Rust側と同じ座標) <sub>`dynamicSymbol`</sub>
- 多段端子台の接続点はすべて2.5mmグリッド上にあり、別の端子どうしが同じ点を共有しない (段数1は`_1l`という別名idを作らないので対象外) <sub>`dynamicSymbol`</sub>
- 段数が0や4(1〜3の範囲外)の端子台は、極数が範囲外のときと同様にnullになる <sub>`dynamicSymbol`</sub>
- `terminal_block_8p_1l`は`terminal_block_8p`の別名として受け付けずnullになる (Task 3。単段端子台のsymbol_idの綴りは1通りだけ、Rust側resolve_symbolと同じ規則) <sub>`dynamicSymbol`</sub>
- 単段の端子台id(terminal_block_{n}p)は多段対応の追加後も数字だけのピン番号のままで、既存プロジェクトとの互換を保つ <sub>`dynamicSymbol`</sub>
- コネクタ接点のピンの鍵は、値 (極の番号) の前後の空白を除いたもの <sub>`throughPinKey`</sub>
- 値が空 (空白だけ) の接点は、これまでどおり定義のピン番号 1 のまま <sub>`throughPinKey`</sub>
- 貫通でないシンボルは、値があってもピン番号そのまま <sub>`throughPinKey`</sub>
- 静的定義を優先し、無ければ動的生成にフォールバックする <sub>`resolveSymbolDef`</sub>
- ブロックのピンは箱の左右に5mmピッチ・2.5mmグリッド上で中央揃えに並ぶ(Rust側と同じ座標) <sub>`blockSymbol`</sub>
- ピン番号は外形の外側に、ピン名は内側に描かれる <sub>`blockSymbol`</sub>
- 外形はピン数とピン名の長さから自動で決まり、必ず5mm刻みになる <sub>`blockSymbol`</sub>
- 外形寸法を明示すると5mm刻みへ切り上げられる <sub>`blockSymbol`</sub>
- 番号の重複・空番号・小さすぎる寸法・壊れたピン表はエラーになる(黙って描かない) <sub>`blockSymbol`</sub>
- ピン表の無いブロックは最小サイズの空の箱になる <sub>`blockSymbol`</sub>
- 配置済みブロックの定義はインスタンスの属性から作られる(同じidでも中身が違う) <sub>`resolveInstanceDef`</sub>
- 属性が壊れているブロックは描かれない(undefinedになる) <sub>`resolveInstanceDef`</sub>
- ピングループ括弧はシンボルと一緒に描かれるので、参照記号・型番の位置決めに使う外形にはその箱も入る (Rust側 svg::symbol_bounds とparity) <sub>`symbolBounds`</sub>
- 端子番号を採番したあとでも、ピングループの箱は外形に入ったままになる (範囲は表示番号と突き合わせられるため。Rust側 pin_group_paper_boxes とparity) <sub>`symbolBounds`</sub>
- 実機ブロック表示のコイルは、ピングループの属性を持っていても括弧のための余白を取らない (そこには括弧を描かないため。Rust側 a_device_block_coil_reserves_no_room_for_brackets_it_never_draws とparity) <sub>`symbolBounds`</sub>
- 回転しても同じで、90度回すと括弧は上に出るので外形は上へ広がる (回転したシンボルで参照記号が括弧の文字に重ならない) <sub>`symbolBounds`</sub>
- ピングループの部品どうし (括弧と、折り返したキャプションの各行) は全ての回転・ミラーで決して重ならない (Rust側 svg_pin_group_pieces_never_overlap_each_other_at_any_rotation とparity) <sub>`captionLineAnchors`</sub>
- 文字はシンボルを回しても横書きのままなので、キャプションの行は用紙の上で必ず縦に積まれる (同じ中心線に並び、順に下へ下がる。Rust側 svg_pin_group_caption_lines_stack_downwards_on_paper とparity) <sub>`captionLineAnchors`</sub>
- ブロックのピンの接点は Rust と同じく空白を落として PinDef に入り、1つだけの接点や重なる接点は同じ理由で断る <sub>`captionLineAnchors`</sub>
- ピンはコネクタの形を接点と一緒に持て、null は書かなかったのと同じ。知らない種類は Rust と同じく壊れた JSON として断る <sub>`blockSymbol connectors`</sub>
- コネクタの名前の誤りは Rust と同じ文で断り (空・コネクタなし・まとめない種類・2つのまとまり)、名前の無いコネクタは繰り返してよい <sub>`blockSymbol connectors`</sub>
- golden ファイルの全例 (全種類×全辺・AOGU の機器・コネクタの無いブロック) で、TS は Rust と同じプリミティブとピンを返す <sub>`connector golden (Rust twin)`</sub>
- 左右にまとまりの名前があるときは、同じ行の2つの名前が文字の間隔 (1mm) を空けて収まる幅になる (44 の 20 x 20 指定は広がる) <sub>`block captions and group names (Rust twin)`</sub>
- まとまりの名前が片側だけ、またはもう収まっている箱は指定の大きさのまま <sub>`block captions and group names (Rust twin)`</sub>
- 参照記号・型番は文字の箱まで含めた上端の上、機能ラベルは下端の下に置く (回転・ミラーでも。Rust の captions_clear_everything_the_pins_draw と同じ) <sub>`block captions and group names (Rust twin)`</sub>
- 外形が自動で上辺にピンの無いブロックと普通のシンボルの参照記号・型番の位置は今までと同じ <sub>`block captions and group names (Rust twin)`</sub>
- 最小の高さを指定したブロックは最初の左右のピン番号が外形の上端から 0.5 mm はみ出すので、上辺にピンが無くても参照記号・型番は 0.5 mm 上がる (Rust の captions_of_a_minimum_height_block_clear_the_side_pin_numbers と同じ) <sub>`block captions and group names (Rust twin)`</sub>
- 描かれた上辺にピンのあるブロックは、参照記号・型番を外形の左上の角 (左辺の 1.0 mm 左・型番の箱の下端が上辺の 1.0 mm 以上上) に右揃えで置き、ブロックが描くものと重ならない。それ以外は今まで通り (Rust の captions_of_a_block_with_top_pins_sit_at_the_top_left_corner と同じ) <sub>`block captions and group names (Rust twin)`</sub>
- 参照記号・型番が動くのはブロックだけ。普通のシンボルは今まで通り中央揃え (Rust の captions_of_a_plain_symbol_keep_the_centred_anchor と同じ) <sub>`block captions and group names (Rust twin)`</sub>
- 上辺と左辺に1本ずつピンのあるブロックは、手で書いた表のとおりに角へ置く (Rust の corner_placement_follows_the_rotation_table と同じ) <sub>`block captions and group names (Rust twin)`</sub>
- 外形の左上の角の外に描かれたもの (手で足した文字) があると、角の参照記号・型番はその上まで上がり、重ならない (Rust の corner_captions_rise_above_a_drawing_at_the_corner と同じ) <sub>`block captions and group names (Rust twin)`</sub>
- golden ファイルの全例 (2.5mm間隔・番号内側) で、TS は Rust と同じプリミティブ・ピン・属性の置き場所を返す <sub>`fine pitch blocks (Rust twin)`</sub>
- block_pitch は "5" と "2.5" だけ、block_numbers は "outside" と "inside" だけを受け付ける <sub>`fine pitch blocks (Rust twin)`</sub>
- 間隔と番号の属性の誤りは Rust と同じ文言で断る <sub>`fine pitch blocks (Rust twin)`</sub>
- 2.5mm間隔のブロックで、ピンが2本の辺に高さ5mmは小さすぎ、必要な大きさ 5x7.5 をメッセージに出す <sub>`fine pitch blocks (Rust twin)`</sub>
- 2.5mmの倍数でない2.5mm間隔の block_size は先に切り上げてから確かめる: 左に3本で5×6mmは5×7.5mmになり、5×10mm要るので断る <sub>`fine pitch blocks (Rust twin)`</sub>
- 2.5mm間隔のブロックは、コネクタの絵を持つピンを断る <sub>`fine pitch blocks (Rust twin)`</sub>
- 番号を内側に描くブロックは、5mm間隔でも、コネクタの絵を持つピンを Rust と同じ文言で断る (番号が外側なら使える) <sub>`fine pitch blocks (Rust twin)`</sub>
- 2.5mm間隔の大きさは2.5mm刻みに切り上げ、5mm間隔は今までどおり5mm刻み <sub>`fine pitch blocks (Rust twin)`</sub>
- 幅も高さも2.5mmの奇数倍の2.5mm間隔ブロックでは、外形・ピン・文字の置き場所が1.25mmずれ、blockOutline は描かれた長方形と同じ <sub>`fine pitch blocks (Rust twin)`</sub>
- ピンも属性も無い5mm間隔のブロックは、これまでどおり原点中心で、文字の置き場所もずれない <sub>`fine pitch blocks (Rust twin)`</sub>
- 幅も高さも2.5mmの奇数倍で上辺にピンのある2.5mm間隔のブロックでは、左上の角の参照記号・型番は、グリッドへずらして描いた外形の左辺の1.0mm左・上辺の位置から始まる (Rust の corner_captions_of_a_fine_block_follow_the_shifted_outline と同じ) <sub>`fine pitch blocks (Rust twin)`</sub>
- 上辺にピンが無く幅も高さも2.5mmの奇数倍の2.5mm間隔のブロックでは、参照記号・型番は回転・ミラーの後の描かれた外形の中央にそろい、5mm間隔のブロックは配置点ちょうどのまま (Rust の centred_captions_of_a_fine_block_follow_the_shifted_outline と同じ数) <sub>`fine pitch blocks (Rust twin)`</sub>
- 同じピン番号を左と右、または上と下に1回ずつ置ける。辺ごとにピンが1本ずつできる <sub>`feed-through block pins (Rust twin)`</sub>
- 同じ辺に2回・隣り合う辺・3回置いた同じ番号は、これまでどおり断られる <sub>`feed-through block pins (Rust twin)`</sub>
- 貫通ピンの両側は同じ名前 (前後の空白は無視、両方空なら同じ) <sub>`feed-through block pins (Rust twin)`</sub>
- 貫通ピンには、どちらの辺にも接点やコネクタの絵を付けられない <sub>`feed-through block pins (Rust twin)`</sub>
- 2.5mm間隔で番号を内側に書くブロックでも貫通ピンの組を置け、4本のピンは2.5mmのグリッドに乗る <sub>`feed-through block pins (Rust twin)`</sub>
- 番号を内側に描くとき、同じ高さで向かい合う貫通ピンの組は番号を左右の辺の中央に1つだけ描くので、幅5mmの箱に収まる <sub>`feed-through block pins (Rust twin)`</sub>
- 番号を内側に描く上下の貫通ピンの組は、番号を上下の辺の中央に1つだけ描く <sub>`feed-through block pins (Rust twin)`</sub>
- 番号を内側に描くとき、貫通ピンの番号を1つにまとめるのは交わる辺にピンが無いときだけ。あるときは各ピンが番号を描き、番号どうしは重ならない <sub>`feed-through block pins (Rust twin)`</sub>
- 番号を外側に描くときは、貫通ピンも各辺のリードの上に番号を描く (2組で4つ) <sub>`feed-through block pins (Rust twin)`</sub>
- block_caption は "above" と "inside" だけを受け付ける。属性の無いブロックは上に書く <sub>`block caption place (Rust twin)`</sub>
- block_caption が "inside" のブロックは、参照記号と型番を箱の中央に置く。2行のまとまりの中心が箱の中心の高さになる。属性が無ければ箱の上のまま <sub>`block caption place (Rust twin)`</sub>
- 参照記号だけ、または型番だけのとき、中に書く1行は箱の中央の高さにそろう <sub>`block caption place (Rust twin)`</sub>
- block_caption はブロック自身の絵を変えない: 図形とピンは属性の有無で同じ <sub>`block caption place (Rust twin)`</sub>
- block_leads が "none" のブロックは、ピンを外形の辺の上に置き、リード線を描かない。外形と番号はリード線ありと同じ <sub>`leadless blocks (Rust twin)`</sub>
- block_leads は "lead" と "none" だけを受け付け、"none" は番号を内側に描くブロックでなければ断る <sub>`leadless blocks (Rust twin)`</sub>
- 番号の無いピンは名前を鍵にし、外には何も書かず、名前は内側に書く <sub>`block pin rows and text size (Rust twin)`</sub>
- 番号なしで名前が同じ2本・番号なしの名前が別のピンの番号と同じ・番号も名前も無いピンは Rust と同じ文言で断る <sub>`block pin rows and text size (Rust twin)`</sub>
- 番号の無いピンの名前が番号付きのピンの名前と同じなら (どの辺でも、どちらが先でも) Rust と同じ文言で断る。番号付きどうしは同じ名前でよい <sub>`block pin rows and text size (Rust twin)`</sub>
- すき間の行は前後のピンを行数だけ離し、箱の高さにも数える <sub>`block pin rows and text size (Rust twin)`</sub>
- すき間は1〜20行で他の項目を混ぜず、行数の合計にも上限がある。文言は Rust と同じ <sub>`block pin rows and text size (Rust twin)`</sub>
- 見出しの行は1行を使って箱の中に太字で書き、ピンにならない。左辺は左寄せ、右辺は右寄せ <sub>`block pin rows and text size (Rust twin)`</sub>
- block_pin_text は文字の高さを変え、1.5〜5.0mm 以外は Rust と同じ文言で断る <sub>`block pin rows and text size (Rust twin)`</sub>
- block_number_align が "edge" なら、外の番号は外形の辺から0.5mm外で終わり、箱から離れる向きへ伸びる (左右とも)。上下の番号は変わらない <sub>`block pin rows and text size (Rust twin)`</sub>
- block_number_align が無い・"edge" 以外のときは、今までと全く同じ絵になり、断りもしない <sub>`block pin rows and text size (Rust twin)`</sub>
- 2mm を明示しても今までと同じ絵になる (属性を使わないブロックは変わらない) <sub>`block pin rows and text size (Rust twin)`</sub>
- 日本語の画面では、シンボルの日本語名を表示する <sub>`symbolDisplayName`</sub>
- 日本語以外の画面では、シンボルの英語名を表示する <sub>`symbolDisplayName`</sub>
- 日本語名が無いシンボルは、日本語の画面でも英語名を表示する <sub>`symbolDisplayName`</sub>
- 定義が見つからないシンボルや名前の無いシンボルは、内部のidを表示せず、名前なしとして扱う <sub>`symbolDisplayName`</sub>
- 極数で形が決まる端子台も、idではなく名前を表示する <sub>`symbolDisplayName`</sub>

### frameEditor

- 図枠エディタは用紙座標で見せ、表題欄の左上角からの相対座標で保存する (A3の既定図枠なら表題欄は(290,255)) <sub>`frame editor geometry`</sub>
- 線ツールは表題欄の罫線を1本足し、元のテンプレートは変えない <sub>`frame editor geometry`</sub>
- 長さ0の線や幅0の矩形は何も足さない <sub>`frame editor geometry`</sub>
- 矩形ツールは対角の2点から4本の罫線を足す (どちら向きに引いても同じ) <sub>`frame editor geometry`</sub>
- Shiftの水平/垂直拘束は、変化の大きいほうの軸だけを残す <sub>`frame editor geometry`</sub>
- 文字ツールは固定文字のセル、プレースホルダツールはバインドのセルを足す <sub>`frame editor geometry`</sub>
- 表題欄セルツールは大きさ付きのバインドセルと外周の罫線4本を足す <sub>`frame editor geometry`</sub>
- ロゴ枠ツールは矩形をロゴ枠にし、もう一度引けば置き換わる <sub>`frame editor geometry`</sub>
- クリックは罫線の上なら罫線、セルの中ならセルを拾い、何も無い所ではnull <sub>`frame editor selection and editing`</sub>
- 移動は要素を(dx,dy)だけずらし、消去は要素を取り除く <sub>`frame editor selection and editing`</sub>
- セルに固定文字を入れるとバインドは消え、バインドを入れると固定文字は消える <sub>`frame editor selection and editing`</sub>
- プレースホルダは名前の部分一致で絞れ、空の検索語なら全部出る <sub>`frame editor placeholders and pre-save checks`</sub>
- バインド文字列から{名前}を出てくる順に取り出す <sub>`frame editor placeholders and pre-save checks`</sub>
- 同梱の図枠は保存前チェックがすべて0件 <sub>`frame editor placeholders and pre-save checks`</sub>
- 知らないプレースホルダと枠外の要素は数えるが、保存は止めない <sub>`frame editor placeholders and pre-save checks`</sub>
- 改訂欄の列幅の合計が表題欄の幅と違う・文字高が0のセルは保存できない誤りになる <sub>`frame editor placeholders and pre-save checks`</sub>
- 別名で保存の既定idは元のid+-copyで、使われていれば番号を足す。idは英数字・-・_だけ <sub>`frame editor placeholders and pre-save checks`</sub>
- 新しい項目を持つテンプレートに無関係な編集(線の追加・セルの移動と変更・線の削除)をしても、新しい項目は失われない <sub>`frame editor and the extended template items`</sub>
- 列を自分で持つ改訂欄は、列の数・項目の重複・幅・幅の合計で検査される <sub>`frame editor and the extended template items`</sub>
- 辺ごとの余白は4辺とも0以上でなければならず、外枠の外にある要素は辺ごとの余白で数える <sub>`frame editor and the extended template items`</sub>
- 行高・固定行数・回転の不正な値は項目名つきで報告される <sub>`frame editor and the extended template items`</sub>
- 記号の三角・改訂欄の文字サイズ・同じセルに続ける項目・裁断マークの不正な値は項目名つきで報告され、正しい値は通る <sub>`frame editor and the extended template items`</sub>
- 表題欄の自由な欄 {field.名前} は知らないプレースホルダとして報告されない <sub>`frame editor and the extended template items`</sub>
- 同梱の図枠を開くと、-copyのidを付けた新しい下書きになる (同梱はそのまま上書きできない) <sub>`frame editor store`</sub>
- エディタ内の編集は図面のコマンドを送らず、⌘Zで1段ずつ戻り⇧⌘Zでやり直せる <sub>`frame editor store`</sub>
- 何も変えない編集は段を積まず、新しい編集はやり直しの段を捨てる。段数には上限がある <sub>`frame editor store`</sub>
- ユーザー図枠の保存は同じidで書き、一覧を読み直して未保存の印を消す <sub>`frame editor store`</sub>
- まだファイルの無い下書きの保存は、書かずに別名で保存の欄を開く <sub>`frame editor store`</sub>
- 別名で保存は、ファイル名にできないidと既にあるidを断り、通れば新しいidと入力した名前で書く <sub>`frame editor store`</sub>
- 保存前チェックに誤りがあれば保存しない <sub>`frame editor store`</sub>
- 未保存の変更があるときに閉じると確認を出し、破棄を選べば閉じる <sub>`frame editor store`</sub>

### frameImages

- 画像を作れない環境(テストやサーバー側)では、画像は無いものとして扱い、例外を出さない <sub>`frame logo images`</sub>
- 初めての画像は読み込みを始めてnullを返し、読み込みが終わると再描画を頼み、次からはその画像を返す <sub>`frame logo images`</sub>
- 読み込みに失敗した画像は、その後もnullのままで、再描画も読み直しも起きない <sub>`frame logo images`</sub>

### framePreview

- 尺度1:5の盤レイアウトシートでも、図枠全体が1:1と同じ大きさでプレビューに収まる <sub>`frame template preview`</sub>
- 表題欄には、シートの尺度を表示する <sub>`frame template preview`</sub>

### 図枠テンプレートの配置計算 (キャンバス)

- 既定の図枠テンプレートは現行のJIS図枠そのもので、マージン10mm・ゾーン4×6・右下の120×32mm表題欄を持つ <sub>`図枠テンプレート (jis-a3の既定値)`</sub>
- キャンバスが持つ既定の図枠は、同梱のjis-a3.jsonと一字一句同じ内容である(印刷とキャンバスで図枠がずれない) <sub>`図枠テンプレート (jis-a3の既定値)`</sub>
- ゾーンの目盛文字は数字なら1,2,3…、英字ならA,B,C…でZの次はAへ戻る <sub>`図枠テンプレート (jis-a3の既定値)`</sub>
- 表題欄の自由な欄は {field.名前} で解決され、無い名前は空文字になる <sub>`表題欄のバインド解決`</sub>
- 説明書きのバインドはすべて値になる (プロジェクト名・シート番号/総数・シート名・最新改訂・表題欄の全欄) <sub>`表題欄のバインド解決`</sub>
- 配置比較用の複製シートは全シート数に数えないので、シート1枚と複製2枚なら元のシートの全シート数は1になる <sub>`表題欄のバインド解決`</sub>
- 複製シートの全シート数は、そのシート自身の番号より小さくならない <sub>`表題欄のバインド解決`</sub>
- 複製シートが途中にあるときの全シート数は、複製でない最後のシートの番号になる <sub>`表題欄のバインド解決`</sub>
- {date} {scale} {designer} {approver} は表題欄の日付・尺度・設計・承認の別名として同じ値になる <sub>`表題欄のバインド解決`</sub>
- 知らないバインドはエラーにならず空文字になる (テンプレートに書き間違いがあっても図面は出せる) <sub>`表題欄のバインド解決`</sub>
- バインドの無い文字はそのまま出て、閉じ括弧の無い「{」は行の残りを飲み込まずそのまま残る <sub>`表題欄のバインド解決`</sub>
- {rev.latest}は保存されたRev欄ではなく最新の改訂行に追従する <sub>`表題欄のバインド解決`</sub>
- シート単体では「1枚中1枚目・プロジェクト名は空」として解決される <sub>`表題欄のバインド解決`</sub>
- 固定文字のセルは中括弧も含めてそのまま出し、バインドのセルだけが値へ置き換わる <sub>`表題欄のバインド解決`</sub>
- 既定の図枠をA3横へ当てると、外枠は10mmマージンの400×277、表題欄は右下(290,255)の120×32mmになる <sub>`frameLayout`</sub>
- ゾーンの分割数はシートの設定に従い、目盛文字の種類はテンプレートが決める(図枠を替えても図面の住所は変わらない) <sub>`frameLayout`</sub>
- 表題欄の罫線とセルは用紙座標へ移され、セルには解決済みの文字が入る <sub>`frameLayout`</sub>
- 会社名のセルは表題欄の左外に右揃えで置かれ、会社名が空のシートでは描かれない <sub>`frameLayout`</sub>
- A4縦の図枠へ差し替えると表題欄の幅が110mmへ縮み、改訂欄の列も同じ幅に収まる <sub>`frameLayout`</sub>
- ロゴ枠を持つ図枠テンプレートでは、ロゴの位置がそのまま配置に出る(画像が無くても場所が決まる) <sub>`frameLayout`</sub>
- 改訂欄は表題欄の真上に同じ右端・同じ幅で置かれ、行高は表題欄と同じ8mmになる <sub>`revisionLayout (図枠テンプレート版)`</sub>
- 改訂欄の最大行数はテンプレートが決め、上限を超えた分は古い行から省かれる <sub>`revisionLayout (図枠テンプレート版)`</sub>
- 表題欄の中身が空のプロジェクトでは、どのバインドがそこへ入るかを`{...}`のまま重ねて見せる <sub>`bindOverlays (図枠プレビューの青いプレースホルダ)`</sub>
- 実際の値が入っている欄にはプレースホルダを重ねない(図面の値が読めなくならない) <sub>`bindOverlays (図枠プレビューの青いプレースホルダ)`</sub>
- 固定文字のセル(「品名」などの見出し)はバインドではないのでプレースホルダを出さない <sub>`bindOverlays (図枠プレビューの青いプレースホルダ)`</sub>
- 空欄なら描画されない会社名のセルも、プレビューではどのバインドが入るかを見せる <sub>`bindOverlays (図枠プレビューの青いプレースホルダ)`</sub>
- 図枠テンプレートの名前は日本語UIでは日本語名、それ以外では英語名で出す <sub>`frameTemplateName (UI言語ごとの図枠名)`</sub>
- 日本語名を持たないユーザー図枠は、日本語UIでも英語名をそのまま出す <sub>`frameTemplateName (UI言語ごとの図枠名)`</sub>
- 情報行は用紙・ゾーン分割・表題欄の大きさ・改訂欄の有無をまとめて示す <sub>`frameTemplateSummary (一覧・情報行の要約)`</sub>
- 表題欄が使っているバインドを、出てくる順に重複なく並べる(1つのセルに複数書いてもよい) <sub>`bindNames (フィールドバインド表)`</sub>
- バインドを1つも使わない図枠では表は空になる(見出しだけの図枠も作れる) <sub>`bindNames (フィールドバインド表)`</sub>
- 新しい項目の無いテンプレートは今までどおりの値を返す(4辺同じ余白、細い罫線、書いたとおりの文字サイズ、従来の改訂欄4列) <sub>`frame template extensions`</sub>
- 辺ごとの余白を指定すると外枠と表題欄の隅がそれに従い、基準隅が左上ならその隅に置かれる <sub>`frame template extensions`</sub>
- ゾーン目盛を隠すとレイアウトのshowがfalseになる <sub>`frame template extensions`</sub>
- 裁断マークは用紙四隅のL字で線8本、中心マークは外枠の各辺の中央から外向きに4本(長さは余白、最大10mm) <sub>`frame template extensions`</sub>
- 罫線の太さは thin 0.25 / medium 0.5 / heavy 1 mm <sub>`frame template extensions`</sub>
- 大文字高さの指定ではフォントはサイズ÷0.72。fitのセルは幅に収まるまで縮み、収まる文字と幅の無いセルは縮まない <sub>`frame template extensions`</sub>
- 改行を含むセルは複数行になり、回転と枠(文字の箱の0.8mm外側、揃えに従う)がレイアウトに入る <sub>`frame template extensions`</sub>
- 独自の列を持つ改訂欄は、テンプレートの見出しと各列の項目を、指定の行高と揃えで配置する <sub>`frame template extensions`</sub>
- 行数を固定すると、改訂が無くても表が配置され、改訂のほうが多いときは新しい行だけになり、表の高さは変わらない <sub>`frame template extensions`</sub>
- 列より長い内容は列幅まで縮み、2行の内容は行の中央に2行で並び、3行の内容は行高に収まるまで縮む <sub>`frame template extensions`</sub>
- 記号の形が三角なら、記号は上向きの三角の中に中央揃えで置かれる <sub>`frame template extensions`</sub>
- 大文字高さだけを指定したテンプレートは、従来の4列と日本語の見出しのまま、文字を0.72で割った大きさで配置する <sub>`frame template extensions`</sub>
- 読み込んだロゴ画像はレイアウトのdataUrlに入り、画像が無ければnullになる <sub>`frame template extensions`</sub>
- 裁断マークは辺ごとに指定した位置に従い、裁断線の四隅それぞれに腕が2本、線幅0.5で配置される <sub>`mark and revision styles`</sub>
- 裁断線まで伸ばす中心マークは、外枠の各辺の中央から裁断線まで指定の太さで引かれ、その端に開いた矢印が付く <sub>`mark and revision styles`</sub>
- 余白の無い辺には中心マークを配置せず、矢印を頼んでいなければ矢印も無い <sub>`mark and revision styles`</sub>
- 改訂欄に指定した文字サイズが改訂行と見出しに使われる <sub>`mark and revision styles`</sub>
- 形を指定した記号の三角は、行と同じ高さ・指定の縦横比で列の左端から始まり、斜辺の中ほどを空け、改訂の無い行にも配置される <sub>`mark and revision styles`</sub>
- 列のsuffixの項目は、記号の列では三角の横に、その他の列では主の文字のあとに続けて同じセルに配置される <sub>`mark and revision styles`</sub>
- 見出しの揃えを別に指定した列は、見出しをその揃えで、改訂行を列の揃えで配置する <sub>`mark and revision styles`</sub>
- 三角より長い記号は三角に収まるまで縮み、値が空の枠付きセルには枠が無い <sub>`mark and revision styles`</sub>
- 幅に収めるセルは、ストロークフォントの線の幅と字間で縮み、フォントを外すと見積もりの幅で縮む <sub>`frame layout with a stroke font`</sub>
- 英数字を全角にするテンプレートは、図枠の文字だけを全角の字の幅で測る <sub>`frame layout with a stroke font`</sub>

### ハーネス境界

- 矩形ドラッグはどの向きに引いても同じ4隅の頂点になる <sub>`harness geometry`</sub>
- 全ての点が囲みの内側にある配線だけがハーネスに所属する(境界線上は内側) <sub>`harness geometry`</sub>
- 入れ子の囲みでは、その配線を囲む最も小さいハーネスに所属する <sub>`harness geometry`</sub>
- ハーネスの「含む電線」本数は、その囲みが今いくつの配線を囲んでいるかを表す <sub>`harness geometry`</sub>
- 囲みの外接矩形は左上と右下の点を返し、頂点が無ければnullになる <sub>`harness geometry`</sub>
- 名前ラベルは囲みの左上角の外側(右へ1mm・上へ1mm)に置く <sub>`harness geometry`</sub>
- 新しいハーネスの名前は、何も無いシートではW1、既にあるときはその次の番号になる <sub>`harness naming`</sub>
- 同じシートのケーブルが使っている番号は、新しいハーネスの名前に使わない <sub>`harness naming`</sub>
- 部品の参照記号は名前の採番に影響しない <sub>`harness naming`</sub>
- ハーネスとケーブルの次の名前は、ほかのシートのハーネスとケーブル、ケーブルの機器で使っているW番号を飛ばす <sub>`names free in the whole drawing`</sub>
- 矩形ドラッグはadd_entityコマンド1回(kind=harness・自動採番した名前)になる <sub>`harnessAddCommand`</sub>
- つぶれた矩形(クリックしただけ)ではハーネスを作らない <sub>`harnessAddCommand`</sub>

### jumperMarks

- 隣の端子のジャンパは太線で描くので、図形を足さない <sub>`jumperMarks`</sub>
- 離れた端子は内部側の外形から1.25mm外の線と、両端の黒丸になる <sub>`jumperMarks`</sub>
- 範囲が重なる線は外へずれ、電線は細く、内部側が右なら右に描く <sub>`jumperMarks`</sub>
- 別のシンボルの端子には、短い線と相手先の文字を両方の端子に付ける <sub>`jumperMarks`</sub>
- 別のシートの相手はシート番号で示し、各シートは自分の側だけを描く <sub>`jumperMarks`</sub>
- 何もつながないジャンパは描かない <sub>`jumperMarks`</sub>
- 1つの端子に相手が複数あるときは、1行に続けて書く <sub>`jumperMarks`</sub>
- 途中を通るジャンパの線の上には、相手先の黒丸を置かない <sub>`jumperMarks`</sub>
- 端子が横に並ぶ向きでは、相手先の文字を配線に沿って書く <sub>`jumperMarks`</sub>
- 内外を入れ替えた端子の相手先は、その端子の内部側に書く <sub>`jumperMarks`</sub>

### labelPlacement

- プロジェクトの書体で字が見積もりより広く描かれるときは、線番は描かれる幅で測られ、触れてしまう配線をよけて移る <sub>`labelPlaces`</sub>
- 全ての見本で、画面の文字はSVG・PDF・DXF・KiCadの出力と同じ場所に置かれる <sub>`labelPlaces`</sub>
- 配線のないシートでは、動かす文字がない <sub>`labelPlaces`</sub>
- 「すべての配線」に線番を描く設定では、同じ番号でも配線ごとに1か所ずつ置かれる <sub>`labelPlaces`</sub>
- 部品をドラッグしている間、動かした文字は部品との位置関係を保ったまま一緒に動く <sub>`shiftedCaption`</sub>
- 画面には、部品の文字が左に右揃えで、狭い配線の間の線番が配線に沿う向きで描かれる <sub>`moved texts on the canvas`</sub>
- 部品をドラッグしている間、移動先を示す部品の文字は、つかんだときと同じ側に付いたまま動く <sub>`moved texts on the canvas`</sub>

### leader

- 対象の真上にある注記から引く引き出し線は、注記の下辺の中点から始まり、対象の上辺のいちばん近い点で終わる (Rust側 a_leader_above_its_target_runs_from_the_bottom_edge_to_the_top とparity) <sub>`leaderLine`</sub>
- 対象の真横にある注記から引く引き出し線は、注記の近いほうの縦辺から対象の外接矩形まで水平に伸びる (Rust側 a_leader_beside_its_target_runs_horizontally とparity) <sub>`leaderLine`</sub>
- leader_toが未設定の普通の注記はnull (引き出し線を描かない) <sub>`leaderFor`</sub>
- 対象がシート上に実在すれば線が引け、注記を動かすと引き出し線も追従して変わる <sub>`leaderFor`</sub>
- 対象のエンティティidが存在しない・削除されていればnull (パニックせず何も描かない) <sub>`leaderFor`</sub>
- シンボルの外形はその定義から求まるので、引き出し線はシンボルも対象にできる <sub>`entityBounds`</sub>
- シンボルを指す引き出し線は図面に描かれている外形ちょうどで止まる: 配置基準点は必ず外形の内側に入り、シンボルの中の文字は文字の箱ではなく基準点1点として数える (Rust側 a_leader_targets_exactly_the_outline_the_drawing_shows とparity) <sub>`entityBounds`</sub>
- ピングループ括弧の付いたシンボルを指す引き出し線は、シンボル本体ではなく括弧の脇のキャプションの外側で止まる (括弧もキャプションもそのシンボルと一緒に描かれるため。Rust側 a_leader_stops_outside_a_symbols_pin_group_caption とparity) <sub>`entityBounds`</sub>
- 図形・ハーネス・配線・ジャンクションも対象にでき、盤レイアウト専用のエンティティはnull <sub>`entityBounds`</sub>

### macroPreview

- バリアントキーは既定の「A」が先頭で、そのあとにマクロが持つバリアントが並ぶ <sub>`macroVariantKeys`</sub>
- バリアントを持たないマクロのキーは「A」の1つだけ <sub>`macroVariantKeys`</sub>
- バリアントの表示名は「キー+名前」で、UI言語が日本語なら日本語名を使う <sub>`macroVariantLabel`</sub>
- 名前の無いバリアント(既定のA)はキーだけを表示する <sub>`macroVariantLabel`</sub>
- 値セットの表示名はUI言語に合わせ、日本語名が無ければ英語名を使う <sub>`macroValueSetLabel`</sub>
- 名前の無い値セットはidをそのまま表示する <sub>`macroValueSetLabel`</sub>
- 「A」と未指定は既定のコマンド列、それ以外のキーはそのバリアントのコマンド列を読む <sub>`macroCommands / macroEntities`</sub>
- 知らないバリアントキーを指定したときは既定のコマンド列に戻る(空表示にしない) <sub>`macroCommands / macroEntities`</sub>
- マクロが置くエンティティだけを取り出す(add_entity以外のコマンドは描かない) <sub>`macroCommands / macroEntities`</sub>
- 回転0のときは基準点からの相対座標をそのまま挿入位置へ足す <sub>`placePoint`</sub>
- 90度回転は用紙座標系(Y下向き)で (x,y) → (-y,x) に写る <sub>`placePoint`</sub>
- 配置後のシンボルはカーソル位置へ移り、シンボル自身の向きにも回転が加わる <sub>`placeMacroEntities`</sub>
- 配線の頂点もシンボルと同じ変換で動くので、回転しても回路の形は崩れない <sub>`placeMacroEntities`</sub>
- 電線品番凡例ブロックの置き場所も、他のエンティティと同じ変換で移動する <sub>`placeMacroEntities`</sub>
- 配置は複製に対して行われ、元のマクロ定義は書き換えない(何度でも同じ形で置ける) <sub>`placeMacroEntities`</sub>
- プレビューは選んだバリアントのエンティティだけを載せた仮のシートを描く <sub>`macroSheet`</sub>
- マクロ名はUI言語が日本語なら日本語名、それ以外は英語名を出す <sub>`macroName`</sub>
- 日本語名が空のマクロはどちらの言語でも英語名を出す(空欄にしない) <sub>`macroName`</sub>

### mate

- connector_で始まるsymbol_idだけが嵌合対の対象で、端子台は除外される <sub>`mate: connector family gate`</sub>
- 宣言した嵌合相手の参照記号がそのまま読める <sub>`mate: declaredMate`</sub>
- 宣言が無い参照記号は空文字を返す <sub>`mate: declaredMate`</sub>
- 同一シート上で50mm以内にある嵌合対は、描くべきペアがちょうど1組できる <sub>`mate: mateLinks`</sub>
- 50mmを超えて離れた嵌合対は描くべきペアに入らない (帳票だけが伝える) <sub>`mate: mateLinks`</sub>
- 距離の上限は50mmちょうどを含む (50.0mmは描き、50mmを超えると描かない。Rust側 the_mate_link_distance_limit_includes_exactly_fifty_millimetres とparity) <sub>`mate: mateLinks`</sub>
- 宣言していないコネクタはペアに入らない <sub>`mate: mateLinks`</sub>
- 矩形の外側にある点へは、その点へ向かってクランプした周上の点を返す <sub>`mate: rectBoundaryPointToward`</sub>
- 矩形の内側にある点は、いちばん近い辺の上へ押し出される (Rust側 a_point_inside_the_outline_is_pushed_out_to_the_nearest_edge とparity) <sub>`mate: rectBoundaryPointToward`</sub>
- 30mm離れた3極コネクタ2つの嵌合線は、双方の外形の向かい合う辺の上、配置基準点の高さを結ぶ (Rust側 the_mate_link_runs_between_the_facing_outline_edges と同じ配置・同じ座標) <sub>`mate: mateLinkSegment (SVG/canvas parity)`</sub>

### netTag

- タグ「右」のネットラベルは、置いた点から右へ先端が飛び出した五角形の旗として描かれる <sub>`netTag`</sub>
- タグ「左」のネットラベルは、先端が左へ飛び出した左右反転した旗として描かれる <sub>`netTag`</sub>
- 旗の本体はラベルを置いた点を覆わず先端と反対側へ伸びるので、載っている配線が隠れない <sub>`netTag`</sub>
- ラベルを置いた点は先端の付け根にあたるので、左向きの旗と右向きの旗はちょうど鏡像になる <sub>`netTag`</sub>
- タグの文字は必ず旗の内側に収まり、旗の幅はネット名の長さに合わせて伸びる <sub>`netTag`</sub>
- 左向きと右向きのタグは同じ大きさになるので、左右のラベルが並んでも高さと幅がそろう <sub>`netTag`</sub>
- シート間クロスリファレンスは旗の本体側の外へ逃がされるので、先端や配線の上には出ない <sub>`netTag`</sub>
- 注記文字高を小さくすると、文字・余白・先端がまとめて縮み、旗の形はそのままで小さくなる <sub>`netTag`</sub>
- タグ属性の無いネットラベルは、これまでどおり文字だけの見た目のままになる <sub>`netTag`</sub>
- 知らないタグの値(打ち間違いや "up")は無視され、文字だけの表示に戻る <sub>`netTag`</sub>
- ゾーン住所の書き方では、行き先を渡しても旗も文字も変わらない <sub>`netTag destination and flow`</sub>
- シート名の書き方では、旗が広がり、太字のネット名のあとに行き先が文字高0.8倍で、文字高1つぶんあけて入る <sub>`netTag destination and flow`</sub>
- 空白だけの行き先は無いものとして扱われ、tag_dest は前後の空白を落として読まれる <sub>`netTag destination and flow`</sub>
- tag_flow が out のとき、平らな辺はラベルの点にあり、先端は本体の遠い端にある <sub>`netTag destination and flow`</sub>
- tag_flow が out 以外なら、今までの形のまま <sub>`netTag destination and flow`</sub>

### panel

- フットプリントは自分の寸法どおりの矩形を占める。 <sub>`panel layout geometry`</sub>
- 90度回したフットプリントは幅と高さが入れ替わる。 <sub>`panel layout geometry`</sub>
- 部品DBに寸法が無い型番でも既定の矩形で置ける。 <sub>`panel layout geometry`</sub>
- 盤外形の内側には一回り小さい取付板がある。 <sub>`panel layout geometry`</sub>
- インセットより小さい盤外形には取付板が無い。 <sub>`panel layout geometry`</sub>
- DINレールは取付線を中心とした横帯として描かれる。 <sub>`panel layout geometry`</sub>
- 右から左へ引いたレールも同じ範囲を覆う。 <sub>`panel layout geometry`</sub>
- ダクトは45度の斜線で埋まり、斜線はダクトの内側に収まる。 <sub>`panel layout geometry`</sub>
- 幅や高さの無いダクトには描く斜線が無い。 <sub>`panel layout geometry`</sub>
- レールの近くへ置いた部品は、レールの取付線に吸い付く。 <sub>`panel layout geometry`</sub>
- アイテム番号は読み順(上の段から先に、段の中は左から右へ)に並ぶ。 <sub>`panel item numbers and legend`</sub>
- 同じレールに乗った部品は、外形の高さが違っても同じ段として左から右へ数える。 <sub>`panel item numbers and legend`</sub>
- アイテム番号がまだ無いフットプリントにはバルーンが出ない。 <sub>`panel item numbers and legend`</sub>
- バルーンは左上角のすぐ外の丸で、短い引出線で角と結ばれる。 <sub>`panel item numbers and legend`</sub>
- 凡例表は採番済みの部品を番号順に並べ、未採番の部品は番号欄を空けて末尾に置く。 <sub>`panel item numbers and legend`</sub>
- 凡例表は行が増えるぶんだけ下へ伸び、幅は列幅の合計になる。 <sub>`panel item numbers and legend`</sub>
- レールは盤の上から順に番号を振るので、配置表とプロパティが同じレールを指す。 <sub>`panel item numbers and legend`</sub>
- 未配置部品の一覧はRust側 (回路図と盤シートの突き合わせ) から読み込む。 <sub>`unplaced parts store`</sub>
- 図面が変わっていなければ一覧を読み直さない (置くたびの往復を減らす)。 <sub>`unplaced parts store`</sub>
- 部品を盤へ置いて図面が変わると、次の読み込みで一覧から消える。 <sub>`unplaced parts store`</sub>
- 一覧が読めなくても画面は開いたまま (理由を控えて空一覧にする)。 <sub>`unplaced parts store`</sub>
- 配置する部品を選ぶと、その行だけが選択表示になる。 <sub>`unplaced parts store`</sub>

### panelMarks

- 部品に結び付いた銘板は部品の下に中央揃えで付き、指定すれば上に付く。単独の銘板は置いた位置のまま (Rust側と同じ) <sub>`盤の銘板`</sub>
- 説明に追従する銘板は1行目が回路図の説明になる (説明は回路図シンボルの機能ラベルから集める) <sub>`盤の銘板`</sub>
- 2つの部品の間の寸法は中心間の水平距離を測り、線は指定の高さに引く <sub>`盤の寸法線`</sub>
- 寸法ツールは2点の距離が大きい向きの寸法を、端点の外側 (水平なら上) 10mmに置き、同じ点なら何も作らない <sub>`盤の寸法線`</sub>
- クリックした位置の部品を見つけ、寸法線は線の近く、銘板は外形の中で掴める <sub>`盤の寸法線`</sub>

### panelTools

- 盤枠ツールの矩形ドラッグで、盤の外形を1つ足すコマンドを送る (undo一発で消える)。 <sub>`panel drawing tools (enclosure / DIN rail / duct)`</sub>
- 逆向き(右下から左上へ)にドラッグしても同じ盤ができる。 <sub>`panel drawing tools (enclosure / DIN rail / duct)`</sub>
- 盤の名前は自動で採番する (CP-1, CP-2 …)。 <sub>`panel drawing tools (enclosure / DIN rail / duct)`</sub>
- クリックしただけ(つぶれた矩形)ではコマンドを送らない。 <sub>`panel drawing tools (enclosure / DIN rail / duct)`</sub>
- DINレールは水平ドラッグで作る。取付線の高さは押し始めた点で決まる。 <sub>`panel drawing tools (enclosure / DIN rail / duct)`</sub>
- ダクトツールの矩形ドラッグで配線ダクトを1つ足す。 <sub>`panel drawing tools (enclosure / DIN rail / duct)`</sub>
- 未配置部品の行には参照記号・型番・外形寸法が並ぶ。 <sub>`unplaced parts panel`</sub>
- 部品DBに寸法が無い型番は既定の矩形で置ける (行には「寸法から自動」と出る)。 <sub>`unplaced parts panel`</sub>
- 型番が入っていない部品は「未登録」として注意付きで並ぶ。 <sub>`unplaced parts panel`</sub>
- フットプリントはカーソルを中心に置かれる (外形の左上ではなく真ん中を持つ)。 <sub>`footprint placement and rail snapping`</sub>
- 90度回すと幅と高さが入れ替わり、置かれる位置も回した外形の中心になる。 <sub>`footprint placement and rail snapping`</sub>
- DINレールの近くへ落とすと、部品の中心がレールの取付線へ吸い付く。 <sub>`footprint placement and rail snapping`</sub>
- レールから離れた場所ではカーソルの位置のまま置かれる (勝手に吸い付かない)。 <sub>`footprint placement and rail snapping`</sub>
- 未配置部品を置くと、参照記号と型番を持つフットプリントが1つ足される。 <sub>`footprint placement and rail snapping`</sub>
- 置いたフットプリントをレールの近くへ動かすと、移動量がレールへ吸い付くように直る。 <sub>`footprint placement and rail snapping`</sub>
- レールの左右の端より外に置く部品 (扉の部品など) は、近い高さのレールに合わせない <sub>`footprint placement and rail snapping`</sub>
- フットプリントが乗っているレールが分かる (プロパティの「所属レール」)。 <sub>`footprint placement and rail snapping`</sub>
- プロパティの編集は update_entity コマンドになる (モデルを直接書き換えない)。 <sub>`panel entity properties`</sub>
- 何も変わっていなければコマンドを送らない (無駄なundo段を作らない)。 <sub>`panel entity properties`</sub>
- 幅・高さに0や文字を入れても図面は壊れない (その欄は変えない)。 <sub>`panel entity properties`</sub>
- 回転は0度と90度だけ (v1の描画がこの2つしか持たない)。 <sub>`panel entity properties`</sub>
- 盤枠は名前と寸法を、レールは取付線と長さを編集できる。 <sub>`panel entity properties`</sub>
- 回路図の要素(配線など)はこの編集の対象外。 <sub>`panel entity properties`</sub>
- 盤レイアウトシートでは回路図のツール(配線・部品挿入など)を使えない。 <sub>`tools allowed per sheet kind`</sub>
- 回路図シートでは盤のツール(盤枠・レール・ダクト)を使えない。 <sub>`tools allowed per sheet kind`</sub>
- シートが1枚も開いていなければどちらのツールも使えない。 <sub>`tools allowed per sheet kind`</sub>
- バルーン採番は renumber_panel_items コマンド1回 (undo一発で採番前へ戻せる)。 <sub>`balloon numbering and the legend table`</sub>
- 置く部品が1つも無い盤では採番のコマンドを送らない。 <sub>`balloon numbering and the legend table`</sub>
- 凡例表の挿入は add_entity コマンド1つで、決めるのは置き場所だけ。 <sub>`balloon numbering and the legend table`</sub>

### pinGroups

- 「範囲:名前」1項目と、ダッシュの無い単ピン指定は、それぞれ1つのグループとして解析される (Rust側とparity) <sub>`parsePinGroups`</sub>
- チャート順で終点が始点より前に書かれた範囲は不正として報告される <sub>`parsePinGroups`</sub>
- そのインスタンスに無いピンを指す範囲は不明ピンの診断コードで報告される <sub>`parsePinGroups`</sub>
- コロンが無い・範囲が空の読めない記述はパニックせず不正として報告され、残りの項目は解析される <sub>`parsePinGroups`</sub>
- チャート順の範囲が重なる2つのグループはどちらも報告されグループにならないが、重ならない3つ目は残る <sub>`parsePinGroups`</sub>
- 多段端子台のチャート順は段ごとに並ぶ (1a,2a,…,1b,2b,…) ので、"1a-4a"は1段の中で連続する <sub>`parsePinGroups`</sub>
- ピン番号そのものに「-」が入っている端子はピングループに指定できず、使えない理由がそのまま報告される (Rust側とparity) <sub>`parsePinGroups`</sub>
- キャプションの折り返しは4文字ごとに順番どおり分割する <sub>`wrapCaption`</sub>
- シンボル左側のピンにかける括弧は、いちばん上から下のピンまで縦棒でつながり、キャプションはさらに左に置かれる <sub>`pinGroupBracket`</sub>
- ブロックでも括弧は左のピンの足先より外に出て、キャプションはさらに外に置かれる (Rust側の3一族テストとparity) <sub>`pinGroupBracket`</sub>
- コネクタは右側にピンが出るので、括弧とキャプションは足先より右に出る (Rust側の3一族テストとparity) <sub>`pinGroupBracket`</sub>
- 多段端子台で2段目の端子にかけたグループの括弧は、その段の列の外側に出る (列と列の間には入らない、Rust側とparity) <sub>`pinGroupBracket`</sub>
- 多段端子台の段をまたぐ範囲は、黙って何も描かれるのではなく報告される (段ごとに外側の辺が逆で1本の括弧では囲めないため、Rust側とparity) <sub>`pinGroupBracket`</sub>
- 端子番号が上書きされた端子台では、表示ラベルで書かれた範囲がピンを見つけて括弧を描き、古い生のピン番号は「存在しないピン」になる (Rust側とparity) <sub>`pinGroupBracket`</sub>
- 端子番号を上書きした多段端子台でも、1段ぶんの範囲はその段の列の外側に括弧を掛ける <sub>`pinGroupBracket`</sub>
- シンボルの2つの辺にまたがるピン (向きが揃わない) への括弧は拒否される <sub>`pinGroupBracket`</sub>

### pinSnap

- カーソルの近く (1.25mm 以内) にグリッド外のピンがあれば、そのピンちょうどの位置を返す。配線はピンにつながる <sub>`snapping the wire tool to off-grid pins`</sub>
- 1.25mm より遠いとき、グリッド上のピンの近くのとき、シートが無いときは何も返さない (グリッドへ吸着する) <sub>`snapping the wire tool to off-grid pins`</sub>
- グリッド外のピンが2つ近くにあれば、近いほうを返す <sub>`snapping the wire tool to off-grid pins`</sub>

### relayMarks

- コイル所在の文字は、接点を回転・ミラーしても、ピンから出る配線に重ならない。 <sub>`relayMarks`</sub>
- 縦向きの接点のコイル所在は、これまでどおり右の中央に置かれる。 <sub>`relayMarks`</sub>
- 接点のすぐ上を別の配線が通るときは、コイル所在は接点の下に置かれる。機能ラベルがあれば、さらにその下に置かれる。 <sub>`relayMarks`</sub>
- どこも塞がっているときは、注記と重なっても配線に重ならない場所を選ぶ。 <sub>`relayMarks`</sub>
- 限時接点とタイマのコイルの注記は、同じ形のリレーの接点、コイルと同じ場所に置かれる。 <sub>`relayMarks`</sub>
- コイルの機能ラベルがあるときは接点マップがその下にぶら下がり、無いときは外形のすぐ下にぶら下がる。 <sub>`relayMarks`</sub>

### relayXref

- 同じ参照記号を持つコイルと接点は、1つのリレーデバイスとしてまとめられる。 <sub>`relayXref`</sub>
- リレーのコイル・接点以外のシンボルは、リレーデバイスには含まれない。 <sub>`relayXref`</sub>
- デバイスの接点はシート順→ゾーン順に並ぶので、端子対の連番は図面の読み順どおりになる。 <sub>`relayXref`</sub>
- 同じゾーンにある接点は、内部のidに関係なく、上から下、同じ高さなら左から右の順に番号が付く。 <sub>`relayXref`</sub>
- 端子対はIEC 60947-1に従い、先頭の数字が接点の連番、末尾がa接点なら3/4・b接点なら1/2になる。 <sub>`relayXref`</sub>
- コイル下の接点マップには、配置済みの接点が端子対と図面上の住所とともに並ぶ。 <sub>`relayXref`</sub>
- 部品の接点構成が分かっているときは、まだ使っていない接点も行として並び、所在の代わりに「—」が入る。 <sub>`relayXref`</sub>
- 接点構成が分からないときは実際に描かれた接点だけが並び、空の行は作られない。 <sub>`relayXref`</sub>
- シートごとの接点マップはコイルのentity idで引くので、そのシートに居るコイルだけが表を持つ。 <sub>`relayXref`</sub>
- それぞれの接点の脇には、その接点を動かすコイルの住所が丸括弧付きで出る。 <sub>`relayXref`</sub>
- コイルが見つからない接点には、コイル所在が一切表示されない。 <sub>`relayXref`</sub>
- 「2NO+2NC」のような接点構成は、a接点・b接点の数として読み取られ、読めない値は無視される。 <sub>`relayXref`</sub>
- c接点(切換接点)も、a接点・b接点と同じようにそのリレーの接点として数えられる <sub>`relayXref`</sub>
- c接点の端子は「11-12-14」のように、共通・b側・a側の3つを並べて書かれる <sub>`relayXref`</sub>
- 「2CO」のリレーに接点を1つだけ描いたときは、残り1極がc接点の未使用行として並ぶ <sub>`relayXref`</sub>
- c接点の極はa接点・b接点としても描けるので、「2CO」のリレーはa接点2個の使い方も受け付ける <sub>`relayXref`</sub>
- 接点マップの表はコイルの真下に中央揃えで置かれ、接点1個につき1行ずつ下へ伸びる。 <sub>`relayXref`</sub>
- 接点マップはコイルの外形の下にぶら下がり、左右のピンから配線が出る接点のコイル所在は外形のすぐ上に置かれる。 <sub>`relayXref`</sub>
- 切換接点のコイル所在は、上の配線に付く注記と重ならないよう逃げる (G22の衝突の再現)。 <sub>`relayXref`</sub>
- 上も塞がっているときは、コイル所在は外形の下へ逃げる。 <sub>`relayXref`</sub>
- 接点自身に型番が書かれているときは、コイル所在はその文字の上へは逃げず、さらに先の外形の反対側へ回る (G22)。 <sub>`relayXref`</sub>
- 逃がしの判定はそのシートが実際に描く文字高で配線注記を測るので、注記文字を大きくしたシートでもコイル所在はきちんと逃げる (G20とG22) <sub>`relayXref`</sub>
- コイルはattrs.device_blockがちょうど"true"のときだけ実機ブロック表示になり、それ以外(空文字含む)は従来どおりの分散配置になる。 <sub>`relayXref`</sub>
- シートの実機ブロック一覧に入るのはdevice_blockが付いたコイルだけで、従来どおりの分散配置のコイルは入らない。 <sub>`relayXref`</sub>
- 実機ブロックで表示するコイルには、コイルの下にぶら下げる別表としての接点マップはもう付かない。 <sub>`relayXref`</sub>
- 実機ブロックの外形はコイルのピン間隔を下回らないので、幅が最小のときはA1/A2ピンがそのまま外形の左右端になり、引き出し線は要らない。 <sub>`relayXref`</sub>
- 型番があるとヘッダは2行になり、内容で外形がピン間隔より広がっても引き出し線でピンは外形まで届く。 <sub>`relayXref`</sub>
- 行の仕切り線はコイルの引き出し線が付く高さには来ないので、2本の引き出し線が1本の線で繋がって見えることはない <sub>`relayXref`</sub>
- 実機ブロックの接点の行はヘッダ行のすぐ下に続き、外形全体の高さは隙間なく全ての行をちょうど覆う。 <sub>`relayXref`</sub>
- 相互参照を出さない設定のシートには、コイルの下の接点表も、接点の脇のコイルの所在も出ない <sub>`相互参照を出さないシートのリレー`</sub>
- 相互参照を出さないシートにある接点も、他のシートの接点表には従来どおり並ぶ <sub>`相互参照を出さないシートのリレー`</sub>
- 相互参照を出さないシートの実機ブロックには、端子と未使用の接点の「—」は残り、使用中の接点の所在は空欄になる <sub>`相互参照を出さないシートのリレー`</sub>
- 接点表の端子は接点が置かれた機能の番号で、読み順によらない。使っていない機能は後ろに並ぶ <sub>`機器の機能を持つリレーの端子番号`</sub>
- 同じ参照記号の機器が分かれていても、接点表は接点ごとに自分の機器の端子を示す (図面の端子番号と同じ) <sub>`機器の機能を持つリレーの端子番号`</sub>
- c接点の極をb接点として使うと、共通とb側の端子が出る <sub>`機器の機能を持つリレーの端子番号`</sub>
- 機能の無い接点は番号を作らず「—」になる <sub>`機器の機能を持つリレーの端子番号`</sub>
- タイマのコイルと接点は1台になり、限時接点と遅延のない接点は別々に1番から数える <sub>`timer contact tables`</sub>
- 接点構成の未使用の接点は、コイルと同じ区分の限時接点の番号で並ぶ <sub>`timer contact tables`</sub>

### renderer

- 改訂欄は表題欄の真上に同じ右端・同じ幅で置かれ、行高は表題欄と同じ8mmになる <sub>`revisionLayout`</sub>
- 改訂行は古い行が下・新しい行が上に積まれ、列見出しは最下段(表題欄側)に置かれる <sub>`revisionLayout`</sub>
- 改訂が無いシートには改訂欄を作らない(空の枠も描かない) <sub>`revisionLayout`</sub>
- 改訂が7件あると新しい6件だけが描かれ、最も古い行は省略される(データは残る) <sub>`revisionLayout`</sub>
- 列は記号・日付・内容・承認の4つで、合計幅は表題欄の幅と一致する <sub>`revisionLayout`</sub>
- 表示対象の改訂は新しい方から6件までで、古い順のまま返る <sub>`visibleRevisions / effectiveRev`</sub>
- 表題欄のRev欄は最新改訂の記号を出し、改訂が無ければ表題欄の値、それも空ならハイフンを出す <sub>`visibleRevisions / effectiveRev`</sub>
- シンボル内の弧はシンボルと一緒に回るので、電磁接触器の半円はどの回転角でも可動接点の側を向く <sub>`rotateArcAngles`</sub>
- ミラーは弧を左右反転させるが、描画方向(開始→終了を時計回り)は保つ <sub>`rotateArcAngles`</sub>
- ズームアウトしても文字だけ大きいまま残らない。図形と同じ割合で縮み、読めない大きさになったら描かない <sub>`drawSymbol text placement`</sub>
- シンボルの図形の文字に bold があるものだけが太字のフォントで描かれる (ブロックの見出しの行) <sub>`drawSymbol text placement`</sub>
- シンボルの中の文字は、シンボルを回しても反転しても定義どおりの場所に描かれる <sub>`drawSymbol text placement`</sub>
- 1〜2文字の端子番号は、どの向きに回しても反転しても自分の印(丸)の中に丸ごと収まる <sub>`drawSymbol text placement`</sub>
- 画面のキャンバスでは、回していない端子台の番号は印の中心から文字高の約1/3(1/2.8)だけ下にベースラインが来る(出力図面の1/2より小さい) <sub>`drawSymbol text placement`</sub>
- ジャンパバーは太い線だけで描かれ、両端に丸(円)は描かれない <sub>`drawSymbol text placement`</sub>
- attrs["terminal_numbers"]の上書きは、シンボル定義の生のピン番号ではなく上書きラベルを描く (Rust側 svg_draws_the_overridden_terminal_number_instead_of_the_raw_pin_number とparity) <sub>`drawSymbol text placement`</sub>
- 採番後のジャンパバーは、単なる幾何的な近さではなく実際に繋ぐ端子の印刷ラベルへ紐付けて帰属確認できる (Rust側 a_jumper_bar_is_attributed_to_its_terminals_by_label_text_after_renumbering とparity。フェーズ6の「最寄りマーク帰属のテストが端子番号の入れ替わりを検出しない」を閉じる) <sub>`drawSymbol text placement`</sub>
- 実機ブロックをどの向きに回しても反転しても、引き出し線は必ず実際のA1/A2ピンの点から出るので、そこに繋いだ配線は繋がったまま (G7) <sub>`drawDeviceBlock`</sub>
- 実機ブロックの表はどの回転でも正立のままで、外形の位置も大きさも変わらない (回るのはピンだけ) <sub>`drawDeviceBlock`</sub>
- 外形がどれだけ横に広がっても、回していないコイルの引き出し線は水平のまま、配線が来るピンの高さで外形の左右の辺に届く <sub>`drawDeviceBlock`</sub>
- 90度・270度に回したコイルの引き出し線は真上・真下へ伸びて外形の上端・下端で止まり、接点が何行あっても接点イメージの文字を横切らない <sub>`drawDeviceBlock`</sub>
- 実機ブロックの文字はどの回転でも自分のセルの中に収まり、ほかの行と重ならない <sub>`drawDeviceBlock`</sub>
- 選択中の実機ブロックは、ほかのシンボルと同じように選択色の外形で描かれる <sub>`drawDeviceBlock`</sub>
- 実機ブロックのコイルにも機能ラベルは外形の下に描かれる (G4) <sub>`drawDeviceBlock`</sub>
- 表示クラス「参照記号」を隠すと、実機ブロックの接点イメージ(端子対と所在)も消える(外形とヘッダは残る) <sub>`drawDeviceBlock`</sub>
- 嵌合対の破線は表示クラス「シンボル」に属し、シンボルを隠すと一緒に消える (結ぶ相手が見えないため) <sub>`renderSheet mate links`</sub>
- 参照記号を隠しても嵌合対の破線は残る (参照記号の表示クラスには属さない) <sub>`renderSheet mate links`</sub>
- ジャンパバー(G5)は他のシンボル付随描画(嵌合対の破線など)と同じ表示クラス「シンボル」に属し、シンボルを隠すと一緒に消える (フェーズ6積み残しの解消) <sub>`jumper bar view-class gating (Task 3, フェーズ6積み残し)`</sub>
- 参照記号を隠してもジャンパバーは残る (参照記号の表示クラスには属さない) <sub>`jumper bar view-class gating (Task 3, フェーズ6積み残し)`</sub>
- 注記の引き出し線の対象端に描く丸印は、配線の分岐点の丸印とぴったり同じ大きさで描かれる (図面上で同じ印に見える。Rust側 svg_leader_dot_is_the_size_of_a_wire_junction_dot とparity) <sub>`renderSheet dots`</sub>
- 凡例ブロックは列見出しと、シートの配線から導出した行 (色・線径・品番・使用長) を表として描く <sub>`wire legend block drawing`</sub>
- 参照記号を中央そろえで描く部品が同じシートにあっても、凡例の文字は列の左端にそろえて枠の中に描く <sub>`wire legend block drawing`</sub>
- 選択中の凡例ブロックは、外形の矩形を選択色で描く <sub>`wire legend block drawing`</sub>
- hide_reference="true" のシンボルは参照記号を画面に描かない (嵌合の組の片方が同じ記号を二重に描かない。svg.rsと同ルール) <sub>`hidden designator`</sub>
- 太字の注記はキャンバスでも SVG と同じ bold の太さで描き、ストロークフォントでは線が通常の注記の1.5倍の太さになる <sub>`note weight`</sub>
- 90・180・270度回した注記は、キャンバスでも基準点を中心に時計回りへ回して描く。回していない注記は回さない <sub>`note weight`</sub>
- 超過の電線は赤、注意の電線は橙の太い下敷き線で塗り、超過にだけ札を描く <sub>`simulation overlay painting`</sub>
- 超過した区間ケーブルは、区間に沿って電線と同じ太い下敷き線で塗り、中ほどに札を描く <sub>`simulation overlay painting`</sub>
- 区間の無いケーブルは、重ねる表示では何も描かない <sub>`simulation overlay painting`</sub>
- 古い結果は薄く塗り、札は描かない <sub>`simulation overlay painting`</sub>
- 結果にあっても図面から消えた物は描かずに飛ばす <sub>`simulation overlay painting`</sub>
- 計算ケースの短絡と断線の印は、結果が古くても描く (条件そのものなので) <sub>`simulation overlay painting`</sub>
- 尺度1:5では、記号と自由な文字の大きさは変わらず、位置だけが5分の1になる <sub>`panel sheet with a scale`</sub>
- 部品は後ろのDINレールを隠す。塗りつぶした外形をレールの線の後に描く <sub>`panel sheet with a scale`</sub>
- エージェントが編集している間は、表示言語の文でラベルを表示する <sub>`the label shown while an agent edits the drawing`</sub>
- エージェントの編集が終わると、ラベルを表示しない <sub>`the label shown while an agent edits the drawing`</sub>

### search

- 「すべて」チップは対象を絞らない <sub>`検索バーのフィルタ`</sub>
- 「ネット」チップはネット名と線番の両方を探す(図面上はどちらもネットの名前) <sub>`検索バーのフィルタ`</sub>
- 参照記号・型番・テキストのチップはそれぞれ1種類だけに絞る <sub>`検索バーのフィルタ`</sub>
- チップはデザインどおり「すべて/参照記号/型番/ネット/テキスト」の順に並ぶ <sub>`検索バーのフィルタ`</sub>
- Enterは次の結果へ進み、末尾まで行くと先頭へ回り込む <sub>`Enter巡回`</sub>
- Shift+Enterは前の結果へ戻り、先頭からは末尾へ回り込む <sub>`Enter巡回`</sub>
- まだ何も選んでいなければ、Enterで先頭、Shift+Enterで末尾を選ぶ <sub>`Enter巡回`</sub>
- 結果が0件なら選択は無いまま(巡回しても何も起きない) <sub>`Enter巡回`</sub>
- 行クリックのジャンプ先は「そのヒットのシート」と「選択する1エンティティ」 <sub>`結果行`</sub>
- 所在の列はシート名とゾーンを中黒でつないで出す <sub>`結果行`</sub>
- シンボルのヒットの種別欄は、そのシンボルがデバイスで果たす機能で説明する <sub>`結果行`</sub>
- 機能を持たないヒット(ネット名・線番・注記)は検索の対象種別そのもので説明する <sub>`結果行`</sub>
- ツリーとSurferでは、デバイス名の下に並ぶので種別を略した呼び名を使う <sub>`結果行`</sub>
- ⌘Fで検索バーが開く <sub>`検索バー`</sub>
- Escで検索バーと結果パネルが閉じ、検索語は次に開いたときのために残る <sub>`検索バー`</sub>
- 検索すると件数が出て、結果パネルが開く <sub>`検索バー`</sub>
- 検索語が空なら検索そのものを行わず、結果を捨ててパネルを閉じる <sub>`検索バー`</sub>
- 「すべて」のときは対象を絞らずに検索する <sub>`フィルタチップ`</sub>
- チップを切り替えると、その対象で検索し直す <sub>`フィルタチップ`</sub>
- 前後の空白は検索語から落とす <sub>`フィルタチップ`</sub>
- Enterで次のヒットへ進み、末尾からは先頭へ回り込む <sub>`Enter巡回と行クリック`</sub>
- Shift+Enterで前のヒットへ戻る <sub>`Enter巡回と行クリック`</sub>
- 結果が0件なら巡回しても何も選ばれない <sub>`Enter巡回と行クリック`</sub>
- 結果パネルの行をクリックすると、その行が巡回位置になる <sub>`Enter巡回と行クリック`</sub>
- 検索し直すと巡回位置は先頭より前(未選択)に戻る <sub>`Enter巡回と行クリック`</sub>
- パネルの✕は結果パネルだけ閉じ、検索バーは開いたままにする <sub>`Enter巡回と行クリック`</sub>
- 検索語を変えて続けて検索したとき、前の検索語の結果が遅れて届いても、最後の検索語の結果を表示する <sub>`検索の応答が前後して届く場合`</sub>
- 検索中にEscで閉じるか検索語を消した場合、あとから届いた結果で結果パネルが開くことはない <sub>`検索の応答が前後して届く場合`</sub>

### shapes

- 新しい図形は既定色・細線・塗りなし・実線で始まる(何も設定せずに引いた線が図枠と同じ見た目になる) <sub>`shape geometry`</sub>
- 矩形は対角の2点で、どの向きにドラッグしても同じ矩形になる <sub>`shape geometry`</sub>
- 円は中心と円周上の点で表すので、半径はその2点の距離になる <sub>`shape geometry`</sub>
- 折れ線は描いた点をそのまま順に持ち、外接矩形は全ての点を含む <sub>`shape geometry`</sub>
- 矩形・線・円は2点ちょうど、折れ線は何点でもよい(Rust側と同じ規則) <sub>`shape geometry`</sub>
- 線幅は0.1〜2.0mmの範囲だけを受け付ける(Commandエンジンと同じ範囲) <sub>`shape geometry`</sub>
- 図形は色トークンの画面色で描かれ、選択中は選択色が優先する <sub>`shape colours on screen`</sub>
- 塗りは下の配線・記号が透けて読める薄さで塗り、塗り無しは塗らない <sub>`shape colours on screen`</sub>
- 破線の刻みはハーネス境界と同じ3mm/2mm <sub>`shape colours on screen`</sub>
- 矩形は輪郭の線で掴む(塗りの下にある配線を選べるように、面の中では掴まない) <sub>`shape hit testing`</sub>
- 円は円周の上で掴む(中心も外側も掴まない) <sub>`shape hit testing`</sub>
- 線と折れ線はどの区間の上でも掴める <sub>`shape hit testing`</sub>
- 作図の確定は add_entity コマンド1本になる(undo一発で消える) <sub>`shape commands`</sub>
- クリックしただけのつぶれた図形はコマンドを送らない(誤操作で点だけの図形が生まれない) <sub>`shape commands`</sub>
- 折れ線をダブルクリックで確定したときに重なる最後の点は1つにまとめられる <sub>`shape commands`</sub>
- 見た目の編集は update_entity コマンドになり、何も変わっていなければ送らない <sub>`shape commands`</sub>
- 範囲外の線幅は送らない(エンジンも同じ範囲で拒否する) <sub>`shape commands`</sub>
- 図形以外のエンティティにはコマンドを作らない <sub>`shape commands`</sub>
- シートの図形を数えると図形だけが返る(ハーネス境界は混ざらない) <sub>`shape commands`</sub>
- 作図ツールのidは4種の図形にひとつずつ対応する <sub>`shape commands`</sub>
- 図形は電線リストのハーネス列を汚さない(筐体をハーネスで囲まなくてよくなる理由) <sub>`shapes and the reports`</sub>
- 終点に矢印を付けた線・折れ線には三角が付く。先端は最後の点で、最後の区間の向きを向き、長さは2mm+線幅の2倍。指定が無いとき・矩形・長さ0の線には付かない <sub>`arrow at the end of a line`</sub>

### sheetScale

- 尺度は盤レイアウトシートだけに効き、一覧に無い値は1:1として扱う <sub>`scale of a panel layout sheet`</sub>
- 尺度1:5では、用紙がシート上の5倍の範囲になる <sub>`scale of a panel layout sheet`</sub>
- 表題欄の尺度は、盤レイアウトシートではシートの尺度、回路図シートでは入力した文字になる <sub>`scale of a panel layout sheet`</sub>
- ゾーンは実寸ではなく用紙上の位置で決まる <sub>`scale of a panel layout sheet`</sub>
- 寸法値は実寸のままで、寸法の隙間は用紙上の大きさになる <sub>`scale of a panel layout sheet`</sub>
- 新しい寸法線は、端点から用紙上で同じだけ離して置く <sub>`scale of a panel layout sheet`</sub>
- バルーン、ダクトの斜線、2つの表の大きさは用紙上の大きさになる <sub>`scale of a panel layout sheet`</sub>
- 自由な文字の高さは用紙上の大きさで、保存した値は変えない <sub>`scale of a panel layout sheet`</sub>
- A0の1:20でも用紙全体が画面に収まる <sub>`scale of a panel layout sheet`</sub>
- 図枠の内側に尺度を掛けた大きさに収まれば、何も知らせない <sub>`outline that does not fit the frame`</sub>
- 収まらなければ、収まる尺度を大きく描ける順に挙げる <sub>`outline that does not fit the frame`</sub>
- どの尺度でも収まらなければ、候補は空になる <sub>`outline that does not fit the frame`</sub>
- どの尺度でも収まらない盤枠があるときは、いちばん小さく描く尺度でも収まらない盤枠を知らせる <sub>`outline that does not fit the frame`</sub>
- 盤枠の無いシートと回路図シートは対象にしない <sub>`outline that does not fit the frame`</sub>

### sheets

- シートを追加するときに種別を選べる。盤レイアウトを選ぶと盤シートが1枚増える。 <sub>`sheet kind (schematic / panel)`</sub>
- 種別に回路図を選ぶと、これまでどおりの回路図シートが増える。 <sub>`sheet kind (schematic / panel)`</sub>
- 名前は種別ごとに数える (回路図が3枚あっても最初の盤は「Panel1」になる)。 <sub>`sheet kind (schematic / panel)`</sub>
- すでに同じ名前のシートがあるときは、空いている番号まで数を進める。 <sub>`sheet kind (schematic / panel)`</sub>
- 前後に空白のある古い名前も使用中と数える (エンジンと同じ規則) <sub>`sheet kind (schematic / panel)`</sub>
- 用紙は表示中のシートに合わせる (盤シートだけA4になってしまわない)。 <sub>`sheet kind (schematic / panel)`</sub>
- 種別を書いていない古いシートは回路図シートとして扱う。 <sub>`sheet kind (schematic / panel)`</sub>
- 図面タブの「シート種別」の表示は種別ごとの文言になる。 <sub>`sheet kind (schematic / panel)`</sub>

### simCaseView

- 選んだ部品で編集できる値は役割で決まり、どの部品でもピン定格を最後に足す <sub>`simulation case view helpers`</sub>
- 短絡の印は電線の始点かピンの点、断線の印は電線の長さの半分の所に置き、消えた対象は飛ばす <sub>`simulation case view helpers`</sub>
- 同梱の電池、ヒューズ、出力機器、リレーのコイル、LED は、役割の指定が無くても役割に合う値を編集できる <sub>`simulation case view helpers`</sub>
- シンボルに役割の指定があれば、id や分類より指定を使う <sub>`simulation case view helpers`</sub>
- 計算ケースの「図面の値」は、計算と同じ順に、属性、入力値、部品DBの値から読む <sub>`the value of the drawing beside a case value`</sub>
- タイマのコイルと電磁弁は負荷、6端子の電動機は計算しないので負荷の値を編集しない <sub>`roles of the tutorial symbols`</sub>
- 値の欄は、属性の名前ではなくプロパティパネルと同じ項目名を、どの言語でも表示する <sub>`roles of the tutorial symbols`</sub>

### simMenu

- 電線の上では「ここで短絡」と「ここで断線」が出る <sub>`simulation right-click menu`</sub>
- ケースに既にその電線の故障があれば「この条件を外す」も出る <sub>`simulation right-click menu`</sub>
- 部品の上では、マウスに一番近いピンで「ピン N で短絡」が出る <sub>`simulation right-click menu`</sub>
- 端子番号のある接点では、記録するのはシンボルのピン、表示するのは図面に印字した端子番号 <sub>`simulation right-click menu`</sub>
- ケースに既にその部品のピンの短絡があれば「この条件を外す」も出る <sub>`simulation right-click menu`</sub>
- 何も無い所や、電線・部品以外 (接続点など) では何も出さない <sub>`simulation right-click menu`</sub>
- コネクタ接点の上では、ピン番号ではなく極の番号がピンとして選ばれる <sub>`simulation right-click menu`</sub>
- 定義の引けない部品やピンの無い部品では短絡を出さない <sub>`simulation right-click menu`</sub>
- 切り替えられる部品の上では「操作した状態にする」と「開路にする」が出る <sub>`simulation right-click menu`</sub>
- ヒューズと遮断器は常に閉じているので、「開路にする」だけが出る <sub>`simulation right-click menu`</sub>
- サーマルリレーのヒータでは、同じ機器の接点が図面にあるときだけ「操作した状態にする」も出る <sub>`simulation right-click menu`</sub>
- すでに操作指定があるヒューズでは「操作を解除」が出る <sub>`simulation right-click menu`</sub>
- ランプ、コイル、電源、コネクタ接点のように切り替えない部品では出さない <sub>`simulation right-click menu`</sub>
- ケースで操作中、開路中の部品では「操作を解除」「開路を解除」が出る <sub>`simulation right-click menu`</sub>
- 参照記号の無い部品では操作も開路も出さない <sub>`simulation right-click menu`</sub>

### simOverlay

- 負荷率 0.8 未満と限度の無いものは色なし、0.8〜1.0 は注意 (橙)、1.0 を超えると超過 (赤) <sub>`simulation overlay`</sub>
- 超過の札は「電流 (小数1桁) A / 限度 A」 <sub>`simulation overlay`</sub>
- 重ねる表示には注意と超過だけが入り、超過にだけ札が付く <sub>`simulation overlay`</sub>
- 計算の後で消された電線・部品は重ねる表示から外れる <sub>`simulation overlay`</sub>
- 許容電流を超えた区間ケーブルも、電線と同じように重ねる表示に入る <sub>`simulation overlay`</sub>
- 許容電流を超えた電源も、部品として重ねる表示に入る <sub>`simulation overlay`</sub>
- 古い結果 (loads の無い結果) でも空の表示になり、落ちない <sub>`simulation overlay`</sub>
- プローブは電流・電圧・限度・負荷率を読める文字にし、限度が無ければ限度と負荷率は出さない <sub>`simulation overlay`</sub>
- 計算していない電線と部品のピンは 0 ではなく「なし」にし、戻り側の 0 V はそのまま表示する <sub>`simulation overlay`</sub>
- ネット電圧は、計算していないネットを「なし」、0 V のネットを「0.00 V」と表示する <sub>`simulation overlay`</sub>
- 0.01 A より小さい電流は小数第3位まで出し、流れていない電流と区別する <sub>`simulation overlay`</sub>

### stripSplit

- 範囲とカンマ区切りを端子の番号にする <sub>`parsePoles`</sub>
- 読めない指定、逆順、重複、0はnullにする <sub>`parsePoles`</sub>
- 続く番号は範囲にまとめる <sub>`polesToString`</sub>
- strip_polesがあればその番号、無ければ1から順 <sub>`symbolPoles`</sub>
- 指定した端子を新しいシンボル、残りをいまのシンボルにする <sub>`planSplit`</sub>
- 空、すべて、無い端子、読めない指定はそれぞれの理由になる <sub>`planSplit`</sub>
- はじめの指定は後ろ半分で、端子が1つなら空 <sub>`planSplit`</sub>

### stripSplitWiring

- どの回転と反転でも、移す端子に着く配線の数を数え、端から分けるときは詰まる端子がない <sub>`wiring of a split terminal strip`</sub>
- 配線した端子が詰まる分け方では、詰まる端子と、先に分ける端子を示す <sub>`wiring of a split terminal strip`</sub>
- 詰まる端子にも詰める先にも配線がなければ、途中の端子を分けられる <sub>`wiring of a split terminal strip`</sub>
- ネットラベル、接続点、ほかのシンボルのピンだけが着く端子も、配線した端子として扱う <sub>`wiring of a split terminal strip`</sub>

### strokeFont

- 半角の大文字の高さはフォントサイズの0.72倍、送りは0.432倍。全角の字は2倍送る <sub>`stroke font layout`</sub>
- 英数字を全角にするとASCIIは全角の字で描かれ、全角の字が無い文字は半角の字で描く <sub>`stroke font layout`</sub>
- 字間は文字の間だけを広げ、最後の字の後ろは広げない。空白は線なしで送る <sub>`stroke font layout`</sub>
- フォントに無い字を1つでも含む文字列は配置しない <sub>`stroke font layout`</sub>
- 線の太さはフォントサイズの0.07倍で0.13より細くならず、太字は1.5倍 <sub>`stroke font layout`</sub>
- 文字の幅は、フォントが有効な間だけ線の幅になり、外すと見積もりの幅へ戻る <sub>`stroke font layout`</sub>
- withLatin は有効なフォントの英数字の字を一時的に上書きし、終わると元へ戻す <sub>`stroke font layout`</sub>
- キャンバス用の配置は大きさ1で一度だけ求めて覚え、同じ文字列・字間なら同じものを返す。フォントに無い字を含む文字列も「無い」と覚える <sub>`canvas layout cache`</sub>
- 英数字の字 (半角・全角) が違えば別の配置になる <sub>`canvas layout cache`</sub>
- 書体を切り替えると覚えた配置を捨てる (同じidで中身の違うフォントでも古い線を描かない) <sub>`canvas layout cache`</sub>
- 覚える文字列の数には上限があり、超えると古いものから捨てる <sub>`canvas layout cache`</sub>
- プレビューの描画の間だけはシステムの書体で描き (線の字にしない)、終わると (例外でも) プロジェクトの書体へ戻す <sub>`system font for previews`</sub>
- 字形は1つのidにつき1回だけ取りに行き、成功した結果を使い回す <sub>`glyph loading`</sub>
- 取得に失敗したら null を返し、その失敗は覚えない (次に読み込むときにまた取りに行く) <sub>`glyph loading`</sub>
- 配置は Rust 側と共有のケース表のとおりの幅と最初の点になる (二つの描画で字の位置が食い違わない) <sub>`shared layout cases`</sub>
- 書体にペンの太さがあると、文字は大きさによらずその太さで描かれ、太字は1.5倍になる。無ければ太さは大きさに比例する <sub>`text pen`</sub>
- 書体の設定のペンの太さは0.1〜1.0mmだけを使う。範囲外・未設定は無いものとして扱う <sub>`text pen`</sub>
- 書体の字間は全ての文字の送りに掛かり、注記の字間はさらにそれに掛かる。字間1のときの幅を基準に、送りの分だけ幅が変わる <sub>`letter spacing of the font and of a note`</sub>
- 字間は0.3〜3だけを使う。範囲外・未設定は1として扱う <sub>`letter spacing of the font and of a note`</sub>
- 横の伸縮率は字形の x と幅の両方に掛かる。書体が0.5なら幅は半分、字の横線も半分の長さになり、高さは変わらない。注記の伸縮率はさらに掛かる <sub>`horizontal stretch of the font and of a note`</sub>
- 横の伸縮率は0.3〜3だけを使う。範囲外・未設定は1として扱う <sub>`horizontal stretch of the font and of a note`</sub>
- 書体の横の伸縮率は図枠の文字には効かない。図枠の文字の範囲の中では伸縮率なしの幅になり、出ると戻る <sub>`frame text and the font stretch`</sub>

### surfer

- 参照記号のあるシンボルをAlt+クリックすると、同じデバイスの全機能が所在つきで並ぶ <sub>`参照サーフィン (Surfer)`</sub>
- ネットラベルをAlt+クリックすると、同名ラベルの所在が自分のシートも含めて並ぶ <sub>`参照サーフィン (Surfer)`</sub>
- 線番のついたワイヤをAlt+クリックすると、同じ線番のワイヤが全部並ぶ <sub>`参照サーフィン (Surfer)`</sub>
- 所在の並びはシート順→ゾーン順→id順で決まり、同じ図面なら常に同じ順になる <sub>`参照サーフィン (Surfer)`</sub>
- 名前も番号も付いていない要素ではポップアップを出さない <sub>`参照サーフィン (Surfer)`</sub>
- 図面に置かれていない参照記号(デバイスが見つからない)ではポップアップを出さない <sub>`参照サーフィン (Surfer)`</sub>
- 行を選ぶと、その所在のシートへ切り替えてエンティティを選択+ズームする <sub>`参照サーフィン (Surfer)`</sub>
- ↑↓の巡回は検索のEnter巡回と同じ規則で、端まで行くと回り込む <sub>`参照サーフィン (Surfer)`</sub>
- 参照記号のあるシンボルをAlt+クリックすると、同じデバイスの所在一覧が開く <sub>`Surferポップアップ`</sub>
- 巡回はクリックした要素そのものから始まる <sub>`Surferポップアップ`</sub>
- 巡回先の無い要素ではポップアップを出さない <sub>`Surferポップアップ`</sub>
- ↑↓で所在を巡回し、端まで行くと回り込む <sub>`Surferポップアップ`</sub>
- 行をクリックするとその所在が選ばれ、範囲外の行は無視される <sub>`Surferポップアップ`</sub>
- Escで閉じると巡回位置も先頭へ戻る <sub>`Surferポップアップ`</sub>

### symbolEditor

- キャンバスのクリック位置は必ず2.5mmグリッドの交点へ吸い付く <sub>`symbol editor canvas geometry`</sub>
- 原点より左上(マイナス側)をクリックしてもグリッドに吸い付く <sub>`symbol editor canvas geometry`</sub>
- 図形の上に乗っている接続点をクリックすると、図形ではなく接続点が選ばれる <sub>`symbol editor canvas geometry`</sub>
- 図形が重なっている場所では、あとから描いた図形が選ばれる <sub>`symbol editor canvas geometry`</sub>
- 何も無いところをクリックすると選択は外れる <sub>`symbol editor canvas geometry`</sub>
- 属性テキストは配置位置をクリックして選べる <sub>`symbol editor canvas geometry`</sub>
- 図形をドラッグすると、その図形の全ての点が同じ量だけ動く <sub>`symbol editor canvas geometry`</sub>
- 新しい接続点の番号は、いま一番大きい番号の次になる(最初は1番) <sub>`symbol editor canvas geometry`</sub>
- 方向ボタンで足した接続点は、図形の外側1グリッドの位置にグリッドに乗って置かれる <sub>`symbol editor canvas geometry`</sub>
- 同じ方向にもう1本足しても、接続点が同じ点に重なることはない <sub>`symbol editor canvas geometry`</sub>
- 過不足のないシンボルは指摘ゼロで保存できる <sub>`symbol editor validation`</sub>
- free_pins を付けたシンボルは、グリッド外の接続点があっても保存前チェックを通る。座標が数でなければ指摘される <sub>`symbol editor validation`</sub>
- ネット名を固定 (net) と値から取る (net_from_value) の両方で決めたシンボルは指摘され、どちらか一方なら通る <sub>`symbol editor validation`</sub>
- 貫通 (through) のシンボルは、同じ番号の接続点が2つ以上なければ指摘される <sub>`symbol editor validation`</sub>
- 2.5mmグリッドから外れた接続点は保存前に指摘される <sub>`symbol editor validation`</sub>
- 同じ位置に同じ番号の接続点が2つあると保存前に指摘される <sub>`symbol editor validation`</sub>
- 同じ位置に別番号の接続点が重なっていると保存前に指摘される <sub>`symbol editor validation`</sub>
- 離れた2点に同じ番号を置くのは正しい(端子台の貫通端子)ので指摘しない <sub>`symbol editor validation`</sub>
- 参照記号(TAG)の属性スロットが無いと保存できない <sub>`symbol editor validation`</sub>
- 同梱シンボルと同じidは、既存図面の記号が変わってしまうので使えない <sub>`symbol editor validation`</sub>
- idが空・英数字以外・名前や接頭辞が空・図形0個・接続点0個はいずれも保存できない <sub>`symbol editor validation`</sub>
- 指摘は見つかった分を全部返すので、直しては保存し直す回数が減る <sub>`symbol editor validation`</sub>
- 保存前チェックは「グリッド」「番号の重複」「必須属性」「任意属性」の4行を必ず出す <sub>`symbol editor pre-save checklist`</sub>
- 過不足のないシンボルでは、任意属性が未配置なら注意、それ以外は合格になる <sub>`symbol editor pre-save checklist`</sub>
- 任意属性をすべて配置すると4行すべてが合格になる <sub>`symbol editor pre-save checklist`</sub>
- 問題のある行はエラーになり、残りの理由は5行目以降に並ぶ <sub>`symbol editor pre-save checklist`</sub>
- エラーが1つでもあるあいだは保存ボタンを押せない <sub>`symbol editor pre-save checklist`</sub>
- 空から始めると、参照記号(TAG)の置き場だけが入った白紙の下書きになる <sub>`symbol editor store`</sub>
- 既存シンボルを複製して開くと、その図形と接続点がそのまま下書きに入る <sub>`symbol editor store`</sub>
- 図形を描き足すと、その図形が選択された状態になる <sub>`symbol editor store`</sub>
- 選択した図形はドラッグで動かせる <sub>`symbol editor store`</sub>
- 選択した図形・接続点は削除できる <sub>`symbol editor store`</sub>
- 方向ボタンで足した接続点には次の番号が付き、2.5mmグリッドに乗る <sub>`symbol editor store`</sub>
- キャンバスで置いた接続点も、クリック位置に関わらずグリッドの交点に乗る <sub>`symbol editor store`</sub>
- 接続点の番号・名前・方向は表から書き換えられる <sub>`symbol editor store`</sub>
- 属性テキストは置いたり外したりでき、外した属性はチェックで注意になる <sub>`symbol editor store`</sub>
- シンボル情報 (id・名前・接頭辞・検索キー) は右のフォームから書き換えられる <sub>`symbol editor store`</sub>
- 保存先のパスはidに追従する (フッタに出るパス) <sub>`symbol editor store`</sub>
- 同梱シンボルと同じidにすると、保存前チェックがエラーになり保存できない <sub>`symbol editor store`</sub>
- グリッド外の接続点・番号の重複・必須属性の欠落は保存前チェックに出る <sub>`symbol editor store`</sub>
- 保存すると下書きがそのままユーザーライブラリへ書かれ、保存先のパスが返る <sub>`symbol editor store`</sub>
- 保存に成功すると未保存の変更が消え、部品挿入の一覧も読み直される <sub>`symbol editor store`</sub>
- 保存が拒否されたら何も書かれず、理由が全部そのまま出る <sub>`symbol editor store`</sub>
- 未保存の変更があるまま閉じようとすると、いったん確認を出して閉じない <sub>`symbol editor store`</sub>
- 「複製から新規」のピッカーは、同梱もユーザーも合わせた全シンボルから選べる <sub>`symbol editor store`</sub>

### symbolLibrary

- 検索語は英語名・日本語名・シンボルidのどれに当たっても一致する <sub>`symbolMatchesQuery`</sub>
- 名称に無い現場の呼び方 (NFB・マグネットスイッチ等) も検索キーワードで見つかる <sub>`symbolMatchesQuery`</sub>
- 空の検索語はすべてのシンボルに一致する <sub>`symbolMatchesQuery`</sub>
- シンボルはライブラリの並び順のままカテゴリごとにまとまる <sub>`groupSymbolsByCategory`</sub>
- 検索語を渡すと一致するシンボルだけが残り、空になったカテゴリは消える <sub>`groupSymbolsByCategory`</sub>
- 日本語で使っているときは日本語名、英語のときは英語名が一覧に出る <sub>`symbolName`</sub>
- 片方の名前しか無いシンボルは、あるほうの名前が出る <sub>`symbolName`</sub>
- 名前がどちらも空ならシンボルidが出る(一覧から行が消えない) <sub>`symbolName`</sub>

### terminalJumpers

- ジャンパは離れた端子どうしも指定でき、同じ端子どうしは捨てられる <sub>`parseJumperSpec`</sub>
- 複数のジャンパはそれぞれ組として残り、端子番号順に並ぶ <sub>`parseJumperSpec`</sub>
- 空文字や読めない記述はジャンパ無しとして扱う <sub>`parseJumperSpec`</sub>
- 多段端子台では段記号付きのジャンパ(同じ極の段をまたぐ組・同じ段の隣の極)だけが通る <sub>`parseJumperSpec`</sub>
- 多段端子台に段記号なしの指定("1-2")を書いても、どの段か決まらないので捨てられる <sub>`parseJumperSpec`</sub>
- 多段端子台の端子番号に段記号がなければ、番号だけの指定でジャンパを読む <sub>`parseJumperSpec`</sub>
- 端子台に無い段を指すジャンパ("1a-1c")は捨てられ、斜めの組("1a-2b")は通る <sub>`parseJumperSpec`</sub>
- 離れた端子どうしのジャンパにはバーを描かない <sub>`jumper bars`</sub>
- ジャンパバーの寸法(線幅・端子の印の半径・端子番号の文字高さ)はRust側と同じ数値になる <sub>`jumper bar dimensions`</sub>
- 同じ列の2端子を繋ぐジャンパは、列の中心線上の2つの印の隙間だけに描かれる <sub>`jumperBars`</sub>
- ジャンパバーの長さは、その端子台の端子の間隔から両端の印の半径を引いた長さちょうどになる <sub>`jumperBars`</sub>
- 段をまたぐジャンパは、極の行の上、2つの段の列の印の隙間に描かれる <sub>`jumperBars`</sub>
- バーの両端はちょうど自分の端子の印の縁の上にあり、ほかのどの端子よりも自分の端子に近い <sub>`jumperBars`</sub>
- ジャンパバーは、どの端子番号の文字にも重ならない <sub>`jumperBars`</sub>
- 複数のジャンパはそれぞれ独立した線分になる <sub>`jumperBars`</sub>
- 端子台に無い端子番号を指すジャンパは線分を作らない <sub>`jumperBars`</sub>
- 個数が合い、重複も空要素も無ければ妥当 <sub>`validTerminalNumbers`</sub>
- ピン数と合わない個数は無効 <sub>`validTerminalNumbers`</sub>
- 重複したラベルは無効 <sub>`validTerminalNumbers`</sub>
- 空要素は無効 <sub>`validTerminalNumbers`</sub>
- 判定はtrim後の値で行う: ラベル前後の空白は無視し、空白しか違わない2つは重複と数え、空白だけのラベルも無効 (Rust側とparity) <sub>`validTerminalNumbers`</sub>
- 保存形の区切り記号 (カンマ) を含むラベルは無効 (読み戻すと端子の個数が変わってしまう) <sub>`validTerminalNumbers`</sub>
- 対応表は生のピン番号と表示ラベルを相互変換し、知らない番号はそのまま返す (Rust側 TerminalLabels とparity) <sub>`terminalLabels / rewriteJumperLabels`</sub>
- 端子台以外のシンボルには対応表を作らない (上書きは端子台だけの仕組み) <sub>`terminalLabels / rewriteJumperLabels`</sub>
- ジャンパ指定の書き換えは認識できた端子番号だけを置き換え、空白・読めない項目・存在しない端子を含む項目はそのまま残す (逆向きで元の文字列へ戻る。Rust側 rewrite_jumper_labels とparity) <sub>`terminalLabels / rewriteJumperLabels`</sub>
- attrs["terminal_numbers"]が無ければシンボル既定の番号のまま <sub>`terminalNumbersOfInstance / terminalLabels`</sub>
- 妥当な上書きはピン順のラベルとして使われ、生の番号→上書きラベルの対応が引ける <sub>`terminalNumbersOfInstance / terminalLabels`</sub>
- 個数が合わない上書きは既定の番号へフォールバックする <sub>`terminalNumbersOfInstance / terminalLabels`</sub>
- 開始番号から刻み1でピン順に振る (単段) <sub>`terminalRenumberPlan`</sub>
- 多段端子台は段記号を保ったまま極だけ採番するので、同じ極の全段が同じ番号を共有する <sub>`terminalRenumberPlan`</sub>
- 増分と接頭辞はどちらも効く <sub>`terminalRenumberPlan`</sub>
- 極数と段数は端子番号から数え、単段の端子台は段数1になる <sub>`level change helpers (Rust側 poles_and_levels_of / multilevel_id / relabel_for_levels の双子)`</sub>
- 段数を変えたsymbol_idは、段数1のとき`_1l`の別名ではなく単段のidへ正規化される <sub>`level change helpers (Rust側 poles_and_levels_of / multilevel_id / relabel_for_levels の双子)`</sub>
- 端子台以外のシンボルと範囲外の段数はnull (プレビューを出さない) <sub>`level change helpers (Rust側 poles_and_levels_of / multilevel_id / relabel_for_levels の双子)`</sub>
- 段を増やすと極ごとのラベルに段記号が付き、減らすと残る段のラベルだけになる (段数1では段記号が落ちる) <sub>`level change helpers (Rust側 poles_and_levels_of / multilevel_id / relabel_for_levels の双子)`</sub>
- 末尾が英字でない上書きラベル (接頭辞付きの`X11`) は段記号を外す対象にならず、そのまま土台になる <sub>`level change helpers (Rust側 poles_and_levels_of / multilevel_id / relabel_for_levels の双子)`</sub>
- 段aのラベルの末尾が段aの記号以外の文字 (別の文字で終わる手書きの上書き) では土台から取り除かず、2極の土台が同じ文字列に潰れて重複することもない (Task 3再レビューの持ち越し) <sub>`level change helpers (Rust側 poles_and_levels_of / multilevel_id / relabel_for_levels の双子)`</sub>
- 指定した端子の後ろに挿入すると、symbol_idは末尾に1極増え、番号列はそれより後ろが繰り下がって空いた番号を新しい予備が引き継ぐ <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- 挿入位置を指定しない (末尾) と、番号は繰り下がらずそのまま続く <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- 接頭辞付きのラベル (A1..A8) でも数字の部分だけを繰り下げ、接頭辞は保たれる (Rust側 inserting_a_spare_keeps_a_prefixed_labels_prefix と同じ値) <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- 2回目の挿入は番号順 (チャートの並び) で位置を数えるので、1回目で末尾に足した極があっても末尾・途中のどちらへも挿入できる (Rust側 inserting_a_second_spare_counts_the_position_in_the_charts_order と同じ値) <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- 「空き番号のまま残す」(renumberFollowing=false) では後ろの番号を変えず、空いていた番号を予備が取る (Rust側 leaving_the_following_numbers_alone_gives_the_spare_the_vacant_number と同じ値) <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- 「空き番号のまま残す」で予備の番号が既存の端子とぶつかるときはnull (Rust側は理由付きで拒否) <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- 挿入位置のラベルに数字が無い ("予備") ときはnull (Rust側は理由付きで拒否) <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- 0個以下の指定はnull (プレビューを出さない) <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- 端子台に無い端子番号を挿入位置に指定するとnull <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- 多段端子台では、挿入した1つの予備極が段の数だけの端子になる <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- 増分2で採番した表示ラベル(11,13,15,17)でも、表示ラベルで書いたジャンパがそのまま通る <sub>`parseJumperSpec with an overridden display order`</sub>

### textSize

- 図面の文字は図形と同じ割合で拡大・縮小し、画面上で小さすぎて読めない大きさになったら描かない (大きさ 0) <sub>`drawing text size on screen`</sub>
- 読めないほど小さい文字はフォントを変えずに描かない。0px を指定すると WebKit は無視して直前の大きさで描くため <sub>`drawing text size on screen`</sub>
- ストロークフォントが有効なら、文字は文字の色・サイズに応じた太さの丸い線で、揃えに合わせた位置に描かれる <sub>`drawing text size on screen`</sub>
- ストロークフォントで描いた後も、線の色・太さ・端の形は描く前のまま残る (後に描く記号や配線の線が文字の線にならない) <sub>`drawing text size on screen`</sub>
- 線の太さは図面の mm で決まり (0.07 × 文字の高さ、0.13 mm 以上)、画面ではそれを拡大率倍した太さ (1px 未満にはしない)。SVG と同じ太さになる <sub>`drawing text size on screen`</sub>
- 線を1.5倍の太さにするのは bold の指定だけ。画面の文字だけを少し太くする 600 は、SVG と同じく線の太さを変えない <sub>`drawing text size on screen`</sub>
- 文字の縦の基準 (textBaseline) に合わせて線の字の位置を変える: middle は大文字の高さの中央、top は大文字の上端、bottom は字の格子の下端が指定の y に来る <sub>`drawing text size on screen`</sub>
- フォントに無い字を含む文字列と、ストロークフォントが無いときは、従来どおり文字として描く <sub>`drawing text size on screen`</sub>
- Path2D が使える画面では、同じ文字列の線の形を一度だけ作り、大きさや位置が違っても使い回す <sub>`drawing text size on screen`</sub>

### textStyle

- 注記の色はどれも名前付きトークンで、既定のトークンも必ずその中にある <sub>`note styling`</sub>
- 生の色コードは色トークンではないので、図面に紛れ込むことはない <sub>`note styling`</sub>
- 色を指定していない注記は画面でも既定色で描かれ、トークンを指定すればその色になる <sub>`note styling`</sub>
- 選択中の注記は色トークンより選択ハイライトが優先されるので、選んだものが分かる <sub>`note styling`</sub>
- 3つの基準位置はCanvas2Dの3つの寄せ方に対応し、既定は従来どおりの左揃えになる <sub>`note styling`</sub>
- 左揃えの注記は基準点から右へ広がる箱で掴め、箱の高さは文字高さぶんある <sub>`note hit box`</sub>
- 中央揃え・右揃えの注記は、基準点の左側にも箱が広がるので同じように掴める <sub>`note hit box`</sub>
- 長い文字の注記ほど掴める箱も広くなるので、書いた文字のどこを押しても選べる <sub>`note hit box`</sub>
- 機能ラベルの属性が無いシンボルには、余分に描くものが無い <sub>`function label`</sub>
- 空白だけの機能ラベルは「無し」と同じ扱いになり、前後の空白は取り除かれる <sub>`function label`</sub>
- スロットを持たない同梱シンボルでは、機能ラベルは外形のすぐ下・基準点を中心に置かれる <sub>`function label`</sub>
- シンボル定義がFUNCTIONスロットを持つ場合は、そのスロットの位置と文字高さに従う <sub>`function label`</sub>
- 注記の回転は90・180・270度だけを描く。0度・90度刻みでない値・値なしは回さない <sub>`note rotation`</sub>
- 90・180・270度回した注記の箱は、文字と一緒に基準点を中心に回る。回していない注記の箱は変わらない <sub>`box of a turned note`</sub>

### titleBlockHit

- 表題欄の内側と端は当たり、外は当たらない <sub>`title block hit test`</sub>
- 盤レイアウトシートでは、尺度の分だけ離れた座標が表題欄になる <sub>`title block hit test`</sub>

### viewClasses

- エンティティ種別を表示クラスへ対応付ける(ジャンクションは配線扱い) <sub>`entityViewClass`</sub>
- VIEW_CLASSESは全クラスを一意に列挙する(線番・配線注記・ハーネス・図形・盤レイアウトを加えて12クラス) <sub>`entityViewClass`</sub>
- 表示クラスは初期状態で全て表示ONになっている(線番・配線注記・ハーネスも最初から見える) <sub>`view class visibility`</sub>

### viewport

- ワールド⇔スクリーン変換は往復可能で、ズームはアンカー点を固定する <sub>`Viewport`</sub>
- パンはスクリーンpx単位でビューを動かす <sub>`Viewport`</sub>
- スナップは既定で2.5mmグリッドへ丸める <sub>`Viewport`</sub>
- ズーム倍率は妥当な範囲に制限される <sub>`Viewport`</sub>
- 範囲を指定して合わせると、余白を残して中央に収まる <sub>`Viewport`</sub>
- 部品1つのような小さい範囲は、上限の倍率より大きく拡大しない <sub>`Viewport`</sub>
- 大きさの無い範囲(1点)は、上限の倍率でその点を中央に表示する <sub>`Viewport`</sub>
- 幅の無い範囲(縦線)は、高さに合わせて倍率を決める <sub>`Viewport`</sub>
- キャンバスが余白より小さくても、倍率は下限を下回らない <sub>`Viewport`</sub>
- 保存した表示位置は、ビューを動かした後でも元に戻せる <sub>`Viewport`</sub>
- 高解像度ディスプレイ (倍率2) では、キャンバスの実ピクセル数を画面上の大きさの2倍にする (図面がぼやけない) <sub>`the pixel size of the drawing canvas`</sub>
- 普通のディスプレイ (倍率1) では、実ピクセル数は画面上の大きさと同じ <sub>`the pixel size of the drawing canvas`</sub>
- 倍率が半端な値 (1.5) のときは、実ピクセル数を整数に丸める <sub>`the pixel size of the drawing canvas`</sub>
- 倍率が取れない (0や未定義) ときは倍率1として扱う <sub>`the pixel size of the drawing canvas`</sub>

### wheel

- マウスホイールを上に1段回すと1.15倍に拡大する <sub>`deciding what a wheel event does`</sub>
- マウスホイールを下に1段回すと同じ割合で縮小する <sub>`deciding what a wheel event does`</sub>
- 1回の通知で3段分回すと、3段分まとめて拡大する <sub>`deciding what a wheel event does`</sub>
- 非常に速く回しても、1回の拡大は2倍まで、縮小は半分までになる <sub>`deciding what a wheel event does`</sub>
- 行単位で通知するマウスホイールは、3行を1段として拡大縮小する <sub>`deciding what a wheel event does`</sub>
- ページ単位で通知するマウスホイールは、1ページを1段として扱う <sub>`deciding what a wheel event does`</sub>
- トラックパッドのピンチは、指の動きの量に応じて拡大縮小する <sub>`deciding what a wheel event does`</sub>
- ピンチの大きな動きも、1回の拡大縮小は半分から2倍までに収まる <sub>`deciding what a wheel event does`</sub>
- Cmdキーを押しながらのホイールは拡大縮小になる <sub>`deciding what a wheel event does`</sub>
- 2本指スクロールは画面を指の動きに沿って移動し、拡大縮小しない <sub>`deciding what a wheel event does`</sub>
- 斜めの2本指スクロールは縦横の両方に移動する <sub>`deciding what a wheel event does`</sub>
- トラックパッド操作の途中で120の倍数が来ても、移動のままになる <sub>`deciding what a wheel event does`</sub>
- 250ミリ秒操作が無ければ、120の倍数は再びマウスホイールとして扱う <sub>`deciding what a wheel event does`</sub>
- ピンチ操作は、直後のマウスホイールの判定に影響しない <sub>`deciding what a wheel event does`</sub>
- wheelDeltaYが無い環境では、大きな整数の縦移動をマウスホイールと判断する <sub>`deciding what a wheel event does`</sub>
- wheelDeltaYが無い環境では、小さい・小数・横を含む移動はトラックパッドと判断する <sub>`deciding what a wheel event does`</sub>
- Ctrl を押しながらマウスホイールを1段回すと、1段分だけ拡大する (一気に上限まで飛ばない) <sub>`deciding what a wheel event does`</sub>
- macOS のマウスをゆっくり1段回したとき (細かい値で届く) も、移動ではなく1段分の拡大になる <sub>`deciding what a wheel event does`</sub>
- トラックパッドの2本指スクロール (wheelDeltaY が deltaY のちょうど -3倍) は、値が小さくても移動のまま <sub>`deciding what a wheel event does`</sub>
- Shift を押しながらのマウスホイール (macOS では横方向の移動量として届く) は、表示を横へ移動する <sub>`deciding what a wheel event does`</sub>
- Ctrl を押しながらの行単位のマウスホイールは、3行を1段として拡大縮小する <sub>`deciding what a wheel event does`</sub>
- ピンチ (Ctrl 付きで届く細かい移動量) は、wheelDeltaY の値に関係なく指の動きの量で拡大縮小する <sub>`deciding what a wheel event does`</sub>
- 移動量が数値でないイベントでは、表示を動かさない <sub>`deciding what a wheel event does`</sub>
- 指を置いただけ (ジェスチャの開始) では拡大縮小しない <sub>`deciding what a WebKit pinch gesture does`</sub>
- 指を開くと、開いた割合だけ拡大する <sub>`deciding what a WebKit pinch gesture does`</sub>
- 指を閉じると、閉じた割合だけ縮小する <sub>`deciding what a WebKit pinch gesture does`</sub>
- 続けて届くイベントでは、前のイベントからの変化分だけ拡大する (合計が指の開き具合と同じになる) <sub>`deciding what a WebKit pinch gesture does`</sub>
- 1回のイベントでは、2倍・半分までしか拡大縮小しない <sub>`deciding what a WebKit pinch gesture does`</sub>
- 指の開き具合が変わらないイベントでは何もしない <sub>`deciding what a WebKit pinch gesture does`</sub>
- 新しいピンチを始めると、前のピンチの開き具合を引き継がない <sub>`deciding what a WebKit pinch gesture does`</sub>
- 同じピンチが Ctrl+ホイールでも届く環境では、ジェスチャイベントの側では拡大しない (2回拡大しない) <sub>`deciding what a WebKit pinch gesture does`</sub>
- Ctrl+ホイールの拡大から250ミリ秒たてば、ジェスチャイベントのピンチで拡大できる <sub>`deciding what a WebKit pinch gesture does`</sub>
- 開き具合が0以下や数値でないイベントは無視する <sub>`deciding what a WebKit pinch gesture does`</sub>

### wireLegend

- 区間ケーブルの分岐の配線は線色も線径も持たないので、芯の線色とケーブルの線径で数え、空欄の行を増やさない。 <sub>`wire legend with run-cable breakout wires`</sub>
- 配線が1本も無いシートでも、凡例ブロックは列見出しだけの表として出る。 <sub>`wire legend block geometry`</sub>
- 線色・線径・引き当てた品番が同じ配線は1行にまとまり、使用長は合算される。 <sub>`wire legend block geometry`</sub>
- 行は線色順、同じ線色の中では線径順に並ぶ。 <sub>`wire legend block geometry`</sub>
- 足し合わせると二進小数で誠実に表せない使用長も、桁の並んだ長い数字ではなく短い小数で表示される。 <sub>`wire legend block geometry`</sub>
- 英語名と日本語名で書かれた同じ線色は同じ電線なので、1行にまとまり使用長も合算される。 <sub>`wire legend block geometry`</sub>
- 凡例に出る色名は、同じシートの配線注記が印字する色名と同じになる。 <sub>`wire legend block geometry`</sub>
- 電線品番表に無い組み合わせの配線は品番欄が空欄のままで、勝手に品番が作られることはない。 <sub>`wire legend block geometry`</sub>
- 凡例ブロックを置くコマンドはadd_entityでkind="wire_legend"、置き場所だけを決める。 <sub>`wire legend block geometry`</sub>
- シート上の凡例ブロックはentityのまま取り出せる。 <sub>`wire legend block geometry`</sub>

### wireNotes

- 線径・線色・電線長がそろったワイヤには「0.75sq 白 0.4m」という注記が付く <sub>`wireNoteText`</sub>
- 欠けている属性は注記から省かれ、長さの無いワイヤは「0.75sq 白」と書かれる <sub>`wireNoteText`</sub>
- 線径も色も長さも無いワイヤには、空の注記ではなく注記そのものが付かない <sub>`wireNoteText`</sub>
- 線径も長さも無い黒の配線には注記を付けない (黒は既定の色)。線径か長さのある黒の配線は色名も書く (wire_note.rsと同ルール) <sub>`wireNoteText`</sub>
- 色名は英字の大小と前後の空白を無視して照合される。知っている色は表示用の名前で、知らない色は入力のまま (ただし小文字にそろえて) 書かれる <sub>`wireNoteText`</sub>
- 横向きのワイヤの注記は配線の下に置かれ、上に出る線番とは反対側になる <sub>`wireNoteLabels`</sub>
- 縦向きのワイヤの注記は配線の右に置かれ、左に出る線番とは反対側になる <sub>`wireNoteLabels`</sub>
- 注記はワイヤ1本ごとに付く(ネットごとに1回だけ描かれる線番とは違う) <sub>`wireNoteLabels`</sub>
- 折れ曲がったワイヤの注記は、いちばん長い直線部分に置かれて読みやすくなる <sub>`wireNoteLabels`</sub>
- 属性の無いワイヤは注記の一覧に現れない <sub>`wireNoteLabels`</sub>
- 注記文字高を設定していないシートは、これまでどおり2.0mmの注記で描かれる <sub>`annotation text height`</sub>
- シートの注記文字高を1.4mmにすると、配線注記はちょうどその高さで描かれ配線にも寄る <sub>`annotation text height`</sub>
- 配線注記を描かないシートは、色付きの配線があっても注記を1つも返さない。設定を外すと注記が出る <sub>`hidden wire notes`</sub>

### wireNumbers

- 横向きの配線の線番は、配線の中点の2.5mm上に中央揃えで置かれる <sub>`wireNumberLabels`</sub>
- 縦向きの配線の線番は、配線の中点の2.5mm左に右揃えで置かれる <sub>`wireNumberLabels`</sub>
- 1つの線番は、何本のワイヤに分かれていても最も長い線分の中点に1回だけ置かれる <sub>`wireNumberLabels`</sub>
- 線番の無い配線、空白だけの線番は描かない <sub>`wireNumberLabels`</sub>
- 複数の線番があると線番順に並んで返り、同じ図面なら常に同じ並びになる <sub>`wireNumberLabels`</sub>
- 斜めの配線は、横に長ければ上、縦に長ければ左に線番を置く <sub>`wireNumberLabels`</sub>
- 配線以外のエンティティは線番の計算に影響しない <sub>`wireNumberLabels`</sub>
- 注記文字高を設定していないシートの線番は、これまでどおり2.5mm・配線から2.5mmで描かれる <sub>`annotation text height`</sub>
- シートの注記文字高を1.4mmにすると、線番も同じ比率(0.7倍)で小さくなり配線に寄る <sub>`annotation text height`</sub>
- バックエンドのまとまりがあれば、同じ番号でもつながっていない配線にはそれぞれ番号を描く (印刷と同じ) <sub>`wireNumberLabels with the groups of the backend`</sub>
- まとまりを受け取ったあとで番号が変わった配線は、まとまりを使わず同じ文字で束ねて描く <sub>`wireNumberLabels with the groups of the backend`</sub>
- 同じ番号が2本以上の配線にあるシートと、番号のある配線と無い配線が混ざるシートだけ、バックエンドに調べてもらう <sub>`needsWireNumberGroups`</sub>
- 番号のある図面に2枚以上のシートがあれば、番号の無い配線だけのシートも、別のシートの番号を問い合わせる <sub>`needsWireNumberGroups`</sub>
- 番号の無い配線のまとまりを、バックエンドが別のシートの番号として答えたら、その番号を1回描く <sub>`a number borrowed from another sheet`</sub>
- 同じ番号の配線が2本あると、1か所ではなく配線ごとに線番を描く <sub>`図面への表示「すべての配線」`</sub>
- 接続ごとの線番は、指定された線分の中点に描き、配線にその番号を借りさせない <sub>`wireNumberLabels with numbers per connection`</sub>
- 既定は「プロジェクト全体・未採番のみ」で開く <sub>`wire numbering dialog store`</sub>
- 「プロジェクト全体」はシート指定を省き、「現在のシート」はそのシートだけを指定する <sub>`wire numbering dialog store`</sub>
- 「手動を除くすべて」と「すべて」は、それぞれの方式のコマンドになる <sub>`wire numbering dialog store`</sub>
- 「選択した配線」は、開いたときに選んでいた配線だけを指定する。配線を選んでいなければ使えない <sub>`wire numbering dialog store`</sub>
- 対象の件数を問い合わせ、方式ごとに採番するものがあるときだけ実行できる <sub>`wire numbering dialog store`</sub>
- 採番実行はコマンドを1回だけ送り、採番したネット数を返して閉じる <sub>`wire numbering dialog store`</sub>
- 採番で変わった既存の線番は前後の番号で、続きのシートへ書いたことはシート名で控え、次の採番で変わらなければ空に戻る <sub>`wire numbering dialog store`</sub>
- 振り直した番号が前と同じで、状態だけが「自動」に変わったネットも、採番した数に含める <sub>`wire numbering dialog store`</sub>
- 対象のシートが無いままでは採番せず、何も送らない <sub>`wire numbering dialog store`</sub>
- キャンセルするとコマンドは送られずに閉じる <sub>`wire numbering dialog store`</sub>
- 採番に失敗したらダイアログは開いたままエラーを表示する <sub>`wire numbering dialog store`</sub>
- 書式のダイアログを開くと、自動採番のダイアログは閉じる <sub>`線番の書式のダイアログ`</sub>

### wireParts

- ワイヤの品番は線色と線径から電線品番表を引いて決まる <sub>`wirePartNo`</sub>
- 表に無い線色+線径の組み合わせは空のまま <sub>`wirePartNo`</sub>
- ワイヤ自身に書かれた品番は表より優先される <sub>`wirePartNo`</sub>
- 引き当ては線色の前後の空白と英字の大小を無視する <sub>`wirePartNo`</sub>
- ワイヤの英語の色名と表の日本語の色名は同じ電線を指す <sub>`wirePartNo`</sub>
- 線色が空・線径が0のワイヤは引き当てない <sub>`wirePartNo`</sub>
- 同じ線色+線径の行が2つあるときは先に書いた行が勝つ <sub>`wirePartNo`</sub>
- ダイアログはプロジェクトの電線品番表を下書きに複製して開き、下書きの編集はプロジェクトを変えない <sub>`wire part table dialog store`</sub>
- 変更して保存すると、表全体を置き換えるコマンドを1回だけ送って閉じる <sub>`wire part table dialog store`</sub>
- 内容を変えずに保存すると、コマンドを送らずに閉じる <sub>`wire part table dialog store`</sub>
- すべての行を削除して保存すると、空の表を送る <sub>`wire part table dialog store`</sub>
- キャンセルすると変更を破棄し、コマンドを送らない <sub>`wire part table dialog store`</sub>
- 開いている間に表がほかの操作で変わると、1回目の保存は送らずに警告し、2回目の保存で表示中の内容に置き換える <sub>`wire part table dialog store`</sub>
- 警告のあとに表がさらに変わると、次の保存も送らずにもう一度警告する <sub>`wire part table dialog store`</sub>
- ほかの操作で変わった表が表示中の内容と同じなら、警告もコマンドの送信もせずに閉じる <sub>`wire part table dialog store`</sub>
- 保存に失敗したら開いたままにして、失敗の理由を持つ <sub>`wire part table dialog store`</sub>
- 空の線色、0以下や数値でない線径、空の電線品番を行と欄ごとに誤りにする <sub>`wire part table dialog store`</sub>
- 誤りがあるあいだは保存もCSVの書き出しもしない <sub>`wire part table dialog store`</sub>
- 色名の言語、前後の空白、大文字小文字だけが違う同じ線径の行は、先の行を指す重複の警告にする <sub>`wire part table dialog store`</sub>
- 「図面で使用」は、同じ線色と線径の配線が図面にある行に付き、重複する行は先の行だけに付く <sub>`wire part table dialog store`</sub>
- CSVを読み込むと表の内容が置き換わり、行数を知らせる。コマンドは保存まで送らない <sub>`wire part table dialog store`</sub>
- 読めないCSVは表を変えず、接頭辞を除いた行番号つきの理由を持つ <sub>`wire part table dialog store`</sub>
- 表を編集すると、読み込みの知らせを消す <sub>`wire part table dialog store`</sub>
- CSVの書き出しは、保存していない変更を含む表示中の行を渡す <sub>`wire part table dialog store`</sub>
- 線色の一覧との照合は、色名の言語、空白、大文字小文字の違いを無視し、一覧に無い色名はどれにも当たらない <sub>`wire part table dialog store`</sub>

### wireStyle

- 配線の太さを設定していないシートは0.35mm、設定したシートはその太さになる <sub>`sheet wire style`</sub>
- 0.18〜1.0mm の外の太さや数でない太さは使わず、既定の0.35mmで描く <sub>`sheet wire style`</sub>
- 配線注記を描かない設定は、シートが true を持つときだけ有効になる <sub>`sheet wire style`</sub>
- 分岐点の丸は、既定の配線の太さでは半径0.6mmのまま、太い配線のシートでは太さの0.9倍になる <sub>`junction dot on thick wires`</sub>
- シンボルの外形は、太さを設定していないシートでは0.3mm、設定したシートではその太さになる。範囲外は0.3mm <sub>`outline weight, own wire weight and vivid colours`</sub>
- 配線は自分の太さ (0.18〜2.0mm) があればそれ、無ければシートの太さで描く <sub>`outline weight, own wire weight and vivid colours`</sub>
- 鮮やかな色は純色の表で決まる。知らない色名・黒・#始まりは表に無い (いつもの色を使う) <sub>`outline weight, own wire weight and vivid colours`</sub>
- キャンバスでは、暗い背景で見えにくい純色 (青・茶・紫) は使わず、いつもの画面用の色で描く。黄・緑・水色・桃・赤・橙は純色で描く <sub>`vivid colours on the dark canvas`</sub>
- 線番を描かないシートは、キャンバスでも線番の文字を1つも描かない。設定が無ければ描く <sub>`hidden wire numbers`</sub>

### xref

- ゾーンアドレスは行の英字(上から)と列の数字(左から)を組み合わせた「B3」形式になる <sub>`zoneAt`</sub>
- 図枠の外にある点は、無効なアドレスにはならず最も近いゾーンに丸められる <sub>`zoneAt`</sub>
- ラベルの相手先は、他のシートにある同名ラベルの住所「/シート.ゾーン」になる <sub>`cross references`</sub>
- 相手側のシートのラベルからも元のシートが見えるので、双方に相手先が表示される <sub>`cross references`</sub>
- 同じネットが複数のシートに続くときは、相手先の住所が全て列挙される <sub>`cross references`</sub>
- 自分のシート内の所在は、同名ラベルが2つあっても相手先には出ない <sub>`cross references`</sub>
- 他のシートに相手がいないラベルには、クロスリファレンスが一切表示されない <sub>`cross references`</sub>
- 相手先の一覧はジャンプ先のシートidとラベルidを持つので、クリックで飛べる <sub>`cross references`</sub>
- シートごとのクロスリファレンス表は、各ラベルのidを脇に描くテキストへ対応付ける <sub>`cross references`</sub>
- 相手先をクリックすると、相手のシートへ切り替えて相手のラベルを選択・ズームする指示になる <sub>`xrefJumpTarget`</sub>
- クロスリファレンスのテキストは、ラベル本文の右側に同じベースラインで並ぶ <sub>`xrefTextAt`</sub>
- 2枚の違うシートに描かれた参照記号は相互に参照し合う: それぞれのインスタンスにもう一方のシートの住所が出る <sub>`G13 device cross-reference`</sub>
- 1枚のシートにしか描かれていない参照記号には、クロスリファレンスが一切付かない <sub>`G13 device cross-reference`</sub>
- 接点を従えたリレーのコイルと、その接点は、デバイス単位のクロスリファレンスの対象から外れる(コイル⇔接点クロスリファレンスが既に互いの所在を書いているため) <sub>`G13 device cross-reference`</sub>
- 接点をどこにも持たないコイルにはコイル⇔接点クロスリファレンスが何も描かないので、そういうコイルだけの参照記号には普通のデバイス単位クロスリファレンスが付く (G13) <sub>`G13 device cross-reference`</sub>
- 整えバリアントの複製シートがあっても、元シートにも案シートにも住所注記は生えない (複製は「同じ参照記号を持つ別シート」として数えない) <sub>`G13 device cross-reference`</sub>
- 同じ参照記号の部分表示ブロックは、別のシートにあっても場所の表記を出さない。印の無い普通のブロックなら今までどおり出る <sub>`G13 device cross-reference`</sub>
- 部分表示の印は「ブロックで、かつ block_view が 1」のときだけ。ブロックでないシンボルや別の値には効かない <sub>`G13 device cross-reference`</sub>
- シートごとのデバイスXRef表は、各シンボルのentity idを脇に描くテキストへ対応付ける <sub>`G13 device cross-reference`</sub>
- 3枚のシートに跨る参照記号は、シート順で並んだ他シート全部の住所を1行に並べる <sub>`G13 device cross-reference`</sub>
- デバイスXRefのテキストはシンボル外形の右側、参照記号のラベルと同じ高さに置かれる <sub>`G13 device cross-reference`</sub>
- 参照記号のラベルがシンボルの外形より横に長いときは、デバイスXRefはその右まで下がるので、ラベルと重ならない <sub>`G13 device cross-reference`</sub>
- 参照記号が外形の左上の角に右揃えで置かれるブロックでは、デバイスXRefは外形の右端から出て、高さは角の参照記号の行に揃う <sub>`G13 device cross-reference`</sub>
- シート名の書き方では、タグ付きラベルの文字は他のシートの名前になる。2枚なら「・」でつなぎ、3枚以上は先頭2枚のあとに「他」 <sub>`sheetXrefs for tagged labels`</sub>
- 同名ラベルを2つ持つシートは1回だけ並び、シート名が空ならシート番号が使われる <sub>`sheetXrefs for tagged labels`</sub>
- tag_dest は、どちらの書き方でも自動の行き先に代わって使われ、空白なら自動になる <sub>`sheetXrefs for tagged labels`</sub>
- タグの無いラベルは、どちらの書き方でもゾーン住所のままで、tag_dest は無視される <sub>`sheetXrefs for tagged labels`</sub>
- 相互参照を出さない設定のシートでは、他のシートに同名のラベルがあっても、タグの無いラベルにもタグ付きラベルにも自動の住所・行き先が出ない <sub>`sheets that hide cross-references`</sub>
- 相互参照を出さないシートでも、タグ付きラベルが自分の tag_dest に書いた行き先は出る <sub>`sheets that hide cross-references`</sub>
- あるシートで相互参照を出さなくしても、他のシートはそのシートのラベルを行き先として数える <sub>`sheets that hide cross-references`</sub>
- 相互参照を出さないシートでは、別のシートにもある参照記号に住所が付かない。もう一方のシートには従来どおり付く <sub>`sheets that hide cross-references`</sub>
- 同じラベルの所在は、ゾーンの列を数の大きさで比べ、同じゾーンの中では上から下、左から右の順に並ぶ <sub>`所在の並び順`</sub>
- 同じ参照記号の機器の所在も、ゾーンの列の数、同じゾーンの中では位置の順に並ぶ <sub>`所在の並び順`</sub>

### blocks

- 続けて並んだツールは1つのまとまりになり、本文か思考が来るとまとまりが切れる。失敗や実行中の手順があればまとまりにその印が付く <sub>`agent reply display`</sub>
- ブロックの無い古いメッセージは、本文のあとにツールを1つのまとまりで並べる <sub>`agent reply display`</sub>
- 応答中は最後の行だけが開き、履歴の会話や終わったターンではどの行も閉じている。利用者が開閉した行はその状態を保つ <sub>`agent reply display`</sub>
- 思考の時間は秒に丸め、1秒未満や不明なら秒数を出さない <sub>`agent reply display`</sub>
- 切り詰めた結果は省いた量をKB (切り上げ) で示し、全部あるときは何も示さない <sub>`agent reply display`</sub>
- ツールの入力は2字下げのJSONで表示し、文字列はそのまま出す <sub>`agent reply display`</sub>

### markdown

- 見出し・箇条書き・表・強調・インラインコード・引用・区切り線を描画する <sub>`reply markdown`</sub>
- コードブロックには言語名とコピーボタンが付き、閉じていないコードブロックも届いた分までをコードとして描く <sub>`reply markdown`</sub>
- 返答の生のHTMLは動かさず文字として表示する <sub>`reply markdown`</sub>
- リンクはhttp(s)だけをリンクにし、javascript:・file:・data:はただの文字にする <sub>`reply markdown`</sub>
- 画像は読み込まず、代替文字を表示したリンクにする <sub>`reply markdown`</sub>
- 外部で開いてよいURLはhttp(s)だけ <sub>`reply markdown`</sub>

### TerminalCheckList

- 端子台チェックの指摘は、1件ごとに重要度の印、内容の文、対象の説明を表示する <sub>`terminal block check findings`</sub>
- 指摘の文に内部のコード(terminal.unconnected など)は表示しない <sub>`terminal block check findings`</sub>
- 知らないコードの指摘も、汎用の文と説明で表示する <sub>`terminal block check findings`</sub>
- エラーの指摘の行はエラーの色、警告の指摘の行は警告の色で表示する <sub>`terminal block check findings`</sub>
- チェック結果の1行は、エラーがあればエラーの色、警告だけなら警告の色、指摘なしなら正常の色になる <sub>`terminal block check findings`</sub>
- 指摘が1件も無いときは、一覧を表示しない <sub>`terminal block check findings`</sub>
- チェック結果は、指摘の配列でも、配列を包んだ形でも読める <sub>`check result shapes`</sub>
- 説明文の無い指摘は空の説明として、知らない重要度の指摘は「情報」として扱う <sub>`check result shapes`</sub>
- 読めない形の結果は、指摘なしとして扱う(画面を止めない) <sub>`check result shapes`</sub>

### attributeNames

- 回路マクロの保存では、欄の名前をプロパティと同じ表示名で出し、表示名のない属性はそのまま出す <sub>`names of attributes on screen`</sub>
- 計算ケースの条件は、属性の内部の名前ではなく表示名で示す <sub>`names of attributes on screen`</sub>
- 計算ケースの値の欄は表示名で示し、条件の入力欄で使う属性の名前はツールチップで示す <sub>`names of attributes on screen`</sub>

### autoDialogs

- シート名、種別、用紙、図枠、このシートの表題欄を表示し、追加の欄のない図枠ではその枠を出さない <sub>`sheet properties dialog`</sub>
- 盤レイアウトシートの尺度は、一覧から選ぶ <sub>`sheet properties dialog`</sub>
- 削除されたシートでは、知らせを表示してOKと適用を使えなくする <sub>`sheet properties dialog`</sub>
- 引き直しのダイアログは3つの対象を表示し、配線がなければ「選択した配線」を使えない <sub>`auto tool dialogs`</sub>
- 並べ直しのダイアログは回路図シートだけを一覧に出し、通り道の幅の初期値は10 <sub>`auto tool dialogs`</sub>
- 下書きのダイアログは、開いた直後は作成ボタンを使えない <sub>`auto tool dialogs`</sub>

### cableColors

- ケーブルの［芯線割当］の表には、線色を「黒」のように色名で表示する。色名のない文字は、入力したまま表示する <sub>`colours of the cable cores`</sub>
- 配線の［芯］の選択肢にも、線色を色名で表示する <sub>`colours of the cable cores`</sub>

### cableCores

- 選択肢はケーブルの芯で、使用中の芯には接続先が付き、選んだ配線の芯は現在の芯になる <sub>`cable core selection`</sub>
- 芯の表があるケーブルは、表の芯と線色を選択肢にする <sub>`cable core selection`</sub>
- 芯を選び直すと、その行の芯の呼びと表の線色だけを変えるコマンドになる <sub>`cable core selection`</sub>
- 空きの芯の数は、ドレイン線を芯数に含めずに数える <sub>`cable core selection`</sub>
- ほかの図で使っている芯は、空きの芯に数えない <sub>`cable core selection`</sub>
- 芯の表があるケーブルの空きの芯は、表の呼び名で示す <sub>`cable core selection`</sub>
- 型番を変え、その部品に芯の表があると、型番の変更と芯の表の設定を1回の編集にする <sub>`applying a cable edit`</sub>
- 芯の表の無い部品の型番は、型番の変更だけになる <sub>`applying a cable edit`</sub>

### canvasMenu

- 部品を選択中は、回転と反転、切り取りから削除、選択範囲を表示とプロパティを順に出し、削除は危険の色にする <sub>`drawing area context menu`</sub>
- 回転できない選択では回転を無効にし、盤レイアウトシートでは切り取り、コピー、複製を無効にする <sub>`drawing area context menu`</sub>
- 配線だけを選んでいるときは、線番と接続の項目を先に出す <sub>`drawing area context menu`</sub>
- 配線の作図中は、確定、1点戻す、キャンセルだけを出す <sub>`drawing area context menu`</sub>
- 何も選んでいないときは貼り付け、すべて選択、全体表示、シートのプロパティを出し、貼るものが無い図面や空の図面では無効にする <sub>`drawing area context menu`</sub>
- 画面の右と下の端では反対側へ開き、画面より大きいメニューも左上からはみ出さない <sub>`drawing area context menu`</sub>
- 上下の矢印キーとTabキーは使える項目の間を移り、Escはメニューだけを閉じ、ほかのキーはメニューを閉じて図面の操作になる <sub>`drawing area context menu`</sub>
- 項目の移動は端で反対側へ戻り、まだ選んでいないときは最初か最後の項目から始まる <sub>`drawing area context menu`</sub>

### chatDelete

- 会話の行には「会話を削除」のごみ箱を置き、一覧の下に「すべての会話を削除...」を表示する <sub>`chat history popup`</sub>
- 応答中の行にはごみ箱を表示しない <sub>`chat history popup`</sub>
- 会話が無いときは「すべての会話を削除...」を表示しない <sub>`chat history popup`</sub>
- 会話の右クリックメニューは「会話を開く」と「会話を削除...」を表示する <sub>`chat history context menu`</sub>
- 応答中の会話の右クリックメニューは「会話を開く」だけを表示する <sub>`chat history context menu`</sub>
- 開いている右クリックメニューは、Escキーでメニューだけを閉じる <sub>`chat history context menu`</sub>
- 1件の削除は、会話の題名と、元に戻せないことの説明を表示して確認する <sub>`chat delete confirmation`</sub>
- すべて削除は、削除する件数を表示して確認する <sub>`chat delete confirmation`</sub>
- 応答中の会話があるすべて削除は、その件数を残すと知らせる <sub>`chat delete confirmation`</sub>

### chatUndoButton

- 編集が図面に残っている回答のうち、最新の1つにだけ「元に戻す」を表示する <sub>`undo button under an answer`</sub>
- どの回答の編集も図面に残っていなければ、「元に戻す」を表示しない <sub>`undo button under an answer`</sub>
- 応答中は「元に戻す」を表示しない <sub>`undo button under an answer`</sub>

### connectionDialog

- 接続順の編集は、ネット名と線番、接続ごとの両端・電線・端末処理・長さと、選択した接続の入力欄を表示する <sub>`connection dialog`</sub>
- 端子が3個のネットは、順序の名前と端子の一覧を表示し、両端の移動ボタンを押せない <sub>`connection dialog`</sub>
- 端子が2個のネットは移動ボタンを押せず、順序を変更できない理由を表示する <sub>`connection dialog`</sub>
- 端子が増えて指定した順を使えないときは、理由と追加の印を表示する <sub>`connection dialog`</sub>
- 配線がなくなったネットの使えない順も、理由と端子を表示し、図面の順に戻せる <sub>`connection dialog`</sub>
- 指定できない順は理由を表示し、［適用］を押せない <sub>`connection dialog`</sub>
- 順を変えると、変わる接続の本数と、データが残る接続の本数を知らせる <sub>`connection dialog`</sub>
- 名前も線番もないネットでは、ネットの欄に［なし］と表示する <sub>`connection dialog`</sub>
- どの入力欄にも、項目名を結び付ける <sub>`connection dialog`</sub>
- 0以下や数値でない長さを入力すると、理由を表示し、［適用］を押せない <sub>`connection dialog`</sub>
- 接続がない配線では、配線の線番と、配線の端を端子に接続する案内を表示し、［適用］を押せない <sub>`connection dialog`</sub>
- Escキーを押すと、変更を記録せずに閉じる <sub>`connection dialog`</sub>
- 接続がなくなったデータの削除では、件数と、元の両端と記録した内容を表示してから確認する <sub>`connection dialog`</sub>
- 順を変更できるネットでは、知らせが無くても場所を空けておき、知らせはその中に表示する (表の行がずれない) <sub>`the notice above the terminal table`</sub>

### connectionText

- 電線の接続は線色の名前と線径を、ケーブル芯の接続は芯を表示する <sub>`conductor text of a connection`</sub>

### conversionDialog

- 件数、要確認を先にした一覧、古いファイルを残す名前を表示する <sub>`conversion dialog`</sub>
- 変更だけのときは変更の件数だけを表示し、写しを作らないときは写しの説明を表示しない <sub>`conversion dialog`</sub>
- 「一覧をコピー」は、区分と内容をタブで区切って1行ずつコピーする <sub>`conversion dialog`</sub>
- 「OK」で閉じると、もう表示しない <sub>`conversion dialog`</sub>

### deadControls

- プロジェクトマネージャーのツールバーは「シートを追加」と「プロジェクトを開く」だけを表示する <sub>`controls without a function`</sub>
- タイトルバーに印刷ボタンは表示しない <sub>`controls without a function`</sub>
- ステータスバーのボタンは、グリッド表示・グリッドスナップ・直交モード・メッセージを表示の切り替えと、ズームの全体表示・選択範囲を表示・縮小・拡大になる <sub>`controls without a function`</sub>
- ステータスバーに固定表示の「MCP 9310」「モデル」「▾」は出さない <sub>`controls without a function`</sub>
- 設定ダイアログのカテゴリは「一般」と「エージェント」の2つだけになる <sub>`controls without a function`</sub>
- デバイスの右クリックメニューに「未配置をまとめて配置」は表示しない <sub>`controls without a function`</sub>
- チャットの「コンテキストに追加」メニューは添付と図面からの追加だけを表示する <sub>`controls without a function`</sub>
- 線番の自動採番ダイアログに、選べない「ゾーン基準」は表示しない <sub>`controls without a function`</sub>
- 線番の書式は、選択ボタンを付けずに値として表示する <sub>`controls without a function`</sub>
- 線番の自動採番は、選んでいる配線が無ければ「選択した配線」を選べず、すべて振り直すときは手動の件数を警告する <sub>`controls without a function`</sub>
- 未採番の配線が無いときは、付け直す方式を案内して「採番」を押せなくする <sub>`controls without a function`</sub>
- 未採番の配線が無いときの案内は、付け直せる線番がある方式だけを示す (手動だけなら「すべて」、確定だけなら示さない) <sub>`controls without a function`</sub>
- 端子番号の振り直しに、選べない「選択行」の指定は表示しない <sub>`controls without a function`</sub>

### deviceAspectScreens

- 参照記号だけの形式で同じ参照記号の部品があると、図面の表示とともに、区別できないことと対処を警告する <sub>`function and location rows`</sub>
- 機能と位置を付ける形式では図面の表示に位置が付き、警告も案内も表示しない <sub>`function and location rows`</sub>
- ほかの部品と同じ名前になる位置と、使用できない文字は、適用する前にエラーで知らせる <sub>`function and location rows`</sub>
- 複数の部品を選ぶと、値が違う欄は「*各種*」と表示し、同じ値の欄はその値を入れ、入力前は適用できない <sub>`function and location of several parts`</sub>
- 適用や元に戻す操作で図面の値が変わると、選択したままでも欄の値が図面の値に変わる <sub>`fields of several parts after an edit`</sub>
- 区別できない部品があるときに「参照記号だけ」を選ぶと、組と対処を示し、保存できない <sub>`tag style dialog screen`</sub>

### deviceAspects

- 同じ参照記号は位置が違えば使え、同じ位置にすると重複の名前を知らせる <sub>`device aspects`</sub>
- 接点の参照記号をK1にして位置を入力すると、その位置のリレーへ移すことを名前で案内し、使用中のエラーにしない <sub>`device aspects`</sub>
- 機能と位置に =、+、- は入力できない <sub>`device aspects`</sub>
- 複数選択では部品のシンボルを数え、ケーブルや配線を除いたデバイスに、入力した欄だけを適用する <sub>`device aspects`</sub>

### devicePanelKeys

- デバイスの行だけでなく、その下の本体や接点の行、未配置の接点の行でも、F2で参照記号の変更に移る <sub>`keys on the rows of the device tab`</sub>
- 行をクリックすると、macOSのアプリでもその行がキー入力を受け取り、続けて押したF2が効く <sub>`keys on the rows of the device tab`</sub>

### deviceReference

- 同じ参照記号のシンボルが2個以上あるときだけ「変更の対象」を表示し、比較用のシートは数えない <sub>`reference row states`</sub>
- すべてを変更するときは、件数と対象のシートを案内する <sub>`reference row states`</sub>
- 使用中の参照記号はエラーにし、同じ接頭文字の空いている番号を1つ示す <sub>`reference row states`</sub>
- 空欄はエラーになる <sub>`reference row states`</sub>
- このシンボルだけなら使用中の参照記号を指定でき、ほかのシンボルの数を案内する <sub>`reference row states`</sub>
- 移った先に空いた接点が無いときはエラーになる <sub>`reference row states`</sub>
- 移った先の部品に接点構成が無ければ、空きは判定しない <sub>`reference row states`</sub>
- 1個だけの接点は、変更の対象を選ばなくても、コイルと同じ参照記号にしてリレーの接点にできる <sub>`reference row states`</sub>
- 1個だけのシンボルでも、1つのデバイスを分け合えない部品の参照記号には変更できない <sub>`reference row states`</sub>
- このシンボルだけの変更でも、コイルのあるデバイスへ2個目のコイルは移せない <sub>`reference row states`</sub>
- 旧形式の図面で2台が同じ参照記号なら、重複を知らせる <sub>`reference row states`</sub>
- デバイスを持たないシンボル (ネットの印など) は、空欄でもエラーにしない <sub>`reference row states`</sub>
- 空き番号は、使っていない一番小さい番号になる <sub>`reference row states`</sub>
- 使用箇所は、シート番号とゾーンをシートの順に並べる <sub>`reference row states`</sub>
- 変更する件数を案内し、実行できる <sub>`renumbering caption`</sub>
- 確定した参照記号や重複と重なるとき、空欄のときは、エラーを示して実行できない <sub>`renumbering caption`</sub>
- 変更が無いときと対象が無いときは、実行できない <sub>`renumbering caption`</sub>
- サーマルリレーの接点は、ヒータと同じ参照記号にすると1台になる <sub>`thermal relay symbols`</sub>

### diagnosticText

- 知っている指摘コードには、すべて英語と日本語の文がある。 <sub>`diagnostic titles`</sub>
- 知らないコードには汎用の文を出す。 <sub>`diagnostic titles`</sub>
- 内部コードそのものを画面の文として返すことはない。 <sub>`diagnostic titles`</sub>
- 知らない重さには中立の印を付ける。 <sub>`diagnostic titles`</sub>
- 検証とシミュレーションが出す指摘には、すべての言語で見出しがある。 <sub>`diagnostic titles`</sub>

### dialogFooter

- どのダイアログとポップオーバーでも、フッタは実行するボタン(保存、適用、OKなど)を先に、「キャンセル」をその右に並べる <sub>`dialog footers`</sub>

### ファイル操作のショートカット

- ⌘N=新規 / ⌘O=開く / ⌘S=保存 / ⇧⌘S=名前を付けて保存 <sub>`editor shortcuts: ファイル操作`</sub>
- WindowsとLinuxではCtrlでも同じショートカットが効く <sub>`editor shortcuts: ファイル操作`</sub>
- 修飾キー無しのN/O/Sはファイル操作にならない (図面のショートカットのまま) <sub>`editor shortcuts: ファイル操作`</sub>
- モーダル (シンボルエディタ等) を開いている間はファイル操作のショートカットが効かない <sub>`editor shortcuts: ファイル操作`</sub>
- ⌥を足した組み合わせ (⌥⌘Sなど) はファイル操作にしない <sub>`editor shortcuts: ファイル操作`</sub>
- ⇧⌘Nと⇧⌘Oはファイル操作に割り当てない (別のショートカットに残す) <sub>`editor shortcuts: ファイル操作`</sub>
- 判定は物理キー (`code`) で行うので、非ラテン配列でも同じキーで効く <sub>`editor shortcuts: ファイル操作`</sub>
- ⌘Z=元に戻す / ⇧⌘Z=やり直し で、WindowsとLinuxではCtrlでも同じ <sub>`editor shortcuts: 元に戻す・やり直し`</sub>
- 修飾キー無しのZや⌥を足した組み合わせ、Z以外のキーは元に戻す・やり直しにならない <sub>`editor shortcuts: 元に戻す・やり直し`</sub>

### electrical

- 値の出所を「部品DB」「入力」「未設定」「既定」の印で示し、複数の部品を選んだときは示さない <sub>`electrical ratings section`</sub>
- 読み取れない入力は、単位と入力例を示して理由を表示し、保護機器の定格電流では極数の欄も案内する <sub>`electrical ratings section`</sub>
- 部品DBと違う値には部品DBの値と戻す操作を、読み取れなかった以前の値には元の文字を表示する <sub>`electrical ratings section`</sub>
- 定格電流も消費電力もない負荷には入力の案内を、複数の部品を選んだときは表示の条件を示す <sub>`electrical ratings section`</sub>
- 変えた欄だけを適用し、読めない入力は適用せず、空にした入力欄は取り消しにする <sub>`electrical ratings section`</sub>
- 型番を変えても入力値は残し、新しい部品の定格と違うものと、前の部品から写した可能性があるものを挙げる <sub>`electrical ratings section`</sub>
- 値が違う部品をまとめて選び、入力した文字を消しただけの欄は、どの部品の値も取り消さない <sub>`electrical ratings section`</sub>
- 型付きの定格を持つ部品は part_ratings に写し、型番を変えると前の部品の定格を残さない <sub>`electrical ratings section`</sub>

### electricalSettingsDialog

- リンクは「電気の設定」の画面を開く <sub>`link to the electrical settings`</sub>
- 許容電流の表を読めなければ、記録欄にエラーを表示する <sub>`link to the electrical settings`</sub>

### entityKindLabels

- 図面に置ける全てのエンティティ種別に「種類」行のラベルがある (電線品番凡例ブロックも盤の凡例表も含む)。 <sub>`entity kind labels`</sub>
- ラベルが引くi18nキーは英語・日本語の両方に実体があり、空文字にならない。 <sub>`entity kind labels`</sub>
- 配線を選ぶと、英語の画面では「Wire」、日本語の画面では「配線」と、画面の言語で種類を表示する <sub>`entity kind labels`</sub>
- 電線品番凡例ブロックを選ぶと、種別の名前が出る (英語・日本語それぞれの短い名前)。 <sub>`entity kind labels`</sub>

### layoutFit

- ウィンドウが狭いときは、リボンはどのグループも縮めずに横へスクロールする <sub>`layout at narrow widths`</sub>
- リボンから開くシート追加のメニューは、左パネルと作図キャンバスより手前に表示する <sub>`layout at narrow widths`</sub>
- リボンから開くシート追加のメニューは、ダイアログより奥に表示する <sub>`layout at narrow widths`</sub>
- 図枠のプレビューは、列が狭いときは縦横比を保って縮む <sub>`layout at narrow widths`</sub>
- シンボルエディタの座標の行は、折り返さず1行で表示する <sub>`layout at narrow widths`</sub>
- シミュレーションのパネルは、指摘の一覧の高さを3行分より小さくしない <sub>`layout at narrow widths`</sub>
- 下部のパネルを2つ以上開いたときは、シミュレーションのパネルを縮めず、下部の領域をスクロールする <sub>`layout at narrow widths`</sub>
- 検証結果のパネルも、ほかの下部のパネルと並ぶときは縮めないので、一覧の行が見える <sub>`layout at narrow widths`</sub>
- シミュレーションの表は自分の中でスクロールし、列の見出しは上に残る <sub>`layout at narrow widths`</sub>

### FreeCAD対応付けの表示 (プロパティパネル)

- 配置は「(120, 45.5, 0) mm / 90°」の形で、FreeCADアドオンのパネルと同じ文面になる。 <sub>`mechLink`</sub>
- 計算で出た端数 (45.500000000000004 のような値) は有効6桁に丸めて表示する。 <sub>`mechLink`</sub>
- 未同期の配置は空文字になり、「3D対応付け」行はオブジェクト名だけを出す。 <sub>`mechLink`</sub>

### messagesPanel

- 閉じている間は一覧を表示しない <sub>`message list panel`</sub>
- メッセージがないときは「メッセージはまだありません。」と表示する <sub>`message list panel`</sub>
- 絞り込みで行がすべて隠れたときは、重要度の絞り込みの確認を案内する <sub>`message list panel`</sub>
- 行は時刻、種類、内容を表示し、「コピー」は行を選択している間だけ表示する <sub>`message list panel`</sub>
- 一覧のボタンは常に表示し、未読のエラーがあるときだけ件数を付ける <sub>`status bar message entry`</sub>
- ステータスバーの文は、全文をツールチップで表示する <sub>`status bar message entry`</sub>

### modalKeyGuard

- 確認の表示中は、Delete、元に戻す、Escのどれも、後ろのダイアログには届かない <sub>`keys while the unsaved changes dialog is open`</sub>
- 確認を表示していないときは、キー入力をそのまま下の画面へ渡す <sub>`keys while the unsaved changes dialog is open`</sub>
- Escを押すと、キャンセルになる <sub>`keys while the unsaved changes dialog is open`</sub>
- Tabは次のボタン、Shift+Tabは前のボタンへ、ダイアログの中だけでフォーカスを移す <sub>`keys while the unsaved changes dialog is open`</sub>
- EnterとSpaceは、選んでいるボタンを押す動作のまま使える <sub>`keys while the unsaved changes dialog is open`</sub>
- フォーカスは、最後のボタンの次に最初のボタンへ、最初のボタンの前に最後のボタンへ移る <sub>`keys while the unsaved changes dialog is open`</sub>
- ダイアログのボタン以外にフォーカスがあるときは、Tabで最初のボタンへ移る <sub>`keys while the unsaved changes dialog is open`</sub>

### modalRegistry

- ダイアログが1つも開いていなければ、図面のキー操作は止まらない <sub>`the registry of open dialogs`</sub>
- 登録したダイアログが開くと、開いている間だけ「ダイアログが開いている」と判定する <sub>`the registry of open dialogs`</sub>
- 登録した時点ですでに開いているダイアログも、開いていると判定する <sub>`the registry of open dialogs`</sub>
- Esc は最後に開いたダイアログだけを閉じる (下のダイアログは開いたまま) <sub>`the registry of open dialogs`</sub>
- 登録の順ではなく、開いた順で最前面を決める <sub>`the registry of open dialogs`</sub>
- 閉じる処理が確認を出して開いたままにするダイアログは、開いていると判定し続ける <sub>`the registry of open dialogs`</sub>
- ダイアログが開いている間は、新規・開く・保存のショートカットが効かない <sub>`the registry of open dialogs`</sub>
- 開いたままの「元に戻す」は、それを受け付けるダイアログ (端子台エディタ) が最前面のときだけ効く <sub>`the registry of open dialogs`</sub>
- 開いたまま画面から外されたダイアログは、台帳から消える <sub>`the registry of open dialogs`</sub>
- 画面全体を覆うダイアログは、すべて台帳へ登録する (登録が無いと、開いている間も Delete や ⌘Z が下の図面に効く) <sub>`every dialog registers itself`</sub>
- テンプレートのダイアログと図枠テンプレートのダイアログも、登録の検査の対象に入っている <sub>`every dialog registers itself`</sub>
- 図面側のキー処理は、ダイアログの一覧を持たず、台帳だけを見る <sub>`every dialog registers itself`</sub>

### multiPanel

- 部品と配線を選ぶと、合計の個数、対象と件数、共通の欄、部品と配線の欄を表示し、異なる値は*各種*にする <sub>`properties panel for several items`</sub>
- 配線だけを選ぶと本数を見出しに表示し、部品の欄は表示しない <sub>`properties panel for several items`</sub>
- 電源の記号だけを2つ以上選ぶと、値がネットの名前なので、型番の欄を表示しない <sub>`properties panel for several items`</sub>
- 配線の線径は、1本のときと同じ値 (100 sqまで) から選べる <sub>`properties panel for several items`</sub>
- 1つだけを選んでいるときは、複数選択の欄を表示しない <sub>`properties panel for several items`</sub>

### multiProperties

- 対象は部品、配線、ほかの種類の順に種類ごとにまとめ、削除された要素は数えない <sub>`properties of several selected items`</sub>
- 見出しは、配線だけなら本数、1種類なら種類と個数、2種類以上なら合計の個数を書く <sub>`properties of several selected items`</sub>
- 値が全部同じならその値、違うときと対象が無いときは値なし (*各種*) になる <sub>`properties of several selected items`</sub>
- 向きは部品、ネットラベル、文字、盤の部品にだけ指定でき、盤の部品を含むときは0度と90度だけを選べる <sub>`properties of several selected items`</sub>
- 線色と線径は、値が変わる配線だけを変更する <sub>`properties of several selected items`</sub>
- 型番は対象の全部の部品に設定し、部品DBの定格も反映し、通知はあとで出す <sub>`properties of several selected items`</sub>
- 部品DBを調べている間にほかの利用者が部品を変更しても、その変更を残したまま型番だけを変える <sub>`properties of several selected items`</sub>
- 電源と接地の記号は、値がネットの名前なので、型番の対象に含めない <sub>`properties of several selected items`</sub>
- 入力の途中で図面が変わっても入力した文字は残り、選び直すか入力を終えると図面の値に戻る <sub>`properties of several selected items`</sub>

### numberingRule

- 番号と範囲をカンマで区切って読み、空欄は除外なし <sub>`parseExclude`</sub>
- 例の形式でない入力は受け付けない <sub>`parseExclude`</sub>
- 連番と「シートと行」の形は、その名前の書式として開き、ほかはカスタム <sub>`presetOf`</sub>
- 書式を選ぶと要素と番号を戻す単位が入れ替わり、開始番号などはそのまま <sub>`withPreset`</sub>
- 保存した書式は、入力欄を通しても同じ内容になる <sub>`ruleOf`</sub>
- 連番が無い書式は保存できない <sub>`ruleOf`</sub>
- 固定の文字が空か、桁数が1から10でなければ保存できない <sub>`ruleOf`</sub>
- 開始番号と増分は1以上の整数、除外する番号は例の形式だけを受け付ける <sub>`ruleOf`</sub>
- 番号も重複の禁止もシートごとで、シート番号が無い書式は、シートが違うと同じ線番になる <sub>`repeatsAcrossSheets`</sub>
- ダイアログで変えられない設定 (番号の単位、端子台の扱い、電位ごと、電位名) は、保存しても残る <sub>`ruleOf with settings that have no control on the screen`</sub>

### panelDrafts

- 外から図面が変わっても、同じ部品を選んでいる間は適用していない入力が残る <sub>`typed electrical values`</sub>
- 選択を変えると、適用していない入力は捨てる <sub>`typed electrical values`</sub>
- 適用できた入力は消し、次の適用で同じ値を送り直さない <sub>`typed electrical values`</sub>
- 続けて2回適用しても、同じ値は1回だけ送る <sub>`typed electrical values`</sub>
- 図面の値を読めずに適用できなかった入力は、消さずに残す <sub>`typed electrical values`</sub>
- 図面の値に戻した欄は入力していない欄になり、後から変わった図面の値を上書きしない <sub>`typed electrical values`</sub>
- 部品の値に戻したあとは、破棄した入力ではなく図面の値で表示を読み直す <sub>`typed electrical values`</sub>
- ケーブルは何も変えていないと［適用］を押せず、変えると押せて、戻すとまた押せない <sub>`apply button of a cable`</sub>

### panelEditOrder

- 作図領域の入力欄の確定は、前の編集が終わってから送る <sub>`panel edits keep their turn`</sub>
- 文字のプロパティの変更は、前の編集が終わってから送る <sub>`panel edits keep their turn`</sub>
- プロパティの［適用］は前の編集が終わってから送り、その間に動いた配線の位置は戻さない <sub>`panel edits keep their turn`</sub>
- 入力していない欄は、待つ間に前の編集やエージェントが変えた値のまま残す <sub>`panel edits keep their turn`</sub>
- ほかの操作で変わったデバイスの位置を欄に反映し、型番だけを変えた適用で元に戻さない <sub>`panel edits keep their turn`</sub>
- ネットラベルの［適用］を続けて2回押しても、変更は1回だけ送る <sub>`panel edits keep their turn`</sub>
- 前の編集が失敗しても、待っていた適用は送る <sub>`panel edits keep their turn`</sub>
- シートの注記文字高の変更は、前の編集が終わってから送る <sub>`panel edits keep their turn`</sub>
- 複数の配線の線色の変更は、前の編集が終わってから送る <sub>`panel edits keep their turn`</sub>
- 参照記号の確定の切り替えは、前の編集が終わってから送る <sub>`panel edits keep their turn`</sub>
- 複数の部品の機能と位置の適用は、前の編集が終わってから送る <sub>`panel edits keep their turn`</sub>
- 線番の状態の変更は、前の編集が終わってから送る <sub>`panel edits keep their turn`</sub>
- 電気特性の適用は、前の編集が終わってから送る <sub>`panel edits keep their turn`</sub>

### panelReveal

- ほかのパネルを開いたまま新しいパネルを開くと、新しいパネルが見える位置までスクロールする <sub>`revealing a bottom panel`</sub>
- 開いているパネルの検証や計算をもう一度実行すると、そのパネルが見える位置までスクロールする <sub>`revealing a bottom panel`</sub>
- パネルを閉じたときは、ほかのパネルの表示位置を動かさない <sub>`revealing a bottom panel`</sub>
- 下部の6つのパネルは、すべて見える位置へのスクロールの対象になる <sub>`revealing a bottom panel`</sub>

### panelScale

- 盤レイアウトシートでは、尺度の欄と実寸の説明を表示する <sub>`paper dialog of a panel layout sheet`</sub>
- 盤が図枠に収まらない尺度では、収まる尺度を挙げて警告する <sub>`paper dialog of a panel layout sheet`</sub>
- 回路図シートには尺度の欄を表示しない <sub>`paper dialog of a panel layout sheet`</sub>
- 盤レイアウトシートでは尺度のボタンを表示し、ズームは用紙に対する割合になる <sub>`scale in the status bar`</sub>
- 回路図シートでは、表題欄の尺度を表示するだけで一覧は開けない <sub>`scale in the status bar`</sub>
- 凡例表と自由な文字は、用紙上の大きさの範囲で掴める <sub>`picking on a sheet at 1:5`</sub>
- 寸法線は画面上で同じ近さで掴める <sub>`picking on a sheet at 1:5`</sub>
- 用紙全体の表示は、用紙の5倍の範囲を画面に収める <sub>`picking on a sheet at 1:5`</sub>
- 収まらない盤枠を描くと、収まる尺度のボタンがある警告を1回表示する <sub>`outline drawn with the outline tool`</sub>
- 警告のボタンは、用紙変更と同じコマンドで尺度を変える <sub>`outline drawn with the outline tool`</sub>
- どの尺度でも収まらないときは、ボタンを出さない <sub>`outline drawn with the outline tool`</sub>
- 盤枠を描いた直後にEscキーで選択に戻っても、「盤の外形を追加しました」と記録する <sub>`outline drawn with the outline tool`</sub>
- 収まる盤枠では何も表示しない <sub>`outline drawn with the outline tool`</sub>
- 表示中のシートの尺度が変わると、用紙全体を表示し直す <sub>`view after a scale change`</sub>

### partModel

- 受け付ける拡張子は、FreeCADアドオンが挿入できる拡張子と同じ <sub>`3D model path of a part`</sub>
- 対応する形式の絶対パスは、拡張子の大文字と小文字に関係なく受け付ける <sub>`3D model path of a part`</sub>
- 空欄は誤りにしない (登録の解除に使う) <sub>`3D model path of a part`</sub>
- STLのような対応していない形式は誤りにする <sub>`3D model path of a part`</sub>
- フォルダの先頭から書いていないパスは誤りにする <sub>`3D model path of a part`</sub>
- 行に表示するファイル名は、区切りが / でも \ でもパスの最後の部分 <sub>`3D model path of a part`</sub>
- 型番が部品DBにあれば、行はその3Dモデルのパスを持つ <sub>`3D model of a part`</sub>
- 部品DBにない型番は、登録なしの行になる <sub>`3D model of a part`</sub>
- 型番が空なら行はない <sub>`3D model of a part`</sub>
- 部品DBを読めないときは行を出さない <sub>`3D model of a part`</sub>
- 読んでいる間に選択が変わったら、古い読み込みの結果は捨てる <sub>`3D model of a part`</sub>
- 登録したファイルがないときは、行に見つからない印が付く <sub>`3D model of a part`</sub>
- ダイアログは登録済みのパスを入れて開き、変更するまで保存できない <sub>`3D model of a part`</sub>
- 未登録の型番で欄が空のままなら保存できない <sub>`3D model of a part`</sub>
- 部品DBにない型番ではダイアログを開かない <sub>`3D model of a part`</sub>
- 対応していない形式のパスは保存できない <sub>`3D model of a part`</sub>
- ファイルがないパスは注意を出すが、保存はできる <sub>`3D model of a part`</sub>
- 保存すると前後の空白を除いたパスを書き込み、ダイアログを閉じて行を読み直す <sub>`3D model of a part`</sub>
- クリアして保存すると登録を解除する <sub>`3D model of a part`</sub>
- キャンセルすると何も書き込まない <sub>`3D model of a part`</sub>
- 保存に失敗したら、ダイアログを開いたまま誤りを保持する <sub>`3D model of a part`</sub>

### partRating

- 部品の端子に接続できる本数と線径は、値があるときだけ属性に書く <sub>`ratings written from a part`</sub>
- ヒューズ以外のシンボルには、部品の定格電流を属性 current_a に、接点構成を contact_config に書く <sub>`ratings written from a part`</sub>
- 部品の端子の定義は、属性 function_template に写す <sub>`ratings written from a part`</sub>
- ヒューズのシンボルには、部品の定格電流をヒューズの定格 (rating_a) に書き、current_a には書かない <sub>`ratings written from a part`</sub>
- 部品DBに値の無い項目は写さない (定格電流 0 は値として写す) <sub>`ratings written from a part`</sub>
- 役割がヒューズのシンボルと、役割の指定が無い同梱のヒューズをヒューズとして扱う <sub>`ratings written from a part`</sub>
- ほかの役割のシンボルと定義の無いシンボルは、ヒューズとして扱わない <sub>`ratings written from a part`</sub>
- 型番が1件と一致すればその部品を返す (大文字小文字と前後の空白は区別しない) <sub>`finding the part for a typed value`</sub>
- 一致する型番が無ければ、部品なしとして扱う <sub>`finding the part for a typed value`</sub>
- 同じ型番の部品が複数あれば、部品なしとして扱う <sub>`finding the part for a typed value`</sub>
- 値が空のときは部品DBを調べない <sub>`finding the part for a typed value`</sub>
- 部品DBを調べられないときは、部品なしとして扱う <sub>`finding the part for a typed value`</sub>
- 型番を部品DBに無い値へ変えると、前の部品から入った定格電流と接点構成を削除し、ほかの属性は残す <sub>`attributes after the part number changes`</sub>
- ヒューズでは、前の部品から入ったヒューズの定格 (rating_a) を削除する <sub>`attributes after the part number changes`</sub>
- 前の部品の値と異なる属性は別の方法で入れたものなので、部品DBに無い値へ変えても残す <sub>`attributes after the part number changes`</sub>
- 前の値が部品DBの型番でなければ、属性を変えない <sub>`attributes after the part number changes`</sub>
- 前の型番が部品DBから無くなっていても、型番を変えたら前の部品の定格を残さない <sub>`attributes after the part number changes`</sub>
- 新しい型番が部品DBにあれば、別の方法で入れた属性も新しい部品の定格に置き換える <sub>`attributes after the part number changes`</sub>
- 新しい部品に無い項目は、前の部品から入った値を残さない <sub>`attributes after the part number changes`</sub>
- 計算に使った元の属性は書き換えない <sub>`attributes after the part number changes`</sub>

### placeEditing

- 文字の内容が図面に反映されても、入力中の文字高は残る <sub>`text properties while editing`</sub>
- 続けて変更した2つの項目は、どちらも図面に残る <sub>`text properties while editing`</sub>
- 文字高が正の数でないときは元の値に戻し、同時に変えた文字の内容は反映する <sub>`text properties while editing`</sub>
- 図面に反映できなかったときは、欄を図面にある値に戻す <sub>`text properties while editing`</sub>
- 入力欄を離れる前に選択が変わっても、入力した内容を反映する <sub>`text properties while editing`</sub>
- 変換を確定する Enter と変換を取り消す Esc では、入力欄を閉じない <sub>`entry field on the canvas`</sub>
- 複数行の文字では、Shift+Enter で改行し、Enter で確定する <sub>`entry field on the canvas`</sub>
- 作図領域の端に近い位置でも、入力欄の全体が見える <sub>`entry field on the canvas`</sub>
- プロパティでネットラベルの名前を空白にしても反映せず、元の名前に戻して理由を表示する <sub>`net label properties`</sub>

### placeScreens

- 文字を1個選ぶと、文字、文字高、色、回転の順に欄を表示し、色の既定は「標準」と表示する <sub>`placement screens`</sub>
- 電線種別のメニューは、最近使った電線、線色、線径、配線から取得の順に並ぶ <sub>`placement screens`</sub>
- 作図領域の入力欄は、日本語入力の変換中の Enter と Esc では確定も取り消しもしない <sub>`placement screens`</sub>
- 入力欄は、入力を始めるまで表示しない <sub>`placement screens`</sub>

### popoverFit

- 端子台エディタの指定の画面は、すべて画面の中に収まる位置へ移動するので、ボタンが画面の外へ出ない <sub>`terminal editor popovers`</sub>
- 端子台エディタのダイアログは、はみ出した指定の画面を切り取らない <sub>`terminal editor popovers`</sub>
- 多段生成と予備挿入のプレビューは、シンボルの内部の名前ではなく表示用の名前を示す <sub>`terminal editor popovers`</sub>

### potential

- 電圧は3桁区切りと「−」で表示する <sub>`potential text`</sub>
- 電位は種類、極・相、公称電圧の順に表示し、ない項目は省く <sub>`potential text`</sub>
- 供給元が多いときは、3つまで表示して残りを個数にする <sub>`potential text`</sub>
- 交流の負の電圧と数値でない入力は誤りにし、直流の負の電圧と空欄は受け付ける <sub>`potential input`</sub>
- カンマは3桁区切りだけを受け付け、小数点のつもりの「24,5」は245にせず誤りにする <sub>`potential input`</sub>
- 「指定しない」は指定の解除になり、種類に合わない極・相と電圧は送らない <sub>`potential input`</sub>
- 保存した指定は入力欄に戻り、読めない指定は「指定しない」にする <sub>`potential input`</sub>

### potentialActions

- 「指定しない」を適用すると、保存した指定を削除する <sub>`entering a potential`</sub>
- 読めない指定が残っている要素は、そのまま適用すると指定を削除できる <sub>`entering a potential`</sub>
- 誤った電圧がある間は、適用する操作を作らない <sub>`entering a potential`</sub>
- 配置案の複製シートの要素には、決定した電位も「未設定」も表示しない <sub>`entering a potential`</sub>
- 電位をまだ読み込めていないときは「未設定」と表示しない <sub>`entering a potential`</sub>
- 接地の印のように自分の名前を持たない印には、つながっているネットの名前を表示する <sub>`entering a potential`</sub>
- ほかの指定が4つ以上あるときは、3つを表示して残りの個数を添える <sub>`entering a potential`</sub>
- ネットラベルの名前と電位は、1回の操作として送る <sub>`applying the properties`</sub>
- 電圧に誤りがある間は、Enter やタグの向きの変更でも何も適用しない <sub>`applying the properties`</sub>
- 接地のシンボルは「接地の印」と表示し、電位を入力できる。ほかの部品と、2つ以上の選択には電位の欄を表示しない <sub>`applying the properties`</sub>
- 行をクリックすると、そのシートへ移動して対象を選択する <sub>`clicking a row of the potential list`</sub>
- シートで絞り込んでいるときは、そのシートの対象を選択する <sub>`clicking a row of the potential list`</sub>
- 開いている不一致の行は、選択してからもう一度クリックすると内訳を閉じる <sub>`clicking a row of the potential list`</sub>
- シートの絞り込みには、配置案の複製シートを出さない <sub>`clicking a row of the potential list`</sub>

### potentialScreens

- 直流の指定は、種類、極・相、公称電圧、系統、供給元と「入力」を表示する <sub>`potential section of the properties`</sub>
- 保護接地と信号には、極・相と公称電圧の欄を表示しない <sub>`potential section of the properties`</sub>
- 三相交流には、公称電圧が線間電圧であることを表示する <sub>`potential section of the properties`</sub>
- 指定がなく電源から決まるネットは、決定した電位と供給元を表示する <sub>`potential section of the properties`</sub>
- 決定できないネットは「未設定」と、種類を選ぶ案内を表示する <sub>`potential section of the properties`</sub>
- 交流の負の電圧は、誤りを表示する <sub>`potential section of the properties`</sub>
- 不一致のネットは、ほかの指定と「電位の一覧で確認」を表示する <sub>`potential section of the properties`</sub>
- 電源の印は、ネット名の区分も表示する <sub>`potential section of the properties`</sub>
- 配線を選ぶと、ネット名と電位を表示するだけで、入力欄はない <sub>`potential section of the properties`</sub>
- ラベルのないネットの配線は、ネットラベルの配置を案内する <sub>`potential section of the properties`</sub>
- 閉じている間は何も表示しない <sub>`potential list panel`</sub>
- ネットの数、未設定の数、列の見出し、名前のないネットのピンを表示する <sub>`potential list panel`</sub>
- 不一致は先頭に表示し、最初の不一致は内訳と「図面で表示」を開いた状態にする <sub>`potential list panel`</sub>
- 「未設定」で絞り込むと、表示していない件数を知らせる <sub>`potential list panel`</sub>
- ネットがないときは、配線を作図すると表示することを知らせる <sub>`potential list panel`</sub>

### propertyCommands

- ハーネス名を書き換えるとupdate_entityコマンドになり、囲みの形はそのまま残る <sub>`harnessUpdateCommand`</sub>
- 備考だけを変えたときもコマンドになる <sub>`harnessUpdateCommand`</sub>
- 名前の前後の空白は落とされる <sub>`harnessUpdateCommand`</sub>
- 名前も備考も変わっていなければコマンドを送らない(無駄なundo履歴を作らない) <sub>`harnessUpdateCommand`</sub>
- ハーネス以外を選んでいるときはハーネスコマンドを作らない <sub>`harnessUpdateCommand`</sub>
- 注記文字高を入力するとシート設定のコマンドになり、注記・線番・タグがまとめて縮む <sub>`annotationTextCommand`</sub>
- 空欄にすると既定 (2.0mm) へ戻すコマンドになる <sub>`annotationTextCommand`</sub>
- 範囲 (1.0〜3.5mm) を外れた値・数値でない入力は送らない (エンジンも同じ範囲で拒否する) <sub>`annotationTextCommand`</sub>
- 今と同じ高さならコマンドを送らない (無駄なundo履歴を作らない) <sub>`annotationTextCommand`</sub>
- コネクタでないシンボルを保存しても、パネルに欄の無い嵌合相手の属性は残る (MCP・CLIが書いた値を落とさない) <sub>`symbolAttrs`</sub>
- コネクタの嵌合相手欄を空にして保存すると、その属性はキーごと消える <sub>`symbolAttrs`</sub>
- パネルが持たない属性 (端子台のジャンパなど) は、どのシンボルでもそのまま残る <sub>`symbolAttrs`</sub>
- 色・線径・品番・長さのどれも変わっていなければコマンドを送らない <sub>`wireUpdateCommand`</sub>
- 長さを手で変えると更新コマンドになり、出所は「手入力」になる <sub>`wireUpdateCommand`</sub>
- FreeCADで計測した長さを手で上書きすると、その旨のフラグが立つ (呼び出し側が警告する) <sub>`wireUpdateCommand`</sub>
- 長さ以外だけを変えたときはFreeCAD計測の出所を保つ <sub>`wireUpdateCommand`</sub>
- ケーブルのプロパティは型番・芯数・線径・シールド・長さを1回のupdate_entityで書き、芯線割当はそのまま残す <sub>`cableUpdateCommand`</sub>
- 芯数が1以上の整数でない、線径や長さが数値でない入力は図面を変えない <sub>`cableUpdateCommand`</sub>
- 何も変えていなければコマンドを送らない <sub>`cableUpdateCommand`</sub>
- 1本線のケーブル (run_cable) のプロパティを書き換えても、種類・区間・芯の行き先はそのまま残る <sub>`cableUpdateCommand`</sub>
- 銘板の文字・文字高・位置・追従・型番を1回のupdate_entityで書き、空の2行目は付けない <sub>`nameplateUpdateCommand`</sub>
- 文字高が正の数でなければ、また何も変えていなければ図面を変えない <sub>`nameplateUpdateCommand`</sub>
- 編集できる項目が無い要素(ジャンクション、寸法、盤の凡例表、電線品番の凡例)では「適用」ボタンを表示しない <sub>`hasApplicableProperties`</sub>
- 編集できる項目がある要素(配線、シンボル、テキスト、盤の部品など)では「適用」ボタンを表示する <sub>`hasApplicableProperties`</sub>
- プロパティの「シンボル」欄には、内部のidではなくシンボルの名称を表示する(日本語の画面では日本語名) <sub>`symbolDisplayName`</sub>
- ライブラリに無いシンボルは、見分けられるようにidをそのまま表示する <sub>`symbolDisplayName`</sub>

### recoveryScreens

- ファイル名とフォルダ、選んだ行の内訳、3つのボタンを表示する <sub>`recovery dialog`</sub>
- 一度も保存していない図面は、その旨を表示し、最後に保存した日時は「なし」になる <sub>`recovery dialog`</sub>
- 起動時は前回の終了を知らせ、リボンから開いたときは残っている自動保存があることだけを知らせる <sub>`recovery dialog`</sub>
- 読み込めない行は「読み込めません」と表示し、チェックできず、復元ボタンを押せない <sub>`recovery dialog`</sub>
- ファイル名を題に出し、3種類の行と注意書き、2つのボタンを表示する <sub>`backup restore dialog`</sub>
- 自動保存できていれば、時刻つきの「自動保存済み」を表示する <sub>`save state in the title bar`</sub>
- 自動保存のあとに変更すると「未保存の変更があります」に戻る <sub>`save state in the title bar`</sub>
- 保存に失敗すると「保存できませんでした」を表示する <sub>`save state in the title bar`</sub>
- ホームタブに「復元」グループと「バックアップから復元...」を表示する <sub>`ribbon and settings`</sub>
- 設定の「一般」に自動保存のオンオフと間隔があり、.bakを止めるチェックは置かない <sub>`ribbon and settings`</sub>

### resultPanels

- 問題の行を先に、未評価の行をあとに表示する <sub>`verification panel`</sub>
- 図面全体の未評価は、別のシートに絞り込んでも表示し、「指摘はありません」とは表示しない <sub>`verification panel`</sub>
- 未評価が多いときは、理由と件数の1行にまとめ、見出しの件数はそのまま表示する <sub>`simulation panel`</sub>
- 電流が分からない負荷があるときは、ほかの部品の電流にその分が含まれないことを表示する <sub>`simulation panel`</sub>
- 電流が分からない負荷を選ぶと、詳細の電流は 0 A ではなく「なし」になる <sub>`simulation panel`</sub>
- 電源につながらない電線を選ぶと、詳細の電流と電圧は 0 ではなく「なし」になる <sub>`simulation panel`</sub>
- 計算ケースのボタンは「計算ケース」のまとまりにし、長い名前は全体をツールチップで表示する <sub>`simulation panel`</sub>
- プロジェクト全体では「表示」と一覧の件数、シートの列を表示し、シートを選ぶと列を隠して件数を絞る <sub>`simulation panel additions`</sub>
- 安定しない機器は3個まで表示し、残りの件数と、状態を固定する操作を示す <sub>`simulation panel additions`</sub>
- 計算していない部品は理由の見出しと対処を表示する <sub>`simulation panel additions`</sub>
- 計算できる電源がないときは「計算していません」と表示し、「計算済み」と電源の電圧は表示しない <sub>`simulation panel additions`</sub>
- 電圧降下は限度と判定を表示し、「電気の設定...」のリンクを添える <sub>`simulation panel additions`</sub>
- 値に反映しない操作や開路を条件に指定しているときは、接点を閉じた状態の値であることを注意の色で示す <sub>`simulation panel additions`</sub>
- 近似計算の電圧降下には、判定に「近似計算」と添える <sub>`simulation panel additions`</sub>
- 電圧降下を受け取るまでは計算中、図面を変更したあとは未実行と表示し、空の一覧とは区別する <sub>`simulation panel additions`</sub>
- 結果のあとで図面を変えても、位置や部品名は計算したときのまま残す。新しい結果では作り直す <sub>`values taken from the drawing of the run`</sub>

### resultTables

- 位置の欄には、シートの番号と対象のゾーンを出す。 <sub>`sheet and zone of a finding`</sub>
- 配線は、いちばん上で左の端のゾーンを出す。 <sub>`sheet and zone of a finding`</sub>
- 対象が複数の場所にあるときは並べて出し、同じ場所は1回にする。3か所目からは省略する。 <sub>`sheet and zone of a finding`</sub>
- 対象の無い指摘には位置が無い。 <sub>`sheet and zone of a finding`</sub>
- シートで絞り込むと、そのシートの指摘と、そのシートに対象がある指摘を残す。 <sub>`sheet and zone of a finding`</sub>
- 図面全体の指摘は、どのシートで絞り込んでも残す。 <sub>`sheet and zone of a finding`</sub>
- 対象が図面にもう無い指摘は、「全体」とせず、シートの番号を出す。 <sub>`sheet and zone of a finding`</sub>
- 同じ対象が複数のシートにあるときは、指摘のシートの位置を出す。 <sub>`sheet and zone of a finding`</sub>
- 尺度のある盤レイアウトシートでは、用紙の上のゾーンを出す。 <sub>`sheet and zone of a finding`</sub>
- 行はエラー、警告、未評価、情報の順に並べ、同じ区分の中の順は変えない。 <sub>`sheet and zone of a finding`</sub>
- 行を押すと指摘のシートを開く。絞り込んだシートにも対象があれば、そのシートを開く。 <sub>`sheet and zone of a finding`</sub>
- 図面全体の指摘と、削除したシートの指摘では、シートを切り替えない。 <sub>`sheet and zone of a finding`</sub>
- 接続がないデータの指摘を押すと、図面上に対象がなくても、削除の確認を開く。ほかの指摘では開かない。 <sub>`sheet and zone of a finding`</sub>
- 使っていない接続順の指摘を押すと、シートを開いて接続順の編集を開く。削除したシートの指摘では開かない。 <sub>`sheet and zone of a finding`</sub>
- 定格と比べて超えていない部品は「定格内」にする。 <sub>`simulation result of each part`</sub>
- 定格を超えた指摘がある部品は、超過にして指摘を添える。 <sub>`simulation result of each part`</sub>
- 判定していない理由がある部品、または定格が無い部品は、合格にせず「未評価」にする。 <sub>`simulation result of each part`</sub>
- 判定できなかったという指摘がある部品は「未評価」にする。 <sub>`simulation result of each part`</sub>
- 値を読み取れない部品はエラーにする。 <sub>`simulation result of each part`</sub>
- 電線の指摘は1行ずつ出し、電流と許容電流を添える。 <sub>`simulation result of each part`</sub>
- 接点が定まらないという指摘は、コイルの行に混ぜず、値の無い行にする。 <sub>`simulation result of each part`</sub>
- 部品ごとの結果を返さないアプリ本体では、指摘の行だけを出す。 <sub>`simulation result of each part`</sub>
- 問題のある行を先に、未評価をその次に、定格内を最後に並べる。 <sub>`simulation result of each part`</sub>
- 指摘が理由を述べている行と、値を読み取れない行には、「入力されていません」の理由を重ねて出さない。 <sub>`simulation result of each part`</sub>
- 電流が分からない負荷の数を数える。電源とヒューズの電流に含まれない分を知らせるため。 <sub>`simulation result of each part`</sub>
- 同じ理由の未評価が3件までなら、1行ずつ出す。 <sub>`grouping of parts that were not evaluated`</sub>
- 4件以上は、理由と件数の見出し1行にまとめ、問題の行と定格内の行の間に置く。 <sub>`grouping of parts that were not evaluated`</sub>
- 見出しを開くと、その理由の行が見出しの下に並ぶ。ほかの理由は閉じたままにする。 <sub>`grouping of parts that were not evaluated`</sub>
- 理由が無い未評価 (電線の太さなど) は、指摘の種類でまとめる。 <sub>`grouping of parts that were not evaluated`</sub>
- 部品が数千件あっても、すぐに並べ替えとまとめが終わる。 <sub>`grouping of parts that were not evaluated`</sub>

### ribbonCleanup

- 「管理」タブのライブラリには、ユーザーのマクロを置くフォルダを開く「マクロのフォルダ」がある <sub>`ribbon`</sub>
- 機能のない操作(部品DB管理・表題欄の編集・型番から挿入・複数母線・トリムなど)はリボンに表示しない <sub>`ribbon`</sub>
- 選択ツールに切り替える大ボタンの表示名は「選択」になる <sub>`ribbon`</sub>
- どのタブを開いても、押せるボタンが少なくとも1つ表示される <sub>`ribbon`</sub>
- どのタブでも、小ボタンの1列は4個までで、リボンの下端からはみ出すボタンはない <sub>`ribbon`</sub>
- 「回路図」タブは、部品を挿入、配線、線番とラベル、編集、図形、検証の順にグループを並べる <sub>`ribbon`</sub>
- 「回路図」タブには、各グループの操作を決まった順に表示する <sub>`ribbon`</sub>
- 「プロジェクト」タブは、プロジェクト、シート、作図の開始の順にグループを並べる <sub>`ribbon`</sub>
- プロジェクト情報、参照記号の形式、電気の設定、シートの追加、用紙、改訂欄は「プロジェクト」タブにある <sub>`ribbon`</sub>
- 部品表、電線リスト、SVG、PDFの書き出しは「回路図」タブに重複して表示しない <sub>`ribbon`</sub>

### ribbonLayout

- 1列に入る数ちょうどの小ボタンは、1列のままで列が増えない。 <sub>`ribbon small-button columns`</sub>
- 1列に入る数を超えた小ボタンは、リボンからはみ出さないよう次の列へ送られる。 <sub>`ribbon small-button columns`</sub>
- 小ボタンが1つも無いグループは列も作らない (空の列が幅だけ取らない)。 <sub>`ribbon small-button columns`</sub>
- 2列に収まらない数の小ボタンは、必要なだけ列を増やして全部が押せる位置に並ぶ。 <sub>`ribbon small-button columns`</sub>

### rulesSettingsScreens

- ルールがないときは、行の追加を案内する文を表示し、「保存」は無効になる <sub>`termination rules dialog`</sub>
- 誤りのある欄を示し、行の番号と理由を表示する <sub>`termination rules dialog`</sub>
- 使用されない行の警告を表示しても、「保存」は有効のままになる <sub>`termination rules dialog`</sub>
- 図面の部品の値が部品DBと同じときは、値と「部品DB」を表示する <sub>`terminal capacity in the properties`</sub>
- 図面の部品の値が部品DBと違うときは、検証に使う図面の値だけを表示し、「部品DB」は表示しない <sub>`terminal capacity in the properties`</sub>
- 容量がない部品は「未設定」、部品DBにない型番は「設定...」なし、型番が空の部品は入力の案内を表示する <sub>`terminal capacity in the properties`</sub>
- 部品DBに保存できて図面に反映できないときは、保存できたことと反映できなかったことの両方を表示する <sub>`terminal capacity dialog`</sub>
- 部品DBに保存できないときは、値が変わっていないことを表示する <sub>`terminal capacity dialog`</sub>
- 許容電流の表は開くまで表示せず、開くとコアから読んだ行と、判定する線径の範囲だけを表示する <sub>`electrical settings dialog`</sub>
- 誤りのある3つの欄ごとに理由を表示し、「適用」は無効になる <sub>`electrical settings dialog`</sub>
- Esc は保存せずに画面を閉じる <sub>`electrical settings dialog`</sub>

### saveState

- ファイルを開いていて変更が無ければ「保存済み」になる <sub>`title bar save state`</sub>
- 変更があれば、保存先が未定でも「未保存」になる <sub>`title bar save state`</sub>
- 一度も保存していない変更の無い図面には、状態を表示しない <sub>`title bar save state`</sub>
- 文書名は開いているファイル名で、無ければプロジェクト名に拡張子を付ける <sub>`title bar save state`</sub>
- 変更のあとに自動保存できていれば「自動保存済み」になる <sub>`title bar save state`</sub>
- 未保存の変更があるときに保存に失敗すると、「自動保存済み」より先に「保存できませんでした」になる <sub>`title bar save state`</sub>
- 保存に失敗しても、未保存の変更が無ければ「保存できませんでした」にはならない <sub>`title bar save state`</sub>

### sheetLabel

- プロジェクトツリーはシート名だけを表示し、拡張子を付けない。 <sub>`project tree label`</sub>
- プロジェクトツリーのシートには、並び順に1からの番号を付ける <sub>`project tree rows`</sub>
- 盤レイアウトシートの行は、盤レイアウトのアイコンで区別する <sub>`project tree rows`</sub>

### sheetMenu

- プロジェクトツリーでは、開くから削除までを表示し、先頭のシートの「上へ移動」は選べない <sub>`sheet context menu`</sub>
- 図面タブでは左右の移動を表示し、最後のタブの「右へ移動」は選べない <sub>`sheet context menu`</sub>
- リボンの「シートの並べ替え」のメニューは、上下の移動だけを表示する <sub>`sheet context menu`</sub>
- シートが1枚だけのときは移動と削除を選べず、削除には理由を表示する <sub>`sheet context menu`</sub>
- 削除するシートの名前と、含まれる部品と配線の数を表示する <sub>`sheet delete dialog`</sub>
- 部品も配線もないシートは、数を表示しない <sub>`sheet delete dialog`</sub>

### sheetProperties

- 値のない欄は空欄として読み、ほかのシートやプロジェクトの値を代わりに使わない <sub>`sheet property values`</sub>
- 何も変えていなければコマンドはない <sub>`sheet property values`</sub>
- 名前、用紙、図枠、表題欄の変更は、それぞれのコマンドになる <sub>`sheet property values`</sub>
- 盤レイアウトシートでは、用紙の変更に尺度を含める <sub>`sheet property values`</sub>
- 図枠を「プロジェクトの設定」に戻すと、シートの指定を解除する <sub>`sheet property values`</sub>
- 追加の欄を空にすると、その欄の値を取り除く <sub>`sheet property values`</sub>
- とても長い入力も、そのまま保存する <sub>`sheet property values`</sub>
- 追加の欄は図枠の差し込みから順に読み、同じ名前は1回で、名前に使えない差し込みは除く <sub>`sheet property values`</sub>
- 追加の欄の見出しは、図枠に印字される文字から決める。文字がなければ差し込みの書き方のまま表示する <sub>`sheet property values`</sub>
- 追加の欄のない図枠では、欄を出さない <sub>`sheet property values`</sub>
- 適用は変えた項目を1回の編集として実行し、ダイアログを開いたままにする <sub>`sheet properties store`</sub>
- OKは反映して閉じ、閉じる (キャンセル) は何も送らない <sub>`sheet properties store`</sub>
- 空の名前と、ほかのシートと同じ名前は、理由を表示して反映しない <sub>`sheet properties store`</sub>
- 開いている間にほかの利用側が名前を変えると、触っていない欄は新しい値を表示し、上書きしない <sub>`sheet properties store`</sub>
- 開いている間にシートが削除されると、OKと適用は使えない <sub>`sheet properties store`</sub>
- 反映している間に入力した内容は、反映が終わっても残り、OKでも閉じない <sub>`sheet properties store`</sub>
- 反映している間に閉じて別のシートで開き直すと、前の結果は新しいダイアログに影響しない <sub>`sheet properties store`</sub>
- 断られた編集は理由を表示し、入力を残して開いたままにする <sub>`sheet properties store`</sub>

### simContextMenu

- Esc キーを押すと、シミュレーションの右クリックメニューだけを閉じる <sub>`simulation context menu`</sub>
- Esc 以外のキーでは、シミュレーションの右クリックメニューを閉じない <sub>`simulation context menu`</sub>
- 図面の外側をクリックしても閉じるように、クリックを受ける範囲を画面全体にする <sub>`simulation context menu`</sub>
- 図面の下端で開いても、下のパネルに隠れず、メニュー全体が画面に収まる位置に表示する <sub>`simulation context menu`</sub>

### simPanel

- 選択肢は回路図だけで、盤レイアウトとバリアントは含めない。バリアントを計算したときは、そのシートだけにする <sub>`range of the lists`</sub>
- シートを選ぶとそのシートの項目だけにし、対象のない項目は残す <sub>`range of the lists`</sub>
- 安定しない接点の指摘と、理由の一覧にある部品のまとめの指摘は行にせず、安定しない機器の行を先頭にする <sub>`rating rows`</sub>
- 件数の多い理由を先にし、3件までは開き、4件以上は閉じる。開閉は切り替えられる <sub>`parts not calculated`</sub>
- 判定した負荷を本体の順で並べ、同じ理由の未評価が4件以上なら見出しにまとめる <sub>`voltage drop rows`</sub>

### solveBand

- 実行した時刻は、端末の時刻で「月-日 時:分」を2桁ずつ表示する。 <sub>`run time on the status band`</sub>
- 時刻が無ければ空にする。 <sub>`run time on the status band`</sub>
- まだ検証していなければ帯を出さない。 <sub>`verification status band`</sub>
- 検証を実行できなかったときは、赤い帯に理由を出す。 <sub>`verification status band`</sub>
- 図面を変更したあとは「未実行」にし、前回のエラーと警告の件数と時刻を出す。 <sub>`verification status band`</sub>
- 電気の計算に失敗したときは赤い帯にし、詳しい理由は「詳細」で開けるようにする。 <sub>`verification status band`</sub>
- 計算プログラムが無いときは、近似計算で判定していることを灰色の帯で知らせる。 <sub>`verification status band`</sub>
- 計算の対象が無く指摘も無ければ「問題はありません」と出す。 <sub>`verification status band`</sub>
- 計算の対象が無く指摘があれば、評価していないことと理由を出す。 <sub>`verification status band`</sub>
- 計算済みで合格なら「問題はありません」、そうでなければ「計算済み」と実行した時刻を出す。 <sub>`verification status band`</sub>
- 一部の回路だけを近似計算にしたときは、全部を近似計算したとは書かず、本体の理由を出す。 <sub>`verification status band`</sub>
- 回路を組み立てられなかったときは、理由と、近似計算で判定していることを出す。 <sub>`verification status band`</sub>
- 合格の帯には、実行した時刻、検査の項目数、未評価が0件であることを出す。 <sub>`verification status band`</sub>
- 指摘があるときも、実行した時刻と検査の項目数を出す。 <sub>`verification status band`</sub>
- 計算の対象が無い合格では、図面の検査の項目数だけを出す。 <sub>`verification status band`</sub>
- 計算していなければ帯を出さない。 <sub>`simulation status band`</sub>
- 計算できなかったときは、赤い帯に理由を出す。 <sub>`simulation status band`</sub>
- 計算プログラムが失敗したときは、帯に確認することを書き、プログラムの出力は「詳細」に入れる。 <sub>`simulation status band`</sub>
- ブラウザで開いているときも、計算プログラムの失敗を同じように表示する。 <sub>`simulation status band`</sub>
- 図面を変更したあとは「未実行」にする。 <sub>`simulation status band`</sub>
- 結果があれば「計算済み」と、計算したシートと時刻を出す。 <sub>`simulation status band`</sub>
- 交流の計算があるときは、直流の動作点だけとは表示しない <sub>`simulationBand with AC`</sub>
- 計算できた交流の負荷がないときは、「計算済み」と表示しない <sub>`simulationBand with AC`</sub>
- プロジェクト全体を計算した結果は、シートの名前ではなく「プロジェクト全体」と表示する <sub>`simulationBand with AC`</sub>
- 計算できる電源がないときは、「計算していません」と表示する <sub>`simulationBand with AC`</sub>

### solverFailure

- ログに使う文は読める文にし、電源がないなど図面の直し方を述べている文はそのまま使う <sub>`a failed calculation`</sub>
- 電圧降下の一覧には読める文を出し、計算プログラムの出力は［詳細］を押すまで出さない <sub>`a failed calculation`</sub>

### stripScreens

- 後ろの半分を初期値にして、分けた後の2つのシンボルを表示し、「配置」を使える <sub>`split symbol dialog`</sub>
- 移す端子に配線があれば、図面に残る配線の本数を配置の前に知らせる <sub>`split symbol dialog`</sub>
- 配線した端子が詰まる分け方は、理由と先に分ける端子を表示して「配置」を無効にする <sub>`split symbol dialog`</sub>
- 1極のシンボルは、分けられないことを表示して「配置」を無効にする <sub>`split symbol dialog`</sub>
- 多段の端子台では、極の番号で分けることを表示する <sub>`split symbol dialog`</sub>
- 端子番号を変更した端子台では、新しいシンボルの端子番号を表示する <sub>`split symbol dialog`</sub>
- 開いた端子を描くシンボルを選び、分けたシンボルを一覧にする <sub>`split symbol dialog`</sub>
- 分けていない端子台は「すべて」と表示し、ほかの端子の行を表示しない <sub>`terminal strip section of the properties`</sub>
- 分けた端子台は、全体の極数、ほかのシンボルの端子と位置、削除したときの扱いを表示する <sub>`terminal strip section of the properties`</sub>
- ツールバーは、ジャンパ、内部側、並べ替え、編集、シンボルを分ける、の順に並ぶ <sub>`jumper type and internal side in the terminal editor`</sub>
- 離れた端子を選択すると、種類の選択と、作成する組、接続しない端子を表示する <sub>`jumper type and internal side in the terminal editor`</sub>
- ジャンパのある端子を選択すると「変更」になり、表には端子と種類を表示する <sub>`jumper type and internal side in the terminal editor`</sub>
- 内部側の向きは、変更するまで「適用」を無効にし、内外スワップのある端子を知らせる <sub>`jumper type and internal side in the terminal editor`</sub>

### symbolApply

- 部品DBを調べている間に部品を移動しても、適用で元の位置に戻らない <sub>`applying symbol properties`</sub>
- 型番を変えたら、前の部品の端子の定義は残さない。前の部品が部品DBに無くても同じ <sub>`applying symbol properties`</sub>
- 部品DBを調べている間に部品が削除されたら、何も変更しない <sub>`applying symbol properties`</sub>
- 調べている間に型番が別の編集で変わったら、変わった後の型番の定格を削除する <sub>`applying symbol properties`</sub>
- Enter キーを続けて2回押しても、変更は1回だけになる <sub>`applying symbol properties`</sub>
- 適用の途中で別の内容を適用すると、前の適用が終わってから順に反映する <sub>`applying symbol properties`</sub>
- 部品DBを調べられなくても、型番の変更は反映する <sub>`applying symbol properties`</sub>
- 型番/値を変えていないときは、部品DBを調べず定格も変えない <sub>`applying symbol properties`</sub>
- 変更に失敗したら、理由をメッセージで表示する <sub>`applying symbol properties`</sub>
- 変更に失敗した後も、次の適用は反映する <sub>`applying symbol properties`</sub>
- ヒューズの型番を入力すると、ヒューズの定格を設定し、設定した電流をメッセージで表示する <sub>`messages about ratings from the parts database`</sub>
- 型番を部品DBに無い値へ変えると、前の型番の定格を削除したことをメッセージで表示する <sub>`messages about ratings from the parts database`</sub>
- 接点構成だけを設定したときは、接点構成をメッセージで表示する <sub>`messages about ratings from the parts database`</sub>
- 定格が変わらないときは、定格のメッセージを表示しない <sub>`messages about ratings from the parts database`</sub>
- 参照記号が空の部品は、メッセージで「部品」と表示する <sub>`messages about ratings from the parts database`</sub>
- 実機ブロックの表示を切り替えると、変更が反映された後にメッセージで表示する <sub>`messages about ratings from the parts database`</sub>
- シンボルの変更と電気特性の入力は、元に戻す1回で戻る1つの操作にまとめる <sub>`applying symbol properties together with electrical ratings`</sub>
- シンボルに変更がなくても、入力した電気特性は適用する <sub>`applying symbol properties together with electrical ratings`</sub>
- 型番を変えても、前の部品の定格と同じ入力値を取り消さず、残した項目をメッセージで知らせる <sub>`applying symbol properties together with electrical ratings`</sub>
- 型番と同時に入力した項目は、残した値として知らせない <sub>`applying symbol properties together with electrical ratings`</sub>
- すべてを変更するときは、デバイスの参照記号の変更を1回送る <sub>`applying a device reference`</sub>
- このシンボルだけのときは、このシンボルの移し替えを送る <sub>`applying a device reference`</sub>
- 1個だけの接点をコイルと同じ参照記号にすると、デバイスの改名ではなく移し替えを送る <sub>`applying a device reference`</sub>
- 接点だけを移すと同時に位置を変えても、移る先の機能と位置を付けた1つの操作になり、元に戻す1回で戻る <sub>`applying a device reference`</sub>
- 接点だけの位置を変えると、参照記号が同じでもその接点だけを移し、元のデバイスの位置は変えない <sub>`applying a device reference`</sub>
- 1個だけの接点を、同じ参照記号が2台あるときに位置を入力してリレーに入れると、その位置のリレーへ移す <sub>`applying a device reference`</sub>
- 参照記号の変更と電気特性の入力は、元に戻す1回で戻る1つの操作にまとめる <sub>`applying a device reference`</sub>
- このシンボルだけを別のデバイスへ移すとき、入力した電気特性は移った先のデバイスに付き、元のデバイスは変わらない <sub>`applying a device reference`</sub>
- 型番と参照記号の変更は、同じ型番のシンボルも含めて1回の操作で送る <sub>`applying a device reference`</sub>

### symbolPickerDynamic

- 段数ステッパーは1〜3段に収める(1より小さい値は1段、3より大きい値は3段になる) <sub>`clampLevels`</sub>
- 段数の入力欄に数字以外や小数を入れても、1〜3段の整数に直される <sub>`clampLevels`</sub>
- 極数ステッパーは1極から50極までに収める <sub>`clampPins`</sub>
- 段数ステッパーは端子台を選んだときだけ出る(コネクタには段という概念が無い) <sub>`supportsLevels`</sub>
- 段数が既定の1段のままなら、これまでどおりの単段の端子台 (terminal_block_8p) が置かれる <sub>`dynamicSymbolId`</sub>
- 段数を2段にすると2段の端子台 (terminal_block_8p_2l) が置かれる <sub>`dynamicSymbolId`</sub>
- コネクタは段数を上げても段は付かない (コネクタに段は無い) <sub>`dynamicSymbolId`</sub>
- 段数ステッパーのラベルと範囲ヒントは英語カタログにも日本語カタログにも入っている <sub>`段数ステッパーの表示文字列`</sub>

### symbolPickerTabs

- 「部品」で入力した検索語は、「マクロ」に切り替えると消える。保存したマクロが一覧に表示される <sub>`tabs of the part picker`</sub>
- 選択中のタブをもう一度クリックしても、検索語は消えない <sub>`tabs of the part picker`</sub>
- ［部品挿入］は、前にマクロを挿入した後でも、いつも「部品」のタブで開く <sub>`tabs of the part picker`</sub>
- 保存したマクロが検索に一致しないときは、「まだありません」ではなく、一致するマクロがないことを表示する <sub>`tabs of the part picker`</sub>
- 極数、段数、配置の文字は、画面の幅が狭くても1行で表示する <sub>`tabs of the part picker`</sub>

### textEdit

- 文字高や回転の変更は、1回の更新になる <sub>`text property edits`</sub>
- 値が変わらなければ、編集しない <sub>`text property edits`</sub>
- 色を標準に戻すと、色の指定なしで保存する <sub>`text property edits`</sub>

### updateStatus

- 最新のときは最終確認の時刻つきで「最新です」を緑で出す <sub>`update status line`</sub>
- 新しい版があるときは版と公開日を出し、公開日が無ければ版だけを出す <sub>`update status line`</sub>
- ダウンロード中はMB単位の進み具合を出し、全体が分からなければ受け取った量だけを出す <sub>`update status line`</sub>
- 失敗は理由つきで赤く出す <sub>`update status line`</sub>
- 開発ビルドとブラウザ検証モードでは、確認しないことを淡く出す <sub>`update status line`</sub>
- リリースノートは空行を除いた先頭3行を抜粋し、公開日は日付の部分だけを使う <sub>`update status line`</sub>

### useCanvasMenu

- 選んでいない部品を右クリックすると、その部品だけを選んでから選択中のメニューを出す <sub>`right click on the drawing area`</sub>
- 選択中の要素を右クリックすると選択を変えず、何も選んでいないときは空白のメニューを出す <sub>`right click on the drawing area`</sub>
- 何も選んでいないときの［シートのプロパティ］は、表示中のシートの画面を開く <sub>`right click on the drawing area`</sub>
- 配線と部品を一緒に選んで配線を右クリックすると、線番と接続の項目も出し、線番の編集は配線1本だけのときに使える <sub>`right click on the drawing area`</sub>
- 部品の配置中に部品を右クリックしても選択は変わらず、配線の上では線番と接続の項目だけを出す <sub>`right click on the drawing area`</sub>
- メニューを開いている間に配線が削除されたときは、接続の順序を選んでも何も起こらない <sub>`right click on the drawing area`</sub>

### useSimProbe

- 部品の上にマウスを置いたまま計算をやり直すと、吹き出しの値も新しい結果に変わる。 <sub>`simulation value callout`</sub>
- 何もない場所へマウスを動かすか、シミュレーションのパネルを閉じると、吹き出しは表示されない。 <sub>`simulation value callout`</sub>
- マウスを置いたまま部品を削除すると、吹き出しは表示されない。 <sub>`simulation value callout`</sub>

### wireCellText

- 標準の線色のキーは、表示言語の色名で表示する <sub>`wire cell of the terminal editor`</sub>
- 複数の電線を並べた欄は、電線ごとに色名を表示する <sub>`wire cell of the terminal editor`</sub>
- 表示する色名が同じになる電線は、1回だけ表示する <sub>`wire cell of the terminal editor`</sub>
- 標準にない線色と、線色のない欄は、入力したとおりに表示する <sub>`wire cell of the terminal editor`</sub>
- 端子台エディタの端子表は、電線の欄を表示言語の色名で表示する <sub>`wire cell of the terminal editor`</sub>

### wireNumberPanel

- 番号も状態も変えていなければ何も送らない <sub>`planNumberApply`</sub>
- 番号を打ち替えると、手動の番号としてネットに付ける <sub>`planNumberApply`</sub>
- 続けて押した2回目の適用は、もう図面がその番号か状態になっていれば何も送らない <sub>`planNumberApply`</sub>
- 番号と状態を一緒に変えると、選んだ状態で付ける <sub>`planNumberApply`</sub>
- ほかのネットで使っている番号は、重複を許可するまで送らない <sub>`planNumberApply`</sub>
- 確定した番号の変更は確認を求め、状態は確定のまま <sub>`planNumberApply`</sub>
- 確定した番号の状態も一緒に変えるときと、番号を空にするときは、確認に変更後の状態 (削除なら無し) を渡す <sub>`planNumberApply`</sub>
- 2つの番号があるネットでは、表示していない確定の番号が無くなるときも確認を求める <sub>`planNumberApply`</sub>
- 状態だけを変えると、ネットの番号すべての状態を変える <sub>`planNumberApply`</sub>
- 番号を空にすると、ネットの番号を消す <sub>`planNumberApply`</sub>
- 図面が変わると欄を読み直すが、入力した番号と選び直した状態は適用するまで残す <sub>`refreshed`</sub>
- 「そろえる」は、表示している番号とその状態をネット全体に付ける <sub>`planUnify`</sub>
- 2つとも確定しているときの「そろえる」は、無くなる確定の番号を示して確認を求める <sub>`planUnify`</sub>
- 「新しい線番を付ける」は選んだ配線のネットだけを採番し、手動の番号は置き換える方式で送る <sub>`sharedCommand`</sub>
- 確定した番号には「新しい線番を付ける」を出さない <sub>`sharedCommand`</sub>
- 複数選択の値がそろっていればその値、違えば「複数」になる <sub>`commonValue`</sub>

### wireNumberStates

- 線番の変更が続きのシートにも及んだときは、そのシートの名前を順に返し、編集したシートは含めない <sub>`otherSheetNames`</sub>
- プロジェクト全体では、整えの複製を除くシートの、指定した状態の数字の線番を1つずつ対象にする <sub>`numbersToChange`</sub>
- 「数字だけの線番に限る」を外すと、文字を含む線番も対象にする <sub>`numbersToChange`</sub>
- 対象を現在のシートや選んだ配線にすると、その配線の線番だけになる <sub>`numbersToChange`</sub>
- 変更後と同じ状態の線番は数えない <sub>`numbersToChange`</sub>
- 接続ごとの線番は、プロジェクト、シート、選んだ配線のどの対象でも含める <sub>`numbersToChange`</sub>
- 接続ごとの線番を持つ配線でも、「線番を確定する」を使える <sub>`wireMenuItems`</sub>
- 「接続順の編集」は配線を1本だけ選んでいるときに使える <sub>`wireMenuItems`</sub>
- 確定していない線番には「線番を確定」が使え、「線番の確定を解除」は使えない <sub>`wireMenuItems`</sub>
- 確定した線番を含む複数選択では解除が使え、番号の打ち替えは使えない <sub>`wireMenuItems`</sub>
- 番号の無い配線では、状態の操作は使えず、自動採番は使える <sub>`wireMenuItems`</sub>

### chatCard

- 初回起動ではエージェントの入力カードは最小化されている。 <sub>`floating agent card`</sub>
- カードを開いた状態は次の起動でも保たれる。 <sub>`floating agent card`</sub>

### chatComposer

- 会話のトークンはターンをまたいで足し合わされる <sub>`sumUsage`</sub>
- GitHub Copilotのプレミアムリクエストは小数のままトークンと別枠で数える <sub>`sumUsage`</sub>
- 使用量がまだ無い会話は全て0(バッジは「1x」表示になる) <sub>`sumUsage`</sub>
- Cmd+Enter (macOS) で送信する <sub>`isSendShortcut (チャット入力の送信キー)`</sub>
- Ctrl+Enter で送信する <sub>`isSendShortcut (チャット入力の送信キー)`</sub>
- ただのEnterは送信せず、入力欄の改行になる (日本語変換の確定で誤送信しない) <sub>`isSendShortcut (チャット入力の送信キー)`</sub>
- Shift+Enterも送信しない (改行) <sub>`isSendShortcut (チャット入力の送信キー)`</sub>
- IME変換中 (isComposing) は、Cmd/Ctrlを押していても送信しない <sub>`isSendShortcut (チャット入力の送信キー)`</sub>
- 変換確定のEnterがkeyCode 229で届く環境 (WebKit) でも送信しない <sub>`isSendShortcut (チャット入力の送信キー)`</sub>
- Enter以外のキーはCmd/Ctrlと一緒でも送信しない <sub>`isSendShortcut (チャット入力の送信キー)`</sub>

### chipDrag

- 同じ行では、要素の中央を越えると、その要素の後ろに入る <sub>`where a dragged element goes in wrapped rows`</sub>
- 2行目の先頭にポインタを置くと、1行目のすべての要素の後ろに入る <sub>`where a dragged element goes in wrapped rows`</sub>
- すべての行より下では、最後に入る <sub>`where a dragged element goes in wrapped rows`</sub>
- 要素を移しても、ほかの要素の順は変わらない <sub>`where a dragged element goes in wrapped rows`</sub>
- 要素をドラッグして離すと、示した位置へ移動する <sub>`dragging an element`</sub>
- 元の位置で離すと、書式は変わらない <sub>`dragging an element`</sub>
- ドラッグ中にEscを押すと、移動を取り消す <sub>`dragging an element`</sub>
- ドラッグ中のEscはドラッグだけを取り消し、ダイアログを閉じる操作としては扱わない <sub>`dragging an element`</sub>
- Escで取り消したあとウィンドウの外でボタンを離しても、次のクリックは通常どおり使える <sub>`dragging an element`</sub>
- ダイアログの外でドラッグを離しても、背景のクリックとして扱わず、ダイアログは閉じない <sub>`dragging an element`</sub>
- ドラッグせずにクリックしたときは、通常のクリックとして扱う <sub>`dragging an element`</sub>

### 閉じる・リロード時の未保存ガード

- 未保存の編集を捨てないと答えると、ウィンドウは閉じない <sub>`close guard: アプリ (Tauri)`</sub>
- 未保存の編集を捨ててよいと答えると、ウィンドウはそのまま閉じる <sub>`close guard: アプリ (Tauri)`</sub>
- 未保存の編集が無ければ確認は出ず、すぐ閉じる <sub>`close guard: アプリ (Tauri)`</sub>
- ガードを取り外すと閉じる要求に割り込まなくなる <sub>`close guard: アプリ (Tauri)`</sub>
- ブラウザ検証では未保存の編集があるときだけ離脱確認を出す <sub>`close guard: ブラウザ検証`</sub>
- ブラウザ検証でもガードを取り外すと離脱確認は出なくなる <sub>`close guard: ブラウザ検証`</sub>

### composingKey

- 入力欄のEnterは値を適用するが、日本語の変換を確定するEnterと、押し続けたときの繰り返しでは適用しない。 <sub>`Enter in input fields`</sub>
- どの画面の入力欄も、変換を確定するEnterを見分けられる共通の処理でEnterを受ける。 <sub>`Enter in input fields`</sub>

### deviceRemoval

- 削除の前に、参照記号と削除する要素の件数、元に戻せることを示して確認する <sub>`removing a device from the device navigator`</sub>
- 確認で「はい」を選ぶと、デバイスを削除する <sub>`removing a device from the device navigator`</sub>
- デバイスを削除すると、参照記号と削除した要素の件数をログに残す <sub>`removing a device from the device navigator`</sub>
- 削除に失敗すると、どのデバイスを削除できなかったかをトーストで伝え、削除のログは残さない <sub>`removing a device from the device navigator`</sub>
- 確認でキャンセルすると、何も削除しない <sub>`removing a device from the device navigator`</sub>

### drawingContext

- 選択が無ければコンテキストはシート全体になる <sub>`drawingContextTag`</sub>
- シートが無くても文字列は壊れない <sub>`drawingContextTag`</sub>
- 選択があれば参照記号を列挙する(無ければ種別名) <sub>`drawingContextTag`</sub>
- 10件を超える選択は「+N件」に畳まれる <sub>`drawingContextTag`</sub>
- アクティブシートに無い選択idは無視される(全て外れれば全体扱い) <sub>`drawingContextTag`</sub>
- 空の下書きにはそのまま挿入される <sub>`appendContextTag`</sub>
- 既存の下書きとは改行で区切る(改行済みなら重ねない) <sub>`appendContextTag`</sub>

### errorText

- 開くファイルが無いときは、移動または削除された可能性があることを表示する <sub>`error sentences`</sub>
- 保存先のフォルダが無いときは、保存先の変更を案内する <sub>`error sentences`</sub>
- 書き込む権限が無いときは、保存先の変更を案内する <sub>`error sentences`</sub>
- 読み取り専用のファイルへの保存は、書き込む権限が無いときと同じ文を表示する <sub>`error sentences`</sub>
- 別の図面に入れ替わっていて保存しなかったときは、表示中の図面の確認を案内する <sub>`error sentences`</sub>
- KiCad や DXF の拡張子では保存できないときは、拡張子の変更を案内する <sub>`error sentences`</sub>
- 開く権限が無いときは、アクセス権の確認を案内する <sub>`error sentences`</sub>
- ディスクの空き容量が足りないときは、ファイルが無いときの文と取り違えずに表示する <sub>`error sentences`</sub>
- ほかのアプリが使用中のファイルは、アプリの終了を案内する <sub>`error sentences`</sub>
- 新しいバージョンで作成されたファイルは、アプリの更新を案内する <sub>`error sentences`</sub>
- 線番の情報が欠けたファイルは、内容を読み取れないことを表示する <sub>`error sentences`</sub>
- 壊れたファイルや対応していない形式のファイルは、内容を読み取れないことを表示する <sub>`error sentences`</sub>
- 原因が分からない失敗は、内部の文字列を出さずに「処理を完了できませんでした。」と表示する <sub>`error sentences`</sub>
- 読み込むCSVの誤りは、何行目をどう修正するかの説明をダイアログに表示する <sub>`error sentences`</sub>
- ダイアログの中でも、入力の誤り以外の内部の文字列は表示しない <sub>`error sentences`</sub>
- 失敗した操作が分からないときは、内部のエラー文字列ではなく「処理を完了できませんでした。」と表示する <sub>`settings dialog error`</sub>
- APIキーが空のまま保存すると、入力を促す文を表示する <sub>`settings dialog error`</sub>
- エラーが無いときは、設定ダイアログにエラーの文を表示しない <sub>`settings dialog error`</sub>

### f2Key

- 配線を選択してF2を押すと、プロパティの線番の欄へ移動し、シート名は変更しない <sub>`the F2 key`</sub>
- 何も選択せずにF2を押すと、表示中のシートの名前を変更し、プロパティは開かない <sub>`the F2 key`</sub>
- 配線と部品を一緒に選択しているときのF2は、表示中のシートの名前を変更する <sub>`the F2 key`</sub>
- デバイスタブの行でF2を押したときは、参照記号の変更だけが動き、シート名や線番の操作は動かない <sub>`the F2 key`</sub>
- 図面を開いていないときにF2を押しても、何も起こらない <sub>`the F2 key`</sub>

### ファイルメニュー (新規/開く/保存/名前を付けて保存)

- 保存先が決まっていれば「保存」はダイアログを出さずに上書きする <sub>`file menu: 保存`</sub>
- 保存先が未定なら「保存」は保存ダイアログを出す (名前を付けて保存と同じ) <sub>`file menu: 保存`</sub>
- 閉じる前の確認は、アプリ側の最新の状態で判断する (保存時と同じ内容なら確認しない) <sub>`file menu: 保存`</sub>
- 保存先を選んでいる間に図面が置き換わったら、選び始めたときの図面のidで保存を頼む (アプリ側が断り、別の図面を書かない) <sub>`file menu: 保存`</sub>
- 「保存しない」を選んだ後に、画面にまだ届いていない編集がアプリ側にあれば、もう一度確認する <sub>`file menu: 保存`</sub>
- 保存ダイアログをキャンセルすると何も書かない <sub>`file menu: 保存`</sub>
- 「名前を付けて保存」は開いているファイルのパスを既定にする <sub>`file menu: 保存`</sub>
- 上書き保存に失敗したら、書こうとしたパスと理由をログに出し、未保存のまま残る <sub>`file menu: 保存`</sub>
- 保存に失敗したら理由をログに出し、保存先は変えない <sub>`file menu: 保存`</sub>
- 「新規」は無題のプロジェクトを作り、保存先は空になる <sub>`file menu: 新規と開く`</sub>
- 未保存の編集があるときの「新規」は確認し、キャンセルすると図面はそのまま <sub>`file menu: 新規と開く`</sub>
- 新規に失敗したら理由をログに出し、図面はそのまま <sub>`file menu: 新規と開く`</sub>
- 未保存の編集が無ければ確認なしで新規・開くへ進む <sub>`file menu: 新規と開く`</sub>
- 「開く」はダイアログで選んだ.mdkprojを読み込み、そのパスが保存先になる <sub>`file menu: 新規と開く`</sub>
- 開くダイアログをキャンセルすると何も読み込まない <sub>`file menu: 新規と開く`</sub>
- 未保存の編集があるときの「開く」は確認し、キャンセルするとダイアログも出ない <sub>`file menu: 新規と開く`</sub>
- .kicad_schを選ぶとKiCad回路図として読み込み、件数をログに出す <sub>`file menu: 新規と開く`</sub>
- 読み込みの結果は、件数の情報と、読み込まなかった種類と注意の警告を1行ずつ一覧に残し、トーストの行は重ねない <sub>`file menu: 新規と開く`</sub>
- .dxfを選ぶとDXF図面として読み込み、件数と警告をログに出す <sub>`file menu: 新規と開く`</sub>
- 「読み込み」ボタンは選んだ形式のフィルタだけで開くダイアログを出し、未保存の編集があれば先に確認する <sub>`file menu: 新規と開く`</sub>
- 古い形式の図面を開くと、変換の一覧を表示し、同じ内容をメッセージの一覧にも残す <sub>`file menu: 新規と開く`</sub>
- 変換して一覧に表示する項目がないときは、ダイアログを出さず、情報の通知だけを表示する <sub>`file menu: 新規と開く`</sub>
- 最近使ったファイルはダイアログ無しで開く <sub>`file menu: 新規と開く`</sub>
- 無くなっていた最近使ったファイルは一覧から外し、理由をログに出す <sub>`file menu: 新規と開く`</sub>
- 一時的に開けなかっただけ (権限・共有ドライブ未マウント) のファイルは一覧に残す <sub>`file menu: 新規と開く`</sub>
- 「ファイルが無い」という失敗だけを見分ける (最近使ったファイルから外すかの判断に使う) <sub>`fileActions helpers`</sub>
- ディスクの空き容量不足や、ドライブが未接続のときの失敗は、「ファイルが無い」とは扱わない <sub>`fileActions helpers`</sub>
- DXF書き出しは「<シート名>.dxf」を既定にDXFフィルタで保存先を聞き、表示中のシートを書き出す <sub>`file menu: シートの書き出し`</sub>
- KiCad書き出しは「<シート名>.kicad_sch」を既定にし、SVG/PDFは従来どおり拡張子のフィルタで保存する <sub>`file menu: シートの書き出し`</sub>
- 保存ダイアログをキャンセルすると何も書き出さない <sub>`file menu: シートの書き出し`</sub>
- シートが無ければダイアログを出さずにログで案内する <sub>`file menu: シートの書き出し`</sub>
- 書き出しに失敗したら理由をログに出す <sub>`file menu: シートの書き出し`</sub>
- DXF / KiCad書き出しは「何を何件書いたか」と「書けなかったもの」を、画面と同じ言語でコマンドログに出す <sub>`file menu: シートの書き出し`</sub>
- 書き出せなかった要素は、トーストと同じ内容の行を重ねて追加せず、警告の行として一覧に残す <sub>`file menu: シートの書き出し`</sub>
- DXFやKiCadへの書き出しで書き出せなかった要素があると、警告のトーストで内容を表示する <sub>`file menu: シートの書き出し`</sub>
- すべて書き出せたときは、トーストを表示しない <sub>`file menu: シートの書き出し`</sub>
- 配線レイヤが決まらなかったDXF読み込みは、候補のレイヤ名をログで知らせて覚えておく <sub>`file menu: DXFの配線レイヤ`</sub>
- 選んだレイヤで読み直すと、同じファイルをそのレイヤだけを配線として読み込む <sub>`file menu: DXFの配線レイヤ`</sub>
- 直前のDXF読み込みが無ければ読み直しは何もしない <sub>`file menu: DXFの配線レイヤ`</sub>
- 確認には、開いているファイルの名前を表示する <sub>`file menu: 未保存の変更の確認`</sub>
- 「保存」を選ぶと、保存してから操作を続ける <sub>`file menu: 未保存の変更の確認`</sub>
- 「保存」で保存に失敗したら、操作を中止する <sub>`file menu: 未保存の変更の確認`</sub>
- 「保存」で保存先の選択をキャンセルしたら、操作を中止する <sub>`file menu: 未保存の変更の確認`</sub>
- 「保存しない」を選ぶと、保存せずに操作を続ける <sub>`file menu: 未保存の変更の確認`</sub>
- 「キャンセル」を選ぶと、保存も操作もしない <sub>`file menu: 未保存の変更の確認`</sub>
- 保存中に新しい編集が届いて未保存のまま残ったら、もう一度確認する <sub>`file menu: 未保存の変更の確認`</sub>
- 保存中に届いた編集の確認でキャンセルすると、操作を中止する <sub>`file menu: 未保存の変更の確認`</sub>
- 「保存しない」を選んだあと図面が変わっていなければ、ファイルを選んだあとに再び確認しない <sub>`file menu: 未保存の変更の確認`</sub>
- ファイルを選んでいるあいだに編集が届いたら、読み込む前にもう一度確認する <sub>`file menu: 未保存の変更の確認`</sub>
- 保存に失敗すると、理由と「名前を付けて保存」の操作を持つエラーのトーストを表示する <sub>`file menu: 失敗のトースト`</sub>
- トーストには内部のエラー文字列を表示せず、ログにだけ残す <sub>`file menu: 失敗のトースト`</sub>
- ファイルを開けなかったときは、エラーのトーストを表示する <sub>`file menu: 失敗のトースト`</sub>
- KiCadやDXFの読み込みが終わると、読み込んだ件数をトーストで表示する <sub>`file menu: 失敗のトースト`</sub>
- 読み込まなかった種類や注意があるときは、閉じるまで残る警告のトーストで内容を表示する <sub>`file menu: 失敗のトースト`</sub>
- 読み込まなかった種類が多いときは、先頭の3件と残りの件数を表示する <sub>`file menu: 失敗のトースト`</sub>
- 部品表の書き出しに失敗したときは、エラーのトーストを表示する <sub>`file menu: 失敗のトースト`</sub>

### logText

- ステータスバーの文は、先頭の英大文字のコマンド名を付けずに表示する。 <sub>`status messages`</sub>
- 型番などで始まる文は、そのまま表示する。 <sub>`status messages`</sub>

### ネイティブダイアログ (確認/通知/ファイル選択)

- アプリ本体の確認ダイアログはプラグインの`ask`を「警告」として出し、「はい」でtrueになる <sub>`native dialogs: Tauriのdialogプラグイン`</sub>
- 確認ダイアログで「いいえ」を選ぶとfalseになり、続行しない <sub>`native dialogs: Tauriのdialogプラグイン`</sub>
- 確認ダイアログのタイトルと重大度は呼び出し側で上書きできる <sub>`native dialogs: Tauriのdialogプラグイン`</sub>
- 通知はプラグインの`message`で出す (押せるのはOKだけ) <sub>`native dialogs: Tauriのdialogプラグイン`</sub>
- 保存先はプラグインの保存ダイアログで選び、既定のファイル名とフィルタを渡す <sub>`native dialogs: Tauriのdialogプラグイン`</sub>
- 開くファイルは1つだけ選べるダイアログで選ぶ <sub>`native dialogs: Tauriのdialogプラグイン`</sub>
- 開くダイアログをキャンセルするとnullになる (複数選択の結果もnull扱い) <sub>`native dialogs: Tauriのdialogプラグイン`</sub>
- ブラウザ検証では確認は`window.confirm`で出す <sub>`native dialogs: Tauri外 (ブラウザ検証) のフォールバック`</sub>
- ブラウザ検証では通知は`window.alert`で出す <sub>`native dialogs: Tauri外 (ブラウザ検証) のフォールバック`</sub>
- ブラウザ検証ではネイティブのファイルダイアログが無いので、保存先はファイル名を既定にして入力してもらう <sub>`native dialogs: Tauri外 (ブラウザ検証) のフォールバック`</sub>
- ブラウザ検証で開くパスも入力してもらい、キャンセルするとnullになる <sub>`native dialogs: Tauri外 (ブラウザ検証) のフォールバック`</sub>
- ダイアログを持たない実行環境 (テストランナー等) では確認はfalse・入力はnullになり、例外は出さない <sub>`native dialogs: Tauri外 (ブラウザ検証) のフォールバック`</sub>

### panelWidth

- 幅は200pxより狭くできない。 <sub>`left panel width`</sub>
- 幅は480pxより広くできない。 <sub>`left panel width`</sub>
- 数でない幅は既定の260pxになる。 <sub>`left panel width`</sub>
- 初回起動では幅260pxで開いた状態になる。 <sub>`left panel width`</sub>
- 保存した幅と折りたたみは次の起動で戻る。 <sub>`left panel width`</sub>
- 保存内容が壊れているときは既定の状態になる。 <sub>`left panel width`</sub>
- 範囲外の保存値は範囲内に直して使う。 <sub>`left panel width`</sub>
- 折りたたんだ左パネルは、表示中のタブをもう一度求めても開く。 <sub>`opening a collapsed left panel`</sub>
- 折りたたんだ左パネルは、エージェントを開くと開く。 <sub>`opening a collapsed left panel`</sub>
- シートを切り替えても、折りたたんだ左パネルは開かず、保存した状態も変わらない。 <sub>`opening a collapsed left panel`</sub>

### partModelRow

- 部品を選択したときと、型番が変わったときに読み込む <sub>`when the 3D model row is read again`</sub>
- 別のアプリからMadakeCADに戻ると読み直す (FreeCADやコマンドで部品DBを変更した場合に反映する) <sub>`when the 3D model row is read again`</sub>
- エージェントが部品DBを変更すると読み直す <sub>`when the 3D model row is read again`</sub>
- 行を表示しなくなったら読み直さない <sub>`when the 3D model row is read again`</sub>

### popover

- ポップアップは、押したボタンの左下にそろえて表示する <sub>`position of a popup fixed to the screen`</sub>
- ボタンが画面の右端に近いときは、ポップアップが画面からはみ出さない位置まで左へ寄せる <sub>`position of a popup fixed to the screen`</sub>
- ボタンの左側が画面の外に隠れているときは、ポップアップを画面の左端に表示する <sub>`position of a popup fixed to the screen`</sub>
- 右クリックのメニューは、画面に収まる場所ではポインタの位置に表示する <sub>`position of a menu opened at the pointer`</sub>
- 画面の右端や下端の近くでは、メニュー全体が画面に収まる位置へ寄せる <sub>`position of a menu opened at the pointer`</sub>
- メニューより小さい画面では、画面の左上にそろえる <sub>`position of a menu opened at the pointer`</sub>
- Escキーを押すと、ポップアップを閉じる <sub>`closing a popup`</sub>
- ポップアップの上にメニューを開いているときのEscキーはメニューに渡し、メニューを閉じた次のEscキーでポップアップを閉じる <sub>`closing a popup`</sub>
- ダイアログの中で開いたポップアップは、Escキーでポップアップだけを閉じる <sub>`closing a popup`</sub>
- 画面の座標に固定したポップアップは、ウィンドウの大きさを変えると閉じる <sub>`closing a popup`</sub>
- ボタンに付いて動くポップアップは、ウィンドウの大きさを変えても開いたままにする <sub>`closing a popup`</sub>
- 画面の右端と下端からはみ出すポップアップは、全体が見える位置まで左上へずらす <sub>`keeping an open popup inside the window`</sub>
- 画面に収まっているポップアップは、ボタンの下の位置から動かさない <sub>`keeping an open popup inside the window`</sub>
- 開いたまま行が増えて高くなったポップアップも、下のボタンが見える位置へずらす <sub>`keeping an open popup inside the window`</sub>
- ポップアップを閉じると、大きさの監視を終える <sub>`keeping an open popup inside the window`</sub>

### relocalize

- 表示言語を変えると、出ている検証結果とシミュレーション結果を図面の編集なしで受け取り直す <sub>`installRelocalize`</sub>
- 検証の実行中に表示言語を変えると、始めた範囲のまま新しい言語の結果を表示する <sub>`installRelocalize`</sub>
- 言語の変更による受け取り直しの間に閉じたパネルは、閉じたままにする <sub>`installRelocalize`</sub>
- 実行中の回路計算は1回だけ新しい言語で受け取り直し、重ねて始めない <sub>`installRelocalize`</sub>
- 文章が同じ英語のままの言語どうし (英語から中国語など) の変更では、受け取り直さない <sub>`installRelocalize`</sub>
- 端子台のチャートを受け取り直せないときは、理由をエディタに表示する <sub>`installRelocalize`</sub>

### settingsFailure

- 設定を読み込めないときは、設定を開き直すことを案内する <sub>`sentence for a failed settings operation`</sub>
- 設定を保存できないときは、保存先の変更ではなく、もう一度実行することを案内する <sub>`sentence for a failed settings operation`</sub>
- APIキーを保存できないときは、OSのキーチェーンに保存できなかったことを表示する <sub>`sentence for a failed settings operation`</sub>
- APIキーを削除できないときは、OSのキーチェーンから削除できなかったことを表示する <sub>`sentence for a failed settings operation`</sub>
- プロバイダの状態を読み込めないときは、設定を開き直すことを案内する <sub>`sentence for a failed settings operation`</sub>
- 設定の読み込みに失敗した後でプロバイダの状態を読み込めても、設定を読み込めなかったことを表示し続ける <sub>`sentence for a failed settings operation`</sub>
- 失敗の後で設定を保存できると、エラーの文は表示しない <sub>`sentence for a failed settings operation`</sub>

### severityFilter

- 何も絞り込んでいないときは、すべての指摘を表示する。 <sub>`severity filter`</sub>
- 選んだ重さの指摘だけを隠す。 <sub>`severity filter`</sub>
- 絞り込みで隠れている件数を返す。 <sub>`severity filter`</sub>
- 知らない重さの指摘は「情報」と一緒に隠れる。 <sub>`severity filter`</sub>
- 重さのボタンをもう一度押すと、隠した指摘を再び表示する。 <sub>`severity filter`</sub>
- 再実行で新しい結果が出ると、絞り込みを解除してすべて表示する。 <sub>`severity filter`</sub>
- 「未評価」を隠すと判定できなかった指摘だけが隠れ、同じ重さのほかの指摘は残る。 <sub>`severity filter`</sub>

### sheetDrag

- 行をドラッグして離すと、青い線の位置へ移動する <sub>`dragging a sheet`</sub>
- ドラッグ中にEscを押すと取り消し、離しても移動しない <sub>`dragging a sheet`</sub>
- 4px未満の動きはクリックとして扱い、移動しない <sub>`dragging a sheet`</sub>
- ウィンドウの外でボタンを離してから戻ると、ドラッグを取り消す <sub>`dragging a sheet`</sub>

### terminalCheck

- チェックが終わると、結果を出力パネルに記録する <sub>`terminal block check log`</sub>
- チェックに失敗すると、エラーの内容を出力パネルに記録する <sub>`terminal block check log`</sub>
- チェックの途中で図面が変わると、結果を表示していない理由を出力パネルに記録する <sub>`terminal block check log`</sub>
- 続けて2回実行したときは最後の結果だけを記録し、途中で閉じたときは何も記録しない <sub>`terminal block check log`</sub>

### 整えメトリクス (交差・重なり・グリッド)

- 整えモードは配置整理・配線整理・ラベル整頓の3種類 <sub>`tidyPrompt`</sub>
- 配置整理は2.5mmグリッドへ載せる・シンボルの重なりを解消する・列を揃えることを指示する <sub>`tidyPrompt`</sub>
- 配線整理は交差を減らし直交を保ち、余分な曲がりを減らすことを指示する <sub>`tidyPrompt`</sub>
- ラベル整頓は位置を動かすだけで、ラベルや線番を消したり書き換えたりしないよう指示する <sub>`tidyPrompt`</sub>
- どの整えも接続関係(どのピンとどのピンが繋がるか)は変えない <sub>`tidyPrompt`</sub>
- どの整えも「計測 → 編集 → 再計測」をget_tidy_metricsで行うよう指示する <sub>`tidyPrompt`</sub>
- どの整えも改善が止まったら終わり、繰り返しは最大3回まで <sub>`tidyPrompt`</sub>
- どの整えも最終応答にビフォー/アフターの数値を書かせる <sub>`tidyPrompt`</sub>
- 選択が無ければ整える対象はシート全体になる <sub>`tidyPrompt`</sub>
- 選択があれば選択したエンティティのidを並べ、それ以外は動かさないよう指示する <sub>`tidyPrompt`</sub>
- 別シートの選択が残っていても、このシートに無いidは対象にしない(シート全体扱いに戻る) <sub>`tidyPrompt`</sub>
- シートが無くてもプロンプトは壊れない <sub>`tidyPrompt`</sub>
- 整えの実行は普通のチャット送信1回(=undo一発で戻せる1ターン)になる <sub>`runTidy`</sub>
- 整えを実行するとエージェントタブが開いて経過が見える <sub>`runTidy`</sub>
- 選択中のエンティティがあれば、送るプロンプトにそのidが入る <sub>`runTidy`</sub>
- 開いている会話が答えている途中は整えを二重に投げない <sub>`runTidy`</sub>

### i18n

- 英語のシステムでは英語で起動し、訳のない文言も英語で表示する <sub>`i18n`</sub>
- どのカタログでも、ショートカットは「Cmd+Z」の形で書く(表示のときにOSの修飾キーへ置き換える。「⌘」「Ctrl+」「Strg+」の直書きは不可) <sub>`i18n`</sub>
- どの言語の画面の文にも、長いダッシュ(em dash)を使わない(見出しは「: 」で区切る) <sub>`i18n`</sub>
- どの言語の画面の文にも、言葉の代わりの記号(✓、⚡、✕)を使わない <sub>`i18n`</sub>
- どの言語の画面にも、内部の名前(ツール名、属性名、Command、ERC)を表示しない <sub>`i18n`</sub>
- 日本語の画面は用語集の語を使う(接続点、部品、文字、元に戻す。ジャンクションやエンティティは使わない) <sub>`i18n`</sub>
- 日本語の画面で「チェック」と言うのは端子台チェックとチェックマークだけで、ほかは「検証」と言う <sub>`i18n`</sub>
- 更新の説明文は「です・ます」で書く <sub>`i18n`</sub>
- テンプレートのフォルダを開くボタンは、ファイルの読み込みではなく「フォルダを開く」と書く <sub>`i18n`</sub>
- ブロックのピン表の説明は、編集中のブロックのピッチと外形の刻み(5mmまたは2.5mm)を表示する <sub>`i18n`</sub>
- 言語をまだ選んでいない設定(空)はシステムの言語で表示し、日本語のシステムでは日本語になる <sub>`i18n`</sub>
- 設定で選んだ言語は、システムの言語より優先する <sub>`i18n`</sub>
- 設定の言語が未対応の値なら、システムの言語にかかわらず英語で表示する <sub>`i18n`</sub>
- 実装済みロケールは英語・日本語・中国語・スペイン語・フランス語・ドイツ語の6つ <sub>`i18n`</sub>
- 全ロケールのカタログは英語とキーが完全に一致する(訳し漏れ・余分なキーをCIで検出) <sub>`i18n`</sub>
- カタログの同じ階層に同じ名前のキーを2つ書けない(後の定義が前の文言を消し、画面にキー名が出るのを防ぐ) <sub>`i18n`</sub>
- 画面が使う文言は必ずカタログにある(文言の代わりにキー名が表示されない) <sub>`i18n`</sub>
- どのカタログでも文字列は空にできない(キーだけ足して訳し忘れることを防ぐ) <sub>`i18n`</sub>
- カタログの文字列はすべて表示できる(`@`などの記号は書き方を誤ると画面が真っ白になる) <sub>`i18n`</sub>
- 翻訳は英語と同じ名前付きプレースホルダを持つ(`{count}`の欠落・綴り違いを検出) <sub>`i18n`</sub>
- 複数形の文(`|`区切り)は英語と同じ数の形を持つ <sub>`i18n`</sub>
- コネクタの13種類はどれも全ロケールに表示名がある (ピン表エディタの選択肢) <sub>`i18n`</sub>
- 言語名は各言語の自称で表示される(英語に翻訳しない) <sub>`i18n`</sub>
- 言語タグは大文字・余白があっても解決でき、未知の値は英語になる <sub>`i18n`</sub>

### platform

- macOSでは、ショートカットを「Cmd+Z」のように表示する <sub>`shortcut labels`</sub>
- WindowsとLinuxでは、同じショートカットを「Ctrl+Z」のように表示する <sub>`shortcut labels`</sub>
- 1つの文にショートカットが複数あっても、すべてOSの表記になる <sub>`shortcut labels`</sub>
- ショートカットを含まない文は、どのOSでも変わらない <sub>`shortcut labels`</sub>
- macOSとiPadはCmdを使う環境、WindowsとLinuxはCtrlを使う環境と判定する <sub>`host environment`</sub>
- システムの言語は優先順の一覧で読み、一覧が無ければ単独の言語を使う <sub>`host environment`</sub>
- テストの実行中は、実行するOSや言語にかかわらずmacOS・英語として扱う <sub>`host environment`</sub>
- 日本語のシステムでは、初回から日本語で表示する <sub>`system language`</sub>
- 地域や文字の指定が付いた言語は、言語の部分だけで選ぶ <sub>`system language`</sub>
- 最優先の言語が未対応なら、次に優先する対応済みの言語で表示する <sub>`system language`</sub>
- 対応済みの言語が1つも無いシステムでは、英語で表示する <sub>`system language`</sub>

### sentences

- 英語の画面では、結果のメッセージの文と文の間に空白を1つ入れる。空の文は飛ばす。 <sub>`joined sentences`</sub>
- 日本語の画面では、文と文の間に空白を入れない。 <sub>`joined sentences`</sub>

### wording

- 英語では配線の色と太さを、どの画面でも「Wire color」「Wire size」と呼ぶ <sub>`wording of the screens`</sub>
- 対象が1個のときは、英語では単数形で知らせる <sub>`wording of the screens`</sub>
- 中断した応答の表示は、表示言語で出す <sub>`wording of the screens`</sub>
- 新しい計算ケースの名前は、表示言語の言葉で作る <sub>`wording of the screens`</sub>

### autoTools

- ネット名は「,」「、」「，」で区切り、空と重複を除く <sub>`auto tools input`</sub>
- 通り道の幅は全角の数字も読み、2.5 mm の倍数と範囲を確かめる <sub>`auto tools input`</sub>
- 日本語入力の変換中のEscは、ダイアログに伝えない <sub>`auto tools input`</sub>
- 配線を選んでいないと「選択した配線」は実行できない <sub>`reroute dialog`</sub>
- シートにないネット名は実行できない <sub>`reroute dialog`</sub>
- 選んだ配線だけを渡し、結果を本数で知らせる <sub>`reroute dialog`</sub>
- 経路が見つからない配線は警告で知らせ、選択できる <sub>`reroute dialog`</sub>
- あとから図面が変わっていると、「元に戻す」はほかの編集を戻さない <sub>`reroute dialog`</sub>
- 実行中は二重に実行できず、閉じられない <sub>`reroute dialog`</sub>
- 失敗すると理由を残して知らせ、ダイアログは開いたままにする <sub>`reroute dialog`</sub>
- 盤レイアウトシートでは、引き直しと並べ直しを開かない <sub>`reroute dialog`</sub>
- 2.5 mm の倍数でない幅では実行できない <sub>`arrange dialog`</sub>
- 指定した幅で実行し、移動した数を知らせる。ラベル接続にしたネットがあれば警告にする <sub>`arrange dialog`</sub>
- 何も変わらなければ、変更がないことを知らせる <sub>`arrange dialog`</sub>

### chat

- 既知の会話ではtext_deltaが進行中メッセージへ連結される <sub>`chat store: applyAgentEvent`</sub>
- turn_completedでストリーミングを解除し、トークン使用量を確定する <sub>`chat store: applyAgentEvent`</sub>
- デルタが来なかった場合はturn_completedのresultで本文を埋める <sub>`chat store: applyAgentEvent`</sub>
- ツール呼び出しはチップになり、idで成功/失敗が確定する <sub>`chat store: applyAgentEvent`</sub>
- 応答は起きた順のブロックとして組み立てられ、同じ種類が続く間は1つにまとまり、思考には最初から最後の差分までの時間が付く <sub>`chat store: applyAgentEvent`</sub>
- 会話一覧から読み込んだメッセージはブロックとツールの結果を持ち、知らない種類のブロックは捨てる <sub>`chat store: applyAgentEvent`</sub>
- 同じtool_use_idの重複開始は無視される <sub>`chat store: applyAgentEvent`</sub>
- エージェントが部品DBの部品を登録・削除すると、部品DBの変更を画面に知らせる。検索や失敗では知らせない <sub>`chat store: applyAgentEvent`</sub>
- id無しのtool_use_finishedは同名の実行中チップへ対応付けられる <sub>`chat store: applyAgentEvent`</sub>
- errorイベントはメッセージにエラーを付与し、ストリーミングを解除する <sub>`chat store: applyAgentEvent`</sub>
- turn_appliedでrevision範囲を記録し、適用済みとして扱う <sub>`chat store: applyAgentEvent`</sub>
- turn_appliedはターンの安定IDを載せ、「元に戻す」の対象指定に使える <sub>`chat store: applyAgentEvent`</sub>
- turn_appliedにundo深さがあれば正確な編集件数を記録する <sub>`chat store: applyAgentEvent`</sub>
- イベントを畳み込んだ会話はupdated_atが進む(履歴の最新順に反映) <sub>`chat store: applyAgentEvent`</sub>
- 完了後の新しいデルタは新しいターンを開始する <sub>`chat store: applyAgentEvent`</sub>
- 複数会話は独立に畳み込まれ、streamingは開いている会話だけを表す <sub>`chat store: applyAgentEvent`</sub>
- 未知のconversation_idでは幽霊会話を作らず一覧を取り直す <sub>`chat store: applyAgentEvent`</sub>
- 自分のターンが進行中の間は、未知会話のイベントで一覧を取り直さない <sub>`chat store: applyAgentEvent`</sub>
- 進行中ターンの無い会話へのturn_completed/errorは捨てられる <sub>`chat store: applyAgentEvent`</sub>
- 送信に失敗したら、その理由が最初の1通目からチャットに表示される <sub>`chat store: アクション`</sub>
- 添付つきの送信は添付の指定をバックエンドへ渡し、発言には添付の名前・種類・大きさを残す <sub>`chat store: アクション`</sub>
- 保存された会話の発言にも添付の情報が載り、添付の無い発言は空になる <sub>`chat store: アクション`</sub>
- 送信すると、画面に表示しているシートがエージェントの作業対象として渡る <sub>`chat store: アクション`</sub>
- sendは会話を新規作成し、サーバー採番のidを引き取る <sub>`chat store: アクション`</sub>
- send解決前に届いたイベントも同じ会話へ入る <sub>`chat store: アクション`</sub>
- 空プロンプトとストリーミング中の送信は無視される <sub>`chat store: アクション`</sub>
- 答えている最中の割り込み送信は、進行中のターンを中断してから同じ会話へ新しい指示を送る <sub>`chat store: アクション`</sub>
- 答えていないときの割り込み送信は普通の送信と同じで、中断APIは呼ばない <sub>`chat store: アクション`</sub>
- 会話idの採番を待っている間 (最初の送信が返る前) は割り込めず、何も送らない <sub>`chat store: アクション`</sub>
- 空の割り込み送信は無視され、進行中のターンも中断しない <sub>`chat store: アクション`</sub>
- send失敗時はメッセージにエラーを載せてストリーミングを解除する <sub>`chat store: アクション`</sub>
- 初回送信に失敗した会話でも、再送はローカルidを渡さず新規として送れる <sub>`chat store: アクション`</sub>
- cancelは対象の会話だけを止め、他会話のストリーミングは残す <sub>`chat store: アクション`</sub>
- 採番前(local-)の会話ではcancel APIを呼ばずローカル整理だけ行う <sub>`chat store: アクション`</sub>
- 採番前のcancelは採番後にサーバーへ中断を送る <sub>`chat store: アクション`</sub>
- キャンセル後に遅れて届いた同じターンのイベントは捨てられる <sub>`chat store: アクション`</sub>
- キャンセル後に始めた新しいターン(より大きい通し番号)のイベントは通る <sub>`chat store: アクション`</sub>
- 通し番号の無いイベント(旧サーバー)はキャンセル後でも捨てない <sub>`chat store: アクション`</sub>
- cancel APIが失敗してもストリーミング解除は完了する <sub>`chat store: アクション`</sub>
- 会話が無い状態のcancelは何もせず落ちない <sub>`chat store: アクション`</sub>
- undoTurnはターン安定IDでAPIを呼び、適用済み表示を取り下げる <sub>`chat store: アクション`</sub>
- 会話に無いターンIDのundoTurnはAPIを呼ばない <sub>`chat store: アクション`</sub>
- undoTurnのサーバー拒否は呼び出し元へ投げられ、適用済み表示は変わらない <sub>`chat store: アクション`</sub>
- 採番前(local-)の会話ではundoTurn APIを呼ばない <sub>`chat store: アクション`</sub>
- loadConversationsはRust表現を表示用モデルへ正規化する <sub>`chat store: アクション`</sub>
- normalizeConversationは未完了ツールをrunningとして扱う <sub>`chat store: アクション`</sub>
- normalizeConversationはupdated_atをそのまま引き継ぐ <sub>`chat store: アクション`</sub>
- subscribeを同時に呼んでも購読は1本だけになる <sub>`chat store: アクション`</sub>
- 購読の解決前にunsubscribeしても取りこぼさず閉じられる <sub>`chat store: アクション`</sub>
- 購読に失敗しても次のsubscribeで張り直せる <sub>`chat store: アクション`</sub>
- newConversationは採番待ち(pendingLocalId)を巻き込まない <sub>`chat store: アクション`</sub>
- setModel / setPanel / newConversationがそれぞれの状態を更新する <sub>`chat store: アクション`</sub>
- 表示時にMCPツール名のプレフィックスを外す <sub>`summarizeToolUse`</sub>
- GitHub Copilotが付ける「サーバー名-」の接頭辞も外して同じ名前で表示する <sub>`summarizeToolUse`</sub>
- place_symbolはシンボル・参照記号・位置で要約される <sub>`summarizeToolUse`</sub>
- draw_wireは線色・線径・頂点数で要約される <sub>`summarizeToolUse`</sub>
- update_entity / execute_commandsはコマンド内容で要約される <sub>`summarizeToolUse`</sub>
- 読み取り系・書き出し系ツールも適切に要約される <sub>`summarizeToolUse`</sub>
- 要約を作れないツールは空文字になり、表示はツール名のみ <sub>`summarizeToolUse`</sub>
- 会話タイトルは最初のユーザー発話の先頭40字 <sub>`会話履歴ポップアップの表示ヘルパー`</sub>
- ユーザー発話が無ければ「(空の会話)」になる <sub>`会話履歴ポップアップの表示ヘルパー`</sub>
- 相対時刻は たった今/N分前/N時間前/昨日/M-D で表示される <sub>`会話履歴ポップアップの表示ヘルパー`</sub>
- 時刻不明(旧履歴のupdated_at=0)は相対時刻を出さない <sub>`会話履歴ポップアップの表示ヘルパー`</sub>
- メタ行は時刻・件数・適用済みrevを中黒で連ねる <sub>`会話履歴ポップアップの表示ヘルパー`</sub>
- 会話は更新の新しい順に並ぶ(時刻不明は後ろに登録順) <sub>`会話履歴ポップアップの表示ヘルパー`</sub>
- 会話には開始順で編集オーバーレイ色が割り当てられ、表示順を変えても揺れない <sub>`chat store: 並列エージェント`</sub>
- 別の会話が答えている最中でも、開いている会話からは送信できる <sub>`chat store: 並列エージェント`</sub>
- 開いている会話が答えている間は、その会話への追加送信をしない <sub>`chat store: 並列エージェント`</sub>
- 会話一覧を取り直しても、実行中の会話は実行中のまま表示できる <sub>`chat store: 並列エージェント`</sub>
- ターンが終わった会話は実行中の一覧から外れる <sub>`chat store: 並列エージェント`</sub>
- 会話を削除するとサーバーへ依頼し、成功したら一覧から消える <sub>`chat store: deleting conversations`</sub>
- 表示中の会話を削除すると、一覧で次に新しい会話を表示する <sub>`chat store: deleting conversations`</sub>
- 表示していない会話を削除しても、表示中の会話は切り替わらない <sub>`chat store: deleting conversations`</sub>
- 削除したあとも、残った会話の色は変わらない <sub>`chat store: deleting conversations`</sub>
- 応答中の会話は削除を依頼しない <sub>`chat store: deleting conversations`</sub>
- すべて削除では、サーバーが削除した会話だけを一覧から消し、応答中の会話は残す <sub>`chat store: deleting conversations`</sub>
- 送信に失敗してアプリ内だけにある会話は、サーバーへ依頼せずに削除する <sub>`chat store: deleting conversations`</sub>
- 削除した会話に遅れて届いたイベントは捨て、会話を作り直さない <sub>`chat store: deleting conversations`</sub>
- 削除と行き違いで届いた古い一覧に削除した会話があっても、戻さない <sub>`chat store: deleting conversations`</sub>
- 削除に失敗すると会話は一覧に残り、「会話を削除できませんでした」と理由をトーストで表示する <sub>`chat store: deleting conversations`</sub>
- 理由の分からない失敗でも、元のエラーをメッセージの一覧で確認できる <sub>`chat store: deleting conversations`</sub>
- 確認を表示している間に会話が応答を始めたら、削除せずに「応答中の会話は削除できません」と知らせる <sub>`chat store: deleting conversations`</sub>
- 確認を閉じると、何も削除しない <sub>`chat store: deleting conversations`</sub>
- 最新のターンを図面の［元に戻す］で戻すと、「元に戻す」は1つ前のターンに移り、やり直すと最新のターンに戻る <sub>`chat store: turns whose edits are in the drawing`</sub>
- 別の画面から始めたターンが終わると会話を読み直し、前のターンに結果を書き込まない <sub>`chat store: turns whose edits are in the drawing`</sub>
- やり直しだけをしたターンは飛ばし、「元に戻す」は取り消せるターンに表示する <sub>`chat store: turns whose edits are in the drawing`</sub>
- 残っている編集の数を返さない旧サーバーでは、undo深さの増分で判断する <sub>`chat store: turns whose edits are in the drawing`</sub>
- チャットから取り消したターンは、その取り消しを図面で元に戻すと、また「元に戻す」を表示する <sub>`chat store: turns whose edits are in the drawing`</sub>
- 図面が続けて変わっても、問い合わせは1つずつ行い、最後の状態を表示する。会話の一覧は読み直さない <sub>`chat store: turns whose edits are in the drawing`</sub>
- 取り消しの前に頼んだ古い答えが遅れて届いても、取り消したターンは適用済みに戻らない <sub>`chat store: turns whose edits are in the drawing`</sub>
- ターンが終わる前に頼んだ答えが遅れて届いても、終わったターンの「元に戻す」は消えない <sub>`chat store: turns whose edits are in the drawing`</sub>
- 会話の一覧を読んでいる間に図面が変わったら、残っている編集の数を読み直す <sub>`chat store: turns whose edits are in the drawing`</sub>
- 会話が無い間と、チャットを閉じたあとは、図面が変わっても問い合わせない <sub>`chat store: turns whose edits are in the drawing`</sub>
- 残っている編集の数を読めなくても表示は変えず、次に図面が変わったときに読み直す <sub>`chat store: turns whose edits are in the drawing`</sub>
- 「元に戻す」は、表示しているターンを取り消す <sub>`chat store: turns whose edits are in the drawing`</sub>
- クリックした直後に対象が別のターンへ移っていたら、利用者が選んでいないターンは取り消さない <sub>`chat store: turns whose edits are in the drawing`</sub>

### chatAttachments

- 画像 (PNG/JPEG/GIF/WebP)・PDF・Excel (.xlsx)・CSVだけを添付でき、種類は拡張子でも判断する (大文字小文字は問わない) <sub>`pending chat attachments`</sub>
- ブラウザが別の種類を名乗っても、知っている拡張子なら拡張子で決める (WindowsはCSVをExcelの種類と名乗る) <sub>`pending chat attachments`</sub>
- 表計算はPDFを読めないOpenAI互換のモデルにも送れる (テキストにして渡すため) <sub>`pending chat attachments`</sub>
- 20MBを超えるファイルは大きさつきで「大きすぎます」になり、大きさはMB/KBで表示する <sub>`pending chat attachments`</sub>
- 貼り付け・ブラウザのファイルは中身をbase64で持ち、送信する添付と発言に出す情報になる <sub>`pending chat attachments`</sub>
- ⌘Vの画像には「貼り付け画像 N.png」の名前を順に付ける (クリップボードに名前が無いため) <sub>`pending chat attachments`</sub>
- アプリで選んだ・落としたファイルはパスで持ち、名前・種類・大きさと読めない理由はRustの下見から取る <sub>`pending chat attachments`</sub>
- 6件目以降は件数オーバーで送れない状態になり、1件外すと5件以内に戻ったものは送れるようになる <sub>`pending chat attachments`</sub>
- OpenAI互換のモデルを選んでいるとPDFは送れない状態になり (注意帯)、他のプロバイダでは送れる <sub>`pending chat attachments`</sub>
- 送れない添付は送信する添付に入れない <sub>`pending chat attachments`</sub>
- 貼り付けで添付するのは画像だけで、ドラッグはファイルを含むときだけ受ける <sub>`pending chat attachments`</sub>

### connections

- 選んだ配線と同じネットの接続だけを一覧にし、その配線の接続を選択する <sub>`connection editing store`</sub>
- 何も変更していないときは、コマンドを送らずに閉じる <sub>`connection editing store`</sub>
- 変更した接続だけを1回の操作で記録し、変更していない端の初期値は記録しない <sub>`connection editing store`</sub>
- FromとToが鍵と逆の接続は、Fromの端末処理を鍵のbの端に記録する <sub>`connection editing store`</sub>
- 長さを空にすると記録した長さを削除し、ほかの記録は残す。何も残らなければ記録を削除する <sub>`connection editing store`</sub>
- 配線に入力した長さだけがある接続の長さを空にすると、長さを削除する指示を送る <sub>`connection editing store`</sub>
- 0以下の値や数値でない値があるときは、適用できない <sub>`connection editing store`</sub>
- 長さを消した接続と記録した接続が混ざる適用は、1回の操作で送る <sub>`connection editing store`</sub>
- 接続がなくなったデータは、一覧で確認してから削除のコマンドを1回送る <sub>`connection editing store`</sub>
- 端子を移動すると、その順の接続を問い合わせて一覧を入れ替え、適用で接続順の指定を1回送る <sub>`connection order in the store`</sub>
- 順を変えても接続の入力は残り、適用では順の指定の後に長さを記録する <sub>`connection order in the store`</sub>
- 移動して元の順に戻すと、順の指定は送らない <sub>`connection order in the store`</sub>
- 端にある端子を外側へ移動する操作と、端子が2個のネットの移動は何もしない <sub>`connection order in the store`</sub>
- 指定できない順は適用できない <sub>`connection order in the store`</sub>
- ［図面の順に戻す］の後に適用すると、指定の削除を送る <sub>`connection order in the store`</sub>
- 結果を待つ間も移動した順で表示し、続けて移動すると両方の移動を合わせた順を問い合わせる <sub>`connection order in the store`</sub>
- 移動した順を問い合わせられなかったときは、元の順の表示に戻す <sub>`connection order in the store`</sub>
- 検証結果から開いたネットは、配線も接続もなくても、図面の順に戻して適用すると指定を削除する <sub>`connection order in the store`</sub>
- 検証の後で図面が変わり、指摘の順がなくなっていれば、画面を開かない <sub>`connection order in the store`</sub>
- 使えなくなった指定があるとき、順を確認して適用すると、表示している順を指定する <sub>`connection order in the store`</sub>

### devices

- タブを開くとツリーを読み込み、デバイスの件数が分かる <sub>`デバイスツリーの読み込み`</sub>
- 図面が変わっていなければ読み直さない(タブを行き来しても無駄に問い合わせない) <sub>`デバイスツリーの読み込み`</sub>
- 図面が変われば読み直す <sub>`デバイスツリーの読み込み`</sub>
- デバイス行をたたむと機能の行が隠れ、もう一度たたむと戻る <sub>`折りたたみと選択`</sub>
- 行を選ぶと選択が保持される <sub>`折りたたみと選択`</sub>
- 2枚のシートにまたがるデバイスの削除は、1回の編集として実行されるため、元に戻す1回で全シートが戻る <sub>`デバイスの削除`</sub>
- 上の接点が別のデバイスへ移っても、選択は次の行へずれない <sub>`デバイスの削除`</sub>
- デバイスの削除に失敗したときは、選択中の行をそのまま残す <sub>`デバイスの削除`</sub>
- 1つのシンボルが複数の機能を持つ端子台でも、削除は1回だけ送る <sub>`デバイスの削除`</sub>
- 削除のあとの一覧の読み直しに失敗しても、削除は成功として扱う <sub>`デバイスの削除`</sub>
- 消したデバイスの行が選ばれていたら、選択も外してツリーを読み直す <sub>`デバイスの削除`</sub>
- 図面が変わって読み直したあとに前の図面のツリーが届いても、新しい図面のツリーを表示したままにする <sub>`ツリーの応答が前後して届く場合`</sub>

### document

- 自動注記 (シート間XRef・リレー注記・デバイス単位XRef) はドキュメントが変わったときだけ計算し直す (描画のたびに全プロジェクトを走査しない) <sub>`document store`</sub>
- entity_upserted / entity_removed パッチがミラーのシートを更新する <sub>`document store`</sub>
- project_replacedでミラーのプロジェクト全体が置き換わる <sub>`document store`</sub>
- シート追加・削除のパッチは並び順を保つ <sub>`document store`</sub>
- シート移動のパッチは並び順だけを変え、表示中のシートと選択はそのままにする <sub>`document store`</sub>
- シートメタ更新のパッチはエンティティに触れない <sub>`document store`</sub>
- シートメタ更新のパッチに無い項目は消える。配線の太さと配線注記の非表示を元に戻すと、キャンバスも既定へ戻る <sub>`document store`</sub>
- 古いrevisionのパッチは破棄される(二重配信しても安全) <sub>`document store`</sub>
- mech_links_replaced パッチでFreeCAD対応付けの一覧が置き換わる <sub>`document store`</sub>
- 接続のデータと端末処理ルールのパッチで、図面の一覧が置き換わり、空なら項目ごと消える <sub>`document store`</sub>
- device_upserted と device_removed のパッチで機器表が更新される <sub>`document store`</sub>
- 図枠テンプレートを差し替えるパッチはミラーへ反映され、undoでも即座に元へ戻る <sub>`document store`</sub>
- text_font_changed のパッチで、プロジェクトの書体の設定が切り替わり、undoで元へ戻る <sub>`document store`</sub>
- 起動時に図枠テンプレートの一覧を読み込み、以降の描画はその定義で行う <sub>`document store: 図枠テンプレートの解決`</sub>
- シートが自分の図枠テンプレートを持てば、そのシートを開いている間はその図枠で描く。持たないシートはプロジェクトの図枠に従う <sub>`document store: 図枠テンプレートの解決`</sub>
- 図枠テンプレートの一覧が読めなくても図面は開ける(同梱のjis-a3で描く) <sub>`document store: 図枠テンプレートの解決`</sub>
- 図枠テンプレートの一覧が読めなかったときは、標準の図枠で表示することを警告のトーストで伝える <sub>`document store: 図枠テンプレートの解決`</sub>
- 図枠テンプレートの一覧が読めたときは、トーストを出さない <sub>`document store: 図枠テンプレートの解決`</sub>
- シンボルの一覧が読めなかったときは、失敗をトーストで伝え、今の一覧のまま続ける <sub>`document store: 図枠テンプレートの解決`</sub>
- 一覧の読み込みに失敗したトーストは、元のエラーをメッセージの一覧用に持つ <sub>`document store: 図枠テンプレートの解決`</sub>
- シンボルの一覧を読み直せたときは、新しい一覧に替わり、トーストは出ない <sub>`document store: 図枠テンプレートの解決`</sub>
- プロジェクトが選んでいる図枠テンプレートの定義が、図面の描画に使われる <sub>`document store: 図枠テンプレートの解決`</sub>
- 図枠テンプレートが未指定なら同梱のjis-a3で描く(従来どおりの見た目) <sub>`document store: 図枠テンプレートの解決`</sub>
- 他所で作った図面が知らない図枠idを持っていても、jis-a3で開けて図面は失われない <sub>`document store: 図枠テンプレートの解決`</sub>
- 図枠を差し替えるとキャンバスへ渡す図枠定義もその場で入れ替わる(全シートに効く) <sub>`document store: 図枠テンプレートの解決`</sub>
- 表題欄のバインドはプロジェクト文脈で解決される(「3枚中2枚目」がシートごとに入る) <sub>`document store: 図枠テンプレートの解決`</sub>
- シートが1枚も無ければ図枠の描画情報は無い(空の図面でも落ちない) <sub>`document store: 図枠テンプレートの解決`</sub>
- 変更の通知が1つ抜けて届いたら、図面全体を読み直して画面を実際の図面に合わせる <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- 読み直している間に次の変更が届いて、読んだ内容のほうが古くなったら、もう一度読み直す (抜けた変更を取りこぼしたままにしない) <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- 変更の通知が順番どおりに届いている間は、図面を読み直さない <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- 図面を丸ごと差し替える通知 (図面を開いたとき) は、番号が飛んでいても読み直さない <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- 読み直したあとも、表示中のシートが残っていればそのシートを表示し続け、消えた要素は選択から外す <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- 読み直しの途中に届いた古い通知は、読み直した図面へ重ねて当てない <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- AIや外部ツールの編集が届いたら「元に戻す」が使えるようになる (可否は図面の側から受け取る) <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- 画面の外からプロジェクトが入れ替わると、前のプロジェクトの表を開いている電線品番表のダイアログは閉じる <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- AIや外部ツールが編集すると、やり直しの履歴は消えるので「やり直し」は使えなくなる <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- AIや外部ツールが「元に戻す」を実行して履歴が空になると、「元に戻す」は使えなくなり「やり直し」が使える <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- すでに適用した変更通知がもう一度届いても、履歴の状態は問い合わせない <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- 外からの編集が続けて届いたときは、最後に問い合わせた履歴の状態を表示する (古い答えが後から届いても戻らない) <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- 履歴の状態を問い合わせている間に自分で編集したときは、編集後の状態を表示する (問い合わせの古い答えで上書きしない) <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- 履歴の状態を取得できなかったときは、今の表示のまま続ける <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- 元に戻したあとの「元に戻す」「やり直し」の可否は、図面の側の履歴から受け取る <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- 元に戻せなくなったときは、それより前の編集も戻せないことと図面が変わっていないことを通知し、ボタンの可否も更新する <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- やり直しに失敗したときも通知し、内部の理由は画面の通知に含めない <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- 複数のコマンドをまとめて実行すると、1回の編集として図面へ送られる (元に戻す1回で全体が戻る) <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- まとめて実行するコマンドが1つも無ければ、図面には何も送らない <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- 線番の表の差分で、表の1件が追加・更新・削除される <sub>`useDocumentStore wire number table`</sub>

### draftSheet

- 機器は選んでいる列の下に足し、同じ機器は2回載せない <sub>`draft columns`</sub>
- 機器を外し、空の列を選んで外すと列を削除する <sub>`draft columns`</sub>
- 機器を選んでいれば列の中で、列を選んでいれば列の順を入れ替え、端では何もしない <sub>`draft columns`</sub>
- 元の図を指定するまで作成できず、指定と名前と機器がそろうと作成できる <sub>`draft dialog`</sub>
- ピンの情報がない機器は列に載せられず、理由を表示する <sub>`draft dialog`</sub>
- リレーのように複数の図記号で描いた機器は、そのことを理由として表示する <sub>`draft dialog`</sub>
- 配線の途中に描いたコネクタの接点は、接続だけが残ることを理由として表示する <sub>`draft dialog`</sub>
- 変更の通知が返事よりあとに届いても、作ったシートを表示する <sub>`draft dialog`</sub>
- 場所を消すと、読み込みの途中でも「読み込み中」のままにならない <sub>`draft dialog`</sub>
- 同じ名前、元の図にないネット、開いている図面を元の図にすると作成できない <sub>`draft dialog`</sub>
- 作成すると空の列を除いて依頼し、作ったシートを表示して、一致を知らせる <sub>`draft dialog`</sub>
- 一致しないときは本数を知らせ、検証結果パネルに行を表示できる <sub>`draft dialog`</sub>
- 照合を外すと照合せず、照合できなかったときは警告にする <sub>`draft dialog`</sub>
- 作成に失敗すると知らせて、入力を残す <sub>`draft dialog`</sub>

### electricalSettings

- 設定を持たないプロジェクトは、コアから読んだ初期値で開き、適用も初期値に戻すもできない <sub>`electrical settings dialog store`</sub>
- 適用すると3つの値を設定するコマンドを1回だけ送って閉じる <sub>`electrical settings dialog store`</sub>
- 範囲の外の値と空欄は誤りになり、適用できない <sub>`electrical settings dialog store`</sub>
- 範囲の端の値 (低減係数1、限度100) は受け付ける <sub>`electrical settings dialog store`</sub>
- 初期値に戻すと下書きだけを初期値にし、適用するまで保存しない <sub>`electrical settings dialog store`</sub>
- 開いている間にほかの操作で設定が変わると知らせ、適用するとこの画面の値で置き換える <sub>`electrical settings dialog store`</sub>
- 表の値を読めないときは、ダイアログを開かない <sub>`electrical settings dialog store`</sub>
- 適用に失敗したら、画面を開いたまま理由を表示し、入力した値を残す <sub>`electrical settings dialog store`</sub>
- 適用の処理中はキャンセルできず、適用できたら画面が閉じる <sub>`electrical settings dialog store`</sub>
- 適用すると、前の検証結果とシミュレーションの結果は古い結果になる <sub>`electrical settings dialog store`</sub>

### frameTemplates

- ダイアログを開くと同梱とユーザーの図枠が一覧され、いま図面が使っている図枠が選ばれた状態で出る <sub>`frame template dialog store`</sub>
- 図枠が未指定の図面では、実際に描かれている同梱のjis-a3が選ばれた状態で開く <sub>`frame template dialog store`</sub>
- 一覧の各行は同梱かユーザーかの区別を持つ(どこから来た図枠かが分かる) <sub>`frame template dialog store`</sub>
- 行を選ぶとプレビューと情報行がその図枠の内容に切り替わる <sub>`frame template dialog store`</sub>
- 適用範囲の既定は「このプロジェクト」で、適用すると set_frame_template を1回だけ実行する <sub>`frame template dialog store`</sub>
- いま使っている図枠をそのまま適用してもコマンドは送らない(空のundo段を積まない) <sub>`frame template dialog store`</sub>
- 適用しても一覧の「使用中」は選んだ図枠へ移り、続けて適用を押しても二重にコマンドは飛ばない <sub>`frame template dialog store`</sub>
- 適用範囲を「グローバル既定」にすると図面は編集せず、新規プロジェクトの既定として設定に保存する <sub>`frame template dialog store`</sub>
- 図面の図枠を替えたあとに適用範囲を切り替えても、それぞれの適用は1回ずつしか起きない <sub>`frame template dialog store`</sub>
- OKは適用してからダイアログを閉じる <sub>`frame template dialog store`</sub>
- 適用は閉じずに反映する(続けて別の図枠を試せる) <sub>`frame template dialog store`</sub>
- キャンセルは何も適用せずに閉じる <sub>`frame template dialog store`</sub>
- 適用が失敗したらダイアログは開いたままで理由を表示する <sub>`frame template dialog store`</sub>
- 読み込めなかった図枠JSONは一覧の代わりに理由として並べる(壊れたファイルで一覧が空にならない) <sub>`frame template dialog store`</sub>
- 「+ JSONを読み込み…」はユーザー図枠の置き場を開き、戻ってきたときに一覧を読み直す <sub>`frame template dialog store`</sub>
- フォルダを開けない環境(ブラウザ検証)では置き場のパスだけを案内する <sub>`frame template dialog store`</sub>

### 回路マクロ

- 一覧を読み込むとマクロ・読めなかったファイル・置き場のパスがそろう <sub>`macro library listing`</sub>
- カテゴリツリーは「すべて」が先頭で、分類の無いマクロは「ユーザー」に入る <sub>`macro library listing`</sub>
- タイルにはバリアント数(既定のA+持っているバリアント)のバッジが付く <sub>`macro library listing`</sub>
- カテゴリを選ぶとそのカテゴリのタイルだけが並ぶ <sub>`macro library listing`</sub>
- 検索語は名前(英語・日本語)とidに部分一致し、大文字小文字は区別しない <sub>`macro library listing`</sub>
- タイルを選ぶとバリアントは既定の「A」に戻り、右のプレビューが切り替わる <sub>`macro library listing`</sub>
- 一覧の読み込みに失敗しても画面は壊れず、理由がエラーとして残る <sub>`macro library listing`</sub>
- 選択範囲があるときだけ保存ダイアログが開き、選択範囲のプレビューを組み立てる <sub>`macro save dialog`</sub>
- 何も選択していないときは保存ダイアログを開かない(マクロにする回路が無い) <sub>`macro save dialog`</sub>
- 名前が空のあいだは保存できない(名前がマクロのidになるため) <sub>`macro save dialog`</sub>
- 保存は選択範囲・名前・カテゴリをそのまま渡し、保存後は一覧を読み直して閉じる <sub>`macro save dialog`</sub>
- 保存に失敗したらダイアログは開いたまま理由を出す(入力をやり直せる) <sub>`macro save dialog`</sub>
- 基準点は選択範囲から自動で決まり(左下ピン)、保存ダイアログには表示だけする <sub>`macro save dialog`</sub>
- プレースホルダの候補は、選択したシンボルの型番欄と属性の一覧から作られる <sub>`placeholders and value sets in the save dialog`</sub>
- 同じキー名を付けた複数の欄は、行き先を複数持つ1つのプレースホルダにまとまる <sub>`placeholders and value sets in the save dialog`</sub>
- 値セットは行を足して名前とキーごとの値を入れると組み立てられ、idは名前から作られる <sub>`placeholders and value sets in the save dialog`</sub>
- 名前を入れていない値セットの行は保存されない(空の値セットは作らない) <sub>`placeholders and value sets in the save dialog`</sub>
- プレースホルダと値セットは保存時にマクロの情報として一緒に渡される <sub>`placeholders and value sets in the save dialog`</sub>
- 何も指定しなければ保存の中身は今までどおり(プレースホルダも値セットも付かない) <sub>`placeholders and value sets in the save dialog`</sub>
- 保存ダイアログを開き直すと、前回のプレースホルダと値セットは残らない <sub>`placeholders and value sets in the save dialog`</sub>
- 値セットを持たないマクロでは選ぶものが無い(挿入ダイアログのドロップダウンを出さない) <sub>`choosing a value set when inserting`</sub>
- 値セットを持つマクロでは一覧が並び、選んだ値セットを覚える <sub>`choosing a value set when inserting`</sub>
- 別のマクロを選び直すと、値セットの選択は外れる(そのマクロには無い値セットのため) <sub>`choosing a value set when inserting`</sub>
- ⌘Cは選択範囲を無名マクロとしてメモリに持ち、ファイルには書き出さない <sub>`unnamed clipboard macro (Cmd+C / Cmd+V)`</sub>
- 何も選択していない状態の⌘Cは何もしない(前のコピー内容も消さない) <sub>`unnamed clipboard macro (Cmd+C / Cmd+V)`</sub>
- コピーした無名マクロは何度でも貼り付けられる(貼り付けても消えない) <sub>`unnamed clipboard macro (Cmd+C / Cmd+V)`</sub>
- 何もコピーしていないときの⌘Vは何も起こさない <sub>`unnamed clipboard macro (Cmd+C / Cmd+V)`</sub>
- 次の空きバリアントは登録済みでない最初の文字で、26文字すべて使っていれば無い <sub>`adding a variant to an existing macro from the save dialog`</sub>
- バリアントチップは登録済みのキーと次の空きキー1つを並べ、選んだキーが登録済みなら上書きの印が付く <sub>`adding a variant to an existing macro from the save dialog`</sub>
- 名前欄に入力すると、その文字を含む既存マクロが候補に出る <sub>`adding a variant to an existing macro from the save dialog`</sub>
- 候補から既存マクロを選ぶと、名前と分類がそのマクロのものになり、次の空きバリアントが選ばれる <sub>`adding a variant to an existing macro from the save dialog`</sub>
- 既存マクロへの保存は、そのマクロのidと選んだバリアントキーを渡す <sub>`adding a variant to an existing macro from the save dialog`</sub>
- 登録済みのバリアントを選んで保存すると、まず上書き確認を出し、確認してから保存する <sub>`adding a variant to an existing macro from the save dialog`</sub>
- 上書き確認で「別のバリアントに保存」を選ぶと、次の空きキーで保存する <sub>`adding a variant to an existing macro from the save dialog`</sub>
- 既存マクロの選択をやめると、従来どおり新しいマクロ (バリアントAだけ) として保存する <sub>`adding a variant to an existing macro from the save dialog`</sub>

### messages

- メッセージは時刻、重要度、内容を持ち、重要度を指定しなければ「情報」になる <sub>`message list`</sub>
- 一覧は新しいメッセージを上に並べる <sub>`message list`</sub>
- 200件を超えると、古いメッセージから削除する <sub>`message list`</sub>
- ツールの操作の案内はステータスバーに表示し、一覧には追加しない <sub>`message list`</sub>
- 重要度のバッジで行を絞り込める。件数は絞り込みに関係なく全体の数を示す <sub>`message list`</sub>
- 選択した行だけが「コピー」の対象になり、絞り込みで隠した行は選択されていない扱いになる <sub>`message list`</sub>
- 赤い件数は、一覧を最後に開いたあとのエラーの数。開くと0になる <sub>`message list`</sub>
- 一覧を開いている間に出たエラーは、未読に数えない <sub>`message list`</sub>
- 「クリア」は一覧とステータスバーの文を空にする <sub>`message list`</sub>
- コピーする文字列は、1行ごとに時刻、種類、内容をタブで区切る <sub>`message list`</sub>
- トーストは題と本文をまとめた1行として一覧に残り、成功のトーストは「情報」になる <sub>`toasts in the message list`</sub>
- トーストを閉じても一覧の行は残る <sub>`toasts in the message list`</sub>
- エラーのトーストには「メッセージを表示」を追加し、押すと一覧を開く <sub>`toasts in the message list`</sub>
- ほかの操作が2つあるトーストと、エラー以外のトーストには「メッセージを表示」を置かない <sub>`toasts in the message list`</sub>

### nameplates

- 部品をクリックして開くと、1行目は回路図の説明から始まり、説明への追従が付く <sub>`銘板の挿入`</sub>
- 挿入は部品に結び付いた銘板をadd_entity 1回で置き、何も無い所で開けば単独の銘板になる <sub>`銘板の挿入`</sub>

### 部品データベース

- searchは部品APIの結果を保持する <sub>`parts store`</sub>
- 検索失敗時は結果を空にしloadingを戻す <sub>`parts store`</sub>

### plcIo

- 三菱のアドレスは8進で数えるので X7 の次は X10 になる <sub>`PLC address numbering`</sub>
- Siemensのアドレスは「バイト.ビット」(1バイト8点) で数える <sub>`PLC address numbering`</sub>
- Allen-Bradleyのアドレスは「ワード/ビット」(1ワード16点) で数える <sub>`PLC address numbering`</sub>
- 自動採番の開始アドレスは何点目から始めるかを表す (2枚目のユニットは続き番号から振れる) <sub>`PLC address numbering`</sub>
- アドレス体系に合わない開始アドレスは受け付けない (採番できないため) <sub>`PLC address numbering`</sub>
- 開くと図面に置かれているPLCモジュールを読み込み、先頭のモジュールを表示する <sub>`PLC I/O assignment editor`</sub>
- グリッドはモジュールの点数ぶんの行になり、未割付の行にも自動採番の候補アドレスが出る <sub>`PLC I/O assignment editor`</sub>
- 割付表に保存済みの行はアドレス・信号名・コメントがそのまま表示される <sub>`PLC I/O assignment editor`</sub>
- 接続先と線番は図面から読んだ値で、編集はできない (読み取り専用の列) <sub>`PLC I/O assignment editor`</sub>
- 「自動採番で埋める」は開始アドレスから全行のアドレスを埋め、信号名とコメントは触らない <sub>`PLC I/O assignment editor`</sub>
- 開始アドレスを変えて自動採番すると、その番号から続けて振られる <sub>`PLC I/O assignment editor`</sub>
- アドレス体系に合わない開始アドレスで自動採番するとエラーになり、表は変わらない <sub>`PLC I/O assignment editor`</sub>
- 開始アドレスが空欄なら先頭のアドレスから採番し、前のエラーは消える <sub>`PLC I/O assignment editor`</sub>
- 8進の最後の桁の7は開始アドレスにでき、その次はX10になる <sub>`PLC I/O assignment editor`</sub>
- 保存はset_plc_assignmentsコマンド1回で、編集した表がまとめてプロジェクトへ入る <sub>`PLC I/O assignment editor`</sub>
- 保存しても他のモジュールの行は順番も中身もそのまま残る <sub>`PLC I/O assignment editor`</sub>
- すでにある行はidを引き継ぐので、保存し直しても表の同一性が保たれる <sub>`PLC I/O assignment editor`</sub>
- 何も編集していなければ保存してもコマンドは送らない <sub>`PLC I/O assignment editor`</sub>
- 末尾の空行は保存しない (途中の空行は点番号がずれないよう残す) <sub>`PLC I/O assignment editor`</sub>
- CSVを読み込むと、そのモジュールの行だけがCSVの中身で置き換わる (undo一発で戻る) <sub>`PLC I/O assignment editor`</sub>
- 列数の合わないCSVはエラーになり、表は一切変わらない <sub>`PLC I/O assignment editor`</sub>
- 図面が外から変わったら (結線の追加やundo) 接続先・線番の列を取り直す <sub>`PLC I/O assignment editor`</sub>
- 編集の途中で図面が変わっても、まだ保存していない信号名は消えない <sub>`PLC I/O assignment editor`</sub>
- 編集していないときの外からの変更は、表そのものを読み直す <sub>`PLC I/O assignment editor`</sub>
- エディタを閉じている間は図面が変わっても読み込みに行かない <sub>`PLC I/O assignment editor`</sub>
- PLCモジュールが1つも置かれていなければ表は空になり、保存も生成もできない <sub>`PLC I/O assignment editor`</sub>
- 閉じると下書きと選択を捨てる <sub>`PLC I/O assignment editor`</sub>
- 生成設定の既定はJIS慣行の縦バス+横ラング・ラング間隔10mm・先頭スキップ0・新しいページ・分割の単位8点 <sub>`PLC I/O sheet generation settings`</sub>
- 生成は選んだ設定と、部品DBから引いたモジュール定義でI/O図面を作る。設定はその前にプロジェクトへ保存する <sub>`PLC I/O sheet generation settings`</sub>
- 横バス+縦ラングと「同居し必要なら分割」(分割の単位つき) でも生成できる <sub>`PLC I/O sheet generation settings`</sub>
- プロジェクトに保存した設定は、次に生成ダイアログを開いたときの初期値になり、変えずに生成すれば保存し直さない <sub>`PLC I/O sheet generation settings`</sub>
- 「プロジェクトに保存」を外して生成すると、設定は保存しない <sub>`PLC I/O sheet generation settings`</sub>
- 未保存の編集があれば、生成の前に割付表を保存する (図面のラベルが下書きと一致する) <sub>`PLC I/O sheet generation settings`</sub>
- 部品DBに無い型番のモジュールは、種別どおりの既定のアドレス体系 (三菱) で扱う <sub>`PLC I/O sheet generation settings`</sub>
- 保存していない編集があるまま閉じると、表の名前を示して保存するかを確認する <sub>`PLC I/O editor with unsaved changes`</sub>
- 確認で「保存」を選ぶと、割付表を保存してから閉じる <sub>`PLC I/O editor with unsaved changes`</sub>
- 保存に失敗したら閉じずに、入力した内容とエラーを残す <sub>`PLC I/O editor with unsaved changes`</sub>
- 確認で「保存しない」を選ぶと、何も保存せずに閉じる <sub>`PLC I/O editor with unsaved changes`</sub>
- 確認で「キャンセル」を選ぶと、表は開いたままで入力した内容も残る <sub>`PLC I/O editor with unsaved changes`</sub>
- 編集していなければ、確認せずにそのまま閉じる <sub>`PLC I/O editor with unsaved changes`</sub>
- 保存していない編集があるまま別のモジュールを選ぶと、切り替える前に保存するかを確認する <sub>`PLC I/O editor with unsaved changes`</sub>
- モジュールの切り替えで「保存」を選ぶと、元のモジュールの表を保存してから切り替える <sub>`PLC I/O editor with unsaved changes`</sub>
- モジュールの切り替えで保存に失敗したら、切り替えずに入力した内容を残す <sub>`PLC I/O editor with unsaved changes`</sub>
- モジュールの切り替えで「保存しない」を選ぶと、何も保存せずに切り替える <sub>`PLC I/O editor with unsaved changes`</sub>
- モジュールの切り替えで「キャンセル」を選ぶと、元のモジュールと入力した内容が残る <sub>`PLC I/O editor with unsaved changes`</sub>
- 編集していなければ、確認せずにそのままモジュールを切り替える <sub>`PLC I/O editor with unsaved changes`</sub>
- 保存していない入力があるときは、CSVを読み込む前に保存するかを確認する <sub>`PLC I/O CSV import with unsaved changes`</sub>
- CSVの読み込みの確認で「保存」を選ぶと、入力を保存してから読み込む <sub>`PLC I/O CSV import with unsaved changes`</sub>
- CSVの読み込みの確認でキャンセルすると、読み込まず、入力した内容が残る <sub>`PLC I/O CSV import with unsaved changes`</sub>
- 保存していない入力がなければ、確認せずにCSVを読み込む <sub>`PLC I/O CSV import with unsaved changes`</sub>
- モジュールを続けて切り替えたとき、前のモジュールの表が遅れて届いても、選んだモジュールの表と入力中の内容を残す <sub>`PLC I/O editor with answers that arrive out of order`</sub>
- 読み込みの途中で閉じた場合、あとから届いた表は残らない <sub>`PLC I/O editor with answers that arrive out of order`</sub>

### potentials

- 図面が変わらないあいだは、何度呼んでも1回だけ読み込む <sub>`loading the potentials`</sub>
- 編集や元に戻すで図面の版が変わると、読み込み直す <sub>`loading the potentials`</sub>
- 読み込み中に何度編集しても、読み終えたあとに1回だけ読み直す <sub>`loading the potentials`</sub>
- 読み込みに失敗したら前の内容を残し、繰り返し要求しない <sub>`loading the potentials`</sub>
- 最初の読み込みに失敗したときは「ネットがない」とは扱わず、出力に理由を表示する。一覧を開き直すと読み直す <sub>`loading the potentials`</sub>
- 不一致を先頭に、次に決定した電位、未設定、名前のないネットの順に並べる <sub>`the potential list`</sub>
- 不一致のネットは未設定に数えず、種類を「不明」と入力したネットも未設定にしない <sub>`the potential list`</sub>
- バッジの絞り込みは、もう一度押すと解除する。シートの絞り込みと合わせて使える <sub>`the potential list`</sub>
- 最初の不一致の内訳は、開いた状態で表示する <sub>`the potential list`</sub>
- 開いていた不一致が解消すると、残りの最初の不一致を開く <sub>`the potential list`</sub>
- 選択した行は、電位を指定して行の選択先が変わっても選択したままになる <sub>`the potential list`</sub>
- 「電位の一覧で確認」は、絞り込みを解いて一覧を開き、そのネットの行を開く <sub>`the potential list`</sub>
- ラベル、印、配線から、それが載っているネットを引く <sub>`the potential list`</sub>

### printedLengths

- 接続に長さを記録した図面では、画面の配線にも電線リストと同じ長さを書き、図面のデータは変えない <sub>`図面に書く配線の長さ`</sub>
- 接続に長さの記録がない図面では問い合わせず、配線に入力した長さを書く <sub>`図面に書く配線の長さ`</sub>
- 配線を編集すると新しい形で描き、書く長さをもう一度問い合わせる <sub>`図面に書く配線の長さ`</sub>
- 問い合わせに失敗したときと、最後の記録を削除したときは、配線に入力した長さを書く <sub>`図面に書く配線の長さ`</sub>

### プロジェクトファイル (開く/保存/最近使ったファイル)

- 起動直後は読み込み済みの図面が「保存済み」の基準になり、未保存の編集は無い <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- 画面の外 (madake open・MCP・AI) が別の図面に入れ替えると保存先を忘れる (上書き保存で前のファイルを別の図面で上書きしない) <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- 画面の「開く」は、同じ入れ替えの通知が先に届いても、開いたファイルを保存先として覚える <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- 画面の「開く」の通知があとから届いても、保存先は変わらない <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- 図面を編集すると未保存の編集ありになる <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- undoで保存時と同じ内容に戻すと、アプリ側の知らせで未保存の印が消える <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- 知らせより新しい編集が画面にあれば、知らせを受けても未保存のまま <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- 古い知らせは、保存先や未保存の状態を前に戻さない <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- 画面の外の madake open は、知らせが届くと開いたファイルが保存先になる (知らせと図面のどちらが先でも同じ) <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- 保存の前にアプリ側の保存先を読み直すので、置き換わった図面を前のファイルへ書かない <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- 起動時にアプリ側へつなぐと、いまの保存先と未保存の状態を読み、以後の知らせも受け取る <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- 保存の指示には対象の図面のidを添える (置き換わっていればアプリ側が書かない) <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- 保存の間に図面が置き換わったら、保存先は置き換わった図面に引き継がない <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- ファイルを開くとそのパスが保存先になり、未保存の編集は無くなる <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- ファイルを開くとundo/redoの履歴は空になる (前の図面には戻れない) <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- 保存先が決まっていれば「保存」はダイアログ無しで同じファイルへ上書きする <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- 保存先が無ければ「保存」は何も書かずnullを返す (名前を付けて保存へ回す) <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- 「名前を付けて保存」は新しいパスへ書き、以後そのパスが保存先になる <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- 保存中に届いた編集はディスクに無いので、保存後も未保存の編集ありのまま <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- 新規プロジェクトは保存先が無く、未保存の編集も無い状態から始まる <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- KiCad回路図の読み込みは保存先が無く、内容は未保存の編集として扱う <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- DXFの読み込みも保存先が無く、内容は未保存の編集として扱う <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- 起動時に保管先から最近使ったファイルを読む <sub>`projectFile store: 最近使ったファイル`</sub>
- 開いたファイル・保存したファイルは一覧の先頭に入り、保管先へ書かれる <sub>`projectFile store: 最近使ったファイル`</sub>
- 同じファイルを開き直すと重複せず先頭へ移る <sub>`projectFile store: 最近使ったファイル`</sub>
- 一覧は上限件数までで、古いものから落ちる <sub>`projectFile store: 最近使ったファイル`</sub>
- 一覧から外したファイルは保管先からも消える <sub>`projectFile store: 最近使ったファイル`</sub>
- 保管データが重複していても起動時の一覧は重複なしになる <sub>`projectFile store: 最近使ったファイル`</sub>
- 保管データが上限を超えていても起動時の一覧は上限件数までになる <sub>`projectFile store: 最近使ったファイル`</sub>
- 書いた一覧はlocalStorageから読み戻せる (アプリを閉じても残る) <sub>`projectFile store: 最近使ったファイルの保管 (localStorage)`</sub>
- 保管が空なら一覧も空から始まる <sub>`projectFile store: 最近使ったファイルの保管 (localStorage)`</sub>
- 壊れたJSONが保管されていても空の一覧になる (起動を止めない) <sub>`projectFile store: 最近使ったファイルの保管 (localStorage)`</sub>
- 配列でない値が保管されていても空の一覧になる <sub>`projectFile store: 最近使ったファイルの保管 (localStorage)`</sub>
- 文字列でない要素は一覧から落とす <sub>`projectFile store: 最近使ったファイルの保管 (localStorage)`</sub>
- 保管できない環境 (プライベートモード・容量超過) でも例外にせず、一覧はセッション内だけ生きる <sub>`projectFile store: 最近使ったファイルの保管 (localStorage)`</sub>
- localStorageが無い実行環境でも一覧は空として扱う <sub>`projectFile store: 最近使ったファイルの保管 (localStorage)`</sub>
- パスからファイル名を取り出す (`/`区切りと`\`区切りの両方) <sub>`projectFile helpers`</sub>
- 拡張子が.dxf(大文字小文字を問わず)ならDXF図面とみなす <sub>`projectFile helpers`</sub>
- 拡張子が.kicad_sch(大文字小文字を問わず)ならKiCad回路図とみなす <sub>`projectFile helpers`</sub>

### projectInfo

- 開くと、プロジェクト名・番号と現在のシートの表題欄が下書きへ複製される <sub>`project info dialog store`</sub>
- 図番には表示中のシートの図番ではなく、最も多くのシートで使われている共通の図番が入る <sub>`project info dialog store`</sub>
- 同じ枚数で使われている図番が2つあれば、前のシートの図番が入る <sub>`project info dialog store`</sub>
- 整えの案が元のシートと同じ図番を持っていても、共通の図番とは数えない <sub>`project info dialog store`</sub>
- どのシートの図番も違うか空なら、共通の図番は無いので図番は空になる <sub>`project info dialog store`</sub>
- 何も変えずに保存してもコマンドは送られない <sub>`project info dialog store`</sub>
- 変えた欄だけがset_project_metaコマンドに載り、他の欄はundefinedのまま(触っていないシートの値を壊さない) <sub>`project info dialog store`</sub>
- 名前・会社名・図番・表題をすべて変えれば、すべての欄がコマンドに載る <sub>`project info dialog store`</sub>
- プロジェクト番号を空にして保存すると、空文字ではなくnullを送って番号を未設定へ戻す <sub>`project info dialog store`</sub>
- キャンセルすると下書きが捨てられ、コマンドは送られない <sub>`project info dialog store`</sub>

### provider

- 既定のプロバイダはClaude Code CLIで、API経由に切り替えたときのモデルはClaude Sonnet 5 <sub>`AI provider settings`</sub>
- プロバイダを選び直すと設定として保存される <sub>`AI provider settings`</sub>
- プロバイダの状態を読み込むと「キーが保存済みか」が分かる <sub>`AI provider settings`</sub>
- 保存したAPIキーの文字列はフロントの状態に一切残らない <sub>`AI provider settings`</sub>
- キー欄が空のままなら送信せず、入力を促すエラーになる <sub>`AI provider settings`</sub>
- キーを削除すると「保存済み」表示が消える <sub>`AI provider settings`</sub>
- 接続テストは成功すると確かめたモデル名を表示する <sub>`AI provider settings`</sub>
- 接続テストが失敗すると理由をそのまま表示する <sub>`AI provider settings`</sub>
- 接続テストの実行中はtestingが立ち、前回の結果は消える <sub>`AI provider settings`</sub>
- 接続バッジはClaude Code CLIならCLIの検出、Anthropic APIならキーの保存状況を見る <sub>`AI provider settings`</sub>
- 保存済みのキーは伏せ字で表す(値そのものは画面に出さない) <sub>`AI provider settings`</sub>
- プロバイダの選択肢にGitHub Copilot CLIがある <sub>`GitHub Copilot CLI provider`</sub>
- Copilotの既定はモデルをCopilotに任せる`auto`で、実行ファイルはPATHから探す <sub>`GitHub Copilot CLI provider`</sub>
- GitHub Copilot CLIを選ぶと設定として保存される <sub>`GitHub Copilot CLI provider`</sub>
- Copilotのモデルと実行ファイルのパスは設定として保存できる <sub>`GitHub Copilot CLI provider`</sub>
- プロバイダの状態からCopilot CLIが見つかったか(とバージョン)が分かる <sub>`GitHub Copilot CLI provider`</sub>
- Copilotを選んでいるときの接続バッジは、Copilot CLIが見つかったかどうかを見る <sub>`GitHub Copilot CLI provider`</sub>
- Copilotが未認証のときは、接続テストがサインイン手順つきで失敗を返す <sub>`GitHub Copilot CLI provider`</sub>
- Copilotの認証情報(GitHubトークン)はフロントの状態に一切持たない <sub>`GitHub Copilot CLI provider`</sub>
- プロバイダの選択肢にOpenAI互換APIがある <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- 既定の接続先はOpenAI本体で、モデル名は空(接続先ごとに違うので必ず選ばせる) <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- 「Ollama (ローカル)」プリセットはローカルの11434番へ向ける <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- OpenAI互換APIのURLとモデル名は設定として保存できる <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- OpenAI互換APIのキーはAnthropicのキーとは別枠で保存され、値は状態に残らない <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- OpenAI互換APIのキーを削除すると、そのプロバイダ指定で削除が呼ばれる <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- 接続バッジは、キー保存済み(またはローカルURL)でモデル名が入っているときだけ「接続済み」 <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- プロバイダの状態からOpenAI互換APIのURL・モデル・キーの保存状況が分かる <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- キーが弾かれたときは、接続テストがOpenAI互換API用の区分つきで失敗を返す <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- プロバイダの選択肢にGoogle Geminiがあり、既定のモデル名が入っている <sub>`Google Gemini provider`</sub>
- Geminiのモデル名は設定として保存できる <sub>`Google Gemini provider`</sub>
- GeminiのキーはAnthropic・OpenAI互換とは別枠で保存され、値は状態に残らない <sub>`Google Gemini provider`</sub>
- Geminiのキーを削除すると、そのプロバイダ指定で削除が呼ばれる <sub>`Google Gemini provider`</sub>
- 接続バッジは、キーが保存済みでモデル名が入っているときだけ「使えます」 <sub>`Google Gemini provider`</sub>
- プロバイダの状態からGeminiのモデルとキーの保存状況が分かる <sub>`Google Gemini provider`</sub>
- キーが弾かれたときは、接続テストがGemini用の区分つきで失敗を返す <sub>`Google Gemini provider`</sub>

### recovery

- 未保存の変更があるときだけ、5分ごとに自動保存する <sub>`recovery store: autosave timer`</sub>
- 前の自動保存から変更が無ければ、書き直さない <sub>`recovery store: autosave timer`</sub>
- 「自動保存する」をオフにすると、変更があっても書かない <sub>`recovery store: autosave timer`</sub>
- 間隔を変えると、新しい間隔で自動保存する <sub>`recovery store: autosave timer`</sub>
- 自動保存に失敗したら、理由を知らせるトーストを1回だけ出す <sub>`recovery store: autosave timer`</sub>
- 画面が図面の変化に追いついていなくて書けなかったときは、「自動保存済み」にせず、1秒後にもう一度書く <sub>`recovery store: autosave timer`</sub>
- 保存できたら、この図面の自動保存を削除する <sub>`recovery store: when the entry is removed`</sub>
- 保存に失敗したら自動保存を残し、失敗の状態にする。次の保存が成功すると解除する <sub>`recovery store: when the entry is removed`</sub>
- 新規作成で図面が入れ替わったら、前の図面の自動保存を削除する <sub>`recovery store: when the entry is removed`</sub>
- 画面の外から図面が入れ替わったときは、新しい図面を自動保存しても、保存しても、前の図面の自動保存を残す <sub>`recovery store: when the entry is removed`</sub>
- 自動保存を書いている間に画面の外から図面が入れ替わっても、書き終わった前の図面の自動保存を残す <sub>`recovery store: when the entry is removed`</sub>
- 新規作成の知らせが画面の外からの入れ替えと同じ形で先に届いても、前の図面の自動保存を削除する <sub>`recovery store: when the entry is removed`</sub>
- 自動保存を書いている間にウィンドウを閉じるときは、書き終わるのを待ってから削除する <sub>`recovery store: when the entry is removed`</sub>
- 前回の起動で残った自動保存は、同じファイルを開いて編集し保存しても、削除しない <sub>`recovery store: when the entry is removed`</sub>
- ウィンドウを閉じることが確定したら、この図面の自動保存を削除する <sub>`recovery store: when the entry is removed`</sub>
- いまの図面の自動保存を破棄すると、「自動保存済み」ではなくなる <sub>`recovery store: when the entry is removed`</sub>
- 保存が終わったあとに書き終わった自動保存は、残さず削除する <sub>`recovery store: when the entry is removed`</sub>
- 自動保存が残っていなければ、起動時にダイアログを出さない <sub>`recovery store: startup dialog`</sub>
- 自動保存が残っていれば、起動時に1回だけダイアログを出し、読めるものにすべてチェックを付ける <sub>`recovery store: startup dialog`</sub>
- 読み込めない行はチェックできず、復元もできない <sub>`recovery store: startup dialog`</sub>
- 破棄すると指定した自動保存を削除し、残りが無くなればダイアログを閉じる <sub>`recovery store: startup dialog`</sub>
- 復元した図面は、元の保存先を持つ未保存の状態で開き、自動保存はまだ残る <sub>`recovery store: restore`</sub>
- 復元した図面を保存しないで閉じると、復元に使った自動保存は残り、次の起動時にまた選べる <sub>`recovery store: restore`</sub>
- 確認でキャンセルしたあとに別の行を復元すると、あとで選んだ内容を読み直して開く <sub>`recovery store: restore`</sub>
- 画面に未保存の印がまだ出ていなくても、入れ替えの前に必ず確認へ回す (最新の状態で判断する) <sub>`recovery store: restore`</sub>
- 未保存の変更の確認でキャンセルすると、図面は入れ替わらない <sub>`recovery store: restore`</sub>
- 確認で「保存」して自動保存が消えても、復元した内容をすぐに自動保存し直す <sub>`recovery store: restore`</sub>
- 読み込みに失敗したら、図面は変えずに理由をトーストで知らせる <sub>`recovery store: restore`</sub>
- 「バックアップから復元」は1つ前の保存を最初に選んだ状態で開く <sub>`recovery store: restore from backup`</sub>
- 選んだバックアップを、元の保存先を持つ未保存の状態で開き、ファイルには書かない <sub>`recovery store: restore from backup`</sub>
- 自動保存を選んで復元すると、自動保存がオフでも、次に保存したときにその自動保存を削除する <sub>`recovery store: restore from backup`</sub>
- 読み込めないバックアップは選べない <sub>`recovery store: restore from backup`</sub>
- 一度も保存していない図面では、残っている自動保存があれば「図面の復元」を開く <sub>`recovery store: restore from backup`</sub>
- 一度も保存していない図面では、いま開いている図面自身の自動保存は一覧に出さない <sub>`recovery store: restore from backup`</sub>
- 自動保存を書いている間に「バックアップから復元」を開いても、いま開いている図面自身の自動保存は出さない <sub>`recovery store: restore from backup`</sub>
- 画面の外から図面が入れ替わると、残した前の図面の自動保存を、再起動しなくても一覧で選べる <sub>`recovery store: restore from backup`</sub>
- 一度も保存していない図面で自動保存も無ければ、バックアップが無いことを知らせる <sub>`recovery store: restore from backup`</sub>
- 時間を待たず、50回の編集がたまると自動保存する <sub>`recovery store: 編集の回数と、画面の外の保存`</sub>
- madake save などで画面の外から保存されたら、この図面の自動保存は削除する <sub>`recovery store: 編集の回数と、画面の外の保存`</sub>
- 画面にある新しい編集より前の版の「未保存なし」の知らせでは、自動保存を削除しない <sub>`recovery store: 編集の回数と、画面の外の保存`</sub>
- 保存の間に届いた編集は、保存した後すぐに自動保存し直す (古い自動保存だけを残さない) <sub>`recovery store: 編集の回数と、画面の外の保存`</sub>
- 自動保存を削除している途中に次の自動保存が始まっても、削除が終わってから書く (書いた内容が消えない) <sub>`recovery store: 編集の回数と、画面の外の保存`</sub>
- 別の図面の「未保存なし」の知らせでは、前の図面の自動保存を削除しない <sub>`recovery store: 編集の回数と、画面の外の保存`</sub>

### 帳票 (部品表 / 電線リスト)

- 帳票の種類は From-To電線リスト・端子台チャート・端子接続図・部品表・ケーブル一覧・XRef表・PLC I/Oレポート・盤内部品配置表・盤内配線図・負荷・電圧降下一覧・保護機器一覧・ハーネス表・マークチューブデータ・電線切断リスト の14種 <sub>`report generation dialog store`</sub>
- 部品表はプロジェクト全体が対象で、既定はCSV出力 <sub>`report generation dialog store`</sub>
- 出力形式を図面シートPDFにすると、同じ帳票がPDF要求になる <sub>`report generation dialog store`</sub>
- 端子台チャートは「プロジェクト全体」に加えて端子台1つを対象に選べる <sub>`report generation dialog store`</sub>
- 端子接続図はグラフィカルな図面なのでPDFだけを選べる <sub>`report generation dialog store`</sub>
- 「帳票のシート化」から開くと図面シートPDFを選んだ状態で開く <sub>`report generation dialog store`</sub>
- 帳票にその出力形式が無ければ、選べる形式に読み替えて開く <sub>`report generation dialog store`</sub>
- ダイアログを開いたまま帳票を変えると、対象と出力形式もその帳票のものに入れ替わる <sub>`report generation dialog store`</sub>
- 既定のファイル名は帳票名と対象と出力形式から決まる <sub>`report generation dialog store`</sub>
- 出力先パスが空のままでは生成できない <sub>`report generation dialog store`</sub>
- 生成すると帳票を1回だけ書き出し、書き出した件数を返して閉じる <sub>`report generation dialog store`</sub>
- 書き出しに失敗したらダイアログは開いたままエラーを表示する <sub>`report generation dialog store`</sub>
- 既定では表紙付きで、保護の確認の2帳票と製造用の3帳票を除く全ての帳票が回路図の後ろに付く <sub>`PDF book dialog store`</sub>
- 負荷・電圧降下一覧、保護機器一覧、ハーネス表、マークチューブデータ、電線切断リストは、選ぶとPDF一括出力に付く <sub>`PDF book dialog store`</sub>
- 選んだ帳票は種類の並び順どおりに並ぶ(選んだ順ではない) <sub>`PDF book dialog store`</sub>
- 表紙は外せる。帳票を1つも選ばなければ回路図だけのPDFになる <sub>`PDF book dialog store`</sub>
- 出力先パスが空のままでは出力できない <sub>`PDF book dialog store`</sub>
- 出力すると1ファイルに書き出し、ページ数を返して閉じる <sub>`PDF book dialog store`</sub>
- 帳票の種類を続けて変えたとき、前の種類のために読んだ端子台の一覧が遅れて届いても、対象の候補に混ざらない <sub>`report dialogs with answers that arrive late`</sub>
- 書き出しの途中で帳票のダイアログを閉じて開き直した場合、前の書き出しが終わっても、開き直したダイアログは閉じない <sub>`report dialogs with answers that arrive late`</sub>
- ダイアログを閉じたあとに書き出しが失敗した場合、開き直したダイアログではなく出力パネルにエラーを表示する <sub>`report dialogs with answers that arrive late`</sub>
- 書き出しの途中でPDF一括出力のダイアログを閉じて開き直した場合、前の書き出しが終わっても、開き直したダイアログは閉じない <sub>`report dialogs with answers that arrive late`</sub>

### revisions

- 改訂が1件も無いシートで行を追加すると、記号Aと今日の日付が入る <sub>`revisions dialog store`</sub>
- 既に改訂がある場合、追加行の記号は既存の最大記号の次のアルファベットになる <sub>`revisions dialog store`</sub>
- 記号がZまで進んだらAAへ繰り上がる <sub>`revisions dialog store`</sub>
- 記号が空欄や数字だけの行があっても採番は壊れず、アルファベットの続きが入る <sub>`revisions dialog store`</sub>
- 今日の日付はYYYY-MM-DD形式で入る <sub>`revisions dialog store`</sub>
- 表は最新の改訂が一番上に並ぶ(図枠の改訂欄と同じ並び) <sub>`revisions dialog store`</sub>
- ダイアログを開いてもシートの改訂は書き換わらない(編集は下書きの上だけ) <sub>`revisions dialog store`</sub>
- 保存すると編集後の一覧を積んだset_revisionsコマンドが1回だけ送られる <sub>`revisions dialog store`</sub>
- キャンセルするとコマンドは送られず、編集内容は捨てられる <sub>`revisions dialog store`</sub>
- 行の削除と内容の書き換えは保存する一覧に反映される <sub>`revisions dialog store`</sub>
- 何も編集せずに保存したときはコマンドを送らない(無駄なundo履歴を作らない) <sub>`revisions dialog store`</sub>
- ダイアログに欄の無い改訂番号、承認、個数は、ほかの欄を編集して保存しても残る <sub>`revisions dialog store`</sub>
- 全欄が空のまま残った行は保存時に取り除かれ、前後の空白も落とされる <sub>`revisions dialog store`</sub>
- 保存に失敗したらダイアログは開いたままエラーを表示する <sub>`revisions dialog store`</sub>

### AI設定

- 既定では表示言語を選んでいない状態(空)で、画面はシステムの言語で表示される <sub>`settings store`</sub>
- 既定値は自動適用・図面自動読み取りがON <sub>`settings store`</sub>
- 図枠テンプレートのグローバル既定は初期状態では未設定(新しい図面は同梱のJIS A3図枠で始まる) <sub>`settings store`</sub>
- 図枠選択ダイアログの「グローバル既定」は設定として保存され、以降の表示にも残る <sub>`settings store`</sub>
- loadでバックエンドの設定を取り込む <sub>`settings store`</sub>
- saveは変更分をマージして送り、正規化後の戻り値を採用する <sub>`settings store`</sub>
- 知識ファイルのパスを保存でき、空文字はバックエンドが未設定へ正規化する <sub>`settings store`</sub>
- save失敗時はエラーを保持し、表示中の設定を変えない <sub>`settings store`</sub>

### severity

- 読み取れない値はエラーとして数え、未評価にはしません。 <sub>`finding severity`</sub>
- 知らない重さは「情報」として扱う。 <sub>`finding severity`</sub>
- 判定できなかった指摘のコードは「未評価」とみなし、それ以外のコードはみなさない。 <sub>`finding severity`</sub>
- 判定できなかった指摘は、重さに関わらず「未評価」として表示する。 <sub>`finding severity`</sub>
- 件数はエラー、警告、情報、未評価に分けて数え、1件を二重に数えない。 <sub>`finding severity`</sub>

### sheetOps

- 前後の空白を取り除いた名前で変更する <sub>`renaming a sheet`</sub>
- 空の名前と重複した名前は確定できず、入力欄を開いたままにする <sub>`renaming a sheet`</sub>
- エラーの状態で欄の外へ移ると、元の名前に戻す <sub>`renaming a sheet`</sub>
- 名前を変えずに確定しても、編集は行わない <sub>`renaming a sheet`</sub>
- 入力中にほかの利用側が名前を変更しても、入力欄を触らずに閉じれば、その変更を元に戻さない <sub>`renaming a sheet`</sub>
- 名前の変更を始めても表示中のシートは変わらない (盤レイアウトのシートでも入力欄が隠れない) <sub>`renaming a sheet`</sub>
- Enterで確定、Escで取り消し。日本語入力の変換中のEnterとEscでは、どちらも行わない <sub>`renaming a sheet`</sub>
- 操作中のシートをほかの利用側が削除すると、名前の変更、メニュー、削除の確認を閉じる。元に戻しても再び開かない <sub>`sheets changed by another client`</sub>
- ドラッグ中にシートの並びが変わると、古い位置へは移動しない。残っているシートの名前の入力は続けられる <sub>`sheets changed by another client`</sub>
- 上へ移動と下へ移動は1枚ずつ移動し、端より先へは移動しない <sub>`moving a sheet`</sub>
- ドラッグした位置は行の中央で決め、挿入位置を移動後の順番に直す <sub>`moving a sheet`</sub>
- 複製したシートを開き、新しい参照記号の数 (同じ記号のままの部品は数えず、コイルと接点は1個と数える) と線番が未採番であることを通知する <sub>`duplicating a sheet`</sub>
- 部品も配線もないシートの通知には、本文も採番の操作も付けない <sub>`duplicating a sheet`</sub>
- 確認に表示する部品の数は、同じ参照記号のコイルと接点を1個と数え、参照記号のない部品も数える <sub>`deleting a sheet`</sub>
- 削除の前に確認し、確定すると削除する <sub>`deleting a sheet`</sub>
- 最後の1枚は削除せず、確認も表示しない <sub>`deleting a sheet`</sub>

### sheetPaper

- 開くと、シートの現在の用紙サイズ・向きが下書きへ複製される <sub>`sheet paper dialog store`</sub>
- 何も変えずに保存してもコマンドは送られない <sub>`sheet paper dialog store`</sub>
- サイズ・向きを変えて保存すると、set_sheet_paperコマンドが1回送られる <sub>`sheet paper dialog store`</sub>
- キャンセルすると下書きが捨てられ、コマンドは送られない <sub>`sheet paper dialog store`</sub>
- 尺度だけを変えて保存すると、サイズと向きと尺度を1つのコマンドで送る <sub>`scale of a panel layout sheet`</sub>
- ステータスバーからの切り替えは、同じ尺度と回路図シートには何も送らない <sub>`scale of a panel layout sheet`</sub>

### simConditions

- 「参照記号.属性=値」は部品の属性の置き換えとして読む (空白は無視) <sub>`simulation condition input`</sub>
- 「短絡 ネット名」と「short ネット名」はネットの短絡として読む <sub>`simulation condition input`</sub>
- どちらの形でもない入力 (値の無い置き換え・ネット名の無い短絡・ただの文字) は読めないと返す <sub>`simulation condition input`</sub>
- 大文字の SHORT、全角の空白、日本語入力の全角の ． ＝ も読める。値には空白や = を含められる <sub>`simulation condition input`</sub>
- 短絡のネット名の後ろに余計な語があれば読めないと返す <sub>`simulation condition input`</sub>
- 「操作 K1」と「operate K1」は、部品を操作した状態にする条件として読む (カンマで複数指定できる) <sub>`simulation condition input`</sub>
- 「開路 SW1」と「open SW1」は、部品を開路にする条件として読む <sub>`simulation condition input`</sub>
- 参照記号が無い、空の区切りがある、空白で並べた入力は読めないと返す <sub>`simulation condition input`</sub>

### simulation

- runでDC解析結果を取得してパネルを開く <sub>`simulation store`</sub>
- 開閉トグルは再実行時にopen_switchesとして渡される <sub>`simulation store`</sub>
- 失敗時(ngspice未導入等)はエラーメッセージを保持したままパネルを開く <sub>`simulation store`</sub>
- 計算が重なったときは、あとから始めた計算の結果を残す (ケースを続けて切り替えても、選んだケースの結果になる) <sub>`simulation store`</sub>
- 電流の値が無い負荷は「電流が分からない」とし、0 A と区別する <sub>`simulation store`</sub>
- 定格超過は重さごとに数えられ、結果に定格超過が無ければ空になる <sub>`simulation store`</sub>
- 知らない重さの定格超過は「情報」の件数に入る <sub>`simulation store`</sub>
- 計算したシートを覚え、シートの指定が無ければ先頭シートを覚える <sub>`simulation store`</sub>
- 結果は計算したシートにだけ重ね、ほかのシートを開いているときは描かない <sub>`simulation store`</sub>
- プロジェクト全体の結果は、別の回路図シートを開いても重ねる <sub>`simulation store`</sub>
- 整えバリアントのシートは、そのシートだけを計算し、「表示」もそのシートになる <sub>`simulation store`</sub>
- 計算できる電源がないときは、「計算していない部品」を表示する <sub>`simulation store`</sub>
- 電圧降下は一覧を表示したときに受け取り、負荷を開くとその内訳を求め、経路の配線を図面で強調する <sub>`simulation store`</sub>
- 新しい計算のあとに届いた、前の計算の電圧降下は使わない <sub>`simulation store`</sub>
- 内訳を受け取る前に行を閉じても、一覧は表示する。前の問い合わせの失敗は、あとの答えを消さない <sub>`simulation store`</sub>
- 図面を変更したあとは電圧降下を受け取らず、結果と違う版の値も使わない <sub>`simulation store`</sub>
- 電源を直して計算できるようになると、定格の一覧に戻る <sub>`simulation store`</sub>
- 計算の後で図面を編集すると結果は古いとみなされ、重ねる表示は「古い」印付きになる <sub>`simulation store`</sub>
- 計算に失敗すると、前の結果の色は残らない <sub>`simulation store`</sub>
- 「図面に重ねる」を切ると表示が消え、パネルを閉じても消える <sub>`simulation store`</sub>
- 図面で選んだ電線・部品の値を引ける (値の無い物を選んでいれば空) <sub>`simulation store`</sub>
- 計算中に図面を編集すると、その結果は最初から古いとみなされる (計算を始めたときの図面で判定する) <sub>`simulation store`</sub>
- 図面の変更の通知が計算の結果より遅れて届いても、結果は古い扱いにならない <sub>`simulation store`</sub>
- 「通常」のまま条件を足すと「ケース 1」が作られて選ばれ、条件はそのケースに入る <sub>`simulation store`</sub>
- ケースの名前は空いている一番小さい番号になる <sub>`simulation store`</sub>
- 選んだケースで計算し、条件のチップはそのケースから作られる (消えた電線を指す故障は「見つからない」印付き) <sub>`simulation store`</sub>
- 選んでいるケースを消すと「通常」に戻る <sub>`simulation store`</sub>
- undo などでケースが無くなったら、選択は「通常」として扱われる <sub>`simulation store`</sub>
- 「短絡 ネット名」はそのネットの最初の電線への短絡としてケースに入る <sub>`simulation store`</sub>
- 「短絡 ネット名」のネットを調べている間に別のケースを選んでも、条件は追加したときのケースに入る <sub>`simulation store`</sub>
- ケースの名前の変更が断られたら false を返し、ケースは変わらない <sub>`simulation store`</sub>
- ケースの名前を変えると、結果が「未実行」にならないように計算し直す。結果が古ければ計算しない <sub>`simulation store`</sub>
- 読めない条件の入力は断られ、ケースは作られない <sub>`simulation store`</sub>
- 結果が出ているときにケースの条件を変えると、同じシートで自動で計算し直す <sub>`simulation store`</sub>
- 結果がまだ無いときにケースを変えても、計算は始めない <sub>`simulation store`</sub>
- 条件は1つずつ外せ (部品の最後の属性を外すとその部品も消える)、属性名に「.」があっても外せる。まとめて全部外すとケースは空で残る <sub>`simulation store`</sub>
- 同じ故障は2回足しても1つだけ <sub>`simulation store`</sub>
- ケースの複製は「元の名前 1」のような空いた名前で作られ、選ばれる <sub>`simulation store`</sub>
- 別のシートにある電線を指す故障は「見つからない」にしない (どのシートにも無いときだけ印を付ける) <sub>`simulation store`</sub>
- 続けて速く編集しても、編集は1つずつ順に保存され、どれも失われない (「通常」から2つ足してもケースは1つ) <sub>`simulation store`</sub>
- 新しいケースの名前の頭は画面の言語に合わせて変えられる <sub>`simulation store`</sub>
- 接点の短絡のチップは、図面に印字した端子番号で示す <sub>`simulation store`</sub>
- 故障のチップは、電線かどうか・参照記号・ピン番号を言語に依らない形で持つ <sub>`simulation store`</sub>
- 判定できなかった項目は警告ではなく「未評価」の件数に入る <sub>`simulation store`</sub>
- 計算した時刻を覚え、失敗すると消す <sub>`simulation store`</sub>
- 条件のチップは、値の置き換え、操作した部品、開路にした部品、故障の順に並ぶ <sub>`simulation store`</sub>
- どのシートにも無い参照記号の操作と開路は「見つからない」印付きになる <sub>`simulation store`</sub>
- 操作の一覧が無い古いケースも読める <sub>`simulation store`</sub>
- 部品を操作した状態にすると同じ部品の開路は外れ、開路にすると操作は外れる <sub>`simulation store`</sub>
- 同じ部品を2回操作しても1つだけ保存し、図面に無い参照記号も受け付ける <sub>`simulation store`</sub>
- 「操作 K1,K2」と「開路 SW1」の入力は、ケースの操作と開路に入る <sub>`simulation store`</sub>
- 操作と開路のチップは1つずつ外せ、まとめて外すと操作も消える <sub>`simulation store`</sub>
- 新しいケースは、操作した部品が無い状態で作られる <sub>`simulation store`</sub>

### tagStyle

- 開いた直後は保存できず、形式か接頭文字を変えると1回のコマンドで保存する <sub>`tag style dialog`</sub>
- 参照記号だけでは区別できないデバイスがあると、参照記号だけへの変更は保存できず、組を知らせる <sub>`tag style dialog`</sub>
- エンジンが保存を断ったときは、開いたまま理由を表示する <sub>`tag style dialog`</sub>

### 開始テンプレート

- ダイアログを開くとテンプレート一覧を読み込み、先頭を選んだ状態で表示する <sub>`template picker store`</sub>
- タイルを選ぶと選択中のテンプレートが切り替わる (右のプレビューが変わる) <sub>`template picker store`</sub>
- 「このテンプレートで開始」で選択中のテンプレートが現在のシートへ適用され、ダイアログが閉じる <sub>`template picker store`</sub>
- 適用したテンプレートは図面ミラーにも反映され、「元に戻す」が使える状態になる <sub>`template picker store`</sub>
- キャンセルではダイアログが閉じるだけで、図面には何も適用されない <sub>`template picker store`</sub>
- 適用に失敗したときは理由を表示し、ダイアログは開いたままにする (選択をやり直せる) <sub>`template picker store`</sub>
- 読み込めなかったテンプレートファイルはパスと理由つきで持ち帰り、残りのテンプレートは選べる <sub>`template picker store`</sub>
- テンプレートが1つも無いときは選択なしで開き、適用しても何も起きない <sub>`template picker store`</sub>
- 「+ ユーザーテンプレートを追加...」はテンプレートフォルダをファイラで開く <sub>`template picker store`</sub>
- ファイラを開けない環境では、テンプレートを置くフォルダのパスだけを案内する <sub>`template picker store`</sub>
- 名前と説明はUI言語に従い、日本語以外では英語表記になる <sub>`template picker store`</sub>
- プレビューはテンプレートが置くエンティティを仮のシートに組み立てて描く <sub>`template preview`</sub>
- プレビューは図面の描画範囲を求め、その中心がキャンバスの中心に来るよう合わせる <sub>`template preview`</sub>
- 空のテンプレートでもプレビューは既定のビューポートを返す (描画で落ちない) <sub>`template preview`</sub>

### terminalCapacity

- 型番が部品DBにあるかを行に持ち、型番が空なら行はない <sub>`terminal capacity of a part`</sub>
- 同じ型番の部品はすべてのシートから数え、比較用の複製シートは数えない <sub>`terminal capacity of a part`</sub>
- リレーのコイルと接点は1個に数え、型番が空の接点にも値を書く <sub>`terminal capacity of a part`</sub>
- 型番は部品DBと同じく大文字と小文字を区別し、違う型番の部品には値を書かない <sub>`terminal capacity of a part`</sub>
- 1台の機器に型番が2種類あるときは、型番が空の接点にどちらの値も書かない <sub>`terminal capacity of a part`</sub>
- 部分表示のブロックは1個に数え、端子ごとに描いた端子台は端子の数だけ数える <sub>`terminal capacity of a part`</sub>
- 行の表記は図面の部品が持つ本数と線径で、どちらもなければ空になる <sub>`terminal capacity of a part`</sub>
- 保存すると部品DBに書き、同じ型番の部品を1回の編集で書き換える <sub>`terminal capacity of a part`</sub>
- 空欄にして保存すると、部品DBの登録と部品の値を削除する <sub>`terminal capacity of a part`</sub>
- 反映を選ばないと、部品DBだけに保存して図面は変えない <sub>`terminal capacity of a part`</sub>
- 部品DBの値が同じでも、図面の部品の値が違えば保存して反映できる <sub>`terminal capacity of a part`</sub>
- 部品DBに保存できないときは図面を変えず、失敗を表示する <sub>`terminal capacity of a part`</sub>
- 部品DBに保存できて図面に反映できないときは、そのことを表示し、もう一度保存できる <sub>`terminal capacity of a part`</sub>
- 本数は1以上の整数、線径は0より大きい数値でなければ保存できない <sub>`terminal capacity of a part`</sub>
- 部品DBへの保存中はキャンセルできず、反映する部品と値は保存を始めたときのまま変わらない <sub>`terminal capacity of a part`</sub>
- ［設定...］を押したときに部品DBの登録がなくなっていたら、画面を開かず、行に登録がないと表示する <sub>`terminal capacity of a part`</sub>

### terminals

- ジャンパ指定は「小さい端子番号が先・昇順・重複なし」に正規化される <sub>`jumper specification`</sub>
- 壊れた記述は読み飛ばし、離れた端子どうしのジャンパは残す <sub>`jumper specification`</sub>
- 隣り合う端子を選んでジャンパを掛けると既存のジャンパは残る <sub>`jumper specification`</sub>
- 3つ以上の端子を選ぶと隣どうしを順につないだジャンパになる <sub>`jumper specification`</sub>
- 離れた端子どうしにもジャンパを掛けられ、1端子だけでは掛けられない <sub>`jumper specification`</sub>
- ジャンパ削除は選んだ端子に掛かっているものだけを外す <sub>`jumper specification`</sub>
- 5つの並べ替え順はRust側`RowOrder`のバリアントと同じ5つ、同じ表記 <sub>`row order (parity with madake-core terminal_chart::RowOrder)`</sub>
- 未設定・未知語は数値順に落ちる(Rust側 row_order_of と同じ既定) <sub>`row order (parity with madake-core terminal_chart::RowOrder)`</sub>
- 5つの既知の語はそのまま対応する並びに解決される <sub>`row order (parity with madake-core terminal_chart::RowOrder)`</sub>
- 開くとそのシートの端子台一覧を読み込み、先頭の端子台のチャートを表示する <sub>`terminal strip editor store`</sub>
- グリッドは端子番号ごとに1行で、外部側・内部側・線番・電線が図面どおりに並ぶ <sub>`terminal strip editor store`</sub>
- グリッドの行は段記号(Lv)も運ぶ(単段は空欄、多段端子台は"a"/"b"のような文字) <sub>`terminal strip editor store`</sub>
- 端子台の一覧より先にチャートだけが読めているときは、行の段記号からLv列の要否を判定する <sub>`terminal strip editor store`</sub>
- 単段の端子台ではLv列は空欄で、多段端子台とは判定される <sub>`terminal strip editor store`</sub>
- 電線が1本も繋がっていない端子は予備端子として印が付く <sub>`terminal strip editor store`</sub>
- 隣り合う2端子を選んでジャンパを生成すると、update_entityコマンド1回で属性に書き込まれる <sub>`terminal strip editor store`</sub>
- 多段端子台の見出しには端子数ではなく極数を使う(4極2段は「8極」ではなく「4極」) <sub>`terminal strip editor store`</sub>
- 端子台の一覧より先にチャートだけが読めているときは、極数をチャートの行から数える(4極2段のチャートなら「4極」) <sub>`terminal strip editor store`</sub>
- チャートも端子台の一覧も読めていなければ極数は0極になる <sub>`terminal strip editor store`</sub>
- 端子を選んでいないとジャンパは生成できない <sub>`terminal strip editor store`</sub>
- 離れた端子を2つ選んでもジャンパを生成できる <sub>`terminal strip editor store`</sub>
- ジャンパ削除は選んだ端子に掛かるジャンパだけを外したコマンドになる <sub>`terminal strip editor store`</sub>
- ジャンパが1本も残らないときは属性ごと消す <sub>`terminal strip editor store`</sub>
- ジャンパを編集したらチャートを読み直し、グリッドが図面と一致し続ける <sub>`terminal strip editor store`</sub>
- 並べ替え順を変えると、update_entityコマンド1回で属性(row_order)に書き込まれる <sub>`terminal strip editor store`</sub>
- 既定の数値順を選び直すと、row_order属性ごと消す(未設定の端子台と同じ状態に戻す) <sub>`terminal strip editor store`</sub>
- 現在のチャートの並べ替え順をそのまま見せる(サーバ側で並べ替え済み) <sub>`terminal strip editor store`</sub>
- 「図面へジャンプ」は表示中の端子台のシート・entity idをrevealへそのまま渡す <sub>`terminal strip editor store`</sub>
- 「図面へジャンプ」はエディタを閉じてから図面を出す(全画面モーダルの下にジャンプ先が隠れないように) <sub>`terminal strip editor store`</sub>
- ジャンプで閉じたエディタを開き直すと、同じ端子台と同じ行選択に戻る <sub>`terminal strip editor store`</sub>
- ×やスクリムで閉じたときは覚え書きを残さない(次に開くと先頭の端子台・選択なし) <sub>`terminal strip editor store`</sub>
- 並べ替えを変えたときの読み直しは1回だけ(自前の読み直しと図面のrevision通知で二重に取りに行かない) <sub>`terminal strip editor store`</sub>
- 端子台が無ければ「図面へジャンプ」は何もしない <sub>`terminal strip editor store`</sub>
- 図面が外から変わったら (undoやAIの編集) グリッドを取り直し、古いチェック結果は捨てる <sub>`terminal strip editor store`</sub>
- 端子台エディタを閉じている間は図面が変わっても読み込みに行かない <sub>`terminal strip editor store`</sub>
- 端子台チェックの結果は重大度ごとの件数に整形される <sub>`terminal strip editor store`</sub>
- 端子台チェックの指摘は、エラー、警告、情報の順に並べて1件ずつ表示できる形で保持する <sub>`terminal strip editor store`</sub>
- チェック結果が一覧を包んだ形で届いても、説明文の無い指摘があっても、指摘を表示できる <sub>`terminal strip editor store`</sub>
- 問題が1件も無ければチェックは「問題なし」になる <sub>`terminal strip editor store`</sub>
- 端子台を切り替えると選択と直前のチェック結果は消える <sub>`terminal strip editor store`</sub>
- 端子台が1つも無いシートでは行が空になり、生成もチェックもできない <sub>`terminal strip editor store`</sub>
- 閉じると選択・チャート・チェック結果を捨てる <sub>`terminal strip editor store`</sub>
- プレビューは旧番号→新番号の対応として並び、多段端子台では段記号を保ったまま出る <sub>`renumber popover`</sub>
- 増分0の採番は全端子を同じ番号にしてしまうので、重複するラベルと件数を理由として返す <sub>`renumber popover`</sub>
- 適用できない案はコマンドを1本も送らずに断られる (図面は変わらない) <sub>`renumber popover`</sub>
- 負の開始番号・小数の増分は0以上の整数へ丸めてから送る (JSONの型エラーにしない) <sub>`renumber popover`</sub>
- 端子台が1つも無ければ採番の対象が無いことを理由として返す <sub>`renumber popover`</sub>
- プレビューは採番に追従したあとのジャンパ指定も見せる (適用と同じ書き換え規則) <sub>`renumber popover`</sub>
- ジャンパが1本も無ければ追従の行は出さない <sub>`renumber popover`</sub>
- 段数は一覧の`levels`をそのまま見せ、単段は1になる <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- 一覧より先にチャートだけが読めているときは、行の段記号の種類数から段数を数える <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- 段数を変えると、set_terminal_levelsコマンド1回だけが送られる <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- 今と同じ段数を指定したら何もコマンドを送らない (無駄なundoの段を作らない) <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- 1〜TERMINAL_LEVEL_MAXの範囲外は、コマンドを送らずに断る (ステッパーの+/-ボタンが外へ出さないための門と同じ判定) <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- Rust側が段数変更を拒否したら (消える段に参照が残っている等)、その理由を`error`へ残す (図面は変えない) <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- プレビューは適用と同じ純関数で symbol_id・端子番号・ジャンパの追従を見せる (デザイン「P 段数 (既定)」の3行) <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- 今と同じ段数のプレビューは出さない (何も変わらないので) <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- 段を減らせないときは、消える段の端子とその結線相手を理由付きで並べる (デザイン「P 段数 (解除不可)」の囲み) <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- 消える段を指すジャンパも、結線と同じように解除を止める理由として並ぶ <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- 段を増やすときは消える段が無いので、理由の一覧は常に空 (適用ボタンは有効のまま) <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- 理由が1件でもある段数はコマンドを送らずに断る (ポップオーバーが適用ボタンを無効にしている門と同じ判定) <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- 予備を挿入すると、insert_spare_terminalsコマンド1回だけが送られる <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- 末尾挿入は`after`がnullのコマンドになる <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- 「空き番号のまま残す」で末尾に挿入すると、後ろの番号を変えずに次の空き番号 (9) が予備に付き、renumber_following=false で送られる <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- 「空き番号のまま残す」で途中に挿入して番号がぶつかるときは keepDuplicate の指摘になり、コマンドは送られない <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- 0個以下の指定は、コマンドを送らずに断る <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- フロントの検証を通っても、Rust側が挿入を拒否したら (エンティティが図面から消えていた等) その理由をerrorへ残す (図面は変えない) <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- プレビューは適用と同じ純関数で symbol_id と新しく増える予備のラベルを見せる (デザイン「P 予備端子の挿入 (既定)」の2行) <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- 0個以下の指定は指摘 (適用ボタンを無効にする) <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- 極数の上限を超える指定も指摘になる <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- 挿入位置の選択肢は極ごとに1つ、多段端子台では段aのラベルを代表にする <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- 個数ステッパーの入力は1以上の整数へ丸める <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- 付属品の行は「端子番号:種別:型番」のカンマ列になり、型番の前後の空白と書式を壊す「,」「:」は取り除かれる <sub>`part assignment and accessories (M4 phase 5 Task 5)`</sub>
- 付属品が1つも無いときは空文字になる (ストアは属性ごと消す) <sub>`part assignment and accessories (M4 phase 5 Task 5)`</sub>
- チャートの付属品は、末尾 (before=null) を "end" にしてポップオーバーの行へ写る <sub>`part assignment and accessories (M4 phase 5 Task 5)`</sub>
- 部品割当は update_entity 1回で、端子台の型番 (value) と種別 (attrs.terminal_kind) を同時に書く <sub>`part assignment and accessories (M4 phase 5 Task 5)`</sub>
- 種別の無い部品を割り当てると、古い種別の属性は消える <sub>`part assignment and accessories (M4 phase 5 Task 5)`</sub>
- 付属品を全部消して適用すると、accessories属性そのものが消える <sub>`part assignment and accessories (M4 phase 5 Task 5)`</sub>
- 付属品の行を適用すると、書式どおりの accessories 属性を update_entity 1回で書く <sub>`part assignment and accessories (M4 phase 5 Task 5)`</sub>
- 選んだ端子のうち、入れ替わっていなかった端子は内外スワップの指定に加わり、入れ替わっていた端子は外れる <sub>`inside/outside swap (M4 phase 5 Task 6)`</sub>
- 内外スワップの指定にある端子台に無い番号や余分な空白・空の項は、反転しても残るか取り除かれるだけで壊れない <sub>`inside/outside swap (M4 phase 5 Task 6)`</sub>
- 端子を選んでいないと内外スワップはできず、コマンドも送られない <sub>`inside/outside swap (M4 phase 5 Task 6)`</sub>
- 内外スワップは選んだ端子の番号を swapped 属性へ書く update_entity 1回で、選択はそのまま残る <sub>`inside/outside swap (M4 phase 5 Task 6)`</sub>
- 入れ替え済みの端子をすべて戻すと、swapped 属性そのものが消える <sub>`inside/outside swap (M4 phase 5 Task 6)`</sub>
- グリッドの行は、チャートで内外を入れ替えた端子かどうかを運ぶ (古いチャートで欠けていれば入れ替えなし) <sub>`inside/outside swap (M4 phase 5 Task 6)`</sub>
- 端子台のチャートの応答が前後して届いても、最後に頼んだチャートを表示する <sub>`terminal editor with answers that arrive out of order`</sub>
- チェックの途中で図面が変わった場合、変わる前の図面に対する指摘は表示しない <sub>`terminal editor with answers that arrive out of order`</sub>
- 別の端子台を選んだあとに前のチェックが失敗しても、そのエラーは表示しない <sub>`terminal editor with answers that arrive out of order`</sub>
- 端子台の一覧の応答が前後して届いても、最後に読み直した一覧を表示する。閉じたあとに届いた一覧は使わない <sub>`terminal editor with answers that arrive out of order`</sub>
- ジャンパの追加は端子の鍵で端子台に指定し、既存のジャンパの種類を残す <sub>`a strip drawn by several symbols`</sub>
- 前の版で無効だったジャンパも、端子を選択して［ジャンパ削除］で削除できる <sub>`a strip drawn by several symbols`</sub>
- 1つのシンボルで描く端子台でも、前の版で無効だったジャンパを削除できる <sub>`a strip drawn by several symbols`</sub>
- 前の版で無効だった2端子にジャンパを生成すると、無効な指定は残らない <sub>`a strip drawn by several symbols`</sub>
- 内外の入れ替えは端子台の向きの指定として送る <sub>`a strip drawn by several symbols`</sub>
- 付属品は直前の端子の鍵を付けて端子台に指定する <sub>`a strip drawn by several symbols`</sub>
- 採番のプレビューは端子台の全端子を対象にする <sub>`a strip drawn by several symbols`</sub>
- バー以外の種類は、端子台の内容に種類を付けて1回のコマンドで作る <sub>`jumper kinds and the internal side`</sub>
- 作る組が無ければ、選んだ端子のジャンパの種類を変え、同じ種類なら何も送らない <sub>`jumper kinds and the internal side`</sub>
- 表のジャンパは種類ごとに分かれ、接続していないジャンパは数えない <sub>`jumper kinds and the internal side`</sub>
- 内部側の変更はほかの向きの指定を残して送り、同じ向きなら何も送らない <sub>`jumper kinds and the internal side`</sub>

### terminationRules

- ダイアログはプロジェクトのルールを下書きに複製して開き、変更がないあいだ保存できない <sub>`termination rule dialog store`</sub>
- 保存すると表全体を置き換えるコマンドを1回だけ送って閉じる <sub>`termination rule dialog store`</sub>
- 行を上下に移動でき、先頭より上と末尾より下には移動しない <sub>`termination rule dialog store`</sub>
- すべての行を削除して保存すると、空の表を送る <sub>`termination rule dialog store`</sub>
- 下限が上限を超える行、負の線径、0以下のストリップ長は誤りになり、保存できない <sub>`termination rule dialog store`</sub>
- 下限と上限が同じ値の行と、下限が0の行は誤りにならない <sub>`termination rule dialog store`</sub>
- 先の行が後の行の条件をすべて含むと、後の行は使用されないと知らせる。警告があっても保存できる <sub>`termination rule dialog store`</sub>
- 線径の条件がある行は、線径の条件がない行を含まない。端子の種類が違う行も含まない <sub>`termination rule dialog store`</sub>
- 開いている間にほかの操作でルールが変わると知らせ、保存するとこの表で置き換える <sub>`termination rule dialog store`</sub>
- 保存に失敗したら、ダイアログを開いたまま理由を表示する <sub>`termination rule dialog store`</sub>
- 保存中はキャンセルできず、保存できたら画面が閉じる <sub>`termination rule dialog store`</sub>

### textEntry

- 空白だけの名前は確定せず、入力を求める案内を出して入力欄を開いたままにする <sub>`text entry on the canvas`</sub>
- 空のまま入力欄を離れたときは、何も置かずに閉じる <sub>`text entry on the canvas`</sub>
- 取り消すと図面は変わらない <sub>`text entry on the canvas`</sub>
- 名前の変更はほかの属性を残して1回の編集になり、同じ名前なら編集しない <sub>`text entry on the canvas`</sub>
- 名前を変えずに閉じたときは、開いている間にほかの操作で変わった名前を元に戻さない <sub>`text entry on the canvas`</sub>
- 入力中にラベルが削除されたときは、入力した内容を反映できなかったことを知らせる <sub>`text entry on the canvas`</sub>
- 改行のある文字は、改行を残したまま変更できる複数行の入力になる <sub>`text entry on the canvas`</sub>
- 古い入力欄の確定は、あとから開いた入力欄に影響しない <sub>`text entry on the canvas`</sub>
- どこにもつながらないラベルを置いたときは、接続されていないことを知らせる <sub>`text entry on the canvas`</sub>

### toasts

- 追加したトーストは、古い順に並び、最新が下に来る <sub>`toasts`</sub>
- 見出しが句点で終わるトーストも、ステータスバーでは句点を1つだけにして本文とつなぐ <sub>`toasts`</sub>
- 成功と情報のトーストは5秒で消える <sub>`toasts`</sub>
- エラーと警告のトーストは、閉じるまで残る <sub>`toasts`</sub>
- 同時に表示するのは新しいほうから4件まで <sub>`toasts`</sub>
- 表示中のトーストを閉じると、隠れていた古いトーストが表示される <sub>`toasts`</sub>
- 閉じたトーストは一覧から消える <sub>`toasts`</sub>
- 同じ種類、題、本文のトーストは増やさず、最新の位置へ移す <sub>`toasts`</sub>
- 本文が違うトーストは、題が同じでも別々に表示する <sub>`toasts`</sub>
- 同じ成功のトーストをもう一度追加すると、消えるまでの5秒を数え直す <sub>`toasts`</sub>
- 1件のトーストに置く操作は2つまで <sub>`toasts`</sub>

### ui

- 既定はプロジェクトタブ+チャット折りたたみ <sub>`ui store: 左ドックのタブとチャット下書き`</sub>
- openAgentTabでエージェントタブ切替とチャット展開が同時に行われる <sub>`ui store: 左ドックのタブとチャット下書き`</sub>
- closeAgentTabでプロジェクトタブへ戻り、チャットも畳まれる <sub>`ui store: 左ドックのタブとチャット下書き`</sub>
- チャット下書きはドックと浮きカードで共有される <sub>`ui store: 左ドックのタブとチャット下書き`</sub>
- 既定では全表示クラスが表示される <sub>`表示クラス (レイヤ)`</sub>
- toggleViewClassで表示クラスの非表示・再表示を切り替える <sub>`表示クラス (レイヤ)`</sub>
- 起動直後のリボンは回路図タブ <sub>`シート種別に合わせた画面の切り替え`</sub>
- 盤レイアウトシートを開くとリボンのパネルタブと左ドックの未配置部品が自動で開く <sub>`シート種別に合わせた画面の切り替え`</sub>
- 回路図シートへ戻すと回路図タブとプロジェクトツリーへ戻る <sub>`シート種別に合わせた画面の切り替え`</sub>
- 自分で開いた表示タブは盤シートを開いても勝手に切り替わらない <sub>`シート種別に合わせた画面の切り替え`</sub>
- エージェントと会話中は左ドックのタブを取り上げない <sub>`シート種別に合わせた画面の切り替え`</sub>
- 起動直後のステータスバーは、設定の言語が読み込まれたあと、その言語で基本の操作を案内する <sub>`ui store: the status bar message`</sub>
- 起動時の案内は操作の記録には入らない <sub>`ui store: the status bar message`</sub>
- 操作のメッセージが出ると、案内の代わりにそのメッセージを表示する <sub>`ui store: the status bar message`</sub>
- メッセージを消すと基本の案内へ戻り、記録は残る <sub>`ui store: the status bar message`</sub>
- メッセージを消したあとに出たメッセージは表示する <sub>`ui store: the status bar message`</sub>
- 記録が上限の200件を超えても、新しいメッセージを表示する <sub>`ui store: the status bar message`</sub>

### unsavedConfirm

- 確認を求めると、文書名を持ってダイアログが開き、選んだ答えが返る <sub>`unsaved changes confirmation`</sub>
- 確認の表示中に重ねて求められた確認は、キャンセルになる <sub>`unsaved changes confirmation`</sub>

### updates

- 起動時の確認で新しい版が見つかると、その版と公開日・リリースノートを持って右下の通知を出す <sub>`updates store`</sub>
- 設定で起動時の確認をオフにしていれば確認しない。開発ビルドとブラウザ検証モードでも確認しない <sub>`updates store`</sub>
- 起動時の確認が通信できずに失敗しても、何も表示しない <sub>`updates store`</sub>
- 「今すぐ確認」は、最新なら「最新です」、失敗なら理由を出す <sub>`updates store`</sub>
- 「更新して再起動」はダウンロードの進み具合を数え、入れ替えが済んだらアプリを再起動する <sub>`updates store`</sub>
- 未保存の図面があるときは「保存 / 保存しない / キャンセル」を確認し、キャンセルならダウンロードしない <sub>`updates store`</sub>
- 確認で「保存」を選ぶと、図面を保存してから更新を始める <sub>`updates store`</sub>
- 「保存しない」を選んで更新すると、再起動の直前にこの図面の自動保存を削除する <sub>`updates store`</sub>
- ダウンロードの間に図面を編集したら、その内容を自動保存してから再起動し、次の起動時に復元できるようにする <sub>`updates store`</sub>
- ダウンロードや入れ替えに失敗したら理由を出し、再起動しない <sub>`updates store`</sub>
- 「後で」を押した版は、この起動中は通知を出さない <sub>`updates store`</sub>
- Linuxの.deb/.rpmでは入れ替えず、リリースページを開くだけにする <sub>`updates store`</sub>

### 整えバリアント (シート複製 / 採用)

- 開始すると表示中のシートが案の数だけ複製され、案ごとに別の会話で同じ整え指示が送られ、比較パネルが開く <sub>`variants store: 整え案の開始`</sub>
- 案ごとの指示は、画面のシートではなく自分の複製シートを作業対象として送る <sub>`variants store: 整え案の開始`</sub>
- 選択があれば、その要素の対応する複製側の要素だけを整える範囲として指示する <sub>`variants store: 整え案の開始`</sub>
- 開始直後に元の図面と各案の指標が取られ、案ごとに自分のシートの数値になる (元シートの数値にすり替わらない) <sub>`variants store: 整え案の開始`</sub>
- 案ごとのプロンプトは、測るときも検証するときも自分の複製シートのsheet_idを指定させる <sub>`variants store: 整え案の開始`</sub>
- シートが無い・案の数が2〜4以外・比較中は開始しない <sub>`variants store: 整え案の開始`</sub>
- 複製に失敗したら理由をログに出し、何も始まらない <sub>`variants store: 整え案の開始`</sub>
- 案の会話が答えている間は「実行中」で、全部終わると採用できる <sub>`variants store: 比較・採用・破棄`</sub>
- 採用すると選んだ案が終了IPCへ渡り、元の図面へ戻って比較は終わる (undo一発で戻せる旨をログ) <sub>`variants store: 比較・採用・破棄`</sub>
- 破棄は実行中の案の会話を止めてから全複製を消す <sub>`variants store: 比較・採用・破棄`</sub>
- 終了に失敗したら理由をログに出し、比較はそのまま続く <sub>`variants store: 比較・採用・破棄`</sub>
- 開始をCmd+Zで戻して複製シートが消えたら、比較は理由つきで片付けられ、採用も破棄もしない <sub>`variants store: 比較・採用・破棄`</sub>
- 表示中のシートが案の複製なら、その案を走らせている会話が分かる (編集オーバーレイの色に使う) <sub>`variants store: 比較・採用・破棄`</sub>
- パネルは閉じても比較は続き、開き直せる。比較が無ければ開かない <sub>`variants store: 比較・採用・破棄`</sub>
- 指標の取り直しで取れなかった案は「指標なし」になる <sub>`variants store: 比較・採用・破棄`</sub>

### verification

- 検証を実行すると指摘を取得してパネルを開き、エラー、警告、情報、未評価の件数を数える <sub>`verification store`</sub>
- 検査の項目数と、一部だけ近似計算かどうかを結果から受け取る <sub>`verification store`</sub>
- シートの絞り込みは、全シートの結果では再検証せずに切り替える <sub>`verification store`</sub>
- 1シートの結果で別のシートを選ぶと、全シートを検証し直してから絞り込む <sub>`verification store`</sub>
- 検証が重なったときは、あとから始めた検証の結果を残し、先に始めた検証の答えが遅れて届いても使わない <sub>`verification store`</sub>
- 先に始めた検証が終わっても、あとの検証が終わるまでは実行中のままにする <sub>`verification store`</sub>
- 絞り込みで始めた検証の途中に別の検証を始めたら、絞り込みはあとの検証に合わせる <sub>`verification store`</sub>
- 絞り込んだシートを削除したら、すべてのシートの指摘を出す <sub>`verification store`</sub>
- 検査を1つもしていない結果 (盤レイアウト1枚だけの検証など) は、合格にしない <sub>`verification store`</sub>
- 知らない重さの指摘は「情報」の件数に入る <sub>`verification store`</sub>
- 計算の前提、計算の失敗、近似計算の知らせは行にも件数にも入れない <sub>`verification store`</sub>
- 計算済みで指摘がなければ合格とする。情報だけの指摘は合格を妨げない <sub>`verification store`</sub>
- エラー、警告、未評価のどれかが1件でもあれば合格としない <sub>`verification store`</sub>
- 計算に失敗した場合や計算プログラムがない場合は、指摘がなくても合格としない <sub>`verification store`</sub>
- 計算の対象がない図面は、指摘がなければ合格とする <sub>`verification store`</sub>
- 検証のあとに図面を編集すると結果は古くなり、合格の扱いではなくなる <sub>`verification store`</sub>
- 検証中に図面を編集すると、その結果は最初から古いとみなす <sub>`verification store`</sub>
- 図面の変更の通知が検証の結果より遅れて届いても、結果は古い扱いにならない <sub>`verification store`</sub>
- 閉じるとパネルは隠れるが、指摘は保持する <sub>`verification store`</sub>
- 検証を実行できないときはパネルを開いて理由を保持し、前回の指摘を消す <sub>`verification store`</sub>
- 次の検証が成功すると、前回の失敗の理由は消える <sub>`verification store`</sub>

### wireNumberLabels

- 図面を開くとすぐ問い合わせ、答えが届くまではまとまりなしで描く <sub>`線番のまとまりの問い合わせ`</sub>
- 編集が続いても問い合わせは同時に1件だけで、途中の答えも画面に使い、最後にもう1回だけ問い合わせる <sub>`線番のまとまりの問い合わせ`</sub>
- シートを切り替えたあとに届いた前のシートの答えは使わず、表示中のシートを問い合わせる <sub>`線番のまとまりの問い合わせ`</sub>
- 問い合わせに失敗したときはまとまりなしで描き、次の編集でまた問い合わせる <sub>`線番のまとまりの問い合わせ`</sub>
- 線番が無いシートと、番号がすべて違うシートでは問い合わせない <sub>`線番のまとまりの問い合わせ`</sub>
- 最後の番号を消したあとに届いた答えは使わない <sub>`線番のまとまりの問い合わせ`</sub>
- 番号の無い配線だけのシートでも、ほかのシートがある番号付きの図面では問い合わせる <sub>`線番のまとまりの問い合わせ`</sub>
- 線番がある図面では、ラベルのある1枚のシートでも番号の無い配線のまとまりを問い合わせる (電源の名前を描くため) <sub>`電源・接地の名前の問い合わせ`</sub>
- 接続ごとの線番があれば、書式の単位をネットに戻したあとも問い合わせる <sub>`電源・接地の名前の問い合わせ`</sub>

### wireType

- 何も保存していないときは、赤の 0.75 sq で始まる <sub>`current wire type`</sub>
- 選んだ線色と線径は、アプリを開き直しても残る <sub>`current wire type`</sub>
- 壊れた保存内容は使わずに、既定値で始まる <sub>`current wire type`</sub>
- 最近使った電線は新しい順に3件までで、同じ組み合わせは1件にまとめる <sub>`current wire type`</sub>
- 配線からの取得では日本語の色名を一覧の線色にそろえ、線径のない配線では線径を変えない <sub>`current wire type`</sub>

### blockPlacement

- ブロックの配置ゴーストは、ピン表どおりの形(接続点の数)で出る <sub>`placing a block with a pin table`</sub>
- 配置を確定すると、ピン表の属性を持ったブロックが1回のadd_entityで追加される <sub>`placing a block with a pin table`</sub>
- 縦長のブロックは外形の中ならどこをクリックしても選べる(固定半径では届かない下端も) <sub>`picking a symbol on the canvas`</sub>
- 外形の外をクリックしてもブロックは選ばれない <sub>`picking a symbol on the canvas`</sub>
- 小さなシンボルもその外形の中で選べる <sub>`picking a symbol on the canvas`</sub>
- 小さなシンボルから離れたところをクリックしても選ばれない(外形で判定するため) <sub>`picking a symbol on the canvas`</sub>
- 実機ブロックで表示したコイルは、描かれているブロックの外形の中ならどこをクリックしても選べる (G7) <sub>`picking a symbol on the canvas`</sub>
- 属性が壊れていて描けないブロックも、置いた位置の近くをクリックすれば選べる(直せる) <sub>`picking a symbol on the canvas`</sub>

### boxSelect

- 左から右へ(または真下へ)ドラッグすると窓選択になる <sub>`box selection`</sub>
- 右から左へドラッグすると交差選択になる <sub>`box selection`</sub>
- 窓選択は枠の中に全部入った配線を選び、半分だけ入った配線は選ばない <sub>`box selection`</sub>
- 交差選択は、端が枠の外にあって枠を通り抜けるだけの配線も選ぶ <sub>`box selection`</sub>
- 交差選択は、枠の角をかすめない斜めの配線は選ばない <sub>`box selection`</sub>
- 交差選択は、枠と重なる外形の部品を選ぶ <sub>`box selection`</sub>
- 交差選択は、部品の外形の内側に枠を描いた場合もその部品を選ぶ <sub>`box selection`</sub>
- 窓選択は外形の全体が枠に入ったときだけ部品を選ぶ <sub>`box selection`</sub>
- 外形と配線の両方を持つものは、窓選択では両方が入ったときだけ選ぶ <sub>`box selection`</sub>
- 枠の線上に接しているものは、窓選択では内側とみなす <sub>`box selection`</sub>
- 枠の線に接するだけの配線や外形も、交差選択で選ぶ <sub>`box selection`</sub>
- 枠の2つの角はどの順番で指定しても同じ結果になる <sub>`box selection`</sub>
- 形状が分からないものや形状が空のものは選ばない <sub>`box selection`</sub>
- 配線は隣り合う点を結ぶ線分になる <sub>`default geometry for box selection`</sub>
- 点が1つの配線は、その位置の大きさの無い矩形になり、点が無ければ対象外になる <sub>`default geometry for box selection`</sub>
- ジャンクションは置かれた位置の大きさの無い矩形になる <sub>`default geometry for box selection`</sub>
- ハーネス囲みは、最後の点から最初の点へ戻る辺も含む <sub>`default geometry for box selection`</sub>
- 矩形の図形は、対角線ではなく4辺で判定する <sub>`default geometry for box selection`</sub>
- 円の図形は、円周の全体が枠に入ったときに窓選択できる <sub>`default geometry for box selection`</sub>
- 折れ線の図形は、点を順に結ぶ線分になる <sub>`default geometry for box selection`</sub>
- 位置の点を持たないものは対象外になる <sub>`default geometry for box selection`</sub>

### connectedTransform

- 移動は点を指定した量だけずらす <sub>`transforming a point`</sub>
- 回転は基準点を中心に、部品の回転角を90度増やすのと同じ向きに点を回す <sub>`transforming a point`</sub>
- 左右反転はXを、上下反転はYを基準点の反対側へ移す <sub>`transforming a point`</sub>
- どの向きと反転の部品を回転・反転しても、すべてのピンは点を同じように変換した位置に来る <sub>`transforming a part`</sub>
- ネットラベルは回転すると向きが90度増える <sub>`transforming other entities`</sub>
- ネットラベルは左右反転で0度と180度が、上下反転で90度と270度が入れ替わる <sub>`transforming other entities`</sub>
- テキストは回転しても位置だけが変わり、文字の向きは変わらない <sub>`transforming other entities`</sub>
- 図形は、移動・回転・反転のどれでも頂点がそのまま変換される <sub>`transforming other entities`</sub>
- 矩形の図形は、回転すると縦横が入れ替わった矩形になる <sub>`transforming other entities`</sub>
- 円の図形は、回転しても半径が変わらない <sub>`transforming other entities`</sub>
- ハーネス境界は、回転と反転で頂点が変換され、名前と備考は変わらない <sub>`transforming other entities`</sub>
- ケーブルの定義線は、回転と反転で2点が変換され、芯線の割当は変わらない <sub>`transforming other entities`</sub>
- 区間ケーブルは、1本線の区間も一緒に回転する <sub>`transforming other entities`</sub>
- フットプリントは、回転するたびに0度と90度が入れ替わり、占める矩形が基準点のまわりを回る <sub>`transforming other entities`</sub>
- フットプリントは、反転しても向きは変わらず、位置だけが基準点の反対側へ移る <sub>`transforming other entities`</sub>
- ダクトと盤枠は、回転すると幅と高さが入れ替わる <sub>`transforming other entities`</sub>
- DINレールは水平にしか置けないので、回転は受け付けない (そのまま残る) <sub>`transforming other entities`</sub>
- DINレールは、左右反転で左右の位置が、上下反転で高さが、基準点の反対側へ移る <sub>`transforming other entities`</sub>
- 単独の銘板は、回転と反転で中心の位置だけが移り、大きさと文字の向きは変わらない <sub>`transforming other entities`</sub>
- 部品に結び付いた銘板は、部品に付いて動くので、回転と反転では変換しない <sub>`transforming other entities`</sub>
- 凡例表は、表の大きさが分かれば中心の位置を移し、表の向きは変えない <sub>`transforming other entities`</sub>
- 凡例表の大きさが分からないときは、左上の位置を変換する <sub>`transforming other entities`</sub>
- 寸法線は、回転すると水平と垂直が入れ替わり、寸法線の位置と点の端点も一緒に回る <sub>`transforming other entities`</sub>
- 寸法線は、寸法線と直角の向きの反転でだけ位置が変わる <sub>`transforming other entities`</sub>
- どの種類の要素も、同じ基準点で4回まわすと元の位置と向きへ戻る <sub>`transforming other entities`</sub>
- どの種類の要素も、同じ基準点で2回反転すると元へ戻る <sub>`transforming other entities`</sub>
- 部品を1つだけ選んだときは、その部品の配置点が回転の中心になる <sub>`choosing the pivot of a selection`</sub>
- 複数を選んで回転するときは、全体を囲む四角の中心が基準になる。中心のままでは点がグリッドから外れる場合だけ、横へ1.25mmずらす <sub>`choosing the pivot of a selection`</sub>
- 反転するときは、全体を囲む四角の中心そのものが基準になる <sub>`choosing the pivot of a selection`</sub>
- キーで反転を2回くり返すと、幅がグリッドの奇数個ぶんの図形やDINレールも元の位置へ戻る (少しずつずれていかない) <sub>`choosing the pivot of a selection`</sub>
- キーで回転を4回くり返すと、縦横がグリッドの奇数個ぶん違う図形やダクトも元の位置へ戻り、途中もグリッドから外れない <sub>`choosing the pivot of a selection`</sub>
- 円を1つ選んで反転しても回転しても、円は動かない (円の中心が基準になる) <sub>`choosing the pivot of a selection`</sub>
- 部品に結び付いた銘板は、基準点の計算に数えない (銘板が持つ古い位置に引っ張られない) <sub>`choosing the pivot of a selection`</sub>
- 部品に結び付いた寸法線だけを選んで回転や反転をしても、寸法線は変わらない (部品が動かないので、測る向きも線の位置もそのまま) <sub>`choosing the pivot of a selection`</sub>
- 寸法線を、結び付いた部品と一緒に選んで回転すると、寸法線も一緒に回る <sub>`choosing the pivot of a selection`</sub>
- 部品に結び付いた寸法線も、移動はできる <sub>`choosing the pivot of a selection`</sub>
- フットプリントを1つだけ選んだときは、その矩形の中心が回転の中心になる (その場で回る) <sub>`choosing the pivot of a selection`</sub>
- フットプリントを1つだけ選んで4回まわすと、元の位置へ戻る <sub>`choosing the pivot of a selection`</sub>
- 図形・ハーネス・ケーブルだけを選んだときも、選んだもの全体の中心が回転の中心になる <sub>`choosing the pivot of a selection`</sub>
- 盤の要素を複数選んだときは、占める矩形全体の中心をグリッドに合わせた点が中心になる <sub>`choosing the pivot of a selection`</sub>
- 何も選んでいないときは原点を返す <sub>`choosing the pivot of a selection`</sub>
- 配線に沿って部品を動かすと、水平な配線は2点のまま長さが変わる <sub>`wires following a moved part`</sub>
- 配線と直角に部品を動かすと、両端が水平に出るZ形に折れ、反対側の端は動かない <sub>`wires following a moved part`</sub>
- L字の配線は、部品を動かすと曲がり角が滑って3点のまま追従する <sub>`wires following a moved part`</sub>
- 縦の区間で終わる配線を横に動かすと、縦に出るZ形になる <sub>`wires following a moved part`</sub>
- 始点がピンにつながる配線は、点の並び順を保ったまま追従する <sub>`wires following a moved part`</sub>
- 追従する配線は色や線径などの属性を保つ <sub>`wires following a moved part`</sub>
- 斜めの区間で終わる配線は、端の点を新しいピン位置に差し替える <sub>`wires following a moved part`</sub>
- 端が反対側の端に重なる移動では、配線は2点のまま残る <sub>`wires following a moved part`</sub>
- 両端が選んだ部品につながる配線は、形を変えずにまとめて移動する <sub>`wires following a moved part`</sub>
- 選んだ配線は移動対象にそのまま含まれる <sub>`wires following a moved part`</sub>
- 追従を切ると、選んでいない配線は変わらない <sub>`wires following a moved part`</sub>
- ピンにつながっていない配線は変わらない <sub>`wires following a moved part`</sub>
- 動きがゼロのときは配線を書き換えない <sub>`wires following a moved part`</sub>
- 部品のピンに配線が2本つながっているとき、部品を動かしても2本とも元の接続位置を通ったまま、片方がピンまで伸びる (配線どうしの接続が切れない) <sub>`wires following a part at a shared connection`</sub>
- ピンの位置に接続点があるときも、配線は元の接続位置を通ったままピンまで伸びる <sub>`wires following a part at a shared connection`</sub>
- 部品を回転すると配線の端は回転後のピンに乗り、すべての区間は水平か垂直のままになる <sub>`wires following a rotated or mirrored part`</sub>
- 部品を左右反転すると配線の端は反転後のピンに乗り、すべての区間は水平か垂直のままになる <sub>`wires following a rotated or mirrored part`</sub>
- 両端が同じ部品につながる配線は、部品と一緒に回転する <sub>`wires following a rotated or mirrored part`</sub>
- 部品を左右に反転すると、左のピンにつながっていた配線は部品をよけて反対側へ回り込む (もう一方のピンには触れないので、部品が短絡しない) <sub>`following wires never touch another pin of the turned part`</sub>
- 部品を90度回しても、追従した配線はもう一方のピンに触れない <sub>`following wires never touch another pin of the turned part`</sub>
- 配線が別のピンに触れない普通の移動では、回り込まずに最短の形のまま追従する <sub>`following wires never touch another pin of the turned part`</sub>
- 配線の途中に別の配線が接続点でつながっているとき、部品を動かしても追従した配線はその接続点を通ったままになる (分岐が外れない) <sub>`following wires keep what was connected along them`</sub>
- 配線の途中に置いたネットラベルも、部品を動かしたあと配線の上に残る (ネット名が消えない) <sub>`following wires keep what was connected along them`</sub>
- 追従した配線は、近くにある別の部品のピンの上を通らない (つないでいない部品とつながらない) <sub>`following wires keep what was connected along them`</sub>
- 選んだ2つの部品の間の配線は形を変えずに一緒に動き、その配線から分岐した配線と接続点も付いていく <sub>`following wires keep what was connected along them`</sub>
- ピン同士が重なった位置に残っている長さの無い配線は、片方の部品を離すとその間をつなぐ配線に戻る <sub>`following wires keep what was connected along them`</sub>
- 動かす部品のピンだけを結ぶ分かれ目 (スター結線の中性点など) は、配線と接続点ごと一緒に動く <sub>`what belongs to the moved parts and what stays`</sub>
- 分かれ目に動かさない部品もつながっているときは、分かれ目は元の位置に残り、配線が伸びる <sub>`what belongs to the moved parts and what stays`</sub>
- 分かれ目を一緒に動かすと別の配線の端に重なるときは、分かれ目は元の位置に残る (別のネットとつながらない) <sub>`what belongs to the moved parts and what stays`</sub>
- 動かす2つの部品の間の配線が、動いた先で動かない部品のピンの上を通るときは、そのピンを避けて曲がる <sub>`what belongs to the moved parts and what stays`</sub>
- 部品と一緒に選んだ配線でも、動かない部品につながっている端は外れない。配線を選んでいないときと同じ形になる <sub>`what belongs to the moved parts and what stays`</sub>
- 配線を追従させない移動 (Alt) と、配線だけを選んだ移動では、選んだ配線はそのままの形で動く <sub>`what belongs to the moved parts and what stays`</sub>
- ピンに直接置いたネットラベルは、部品と一緒に動く。同じピンに配線もあるときは、ラベルは配線の上に残る <sub>`what belongs to the moved parts and what stays`</sub>
- 動かす2つの部品の間の配線の途中に、動かない部品のピン (コネクタの接点など) が載っているときは、そのピンとの接続が残る <sub>`what belongs to the moved parts and what stays`</sub>
- 計画を当てたあとのシートでは、一緒に動かしたものは新しい位置に、形を変えた配線は新しい形になっている (元のシートは変わらない) <sub>`the sheet after a plan`</sub>
- 変更後のピン位置には、動いた部品と動かない部品の両方のピンが含まれる <sub>`the result of a plan`</sub>
- 定義が見つからない部品のピンは数えない <sub>`the result of a plan`</sub>
- 計画を立てても元の図面は書き換わらない <sub>`the result of a plan`</sub>
- 移動の命令は、まとめて移動する命令の後に配線の書き換えが続く <sub>`the result of a plan`</sub>
- 回転の命令は書き換えだけで、移動の命令は出ない <sub>`the result of a plan`</sub>
- 部品から並んで出ている配線は、部品を横へ動かすと1本ずつ違う位置で曲がり、互いに重ならず、交差もしない。上下左右のどの側でも同じ <sub>`a bundle of wires following a part`</sub>
- 向きをそろえる操作で2つの部品がそれぞれの位置で回っても、つながった配線は互いに重ならない <sub>`a bundle of wires following a part`</sub>
- 40本のピンを持つ部品を、1,000本の配線がある図面で動かしても、追従する40本は重ならない <sub>`a bundle of wires following a part`</sub>
- 配線の途中に載っていたピンを離すと、元の位置からピンまでの配線が足され、つながったままになる <sub>`a bundle of wires following a part`</sub>

### drawOps

- 縦横にずれた2点をクリックしてEnterを押すと、横から先のL字の配線ができ、配線ツールのままになる <sub>`wire tool`</sub>
- 2点目の前に / を押すと折れ曲がりの向きが入れ替わり、縦から先になる <sub>`wire tool`</sub>
- 配線を描いている間にVを押すと、次の区間は縦から先になる <sub>`wire tool`</sub>
- 配線を描いている間にHを押すと、次の区間は横から先になる <sub>`wire tool`</sub>
- 描いている途中でEscを押すと配線は捨てられ、配線ツールのままになる <sub>`wire tool`</sub>
- 配線を捨てたあとにもう一度Escを押すと選択ツールへ戻る <sub>`wire tool`</sub>
- 配線ツールで右クリックすると配線が確定し、配線ツールのままになる <sub>`wire tool`</sub>
- 選択ツールでの右クリックはツールでは使わない (メニューを出せる) <sub>`wire tool`</sub>
- 2点目で部品のピンをクリックすると、Enterなしで配線が確定する <sub>`wire tool`</sub>
- 描いている途中のBackspaceは、最後に打った点を取り消す <sub>`wire tool`</sub>
- 配線ツールのBackspaceは、選択中の部品があっても削除しない <sub>`wire tool`</sub>
- ダブルクリックで確定しても、同じ点が二重に入ることはない <sub>`wire tool`</sub>
- 配線の端がほかの配線の途中に乗ると、配線と接続点が1回の編集で追加される <sub>`wire tool`</sub>
- ほかの配線の途中を横切るだけなら、接続点は付かない <sub>`wire tool`</sub>
- 新しい配線がほかの配線の端の上を通ると、その端に接続点が付く <sub>`wire tool`</sub>
- 直交モードを切ると、配線は2点を結ぶ斜めの直線になる <sub>`wire tool`</sub>
- 部品をドラッグすると、ピンにつないだ配線の端が追従し、全体が1回の編集になる <sub>`moving, rotating and mirroring`</sub>
- Altを押しながらドラッグすると、配線は残して部品だけが動く <sub>`moving, rotating and mirroring`</sub>
- 配線のない部品のドラッグは、移動のコマンド1つだけになる <sub>`moving, rotating and mirroring`</sub>
- Rキーは選択中の部品をその場で90度回転する <sub>`moving, rotating and mirroring`</sub>
- Xキーは選択中の部品を左右に反転する <sub>`moving, rotating and mirroring`</sub>
- Yキーは選択中の部品を上下に反転する <sub>`moving, rotating and mirroring`</sub>
- 配線のついた部品を回転すると、配線の端は回転後のピンの位置につながったままになる <sub>`moving, rotating and mirroring`</sub>
- 何も選んでいないときのRキーは使われない <sub>`moving, rotating and mirroring`</sub>
- 部品の配置中にXを押すと、カーソルの仮表示が左右反転する <sub>`moving, rotating and mirroring`</sub>
- 反転した状態で配置した部品は、反転して置かれる <sub>`moving, rotating and mirroring`</sub>
- 前の部品の追加が終わる前に続けてクリックしても、番号の異なる部品が順に置かれる <sub>`moving, rotating and mirroring`</sub>
- 前の配線の追加が終わる前に分岐を描いても、分岐の位置に接続点が付く <sub>`moving, rotating and mirroring`</sub>
- 部品の追加が断られたら理由を表示し、続きのクリックは受け付ける <sub>`moving, rotating and mirroring`</sub>
- 矢印キーは選択中のものをグリッド1つ分 (2.5mm) 動かす <sub>`moving, rotating and mirroring`</sub>
- 何も選んでいないときの矢印キーは使われない <sub>`moving, rotating and mirroring`</sub>
- 矢印キーを続けて2回押しても、2回目は1回目が反映された図面から計算されるので、配線の端はピンに付いたままになる <sub>`moving connected things again and again`</sub>
- R を続けて2回押すと、部品は2回分 (180度) 回る <sub>`moving connected things again and again`</sub>
- T字につながった2本の配線と接続点をまとめて動かしても、接続点は増えない <sub>`moving connected things again and again`</sub>
- 配線でつないだ2つの部品を、ピンが重なる位置まで寄せても配線は消えない (長さの無い配線として残り、ピン同士はつながったまま)。離すと元の配線に戻る <sub>`moving connected things again and again`</sub>
- 配線の端のネットラベルまでピンを寄せても、配線は消えない (ラベルのネット名が残る)。続けて動かすとラベルも一緒に動く <sub>`moving connected things again and again`</sub>
- 配線ツールのままシートを切り替えると選択ツールへ戻り、その変化は画面 (リボンのボタンの強調など) にも伝わる <sub>`what the screen sees after a sheet switch`</sub>
- マウスを動かさずに拡大してからクリックしても、配線の点は拡大後にカーソルが指している位置に置かれる <sub>`what the screen sees after a sheet switch`</sub>
- 配置案の複製シートに部品を置くときは、そのシートにある番号も数える (同じシートで番号が重ならない) <sub>`reference numbering`</sub>
- 参照記号はプロジェクトの全シートを通して採番する <sub>`reference numbering`</sub>
- 比較用の配置案シートの部品は採番に数えない <sub>`reference numbering`</sub>
- ツールを切り替えると選択が外れる <sub>`tools, selection and keys`</sub>
- 選択ツールでEscを押すと選択が外れる <sub>`tools, selection and keys`</sub>
- 選択ツールでDeleteを押すと選択中のものが削除される <sub>`tools, selection and keys`</sub>
- 配線ツールの使用中はDeleteを押しても何も削除されない <sub>`tools, selection and keys`</sub>
- Cmd+Aで、シート上のすべてが選択される <sub>`tools, selection and keys`</sub>
- Ctrl+Aで、シート上のすべてが選択される <sub>`tools, selection and keys`</sub>
- CmdやCtrlとWの組み合わせは使わず、配線ツールにも切り替わらない <sub>`tools, selection and keys`</sub>
- Wキーだけを押すと配線ツールになる <sub>`tools, selection and keys`</sub>
- Ctrl+Yでやり直しができる <sub>`tools, selection and keys`</sub>
- 使うキーには、ブラウザ既定の動作を止められるように動作がすぐ返る <sub>`tools, selection and keys`</sub>
- 使わないキーには何も返さない <sub>`tools, selection and keys`</sub>
- 左から右へ囲むと、枠に全部入ったものだけが選択される <sub>`tools, selection and keys`</sub>
- 右から左へ囲むと、枠に触れただけのものも選択される <sub>`tools, selection and keys`</sub>
- 拡大表示では、画面上で10px離れた配線はつかめない <sub>`tools, selection and keys`</sub>
- 画面上で3pxしか離れていない配線はつかめる <sub>`tools, selection and keys`</sub>
- 配線を描いている途中でシートを切り替えると、描きかけは捨てられて選択ツールに戻る <sub>`sheets and view`</sub>
- シートを切り替えると選択が外れる <sub>`sheets and view`</sub>
- 表示の拡大率と位置はシートごとに覚えている <sub>`sheets and view`</sub>
- 初めて開くシートは、用紙全体がキャンバスに収まるように表示される <sub>`sheets and view`</sub>
- ジャンプ先の表示では、対象がすべて選択されて画面内に収まる <sub>`sheets and view`</sub>
- Fキーで用紙全体を表示する <sub>`sheets and view`</sub>
- Shift+Fで、選択中のものが画面の中央に表示される <sub>`sheets and view`</sub>
- マウスのホイールを1段回すと1.15倍に拡大する <sub>`sheets and view`</sub>
- トラックパッドのスクロールは表示位置を動かし、拡大率は変えない <sub>`sheets and view`</sub>
- トラックパッドのピンチ操作で拡大する <sub>`sheets and view`</sub>

### editOrder

- 前の編集を待つ間に選択を変えても、キーを押した時点で選んでいた部品が動く <sub>`edits made before the previous one has arrived`</sub>
- 前の編集を待つ間に別のシートを開いても、操作したシートの部品が動き、開いたシートは変わらない <sub>`edits made before the previous one has arrived`</sub>
- 部品を離した後、その編集を待つ間に始めた次のドラッグは、取り消されずに続く <sub>`edits made before the previous one has arrived`</sub>
- ドラッグ中に図面が変わると、マウスを動かさなくても、配線の追従する形は新しい図面で計算し直される <sub>`edits made before the previous one has arrived`</sub>
- 元に戻す操作は、先に行った編集がすべて図面に反映されてから実行される <sub>`edits made before the previous one has arrived`</sub>
- 移動を待つ間に部品を削除すると、移動の後に削除される。配線の形の更新が、削除した後の図面に届くことはない <sub>`edits made before the previous one has arrived`</sub>
- 前の編集が失敗しても、次の編集は実行される <sub>`edits made before the previous one has arrived`</sub>

### editTools

- 回転と反転は、何も選んでいないときと、変換を受け付けない要素だけを選んでいるときは、できない <sub>`edit and view tools of screens 01 and 02`</sub>
- 文字を1つだけ選んだときは、回転しても見た目が変わらないので、回転と反転はできない。ほかの要素と一緒ならできる <sub>`edit and view tools of screens 01 and 02`</sub>
- 部品、ネットラベル、文字を一緒に選んで向きを指定すると、どれも位置を変えずにその向きになり、1回の編集になる <sub>`edit and view tools of screens 01 and 02`</sub>
- 部品の配置中は回転と反転ができ、盤の部品の配置中は回転だけができ、配線の作図中はできない <sub>`edit and view tools of screens 01 and 02`</sub>
- 回転や反転で接続が変わる場合は、図面を変えずに、警告を表示する <sub>`edit and view tools of screens 01 and 02`</sub>
- 枝分かれしていた配線を回転して離すだけなら、警告を出さずに実行する <sub>`edit and view tools of screens 01 and 02`</sub>
- 部品の2つのピンが入れ替わるだけのときも、一緒に選んだ配線がほかの接続につながる反転は断る <sub>`edit and view tools of screens 01 and 02`</sub>
- 回転ボタンとRキーは同じ操作で、選んだ部品を90度回し、つながった配線を追従させる1回の編集を送る <sub>`edit and view tools of screens 01 and 02`</sub>
- 向きをそろえると、部品はそれぞれの位置で指定の向きになり、配線も追従して、全部が1回の編集になる <sub>`edit and view tools of screens 01 and 02`</sub>
- 180度回す途中の向きでピンが重なる位置に別の部品の配線があっても、その配線はつながらず、動かない <sub>`edit and view tools of screens 01 and 02`</sub>
- 近くに並ぶ部品の向きを同時にそろえても、それぞれの配線は自分の部品のピンにだけつながる <sub>`edit and view tools of screens 01 and 02`</sub>
- 2つの部品を結ぶ配線は、両方の部品の向きを変えると、両端がそれぞれの部品のピンに追従する <sub>`edit and view tools of screens 01 and 02`</sub>
- 部品をドラッグしている間に見える配線の形は、離したあとの形と同じ。全部で1回の編集になる <sub>`edit and view tools of screens 01 and 02`</sub>
- すでに指定の向きの部品だけのときと、対象が無いときは、何も送らない <sub>`edit and view tools of screens 01 and 02`</sub>
- 盤の部品の向きは、中心を保ったまま90度になる <sub>`edit and view tools of screens 01 and 02`</sub>
- 倍率100%は1mmあたり4pxで、盤レイアウトでは尺度の分母を掛けた割合になる <sub>`edit and view tools of screens 01 and 02`</sub>
- 倍率を指定すると画面の中央の位置を保ち、上限と下限を超える指定は上限と下限になる <sub>`edit and view tools of screens 01 and 02`</sub>
- 窓ズームでドラッグした範囲が画面いっぱいになり、作図ツールは変わらず、窓ズームは終わる <sub>`edit and view tools of screens 01 and 02`</sub>
- 窓ズームでクリックしただけのときは表示を変えず、Escキーで取り消せる <sub>`edit and view tools of screens 01 and 02`</sub>
- 窓ズームの範囲をドラッグしている途中でEscキーを使うと、ボタンを離しても表示は変わらない <sub>`edit and view tools of screens 01 and 02`</sub>
- 窓ズームの間のダブルクリックは、描きかけの配線を確定しない <sub>`edit and view tools of screens 01 and 02`</sub>
- 文字の配置中に窓ズームを使うと、クリックしても入力欄は開かず、終わると配置の案内に戻る <sub>`edit and view tools of screens 01 and 02`</sub>
- 窓ズームの間に文字をダブルクリックしても、文字の入力欄は開かない <sub>`edit and view tools of screens 01 and 02`</sub>
- 窓ズームの途中でツールを選び直すと、窓ズームの案内がステータスバーから消える <sub>`edit and view tools of screens 01 and 02`</sub>
- プロパティパネルを非表示にしていても、参照記号の欄へ移る操作でパネルが表示される <sub>`edit and view tools of screens 01 and 02`</sub>
- 作図中の配線は、1点戻す、キャンセル、確定ができ、点が1つだけの確定は配線を作らない <sub>`edit and view tools of screens 01 and 02`</sub>
- 表示タブの「プロジェクト」と「エージェント」は、左ドックの表示中の内容を切り替え、表示中のものは閉じるか戻す <sub>`edit and view tools of screens 01 and 02`</sub>
- プロパティパネルの表示は次の起動でも保ち、保存を読めないときは表示する <sub>`edit and view tools of screens 01 and 02`</sub>

### junctions

- 新しい配線の端が別の配線の途中に届くと、そこに接続点が必要になる <sub>`adding junction dots so that edited wires connect`</sub>
- 折れ線の途中の曲がり角に端が届いても、接続点が必要になる <sub>`adding junction dots so that edited wires connect`</sub>
- 新しい配線が既存の配線の端の上を通ると、そこに接続点が必要になる <sub>`adding junction dots so that edited wires connect`</sub>
- 配線の途中どうしが交差しても接続ではないので、接続点は要らない <sub>`adding junction dots so that edited wires connect`</sub>
- 端と端が重なれば接続済みなので、接続点は要らない <sub>`adding junction dots so that edited wires connect`</sub>
- すでに接続点がある場所には足さない <sub>`adding junction dots so that edited wires connect`</sub>
- シンボルのピンの位置は、ピンが配線をつなぐので接続点は要らない <sub>`adding junction dots so that edited wires connect`</sub>
- 新しい配線の両端がそれぞれ別の配線の途中に届くと、接続点が2つ必要になる <sub>`adding junction dots so that edited wires connect`</sub>
- 同時に変えた配線どうしでも、一方の端が他方の途中に届けば接続点が必要になる <sub>`adding junction dots so that edited wires connect`</sub>
- 同じ配線を置き換えるときは、置き換える前の形とは比べない <sub>`adding junction dots so that edited wires connect`</sub>
- 2本の端が同じ場所に届いても、接続点は1つだけ <sub>`adding junction dots so that edited wires connect`</sub>
- 配線の端がその配線自身の途中に重なっても、接続点は足さない <sub>`adding junction dots so that edited wires connect`</sub>
- 点が2つ未満の配線は無視する <sub>`adding junction dots so that edited wires connect`</sub>

### macroMirror

- 反転したマクロでは、部品が基準点の反対側へ移り、部品自身も左右に反転する <sub>`mirroring a macro`</sub>
- 配線、接続点、図形、ケーブルの定義線も、基準点の反対側へ移る <sub>`mirroring a macro`</sub>
- ネットラベルは、位置が移り、向きが左右で入れ替わる <sub>`mirroring a macro`</sub>
- 配線の両端は、反転したあとも部品のピンと同じ位置に残る (つながりは変わらない) <sub>`mirroring a macro`</sub>
- 回転角を省いた部品やネットラベルを含むマクロも反転できる (回転角は0として扱う) <sub>`mirroring a macro`</sub>
- すべてのバリアントを反転する <sub>`mirroring a macro`</sub>
- 要素のid、芯線の割当、プレースホルダ、値セットは変わらない <sub>`mirroring a macro`</sub>
- 元のマクロは書き換えない (同じマクロを反転なしでも置ける) <sub>`mirroring a macro`</sub>
- 2回反転すると元のマクロと同じ配置に戻る <sub>`mirroring a macro`</sub>

### macroPlacement

- マクロを配置し始めるとマクロツールになり、バリアントAで回転0のゴーストが出る <sub>`starting macro placement`</sub>
- Escでマクロ配置をやめると選択ツールへ戻り、ゴーストが消える <sub>`starting macro placement`</sub>
- 配置中のRは90度ずつ回転し、4回で元の向きへ戻る <sub>`R and Tab during macro placement`</sub>
- 配置中のTabはバリアントをA→B→C→Aと巡回し、ゴーストが差し替わる <sub>`R and Tab during macro placement`</sub>
- バリアントが1つしか無いマクロではTabを押しても「A」のまま <sub>`R and Tab during macro placement`</sub>
- マクロを配置していないときのTabは横取りしない(キャンバス外の操作を邪魔しない) <sub>`R and Tab during macro placement`</sub>
- ライブラリのマクロはid・バリアント・クリック位置・回転を渡して挿入される <sub>`confirming a macro placement`</sub>
- 貼り付けた無名マクロはidではなくマクロそのものを渡して挿入される(ファイルが無いため) <sub>`confirming a macro placement`</sub>
- 確定してもマクロツールのままなので、同じマクロを続けて何個でも置ける <sub>`confirming a macro placement`</sub>
- 挿入ダイアログで選んだ値セットは、挿入の引数にそのまま乗る(定格が一括で入る) <sub>`placing a macro with a value set`</sub>
- 値セットを選ばずに置いたマクロは、保存時の値のまま入る <sub>`placing a macro with a value set`</sub>
- 選択範囲を⌘Cすると無名マクロとして覚え、⌘Vでそのまま配置モードに入る <sub>`Cmd+C / Cmd+V`</sub>
- 何も選択していない⌘C・何もコピーしていない⌘Vはキー入力を横取りしない <sub>`Cmd+C / Cmd+V`</sub>

### panelPlacement

- 盤枠ツールは矩形ドラッグで盤の外形を1つ作る (undo一発で消える)。 <sub>`panel drawing tools on a panel sheet`</sub>
- DINレールツールは水平ドラッグでレールを1本作る。 <sub>`panel drawing tools on a panel sheet`</sub>
- ダクトツールは矩形ドラッグでダクトを1つ作る。 <sub>`panel drawing tools on a panel sheet`</sub>
- 作図をやめる (Esc) と選択ツールへ戻り、コマンドは送られない。 <sub>`panel drawing tools on a panel sheet`</sub>
- 未配置部品を選ぶとフットプリントの配置モードに入る (ゴーストがカーソルに付く)。 <sub>`placing an unplaced part`</sub>
- クリックでフットプリントが確定し、レールの近くなら取付線へ吸い付く。 <sub>`placing an unplaced part`</sub>
- 配置中のRは向きを0度と90度で入れ替える (盤の描画はこの2つだけを持つ)。 <sub>`placing an unplaced part`</sub>
- 置いたあとは選択ツールへ戻る (同じ部品を2台置いてしまわない)。 <sub>`placing an unplaced part`</sub>
- 盤の要素 (フットプリント・レール・ダクト・盤枠) はクリックで選べる。 <sub>`placing an unplaced part`</sub>
- 置いたフットプリントをレールの近くへ動かすと、移動もレールへ吸い付く。 <sub>`placing an unplaced part`</sub>
- 盤レイアウトシートでは回路図のツール(配線・部品挿入)へ切り替わらず、理由をログに出す。 <sub>`tools that do not belong to the sheet`</sub>
- 回路図シートでは盤のツール(盤枠・レール・ダクト)へ切り替わらない。 <sub>`tools that do not belong to the sheet`</sub>
- 回路図シートでは未配置部品の配置も始まらない (置き場所が無い)。 <sub>`tools that do not belong to the sheet`</sub>
- 盤シートでも選択・移動・削除はこれまでどおり使える。 <sub>`tools that do not belong to the sheet`</sub>

### placeTools

- 配線の交差部分の近くをクリックすると、交差の点に接続点を置く <sub>`junction placement`</sub>
- 配線の上をクリックすると、配線の上のグリッドに合わせた点に接続点を置く <sub>`junction placement`</sub>
- グリッドから外れた高さの配線でも、接続点は配線の上に置く <sub>`junction placement`</sub>
- グリッドスナップが無効なら、クリックにいちばん近い配線上の点に置く <sub>`junction placement`</sub>
- 配線のない所には接続点を置かない <sub>`junction placement`</sub>
- すでに接続点がある位置には、重ねて置かない <sub>`junction placement`</sub>
- 表示していない配線には接続点を置かない <sub>`junction placement`</sub>
- 配線の端の近くをクリックすると、端の点にラベルを置く <sub>`net label placement`</sub>
- 端子の近くをクリックすると、端子の点にラベルを置く <sub>`net label placement`</sub>
- 配線も端子もない所にもラベルを置けるが、接続のないラベルとして扱う <sub>`net label placement`</sub>
- 接続されていない配線の交差部分には、両方がつながってしまうのでラベルを置かない <sub>`net label placement`</sub>
- 接続点のある交差部分には、ラベルを置ける <sub>`net label placement`</sub>
- 端子の上で配線が交わる所は、接続点がなくても端子でつながっているので、ラベルを置ける <sub>`net label placement`</sub>
- 配線を非表示にしていても、配線の上に置いたラベルは接続ありとして扱い、つながっていない交差には置かない <sub>`net label placement`</sub>
- すでにラベルがある位置をクリックすると、そのラベルを返す <sub>`net label placement`</sub>
- ラベルの文字の上をクリックすると、そのラベルを掴む。文字から離れた配線の上は掴まない <sub>`net label placement`</sub>
- 注記文字高を小さくしたシートでは、小さく描かれた文字の範囲だけでラベルを掴む <sub>`net label placement`</sub>
- 2本の配線が近いときは、クリックに近い方の配線を選ぶ <sub>`wire lookup`</sub>

### placeToolsController

- 配線の交差部分をクリックすると接続点を1回の編集で置き、ツールは続く <sub>`junction tool`</sub>
- 図面に反映する前に続けてクリックしても、接続点は重ならない <sub>`junction tool`</sub>
- 前の接続点が図面に反映される前でも、別の位置のクリックは接続点になる <sub>`junction tool`</sub>
- 非表示にした配線は、接続点のツールを選んだ時点で表示に戻る。ネットラベルと文字も同じ <sub>`junction tool`</sub>
- 配線のない所をクリックすると、何も置かずに理由を表示する <sub>`junction tool`</sub>
- 盤レイアウトシートでは、接続点、ネットラベル、文字のツールに切り替わらない <sub>`junction tool`</sub>
- Esc で選択ツールへ戻る <sub>`junction tool`</sub>
- 配線をクリックして名前を入力すると、前後の空白を除いたネットラベルを1回の編集で置き、続けて置ける <sub>`net label and text tools`</sub>
- 位置をクリックして文字を入力すると、文字高 3.5 mm の文字を1回の編集で置く <sub>`net label and text tools`</sub>
- 文字ツールで既存の文字をクリックすると、その文字の変更になる <sub>`net label and text tools`</sub>
- 選択ツールでは、ダブルクリックで文字とネットラベルを変更できる <sub>`net label and text tools`</sub>
- ツールを替えると、入力中の内容を確定してから替える <sub>`net label and text tools`</sub>
- 新しく引く配線は、現在の電線種別の線色と線径になり、最近使った電線に残る <sub>`current wire type`</sub>
- 配線から取得は、クリックした配線の線色と線径を設定して、元のツールへ戻る <sub>`current wire type`</sub>
- 接続点やほかの要素と重なる所でも、クリックした配線の線色と線径を取得する <sub>`current wire type`</sub>
- 配線を図面に反映できなかったときは、最近使った電線に残さない <sub>`current wire type`</sub>
- 配線を反映している間に線色を変えても、最近使った電線には引いた配線の線色が残る <sub>`current wire type`</sub>
- 配線のない所をクリックすると、設定を変えずに取得を続ける <sub>`current wire type`</sub>

### reference

- 部品が1つも無いプロジェクトでは1番から始まる <sub>`numbering the next reference designator`</sub>
- プロジェクトが開かれていないときは1番になる <sub>`numbering the next reference designator`</sub>
- 番号は全シートを通して続く <sub>`numbering the next reference designator`</sub>
- 配置案の比較用の複製シートは数えない <sub>`numbering the next reference designator`</sub>
- 頭の文字が同じだけの別の接頭辞は数えない <sub>`numbering the next reference designator`</sub>
- 欠番があっても最大の番号の次になる <sub>`numbering the next reference designator`</sub>
- K12Aのように後ろに文字が付く番号も数える <sub>`numbering the next reference designator`</sub>
- 番号の後に別の数字が続く記号や番号の無い記号は数えない <sub>`numbering the next reference designator`</sub>
- 部品以外の要素は数えない <sub>`numbering the next reference designator`</sub>

### selectionRules

- 表示クラスで非表示にした部品は、クリックしても選択されない <sub>`elements hidden by a display class`</sub>
- 非表示の部品の下にある、表示中の配線はクリックで選択できる <sub>`elements hidden by a display class`</sub>
- どの種類の要素も、属する表示クラスを非表示にするとクリックで選択できなくなる <sub>`elements hidden by a display class`</sub>
- 非表示にした盤の要素は、盤レイアウトシートでもクリックで選択できない <sub>`elements hidden by a display class`</sub>
- 範囲選択は、非表示の要素を選択に含めない <sub>`elements hidden by a display class`</sub>
- すべて選択 (Cmd+A / Ctrl+A) は、非表示の要素を選択に含めない <sub>`elements hidden by a display class`</sub>
- 選択中の要素の表示クラスを非表示にすると、その要素は選択から外れる <sub>`elements hidden by a display class`</sub>
- 選択中の要素を非表示にしてから Delete を押しても、非表示の要素は削除されない <sub>`elements hidden by a display class`</sub>
- 非表示の要素だけを選んでいた場合、非表示にしたあとの Delete は何も削除しない <sub>`elements hidden by a display class`</sub>
- 表示クラスを表示へ戻すと、また選択できる <sub>`elements hidden by a display class`</sub>
- 検索結果などからのジャンプ先が非表示の表示クラスなら、その表示クラスを表示へ戻して選択する <sub>`elements hidden by a display class`</sub>
- 寸法ツールで非表示の盤の部品の位置をクリックしても、その部品には結び付かない (クリックした点から測る) <sub>`elements hidden by a display class`</sub>
- 参照記号や線番のように要素を持たない表示クラスを非表示にしても、選択は変わらない <sub>`elements hidden by a display class`</sub>
- 図形を選んで R を押すと、図形が中心のまわりに90度回る (1回の編集) <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- 図形を選んで X を押すと左右に、Y を押すと上下に反転する <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- ハーネス境界とケーブルも、選んで R を押すと回る <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- 部品と図形を一緒に選んで回すと、両方が同じ中心のまわりに回り、元に戻す1回で戻る <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- フットプリントを選んで R を押すと、その場で0度と90度が入れ替わる <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- 盤の要素を複数選んで X を押すと、全体の中心で左右に反転する <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- DINレールは回転できないので、R を押しても変更されず、変更しなかった数をステータスバーに表示する <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- 回転できない要素だけを選んで R を押したときは、図面を変更しない <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- すべての要素を変換できたときは、変更しなかった数のメッセージを表示しない <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- マクロの配置中に X を押すと、左右に反転したマクロを置く <sub>`mirroring a macro while placing it`</sub>
- マクロの配置中に Y を押すと、上下に反転したマクロを置く (左右反転して180度回したもの) <sub>`mirroring a macro while placing it`</sub>
- X を2回押すと反転が解け、ライブラリのマクロとして置く <sub>`mirroring a macro while placing it`</sub>
- 反転したマクロでも、Tab で選んだバリアントと、選んだ値セットで置く <sub>`mirroring a macro while placing it`</sub>
- 貼り付け (Cmd+V / Ctrl+V) で置く要素も、X で反転できる <sub>`mirroring a macro while placing it`</sub>
- 別のマクロを配置し始めると、前の配置の反転は引き継がない <sub>`mirroring a macro while placing it`</sub>
- マクロを挿入できなかったときは、トーストで失敗を伝え、配置を続けられる <sub>`a macro that cannot be inserted`</sub>
- 理由が内部のエラーのときは、トーストには一般的な説明だけを表示する <sub>`a macro that cannot be inserted`</sub>
- マクロを挿入できたときは、トーストを表示しない <sub>`a macro that cannot be inserted`</sub>
- 配線ツールに入ると配線の案内を表示し、Esc で選択ツールへ戻ると基本の案内へ戻る <sub>`the status bar hint of a tool`</sub>
- 配線ツールから別のツールへ直接切り替えたときも、配線の案内は残らない <sub>`the status bar hint of a tool`</sub>
- ツールに入ったあとに画面が出した案内も、選択ツールへ戻ると消える <sub>`the status bar hint of a tool`</sub>
- マクロの配置を Esc でやめたときも、配置の案内は消える <sub>`the status bar hint of a tool`</sub>
- シートを切り替えてツールが選択ツールへ戻ったときも、案内は消える <sub>`the status bar hint of a tool`</sub>
- 選択ツールのまま出たメッセージは、選択ツールを選び直しても消えない <sub>`the status bar hint of a tool`</sub>
- 予約接点を置いて選択ツールへ戻ったときは、置いた結果のメッセージを表示する <sub>`the status bar hint of a tool`</sub>
- 起動時の案内に挙げるキー (W、Delete、Cmd+Z / Ctrl+Z、F) は、どれも実際に動作する <sub>`the status bar hint of a tool`</sub>
- トラックパッドのピンチ (ジェスチャイベント) は、指の位置を中心に拡大する <sub>`pinch zoom from WebKit gesture events`</sub>
- ジェスチャイベントが位置を持たないときは、カーソルの位置を中心に拡大する <sub>`pinch zoom from WebKit gesture events`</sub>

### shapePlacement

- 矩形ツールは1回のドラッグで矩形を1つ作る(undo一発で消える) <sub>`drawing shapes`</sub>
- 線ツールと円ツールも1回のドラッグで1つ作る(円は押した点が中心) <sub>`drawing shapes`</sub>
- クリックしただけ(ドラッグしていない)ときは何も作らない <sub>`drawing shapes`</sub>
- 折れ線はクリックを重ねて打ち、ダブルクリックで確定する <sub>`drawing shapes`</sub>
- 折れ線はEnterでも確定でき、点が1つだけなら何も作らずに捨てる <sub>`drawing shapes`</sub>
- 図形ツールは盤レイアウトシートでは使えない(回路図の作図要素なので) <sub>`drawing shapes`</sub>
- 図形は輪郭で掴む(塗りの下の配線を選びたいので、面の中では掴まない) <sub>`selecting shapes`</sub>
- 図形を移動すると全ての頂点が動く(move_entitiesコマンド1本) <sub>`selecting shapes`</sub>

### stripSplitPlacement

- クリックした位置に、分ける指定を1回のコマンドで送り、選択ツールに戻る <sub>`placing the new symbol of a split terminal strip`</sub>
- シートを切り替えても指定は続き、切り替えた先のシートに配置する <sub>`placing the new symbol of a split terminal strip`</sub>
- Escで中止すると、何も送らない <sub>`placing the new symbol of a split terminal strip`</sub>
- 配置を断られたら、理由を図面の上に通知して、位置の指定を続ける <sub>`placing the new symbol of a split terminal strip`</sub>

### titleBlockClick

- 選択ツールで表題欄の何もない場所をダブルクリックしたときだけ、シートのプロパティを開く <sub>`double click on the title block`</sub>
- 窓ズームの間と、図枠を表示していないときは開かない <sub>`double click on the title block`</sub>
- 表題欄に重なる文字とネットラベルの上では、その内容の編集を優先する <sub>`double click on the title block`</sub>

### wireFollowCases

- 画面で動かしたときの配線と定義線の形、接続が変わる回転・反転を断ることは、MCPやmadakeコマンドと同じになる <sub>`the same wire shapes on the screen and in commands`</sub>

### wireLegendPlacement

- 電線品番凡例ツールは、クリックした位置を表の左上にしてブロックを1つ置く (置いたらツールは選択へ戻る)。 <sub>`wire legend block on the canvas`</sub>
- 表の矩形の中をクリックすると凡例ブロックが選べ、外をクリックすると選べない。 <sub>`wire legend block on the canvas`</sub>
- 選んだ凡例ブロックはドラッグで動かせる (置き場所だけが動き、中身は動かした先のシートから導出し直される)。 <sub>`wire legend block on the canvas`</sub>

### wireRoute

- 0.01mm より近い2点は同じ場所とみなす <sub>`telling whether two points are the same place`</sub>
- 0.01mm 以上離れた2点は別の場所とみなす <sub>`telling whether two points are the same place`</sub>
- 横を先にすると、まず横へ進んでから縦に曲がって行き先へ届く <sub>`routing one L-shaped leg of a wire`</sub>
- 縦を先にすると、まず縦へ進んでから横に曲がって行き先へ届く <sub>`routing one L-shaped leg of a wire`</sub>
- 行き先が真横か真上にあれば、曲がり角なしでまっすぐ届く <sub>`routing one L-shaped leg of a wire`</sub>
- 始点と行き先が同じなら、何も足さない <sub>`routing one L-shaped leg of a wire`</sub>
- 行き先がグリッドから外れたピンでも、その位置ちょうどで終わる <sub>`routing one L-shaped leg of a wire`</sub>
- 同じ場所が続く点は1つにまとめる <sub>`tidying a wire polyline`</sub>
- まっすぐな線の途中にある点は取り除く <sub>`tidying a wire polyline`</sub>
- 曲がり角は残す <sub>`tidying a wire polyline`</sub>
- 行って戻る折り返しの点は残す <sub>`tidying a wire polyline`</sub>
- 始点へ戻る折り返しでも、折り返し点は残す <sub>`tidying a wire polyline`</sub>
- 点が無い、または1点だけのときはそのまま返す <sub>`tidying a wire polyline`</sub>
- 返す点はコピーで、元の点を書き換えない <sub>`tidying a wire polyline`</sub>
- 直交のときは、クリックした点の間を着く側の指定に従ったL字でつなぐ <sub>`building the wire from the clicked points`</sub>
- 直交でないときは、クリックした点の間をまっすぐつなぐ <sub>`building the wire from the clicked points`</sub>
- 同じ場所を2回クリックしても、点は増えない <sub>`building the wire from the clicked points`</sub>
- クリックが無ければ空、1回だけなら1点になる <sub>`building the wire from the clicked points`</sub>
- 線分の途中にある点は、線分の上にあると判定する <sub>`telling whether a point is on a line segment`</sub>
- 線分の両端も、線分の上にあると判定する <sub>`telling whether a point is on a line segment`</sub>
- 線分の延長上の点は、上にないと判定する <sub>`telling whether a point is on a line segment`</sub>
- 線分から 0.01mm 以上離れた点は、上にないと判定する <sub>`telling whether a point is on a line segment`</sub>
- 長さゼロの線分では、その点と同じ場所だけを上にあると判定する <sub>`telling whether a point is on a line segment`</sub>


## FreeCADアドオン (MadakeCAD Link)


### Link APIクライアント (Python)

- クライアントはローカルのMadakeCAD Link API(既定ポート9310)へ接続する。 <sub>`test_base_url_points_at_the_local_link_api`</sub>
- 接続確認とプロジェクトのスナップショットはJSONを解釈した辞書で返る。 <sub>`test_health_and_project_are_decoded_from_json`</sub>
- ネットリストと部品の要求は、シートid・検索語・カテゴリをクエリパラメータで渡す。 <sub>`test_netlist_and_parts_pass_their_filters_as_query_parameters`</sub>
- 接続の一覧をアプリから読み、一覧の無い以前のアプリではNoneを返して、アドオンは配線単位で動く。 <sub>`test_connections_are_read_and_an_older_app_without_them_gives_none`</sub>
- コマンドはJSON配列として送られ、コマンドごとにpatchが1つ返る(全ての書き込みがMadakeCADのCommandエンジンを通る)。 <sub>`test_commands_are_posted_as_a_json_array_and_return_one_patch_each`</sub>
- batch指定で送るとコマンド配列全体を1回の編集として実行させる(?batch=true)ので、パネルの1操作はMadakeCADでundo1回で戻る。 <sub>`test_a_batch_post_asks_madakecad_for_a_single_undo_step`</sub>
- 読み取り中に切れたストリーム(送信途中の終了・ソケットのリセット・無音)は、ポートと再接続の案内が入った文面で報告され、生のソケットエラーは出さない。 <sub>`test_errors_while_reading_the_event_stream_become_readable_link_errors`</sub>
- 接続拒否・HTTPエラー・不正なJSONはいずれも、原因が読める文面のLinkErrorになる。 <sub>`test_errors_are_reported_as_link_errors_with_a_readable_message`</sub>
- イベントストリームはpatchごとに("patch", {revision, ops})を返し、複数行のdataは結合し、keep-aliveのコメント行は読み飛ばす。 <sub>`test_events_yield_patches_from_the_sse_stream`</sub>
- イベント名の無い行は"message"イベントになり、dataは空行で確定し、末尾の空行が無いイベントも届く。 <sub>`test_parse_sse_defaults_the_event_name_and_dispatches_on_blank_lines`</sub>

### ライブ追従・設定

- patchは前回より新しいrevisionのときだけ受け入れられ、重複や古いpatchは無視される。 <sub>`test_only_newer_revisions_are_accepted`</sub>
- 表示中シートの要素が変わったとき、またはシートの追加・削除・改名やプロジェクト置換のときにパネルは再読込し、別シートの編集では再読込しない。 <sub>`test_refresh_is_needed_for_the_shown_sheet_and_structural_changes`</sub>
- MadakeCADでシートを並べ替えると、別のシートを表示中でもパネルを再読込し、シート一覧の順番をそろえる。 <sub>`test_reordering_sheets_reloads_whatever_sheet_is_shown`</sub>
- シートをまだ選んでいない間は、どの要素の変更でも再読込して最初の表示が最新になるようにする。 <sub>`test_with_no_sheet_shown_yet_any_entity_change_reloads`</sub>
- MadakeCAD側で3D対応付けを追加・置換・undoすると、シート表示中でもパネルを再読込するので、対応付け列・配置列に消えた対応付けが残らない。 <sub>`test_a_change_to_the_freecad_links_reloads_whatever_sheet_is_shown`</sub>
- opの範囲はsheet_idか持っているsheetのidで決まり、シートを示さないopはプロジェクト全体として常に再読込する(新しい全体opを取りこぼさない)。 <sub>`test_an_op_that_names_no_sheet_counts_as_project_wide`</sub>
- ポート設定は1〜65535の整数を保持し、それ以外(文字列・0・大きすぎる値)は既定の9310へ戻る。 <sub>`test_port_setting_accepts_valid_ports_and_falls_back_to_the_default`</sub>

### link_initgui

- FreeCADはInitGui.pyに自身のファイル名を渡さずに実行する。その場合もワークベンチは登録され、アイコンはアドオンのresourcesフォルダにあるファイルを指す。 <sub>`test_the_workbench_registers_when_freecad_runs_initgui_without_a_file_name`</sub>
- ワークベンチを最初に開くと、コマンドが1回だけ登録され、「MadakeCAD Link」のツールバーとメニューに並ぶ。 <sub>`test_opening_the_workbench_puts_its_commands_on_a_toolbar_and_a_menu`</sub>

### 部品対応付け・電線長書き戻し

- 複数のシンボルで描いたデバイスは1行になり、デバイスを鍵にして、コイルのシートと型番を表示する。 <sub>`test_part_rows_have_one_row_per_device`</sub>
- 接点が前のシートにあるタイマも、リレーと同じく、コイルのシートで表示する。 <sub>`test_the_row_of_a_timer_shows_its_coil`</sub>
- 参照記号が同じ2つの部品は、機能と位置を付けた名前で表示する。ほかの部品は図面の参照記号のまま表示する。 <sub>`test_parts_with_one_reference_are_told_apart_by_location`</sub>
- シンボルのidで保存した対応付けも、そのデバイスの行に表示する。 <sub>`test_an_old_link_by_symbol_id_resolves`</sub>
- デバイスの対応付けはどのシンボルからも引けるので、ネットから対応付けたオブジェクトにたどれる。 <sub>`test_every_symbol_of_a_linked_device_finds_the_link`</sub>
- デバイスの対応付けを外すと、以前の版がFreeCADのオブジェクトに書いたシンボルのidも削除する。 <sub>`test_untag_removes_old_symbol_ids_too`</sub>
- 部品リストはシンボルごとに1行(シート・参照記号順)で、型番の3Dモデルと対応付け済みのFreeCADオブジェクト名を持つ。 <sub>`test_part_rows_list_symbols_with_their_3d_model_and_linked_object`</sub>
- 配線リストは配線ごとに1行で、ネット/線番・現在の長さ・長さの出所・対応付け済みの経路オブジェクトを持つ。 <sub>`test_wire_rows_show_net_length_source_and_linked_route`</sub>
- STEP/IGES/BREPはシェイプとして挿入、.FCStdはドキュメントとして取り込み、それ以外は挿入できない。 <sub>`test_model_kind_recognises_shape_files_and_freecad_documents`</sub>
- 対応付けはentity id・FreeCADドキュメントのパス・オブジェクト名・同期時刻を持つset_mech_linkコマンドを送り、解除はremove_mech_linkを送る。 <sub>`test_link_commands_carry_the_entity_id_document_path_object_name_and_time`</sub>
- 対応付けをやり直しても、すでにFreeCADから同期済みの配置は保たれるので、モデルの挿入や再リンクで盤レイアウトの位置が捨てられない。 <sub>`test_relinking_keeps_the_placement_freecad_already_synced`</sub>
- 経路オブジェクトはmadake_idで配線と突き合わせ、長さはmmからm(1mm単位)へ換算し、配線でないオブジェクトは無視する。 <sub>`test_measured_route_lengths_are_converted_to_metres_and_matched_to_wires`</sub>
- 書き戻しはシートごとに1つのset_wire_lengthsコマンドで、各項目はm単位の長さと出所"freecad"を持つ(MadakeCADが手入力の上書きを警告できる)。 <sub>`test_write_back_is_one_command_per_sheet_with_the_freecad_source`</sub>
- 計測時に経路オブジェクトを配線の対応付けとして登録するが、すでに同じオブジェクトに対応付いている配線は登録し直さない。 <sub>`test_routes_are_linked_only_when_not_already_linked_to_that_object`</sub>
- 配線の経路オブジェクトを別のものに付け替えても、その配線に同期済みの配置は保たれるので、計測でFreeCADがマスタのジオメトリが消えない。 <sub>`test_relinking_a_route_to_another_object_keeps_its_synced_placement`</sub>
- 対応付けを解除すると、そのIDを持つFreeCADオブジェクトすべてからMadakeCADのIDが外れる。ほかの部品や配線のオブジェクトは変わらない。 <sub>`test_unlinking_removes_the_id_from_the_freecad_objects_of_that_entity_only`</sub>
- 経路の対応付けを解除したあとの計測では、その経路は対象外になる。長さは書き戻されず、配線に再び対応付けられることもない。 <sub>`test_an_unlinked_route_is_not_measured_or_linked_again`</sub>
- FreeCADがオブジェクトからプロパティを削除できない場合は、IDを空にする。この場合も次の計測の対象から外れる。 <sub>`test_an_object_whose_property_cannot_be_removed_gets_an_empty_id`</sub>
- IDを外せないオブジェクトが1つあっても、残りのオブジェクトのIDは外れる。外せなかったオブジェクトは名前で報告され、利用者が手作業で外せる。 <sub>`test_an_object_that_refuses_the_change_is_reported_and_the_others_are_still_cleared`</sub>
- 空のIDはどのオブジェクトにも一致しない。IDが空または無いオブジェクトは変更されない。 <sub>`test_unlinking_without_an_id_touches_nothing`</sub>
- 接続の鍵を持つ経路は、鍵ごとに長さを出所freecadで書き込む1つのコマンドになる。 <sub>`test_routes_tagged_with_a_connection_key_write_lengths_by_key`</sub>
- 接続がなくなった経路や、読み取れないタグの経路は、何も書き込まない。 <sub>`test_a_route_of_a_connection_that_no_longer_exists_is_left_out`</sub>

### プロジェクト概要・ネットリスト表示

- プロジェクト概要にはプロジェクト名・revisionと、シートごとのシンボル・配線などの件数が入る。 <sub>`test_summary_carries_name_revision_and_per_sheet_entity_counts`</sub>
- 空または欠けたスナップショットは、失敗せずにシート無しの無名プロジェクトとして要約される。 <sub>`test_an_empty_snapshot_summarizes_to_zero`</sub>
- ネットリストの各行には、ネット名・線番・ラベル・「K1:A1, TB1:3」形式のピン一覧・配線本数が並ぶ。 <sub>`test_rows_show_net_name_wire_number_label_pins_and_wire_count`</sub>
- 参照記号の無いシンボルのピンは「?:<ピン番号>」と表示され、行はそのまま読める。 <sub>`test_pins_without_a_designator_show_a_placeholder`</sub>
- 端子番号のあるピンは、シンボルのピン番号ではなく端子番号で並べる。 <sub>`test_pins_show_the_terminal_number`</sub>

### link_panel

- 経路の対応付けを解除すると、その経路の接続だけが外れ、開いている別のドキュメントの同じ名前の経路は変わらない。 <sub>`test_unlinking_a_route_leaves_a_route_of_the_same_name_in_another_document_alone`</sub>
- 新しいスタブは、既に経路がある配線には登録しない。前の経路の対応付けは残る。 <sub>`test_new_stubs_do_not_take_a_wire_that_another_route_is_linked_to`</sub>
- 対応付けた経路がドキュメントから削除されていれば、新しいスタブがその配線の経路になる。 <sub>`test_a_new_stub_replaces_the_link_of_a_route_that_was_deleted`</sub>
- MadakeCADから接続の一覧を読めないときは、長さを1つも書き込まず、理由を表示する。 <sub>`test_lengths_are_not_written_when_the_connections_cannot_be_read`</sub>
- ほかの長さは書き込み、MadakeCADに接続がない経路の名前を表示する。 <sub>`test_routes_without_a_connection_are_named_after_the_write_back`</sub>
- 接続の一覧がない以前のMadakeCADには、配線の経路の長さを書き込み、接続の経路の名前を表示する。 <sub>`test_an_older_madakecad_still_gets_the_lengths_of_wire_routes`</sub>
- 操作の結果は、パネルが概要を読み直してもステータス行に残り、次の操作か［Refresh］で消える。 <sub>`test_result_survives_the_live_refresh`</sub>

### 経路同期・ネットハイライト・配置

- 両端の部品が対応付け済みの配線には、一方の部品の配置から他方の配置へ向かう経路スタブが1本でき、配線idとネット名を持つ。 <sub>`test_a_wire_between_two_linked_parts_gets_one_stub_between_their_placements`</sub>
- 部品が対応付けられていないネットや、対応付け先のオブジェクトがFreeCADドキュメントに無いネットにはスタブができない。 <sub>`test_parts_without_a_link_or_not_in_the_document_produce_no_stub`</sub>
- 1ネットに対応付け済み部品が3つあると名前順に2区間の鎖になり、ネットの配線へ順に割り当てる。余った配線にはスタブを作らず、配線が足りなければ余った区間は捨てる。 <sub>`test_a_net_with_three_parts_is_chained_and_segments_follow_the_wire_ids`</sub>
- すでに経路オブジェクトのある配線は飛ばすので、スタブ生成を再実行しても重複しない。 <sub>`test_rerunning_skips_wires_that_already_have_a_route_object`</sub>
- 両端の部品が同じ位置にあるスタブは線にできないので、利用者へ報告する側へ分け、残りのスタブは作る。 <sub>`test_stubs_between_parts_at_the_same_position_are_reported_instead_of_drawn`</sub>
- 両端が1/1000mmより近ければ同じ点として扱い(FreeCADが線を作れない)、それより離れていれば線を作る。 <sub>`test_ends_a_thousandth_of_a_millimetre_apart_still_count_as_the_same_point`</sub>
- ネットのハイライトは、対応付け済み部品と経路の各オブジェクトを1回ずつ選び、未対応付けのピンは無視する。 <sub>`test_highlighting_a_net_selects_its_linked_parts_and_routes_once_each`</sub>
- 配置の同期はset_mech_linkで基点をmm(1µm単位)・回転を度で送り、既存の対応付け情報は保つ。 <sub>`test_placement_command_carries_the_base_in_mm_and_the_rotation_in_degrees`</sub>
- 配置の同期はドキュメントにある対応付け済みオブジェクトごとに1コマンド送り、保存済みの配置と同じものは飛ばす。 <sub>`test_sync_placements_writes_only_linked_objects_whose_placement_changed`</sub>
- Z軸まわりの回転は軸の向きの符号つきで度で保存し、別の軸に傾いた部品は盤の回転を持たないので、その角度として保存せず報告する。 <sub>`test_only_a_rotation_about_the_z_axis_is_stored_as_a_panel_rotation`</sub>
- 対応付け済みの部品どうしの接続ごとに、その接続のFromの部品からToの部品へのスタブが1本でき、接続の鍵を持つ。 <sub>`test_each_connection_between_linked_parts_gets_a_stub_between_its_own_two_parts`</sub>
- 渡り、対応付けの無い部品を含む接続、同じ部品の端子どうしの接続にはスタブを作らない。 <sub>`test_jumpers_unlinked_parts_and_one_part_connections_get_no_stub`</sub>
- 接続の鍵か、以前の版が付けた配線のidで経路がある接続には、新しいスタブを作らない。 <sub>`test_a_connection_with_a_route_is_not_given_another`</sub>

