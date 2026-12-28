# Detailed Specification

**日本語: [13-specification.ja.md](13-specification.ja.md)** | ← [Roadmap](12-roadmap.md)

> **Generated from the test suite — do not edit by hand.**
> Every clause below is enforced by an automated test; the test id is shown in gray.
> Regenerate with `python3 scripts/gen_spec.py` after changing tests.

This document is the living, always-verified specification of MadakeCAD:
if a behavior is listed here, a test proves it on every run of the suite.


**6783 specification clauses** across 6 areas.


## Core domain (madake-core)


### ac_calc_tests

- A project without an AC source is left alone. <sub>`a_dc_project_is_left_alone`</sub>
- The single-phase drop is 35.6 x length x current / (1000 x size), and passes within the limit. <sub>`single_phase_drop_within_the_limit`</sub>
- A drop above the project limit is reported. <sub>`single_phase_drop_over_the_limit`</sub>
- The three-phase drop is 30.8 x length x line current / (1000 x size) of the line voltage. <sub>`three_phase_drop_and_motor_current`</sub>
- The current from power is P / (V x pf) for single phase and P / (sqrt3 x V x pf) for three phase. <sub>`current_from_power_and_power_factor`</sub>
- A load without current or power, or with power but no power factor, is not judged. <sub>`missing_current_or_power_factor_is_not_judged`</sub>
- A motor with only its power is not judged: the power is its output and the efficiency is unknown. <sub>`a_motor_with_power_only_is_not_judged`</sub>
- Without a wire length the drop is not judged, while the current is still compared. <sub>`no_length_leaves_the_drop_unjudged`</sub>
- A load fed through two paths is not judged. <sub>`two_paths_are_not_judged`</sub>
- Currents on a shared conductor add up, per phase of a three-phase supply. <sub>`single_phase_loads_add_per_phase`</sub>
- A conductor above its ampacity times the reduction factor is reported. <sub>`ampacity_is_compared_with_the_sum`</sub>
- A current above a fuse, breaker or contact rating is reported, and a missing rating is not judged. <sub>`fuse_and_contact_ratings`</sub>
- With contacts as drawn, a load behind an open contact is not judged. <sub>`a_load_behind_an_open_contact_is_not_judged`</sub>
- The transformer primary carries the secondary load current reflected by the voltage ratio. <sub>`a_transformer_reflects_to_the_primary`</sub>
- Loads behind a transformer without its data are not judged and the transformer is named. <sub>`a_transformer_without_data_is_not_judged`</sub>
- A rectifier and a source without a readable voltage are named as not judged. <sub>`unknown_consumers_and_sources_are_named`</sub>
- A neutral used by loads of two phases leaves their drop unjudged. <sub>`a_shared_neutral_is_not_judged`</sub>
- The project verification reports an AC voltage drop and states the assumptions, without a solver. <sub>`the_verification_reports_the_ac_drop`</sub>
- The simulation of an AC-only project returns currents, wire ratios and drop, without a solver. <sub>`the_simulation_returns_the_ac_results`</sub>
- A primary fuse between the load current and the rated current of a transformer is neither passed nor called overloaded. <sub>`a_fuse_below_the_rated_current_of_a_light_transformer_is_not_judged`</sub>
- A secondary load above the rated capacity is reported with its volt-amperes. <sub>`an_overloaded_transformer_is_reported`</sub>
- The loads of a transformer whose primary is behind an open contact have no current. <sub>`a_transformer_behind_an_open_contact_feeds_nothing`</sub>
- A chain of transformers whose first primary voltage differs from the circuit leaves the last loads unjudged too. <sub>`a_wrong_primary_voltage_reaches_the_second_transformer`</sub>
- The neutral pole of a breaker used by several phases is not judged, because its current is not the sum of the magnitudes. <sub>`a_neutral_breaker_is_not_charged_with_the_sum`</sub>
- A forward and a reverse contactor are not closed together, so the motor and the other loads on the supply are judged. <sub>`a_reversing_circuit_is_calculated_one_contactor_at_a_time`</sub>
- Phases joined by the drawing itself are named as the reason, instead of a current. <sub>`a_drawn_short_between_phases_is_the_reason`</sub>
- Loads on both sides of a changeover contact are judged, and the common wire carries only the larger one. <sub>`both_sides_of_a_changeover_are_judged`</sub>
- With one load missing its current, the drop of the others is not shown as a value. <sub>`a_drop_from_an_incomplete_sum_is_not_shown`</sub>
- A connector leaves its supply incomplete, because loads on the mated side are not added. <sub>`a_connector_leaves_the_sum_incomplete`</sub>
- A rated voltage is met by a range that contains the circuit voltage, by one of several listed values, or by the same value. <sub>`rated_voltages_may_be_ranges_or_lists`</sub>
- A load with a rated current on another voltage keeps its current, and the difference is told. <sub>`a_rated_current_on_another_voltage_is_told`</sub>
- Volt-amperes in the power field and a power factor above one are refused with their own reasons. <sub>`volt_amperes_and_a_power_factor_above_one_are_refused`</sub>
- When no AC load can be calculated, the verification and the simulation are not called calculated. <sub>`a_supply_that_cannot_be_read_is_never_called_calculated`</sub>
- A load judged by its power is not also told to have no current. <sub>`a_load_judged_by_power_is_not_called_excluded`</sub>
- The DC result of a power supply with an AC input stays in the result table. <sub>`the_dc_result_of_a_converter_is_kept`</sub>
- The reduced ampacity is shown without a rounding tail. <sub>`a_reduced_ampacity_has_no_tail`</sub>
- Loads on two sheets joined by net labels add up on the wire of the source sheet. <sub>`a_load_on_another_sheet_is_added`</sub>
- Two wires in parallel are not judged: the current is neither doubled nor halved. <sub>`parallel_wires_are_not_judged`</sub>
- The time to calculate a project of 48 sheets with a supply, reversing contactors and loads is printed (run by hand). <sub>`the_time_to_calculate_48_sheets_is_printed`</sub>
- In a drawing with both DC and AC, a fuse without a rating on the AC circuit is reported once. <sub>`an_ac_fuse_without_a_rating_is_reported_once`</sub>
- Every core of a cable is compared with the ampacity of its own size, and the finding names the cable and the core. <sub>`each_core_is_compared_by_its_own_size`</sub>
- The voltage drop through a cable uses the size of each core. <sub>`the_drop_uses_the_size_of_each_core`</sub>

### autosave

- The summary counts the sheets, the placed parts and the wires of every sheet. <sub>`summary_counts_sheets_parts_and_wires`</sub>
- The information written with an autosave records the version of the application that wrote it. <sub>`the_autosave_information_records_the_application_version`</sub>
- Autosaving keeps the drawing in the recovery folder and leaves the project file as it was. <sub>`autosave_does_not_touch_the_project_file`</sub>
- Autosaving the same drawing again during one run replaces the older content instead of adding an entry. <sub>`a_newer_autosave_replaces_the_older_one`</sub>
- An autosave left over from an earlier run stays as it was when the same file is autosaved again. <sub>`a_leftover_of_an_earlier_run_is_not_overwritten`</sub>
- A drawing that was never saved gets a new entry for each run and for each drawing that replaces it, with no last-saved information. <sub>`an_unsaved_drawing_is_kept_per_run_and_drawing`</sub>
- Nothing is autosaved while the window has not caught up with the drawing, and a replaced drawing counts as another one. <sub>`a_window_that_is_behind_gets_no_snapshot`</sub>
- Autosaves of another MadakeCAD that is still running are not offered; once it has ended, they are. <sub>`autosaves_of_a_running_app_are_hidden_until_it_ends`</sub>
- The marker file of an app that ended long ago is cleaned up, while the one of a running app stays. <sub>`old_markers_are_cleaned_up`</sub>
- An entry whose original file was removed is still listed and can be loaded. <sub>`a_missing_original_file_does_not_hide_the_entry`</sub>
- A broken recovery file is listed as unreadable and loading it is an error. <sub>`a_broken_recovery_file_is_listed_as_unreadable`</sub>
- An entry that lost its information file is still listed, as a drawing with no original file. <sub>`a_missing_information_file_keeps_the_entry`</sub>
- Discarding removes the entry, and discarding it again is not an error. <sub>`discard_removes_the_entry`</sub>
- An id that points outside the recovery folder is rejected. <sub>`an_id_outside_the_folder_is_rejected`</sub>
- With no recovery folder yet, the list is empty. <sub>`no_folder_means_no_entries`</sub>
- The restore choices for a file are the file itself, the previous save and the autosave, each loadable. <sub>`backup_choices_are_current_previous_and_autosave`</sub>
- When several autosaves of one file are left, the restore choices show only the newest one. <sub>`the_newest_autosave_of_a_file_is_offered`</sub>
- A file saved only once offers no previous save and no autosave. <sub>`a_file_saved_once_has_only_the_current_choice`</sub>
- A broken previous save is offered as unreadable. <sub>`a_broken_previous_save_is_marked_unreadable`</sub>

### block

- A block's export name follows its drawn shape only (pins and picture): whitespace in the table does not matter, a different name, pin, connector or size does, and the template keeps the name `block`. <sub>`block_export_id_follows_the_drawn_shape_only`</sub>
- One block's export name is pinned to a literal, so a change to the shape key or its serialisation (which would orphan blocks in files written earlier) fails here. <sub>`block_export_id_is_stable_for_a_known_shape`</sub>
- A block symbol puts its named pins on both sides of a box, 5 mm apart and centred on the 2.5 mm grid, each pointing outwards. <sub>`block_pins_sit_on_both_sides_five_millimetres_apart`</sub>
- Pin numbers are drawn outside the outline next to the lead, and pin names inside it. <sub>`pin_numbers_are_drawn_outside_and_pin_names_inside`</sub>
- The box grows automatically with the number of pins and the length of the pin names, always in 5 mm steps. <sub>`auto_size_grows_with_pin_count_and_name_length`</sub>
- A block with no pin table at all is still a valid, minimum-sized empty box. <sub>`a_block_without_a_pin_table_is_an_empty_box`</sub>
- Top and bottom pins run left to right, and their captions stay inside the box because text cannot be drawn sideways. <sub>`top_and_bottom_pins_run_left_to_right`</sub>
- An explicit size is rounded up to the 5 mm step so the outline keeps sitting on the grid. <sub>`an_explicit_size_is_rounded_up_to_the_grid`</sub>
- Two pins with the same number on one side, or a pin with an empty number, are rejected instead of silently drawn. <sub>`duplicate_or_empty_pin_numbers_are_rejected`</sub>
- A pin number may appear once on the left and once on the right, or once on the top and once on the bottom; each side gets its own pin. <sub>`a_pin_number_may_be_on_two_opposite_sides`</sub>
- The same pin number twice on one side, on two neighbouring sides, or three times is still refused. <sub>`a_pin_number_on_the_same_side_neighbouring_sides_or_three_times_is_refused`</sub>
- Both sides of a feed-through pin must have the same name once spaces are trimmed; two empty names are the same. <sub>`both_sides_of_a_feedthrough_pin_need_the_same_name`</sub>
- A feed-through pin cannot carry contacts or a connector picture on either side. <sub>`a_feedthrough_pin_cannot_have_contacts_or_a_connector`</sub>
- A fine-pitch block with numbers inside accepts a feed-through pair and keeps all four pins on the 2.5 mm grid. <sub>`a_fine_block_with_numbers_inside_accepts_feedthrough_pins`</sub>
- With numbers inside, a feed-through pair on one line draws its number once, centred between the left and right edges at the pins' height, so the block fits in 5 mm. <sub>`an_inside_feedthrough_pair_draws_its_number_once_at_the_centre`</sub>
- A top and bottom pair with numbers inside draws its number once at the vertical centre, above the pin's column. <sub>`an_inside_top_bottom_pair_draws_its_number_once_at_the_vertical_centre`</sub>
- With numbers inside, a feed-through pair is drawn once only when the sides that cross its line have no pins; otherwise every pin keeps its own number and no two numbers share a place. <sub>`an_inside_feedthrough_pair_keeps_both_numbers_when_a_crossing_side_has_pins`</sub>
- With numbers outside, a feed-through pair draws a number on each side's lead as before: four numbers for two pairs. <sub>`an_outside_feedthrough_pair_draws_a_number_on_each_side`</sub>
- A size too small for the pins is rejected, and so is a pin table that is not valid JSON or uses an unknown side. <sub>`a_size_too_small_or_a_malformed_pin_table_is_rejected`</sub>
- A block cannot exceed the pin limit, so a runaway pin table fails loudly. <sub>`too_many_pins_are_rejected`</sub>
- The attribute slots (tag, part number, function, rating) stack at the centre of the box. <sub>`attribute_slots_stack_at_the_centre_of_the_box`</sub>
- Rotating or mirroring a block moves its pins with the body but never renumbers them. <sub>`rotating_or_mirroring_keeps_the_pin_numbers`</sub>
- A block pin may list contacts; they reach the pin definition in order, trimmed, and a pin without contacts has none. <sub>`contacts_are_trimmed`</sub>
- Contacts that are empty, repeated on one pin, alone (one conductor is a plain pin) or more than 32 are refused with the pin number in the message. <sub>`bad_contacts_are_refused`</sub>
- A pin may name its physical connector, also together with contacts, and null means no connector; an unknown kind is refused as invalid JSON. <sub>`a_connector_kind_is_read_and_an_unknown_one_is_refused`</sub>
- A connector name (connector_ref) must not be blank, needs a screw or JST connector and is refused on any other kind, with the pin number in the message. <sub>`a_bad_connector_ref_is_refused`</sub>
- One connector name may not be used by two separate connectors: on two sides, split by another pin, or with two different kinds. <sub>`a_connector_ref_used_by_two_groups_is_refused`</sub>
- Unnamed connectors may repeat anywhere, and a named connector may run over several neighbouring pins. <sub>`unnamed_connectors_may_repeat`</sub>
- Every connector kind on every side, and the AOGU hub and amplifier, are drawn exactly as recorded in the golden file that the TypeScript twin is also checked against (rewrite it with MADAKE_UPDATE_GOLDEN=1). <sub>`connector_blocks_match_the_shared_golden_file`</sub>
- A pin with a connector reaches 5 mm out of the box: its lead starts at the outer end of the picture, its number sits 0.25 mm beyond the picture above the lead, and its name starts 3 mm inside; a plain pin in the same block is drawn as before. <sub>`a_connector_pin_reaches_five_millimetres_out`</sub>
- On the top and bottom sides a connector pin's number moves outside the box, right of the lead beyond the picture, while its name stays inside like a plain pin's. <sub>`top_and_bottom_connector_numbers_sit_beside_the_lead`</sub>
- A block without connectors keeps its single outline rectangle, while a block with connectors draws the outline as lines with a gap exactly where each picture crosses the edge. <sub>`the_outline_has_gaps_exactly_at_the_pictures`</sub>
- The automatic outline grows by 1.5 mm on each side that has a connector, because the names there start 3 mm inside instead of 1.5 mm. <sub>`the_outline_makes_room_for_connector_bodies`</sub>
- Group names are drawn where nothing else is: between the middle pins of a 2- or 3-pin group, after the pin name for a 1-pin group, 7 mm inside on the top; JST prints its series and an unnamed screw block prints nothing. <sub>`group_labels_sit_in_the_free_places`</sub>
- The automatic outline also makes room for group names: a name wider than the pin names widens the box, and a top side that prints a group name keeps 10 mm inside the box. <sub>`the_outline_makes_room_for_group_names`</sub>
- Regression test for Tasks 5-6 (already passes): with connectors of every kind, plain pins, pin numbers of one to four characters, names and group names, no two texts overlap and no text covers a picture, a lead or the box outline (the AOGU hub and amplifier included). <sub>`connector_texts_never_overlap`</sub>
- With group names on both the left and the right, the box is wide enough that the two names, which share a row, keep the text gap between them (the 20 x 20 mm size of block 44 used to put them on top of each other). <sub>`group_names_on_both_sides_keep_the_text_gap`</sub>
- A box whose group names are on one side only, or whose names already fit, keeps the size it was given. <sub>`one_sided_group_names_keep_the_given_size`</sub>
- The reference and value captions sit above, and the function label below, everything the block draws: lead ends, pin numbers (whole text boxes, also when the block is rotated), connector pictures and group names. <sub>`captions_clear_everything_the_pins_draw`</sub>
- The captions of an auto-sized block that has no top pins stay exactly where they were (the top of the box plus the usual gaps). <sub>`captions_of_an_auto_sized_block_without_top_pins_do_not_move`</sub>
- A block sized to its minimum height has the number of its first side pin poking 0.5 mm above the box top, so its captions move up 0.5 mm to clear that number even without top pins. <sub>`captions_of_a_minimum_height_block_clear_the_side_pin_numbers`</sub>
- The corner placement follows an explicit table for a block with one top pin and one left pin: the corner is used exactly when the top or the left side is drawn on top. <sub>`corner_placement_follows_the_rotation_table`</sub>
- A hand-built drawing above-left of the box corner pushes the corner captions up until their text boxes end above it. <sub>`corner_captions_rise_above_a_drawing_at_the_corner`</sub>
- A block with pins on its drawn top side puts its reference and value right-aligned at the box's top-left corner (1.0 mm left of the left edge, text boxes ending at least 1.0 mm above the top edge) without overlapping anything the block draws; other blocks keep the centred caption. <sub>`captions_of_a_block_with_top_pins_sit_at_the_top_left_corner`</sub>
- On a 2.5 mm block with a top pin and an odd-multiple width and height, the corner caption sits 1.0 mm left of the drawn left edge and starts from the drawn top edge, where the outline was moved onto the grid. <sub>`corner_captions_of_a_fine_block_follow_the_shifted_outline`</sub>
- A 2.5 mm block without top pins whose width and height are odd multiples of 2.5 mm has its captions centred on the drawn outline, after rotation and mirroring, not on the placement point; a 5 mm block keeps them exactly on the placement point. <sub>`centred_captions_of_a_fine_block_follow_the_shifted_outline`</sub>
- The import warning for a block that cannot be read speaks of the block's attributes in general, because the unreadable value can be the pitch or the number position as well as the pin table, and says a sample box was used. <sub>`the_unreadable_block_warning_names_the_attributes`</sub>
- Only blocks move their captions: a plain symbol keeps the centred caption above its top edge. <sub>`captions_of_a_plain_symbol_keep_the_centred_anchor`</sub>
- A block without the pitch and number attributes is a 5 mm block with numbers outside, as before. <sub>`a_block_without_the_new_attributes_is_coarse_with_numbers_outside`</sub>
- block_pitch accepts only "5" and "2.5", and block_numbers only "outside" and "inside"; anything else is refused with the attribute name in the message. <sub>`unknown_pitch_and_number_values_are_refused`</sub>
- On a 2.5 mm block a side with n pins needs (n + 1) x 2.5 mm, at least 5 mm; a smaller block_size is refused and the message names the needed size. <sub>`a_fine_block_size_must_hold_its_pins`</sub>
- A 2.5 mm block_size that is not a multiple of 2.5 mm is first rounded up and then checked: 5 x 6 mm with three left pins becomes 5 x 7.5 mm, which is refused because it needs 5 x 10 mm. <sub>`a_fine_block_size_is_rounded_before_it_is_checked`</sub>
- After a block with numbers inside is widened, the numbers of the left and right side keep at least 1.0 mm between them, for numbers of every length on both pitches. <sub>`widened_inside_numbers_keep_a_gap_between_left_and_right`</sub>
- On a 2.5 mm block block_size is rounded up to the next 2.5 mm; on a 5 mm block it is still rounded up to 5 mm. <sub>`block_size_is_rounded_up_to_the_step_of_the_pitch`</sub>
- A 2.5 mm block refuses a pin with a connector picture, naming the pin. <sub>`a_fine_block_refuses_connector_pictures`</sub>
- A block with numbers inside refuses a pin with a connector picture, on a 5 mm block too, naming the pin. <sub>`a_block_with_numbers_inside_refuses_connector_pictures`</sub>
- Without block_size a 2.5 mm block with pin numbers inside is as small as its pins allow: one pin gives 5 x 5 mm, two pins on the left give 5 x 7.5 mm. <sub>`a_fine_block_sizes_itself_to_its_pins`</sub>
- The outline and the pins of a 2.5 mm block follow the table of the design: a height that is an odd multiple of 2.5 mm moves the outline down by 1.25 mm, and a row of pins that would miss the grid moves down by 1.25 mm. <sub>`a_fine_block_shifts_its_outline_and_rows_onto_the_grid`</sub>
- Every pin and every outline edge of a 2.5 mm block is on the 2.5 mm grid, for every size from 5 to 20 mm and every pin count that fits, on all four sides, also when the two opposite sides have different pin counts, and every pin is at least 2.5 mm from both ends of its side. <sub>`every_fine_block_is_on_the_grid`</sub>
- With numbers inside, the number of a left or right pin is drawn inside the outline next to its edge at the height of the pin, and pin names are not drawn. <sub>`numbers_inside_are_drawn_inside_and_names_are_not_drawn`</sub>
- A 5 mm wide block with long numbers inside on both sides is widened until the numbers fit, and its pins stay on the grid. <sub>`a_narrow_block_with_numbers_inside_is_widened`</sub>
- Numbers inside also work on a 5 mm block, whose pins stay where they were. <sub>`numbers_inside_work_on_a_coarse_block_without_moving_pins`</sub>
- A 2.5 mm block and a 5 mm block with the same pins get different export names, and the sample block keeps the name "block". <sub>`fine_and_coarse_blocks_get_different_export_ids`</sub>
- The 2.5 mm blocks and the blocks with numbers inside are drawn exactly as recorded in the golden file that the TypeScript twin is also checked against (rewrite it with MADAKE_UPDATE_GOLDEN=1). <sub>`fine_blocks_match_the_shared_golden_file`</sub>
- block_caption accepts only "above" and "inside"; a block without it writes its caption above, as before. <sub>`block_caption_accepts_only_above_and_inside`</sub>
- block_caption does not change what the block itself draws: outline, pins and numbers are the same with and without it. <sub>`block_caption_does_not_change_the_drawn_block`</sub>
- A block's caption place survives being imported back from an exported file: the importer keeps block_caption with the pin table. <sub>`imported_block_attrs_keep_the_caption_place`</sub>
- When a left/right feed-through pair is not merged because the top side has a pin, the box is wide enough for both numbers: with four-character numbers it is as wide as the same block without the feed-through rule. <sub>`an_unmerged_feedthrough_pair_gets_room_for_both_numbers`</sub>
- A block with block_leads "none" puts its pins on the outline itself and draws no lead lines, so a wire runs straight to the box; the outline and the numbers are the same as with leads. <sub>`a_leadless_block_puts_its_pins_on_the_outline`</sub>
- block_leads accepts only "lead" and "none", and "none" is refused unless the numbers are drawn inside (a number outside sits on the lead). <sub>`block_leads_accepts_lead_and_none_and_needs_numbers_inside`</sub>
- A pin with no number is keyed by its name (get_pins, netlist and connect_pins use that key), and nothing is printed outside the box for it; the name stays inside. <sub>`a_pin_without_a_number_is_keyed_by_its_name`</sub>
- A block whose pins all lack numbers is valid: every pin is keyed by its name and no number text is drawn at all. <sub>`a_block_of_only_unnumbered_pins_is_valid`</sub>
- Two pins without a number that share a name are refused, and so is an unnumbered pin whose name is another pin's number; a pin with neither number nor name is refused as before. <sub>`unnumbered_pins_need_unique_names`</sub>
- An unnumbered pin's name must be unique in the whole block: a numbered pin with the same name (on any side, in either order) is refused, while numbered pins may still share a name with each other. <sub>`an_unnumbered_pin_may_not_share_its_name_with_a_numbered_pin`</sub>
- With the numbers drawn inside, an unnumbered pin shows its name where the number would be (the name is its only identity). <sub>`an_unnumbered_pin_shows_its_name_when_numbers_are_inside`</sub>
- A gap entry leaves that many pin positions empty on its side: the pins around it sit that many rows apart, and the gap itself has no pin. <sub>`a_gap_row_leaves_pin_positions_empty`</sub>
- The box grows to hold the gap rows too, so a block with a gap is taller than the same pins without it. <sub>`a_gap_row_counts_toward_the_height_of_the_box`</sub>
- Pins stay on the grid of the block's pitch when a gap sits between them, for both pitches. <sub>`pins_around_a_gap_stay_on_the_pitch_grid`</sub>
- A gap is 1 to 20 rows, stands alone in its entry, and the whole block may not exceed the row limit. <sub>`a_gap_row_is_one_to_twenty_and_stands_alone`</sub>
- A caption entry takes one row on its side and prints its text inside the box on that row, bold and left aligned on the left side; it has no pin. <sub>`a_caption_row_prints_bold_text_on_its_row_without_a_pin`</sub>
- A caption on the right side is right aligned; on the top side it sits on the column at the name row; a blank caption is refused. <sub>`captions_align_to_their_side_and_must_not_be_blank`</sub>
- Captions and gaps do not count as pins: the pin limit is about pins only, and a caption's width is kept apart from the opposite side's names. <sub>`captions_and_gaps_are_not_pins_but_their_width_is_kept`</sub>
- block_pin_text sets the height of pin names, captions and numbers; the box grows so names do not meet the opposite side, and the default is today's 2 mm. <sub>`block_pin_text_scales_the_texts_and_widens_the_box`</sub>
- block_pin_text accepts 1.5 to 5.0 mm only, and refuses anything else with the attribute name. <sub>`block_pin_text_accepts_only_one_and_a_half_to_five_millimetres`</sub>
- Texts keep their size with a manual block size too: a bigger text widens a manual width that would let names meet, and a block that does not use the attribute is unchanged. <sub>`block_pin_text_widens_a_manual_width_only_when_set`</sub>
- Bold text is part of the drawn shape: a caption row changes a block's export name, and the old unbold shapes keep theirs. <sub>`a_caption_row_changes_the_export_name_of_the_shape`</sub>
- Importing a block back from KiCad or DXF keeps block_pin_text with the pin table. <sub>`importing_a_block_keeps_block_pin_text`</sub>

### cable

- Placing a cable assigns the wires its definition line crosses as cores 1, 2, 3 in order from the line's start, each with the wire's colour; one undo removes the cable. <sub>`placing_a_cable_assigns_the_crossed_wires_as_cores_in_order`</sub>
- A cable placed with no core count takes as many cores as wires it crosses; wires the line does not reach are left out. <sub>`a_cable_without_a_core_count_takes_the_number_of_crossed_wires`</sub>
- The label next to a cable reads designator, part number, cores times gauge and length. <sub>`the_cable_label_reads_designator_part_cores_gauge_and_length`</sub>
- Assigning more wires than the cable has cores is an ERC error naming the cable. <sub>`more_assigned_wires_than_cores_is_an_erc_error`</sub>
- In the BOM, cables are counted per part number: by total length when every cable has a length, otherwise by the number of cables; a cable without a part number is left out. <sub>`the_bom_counts_cables_per_part_number`</sub>
- The printed sheet draws the cable's definition line, the shield ellipse when it has a shield, and the label. <sub>`the_printed_sheet_draws_the_definition_line_shield_and_label`</sub>
- A cable whose definition line does not have two points or that has no cores is refused; a core whose wire is not on the sheet (deleted earlier) is accepted and left to ERC, so undoing a cable deletion never fails. <sub>`a_malformed_cable_is_refused`</sub>
- A definition-line cable whose core wire was deleted still renders in the netlist, ERC, cable list, wire list, BOM and printed sheet without panicking; it can be renamed, and deleting it then undoing twice brings back both the cable and the wire. <sub>`a_definition_cable_whose_wire_is_gone_still_works`</sub>
- A run cable is refused when a core lacks an end, reuses a wire or a pin, points a wire end at a part or a pin end at a wire, still uses the definition-line field, or the run has fewer than two points; a definition-line cable with core ends is refused too. An end whose wire, part or pin is not on the sheet is accepted (ERC reports it). <sub>`a_run_cable_is_checked_when_placed`</sub>
- Two cores of a run cable with the same name (after trimming spaces) are refused when placed, naming the duplicate. <sub>`a_run_cable_with_duplicate_core_names_is_refused`</sub>
- Deleting one breakout wire, then the cable as a separate edit, then undoing twice brings back the cable and the wire; redo deletes them again. <sub>`deleting_a_breakout_wire_then_the_cable_can_be_undone`</sub>
- Deleting the part a run cable lands on, then the cable as a separate edit, then undoing twice brings back both; redo deletes them again. <sub>`deleting_the_landing_part_then_the_cable_can_be_undone`</sub>
- A run cable whose breakout wire was deleted can still be updated (renamed); ERC keeps reporting the missing core. <sub>`a_run_cable_whose_wire_is_gone_can_be_updated`</sub>
- Deleting a run cable together with its breakout wires and the part it lands on, then undoing, brings all of them back, and redo deletes them again (the cable is restored after what it points at). <sub>`deleting_a_run_cable_with_its_wires_can_be_undone`</sub>
- The LTE harness drawn with a single-line run passes ERC: no short, no unconnected plug pin, no dangling breakout wire and no cable finding. <sub>`the_lte_harness_passes_erc`</sub>
- Two cores of one cable that end up in the same net are an ERC error naming the cable and both cores, for a run cable and for a definition-line cable alike. <sub>`two_cores_in_one_net_is_a_short`</sub>
- A run-cable core whose wire or part has been deleted is an ERC error naming the cores. <sub>`a_core_whose_target_is_gone_is_unassigned`</sub>
- A single-line run whose end is far from the part its cores land on is warned about; one that touches the part is not. <sub>`a_run_end_away_from_its_part_is_warned`</sub>
- The breakout ends of a run cable's wires are not dangling; without the cable they would be. <sub>`breakout_ends_are_not_dangling`</sub>
- A run cable with more cores than its core count is the same core-overflow error as a definition-line cable. <sub>`a_run_cable_with_too_many_cores_overflows`</sub>
- A run-cable core with both ends unassigned is reported as unassigned, with no extra floating-net or short finding. <sub>`a_core_with_both_ends_unassigned_is_only_unassigned`</sub>
- The cable list names the devices at each end of a single-line cable (the board its breakout wires go to, the plug its run lands on) and counts the cores that have both ends as used. <sub>`the_cable_list_shows_the_ends_of_a_run_cable`</sub>
- The printed sheet draws a single-line cable as a thick line with a slash, a bar across the plug pins it lands on, fan lines to the breakout wires with the core names, and the cable label. <sub>`the_printed_sheet_draws_a_run_cable`</sub>
- Several cores may land on one port pin as long as each names a different contact; two cores on the same contact are refused. <sub>`cores_on_one_port_pin_need_different_contacts`</sub>
- A core end without a contact is written without a "contact" key, so files without ports do not change. <sub>`a_pin_end_without_contact_has_no_contact_key`</sub>
- A cable on a layout-comparison copy of a sheet is not counted again in the cable list or in the parts list. <sub>`a_layout_copy_does_not_double_the_cables`</sub>
- Cable numbers are listed in numeric order, so W2 comes before W10, both in the cable list and in the parts list. <sub>`cable_references_are_listed_in_numeric_order`</sub>
- Two cores landing on terminals that are joined only by a terminal block jumper are not reported as a short. <sub>`cores_joined_only_by_a_terminal_jumper_are_not_a_short`</sub>
- Two cores tied together by a wire are still reported as a short even when a terminal block jumper is present. <sub>`cores_joined_by_a_wire_are_a_short_even_with_a_jumper`</sub>

### cable_cross

- Cores between USB ports on two sheets join contact by contact, by the contact they name or by their own name. <sub>`port_contacts_join_one_by_one_across_sheets`</sub>
- A core whose contact on the other sheet cannot be decided is reported with the reason, and joins nothing. <sub>`an_undecided_contact_on_another_sheet_is_reported`</sub>
- The wire numbers see a port as one conductor on both sides of the cores. <sub>`numbering_joins_whole_ports`</sub>

### cable_run

- Planning the LTE harness draws one wire per core from the board pins to a breakout 10 mm out, runs one line from there to the plug, and maps the cores to the pins in pin order; the result is four nets. <sub>`plans_the_lte_harness`</sub>
- Two connectors joined end to end by one line (3.5 mm AUX) get a run between their pin columns and no wires. <sub>`plans_a_single_line_between_two_connectors`</sub>
- Pins may be given by name as well as number, and a side whose pin count differs from the core count is refused, naming the side and both counts. <sub>`pins_by_name_and_a_count_mismatch`</sub>
- Planning a cable with two cores of the same name (after trimming spaces) is refused, naming the duplicate. <sub>`duplicate_core_names_are_refused`</sub>
- A single line landing on a through terminal block maps each core to one terminal number, using the left connection points unless "#2" picks the right ones. <sub>`a_single_line_on_a_through_terminal_block`</sub>
- A breakout placed behind the pins, or whose wire ends would land on another wire, is refused with a hint to move breakout_at. <sub>`a_bad_breakout_is_refused`</sub>
- With labels on one side every core gets a 10 mm breakout wire running straight away from the run and ending in a net label of that name; the core ends are those wires, and a second sheet carrying the same labels joins each core to its pins in the project netlist. <sub>`breakout_wires_end_at_net_labels`</sub>
- Labels with a single line, a wrong label count, labels together with pins, and labels without breakout_at are each refused with a Japanese message. <sub>`bad_label_sides_are_refused`</sub>
- Breakout wires get no gauge and no colour of their own (the colour stays on the cable core), so they carry no wire note, while the wire list still shows each core's colour. <sub>`breakout_wires_carry_no_note`</sub>
- When the label wires run vertically the labels sit side by side, so the core pitch grows to the widest label plus a gap and no two labels overlap; the run direction follows the first via point. <sub>`side_by_side_labels_do_not_overlap_and_via_sets_the_direction`</sub>
- Two labels with the same name (after trimming) on one side are refused naming the duplicate. <sub>`duplicate_label_names_are_refused`</sub>
- A side may land on one port pin: cores named like the contacts map by name, the line ends at the pin with no bar, and the netlist gives one net per core. <sub>`a_side_lands_on_one_port_pin_by_contact_name`</sub>
- Breakout labels named <port label>.<contact> join each core to that contact of the port net, so a labels-side cable can feed a port drawn elsewhere on the sheet with no ERC finding. <sub>`breakout_labels_named_like_port_contacts_join_them`</sub>
- Cores whose names are none of the contacts map by order when the counts match; a partial name match, a count mismatch or style multi on a port is refused, listing the contacts. <sub>`port_landing_by_order_and_refusals`</sub>

### caption

- A symbol without caption_layout, or with an empty one, has no caption layout: its reference and value stay where they were. <sub>`no_attribute_means_no_layout`</sub>
- A caption line gives an offset from the placement point, a text size, an alignment and a hide switch; what is left out gets its default (offset 0, the usual size, centred, shown). <sub>`a_line_reads_offset_size_alignment_and_hide`</sub>
- Broken JSON, an unknown key, a text size outside 0.5 to 20 mm and a non-number offset are refused with the attribute name in the message. <sub>`bad_layouts_are_refused`</sub>

### Command engine (undo/redo)

- Taking a picture of the drawing copies nothing; asking again without an edit gives the very same data. <sub>`a_snapshot_shares_the_drawing`</sub>
- A picture keeps the content it was taken with while the drawing is edited, undone, redone and replaced. <sub>`a_snapshot_keeps_its_content`</sub>
- Once no picture is held, an edit changes the drawing in place instead of copying it. <sub>`an_edit_without_a_snapshot_copies_nothing`</sub>
- A batch that fails leaves both the drawing and an earlier picture as they were. <sub>`a_failed_batch_keeps_the_drawing_and_the_snapshot`</sub>
- A symbol whose id is not in the library is refused instead of being stored as an invisible entity, and the sheet is left untouched. <sub>`an_unknown_symbol_id_is_refused_and_changes_nothing`</sub>
- A parametric symbol asked for outside its pole range (0 poles, or more than the limit) is refused with a message that says the range. <sub>`a_pole_count_outside_the_range_is_refused`</sub>
- Every ordinary placement still goes through: bundled symbols, parametric symbols inside their range, and a block defined by its attributes. <sub>`valid_symbol_ids_are_still_accepted`</sub>
- Changing an existing symbol to an unknown id is refused too, so a symbol on the sheet can always be drawn. <sub>`changing_a_symbol_to_an_unknown_id_is_refused`</sub>
- A block whose pin table is broken (a duplicate number on one side) is refused when added, and the sheet is left untouched. <sub>`a_block_with_a_broken_pin_table_is_refused_and_changes_nothing`</sub>
- Editing a good block into a broken one is refused too, so a block on the sheet always has a drawable pin table. <sub>`editing_a_block_into_a_broken_one_is_refused`</sub>
- A block whose connector table is wrong (a connector name on a USB socket, or a blank name) is refused when added or edited, with the reason. <sub>`a_block_with_a_bad_connector_table_is_refused`</sub>
- A block with an unknown pin pitch ("3") is refused when added and when an existing block is edited to it, and the document is left exactly as it was. <sub>`a_block_with_an_unknown_pitch_is_refused_and_changes_nothing`</sub>
- A 2.5 mm block placed through the engine at 0, 90, 180 and 270 degrees, plain and mirrored, reports its pins on the 2.5 mm grid, and wires drawn from those reported points to labels connect each pin to the same pin of an unturned twin: one two-pin net per pin and no unconnected pin. <sub>`a_turned_fine_block_reports_grid_pins_that_wires_connect_to`</sub>
- A note whose colour is a name the drawing does not know (a typo, or a raw colour code) is refused instead of being stored and silently drawn in black. <sub>`a_note_with_an_unknown_colour_is_refused`</sub>
- A note that uses one of the drawing's colour tokens (or no colour at all) is accepted. <sub>`a_note_with_a_known_colour_token_is_accepted`</sub>
- Changing an existing note to an unknown colour is refused too, and the note keeps the colour it had. <sub>`recolouring_a_note_to_an_unknown_colour_is_refused`</sub>
- A note whose leader points at an entity id that does not exist on the sheet is refused instead of being stored with a leader line that never draws. <sub>`a_note_with_an_unknown_leader_target_is_refused`</sub>
- A note can set its leader to another entity already on the sheet, and clearing the leader (setting it back to None) is undoable like any other update. <sub>`a_note_can_target_an_existing_entity_and_the_leader_can_be_cleared`</sub>
- Adding an entity can be undone (the entity disappears) and redone (it comes back). <sub>`add_undo_redo_entity`</sub>
- Moving entities shifts their coordinates; undo restores the original position exactly. <sub>`move_and_undo_restores_position`</sub>
- Deleting several entities at once is a single undo step that restores all of them. <sub>`delete_multiple_and_undo`</sub>
- Sheets can be added and removed; undoing a removal restores the sheet with its original id and position. <sub>`sheet_add_remove_undo`</sub>
- Moving the first sheet to the last position shifts the sheets in between one place forward. <sub>`move_sheet_forward`</sub>
- Moving the last sheet to the front shifts the other sheets one place back. <sub>`move_sheet_backward`</sub>
- A position past the end puts the sheet last. <sub>`move_sheet_past_the_end_goes_last`</sub>
- Moving a sheet to where it already is changes nothing and adds no undo step. <sub>`move_sheet_to_the_same_place_adds_no_history`</sub>
- Moving a sheet that does not exist is refused. <sub>`move_an_unknown_sheet_is_refused`</sub>
- Undoing a sheet move puts the sheets back in their previous order. <sub>`undo_restores_the_sheet_order`</sub>
- Redoing an undone sheet move applies the same order again. <sub>`redo_repeats_the_sheet_move`</sub>
- Moving a sheet leaves its contents and every sheet id exactly as they were. <sub>`move_sheet_leaves_contents_and_ids_untouched`</sub>
- The sheet move command is plain JSON ("move_sheet" with a sheet id and a position). <sub>`move_sheet_is_plain_json`</sub>
- Duplicating a sheet puts the copy right after the original, as a new sheet of its own. <sub>`duplicate_sheet_is_inserted_after_the_source`</sub>
- The copy holds as many elements as the original, and none of them shares an id with the original. <sub>`duplicated_entities_get_new_ids`</sub>
- A note with a leader line in the copy points at the copied element, not at the original one. <sub>`duplicated_note_leader_points_at_the_copy`</sub>
- Without a name the copy is called "name (2)", and the next copy takes the next free number. <sub>`duplicate_sheet_default_names_count_up`</sub>
- A name given with the command is used for the copy. <sub>`duplicate_sheet_uses_the_given_name`</sub>
- Device tags in the copy continue after the highest number in the project, while a coil and its contact still share one tag. <sub>`duplicated_reference_designators_do_not_repeat`</sub>
- Wire numbers are left empty in the copy, so it can be numbered again. <sub>`duplicated_wire_numbers_are_cleared`</sub>
- A net label used twice on the original and on no other sheet gets a new name in the copy, so the two circuits are not joined. <sub>`duplicated_internal_net_labels_are_renamed`</sub>
- A net label that also exists on a third sheet keeps its name in the copy, staying on that net. <sub>`duplicated_shared_net_labels_keep_their_name`</sub>
- Labels that carry the name of a power mark on the same sheet keep their name in the copy, so the copied parts stay on the copied power rail. <sub>`duplicated_labels_stay_on_the_copied_power_rail`</sub>
- When two ports are joined by labels and a part taps one contact with a "name.contact" label, all of them get the same new name in the copy, so the tap stays on the copied port. <sub>`duplicated_port_labels_and_their_contact_label_are_renamed_together`</sub>
- When two parts tap one contact of a port that has a single label, the label of the port and both contact labels change together in the copy. <sub>`duplicated_contact_labels_follow_the_label_of_their_port`</sub>
- Duplicating a sheet does not change the original sheet. <sub>`duplicate_sheet_leaves_the_source_unchanged`</sub>
- Undoing a sheet duplication removes the copy. <sub>`undo_removes_the_duplicated_sheet`</sub>
- Redoing a duplication brings back the very same copy, with the same sheet and element ids. <sub>`redo_brings_back_the_same_duplicated_sheet`</sub>
- A panel-layout sheet can be duplicated, and its parts keep pointing at the same device tags. <sub>`duplicated_panel_sheet_keeps_footprint_references`</sub>
- FreeCAD links stay with the original parts and are not copied. <sub>`duplicate_sheet_does_not_copy_mech_links`</sub>
- Duplicating a sheet that does not exist is refused. <sub>`duplicate_an_unknown_sheet_is_refused`</sub>
- The duplicate command is plain JSON ("duplicate_sheet" with a sheet id), and the name may be left out. <sub>`duplicate_sheet_is_plain_json`</sub>
- Adding a sheet without naming a kind gives an ordinary schematic sheet, and a panel-layout sheet is added by asking for the panel kind (undo removes it either way). <sub>`add_sheet_defaults_to_schematic_and_can_add_a_panel_sheet`</sub>
- A sheet-add command written before panel sheets existed (no kind field) still works and adds a schematic sheet. <sub>`a_sheet_add_command_without_a_kind_still_adds_a_schematic_sheet`</sub>
- The four panel entities (panel outline, DIN rail, duct, footprint) are added, moved and deleted with the ordinary entity commands, and every step can be undone. <sub>`panel_entities_are_added_moved_and_deleted_with_undo`</sub>
- Editing a footprint (its reference, part number or rotation) replaces it wholesale, and undo brings back the previous version. <sub>`a_footprint_can_be_edited_and_undone`</sub>
- Commands serialize to JSON and back without loss, so any client can send them over the wire. <sub>`command_json_roundtrip`</sub>
- UpdateEntity replaces an entity wholesale; undo brings back the previous version. <sub>`update_entity_undo_restores_previous_version`</sub>
- SetTitleBlock updates the sheet's title block; undo restores the previous fields. <sub>`set_title_block_is_undoable`</sub>
- Setting a title block with a free field whose name has an upper-case letter is refused and nothing changes. <sub>`set_title_block_refuses_a_bad_field_name`</sub>
- SetRevisions replaces the revision-table rows; undo restores the previous list. <sub>`set_revisions_is_undoable`</sub>
- The annotation text height of a sheet is set through a command, and undo puts the previous height back. <sub>`set_sheet_annotation_text_is_undoable`</sub>
- Clearing the annotation text height with null puts the sheet back to the default 2.0mm. <sub>`clearing_the_annotation_text_height_restores_the_default`</sub>
- An annotation text height outside 1.0-3.5mm is rejected with a reason, and the sheet is left untouched. <sub>`an_out_of_range_annotation_text_height_is_rejected`</sub>
- The annotation text height command is plain JSON, so AI agents and the CLI can send it. <sub>`set_sheet_annotation_text_is_plain_json`</sub>
- SetPlcSheetOptions saves the PLC I/O drawing settings with the project, and undo puts back what was saved before. <sub>`set_plc_sheet_options_saves_the_settings_and_undo_restores_them`</sub>
- SetPlcAssignments replaces the whole PLC I/O assignment table of the project; undo restores the previous table. <sub>`set_plc_assignments_is_undoable`</sub>
- SetFrameTemplate switches the frame template of the whole project in one edit, and undo puts the previous one back (undoing the very first switch returns to the default frame). <sub>`set_frame_template_is_undoable`</sub>
- Selecting the bundled stroke font sets it on the project and reports it in the patch; undo restores the system font. <sub>`set_text_font_and_undo`</sub>
- A font id that is not bundled is refused and nothing changes. <sub>`set_text_font_refuses_an_unknown_id`</sub>
- SetFrameTemplate accepts an id nobody knows: the drawing keeps printing with the default frame, so a project made elsewhere still opens. <sub>`set_frame_template_accepts_an_unknown_id`</sub>
- A harness boundary is added, renamed and deleted with the ordinary entity commands, and every step can be undone. <sub>`harness_add_rename_delete_are_undoable`</sub>
- Moving a harness boundary shifts all of its corners, and undo puts them back exactly. <sub>`harness_move_and_undo_restores_every_corner`</sub>
- A harness boundary survives a JSON round trip with the kind tag "harness", so any client can send it. <sub>`harness_command_json_roundtrip_uses_the_harness_kind`</sub>
- All four kinds of shape are added, edited and deleted with the ordinary entity commands, and every step can be undone. <sub>`shape_add_edit_delete_are_undoable_for_every_kind`</sub>
- Moving a shape shifts every one of its points, and undo puts them back exactly. <sub>`shape_move_and_undo_restores_every_point`</sub>
- A shape with a raw colour code instead of a colour token is refused, and the drawing is left untouched. <sub>`a_shape_with_a_raw_colour_code_is_refused`</sub>
- A shape whose stroke is too thin to print or thick enough to swamp the grid is refused. <sub>`a_shape_with_an_unprintable_stroke_width_is_refused`</sub>
- A rectangle sent with the wrong number of points is refused, so a half-drawn shape never reaches the drawing. <sub>`a_shape_with_the_wrong_number_of_points_is_refused`</sub>
- A shape survives a JSON round trip with the kind tag "shape", so any client can send it. <sub>`shape_command_json_roundtrip_uses_the_shape_kind`</sub>
- Every execute/undo/redo increases the document revision, so clients can discard stale patches. <sub>`revision_increases_monotonically`</sub>
- Commands targeting a non-existent sheet fail with an error and change nothing. <sub>`unknown_sheet_is_rejected`</sub>
- Undo with an empty history returns None instead of an error. <sub>`undo_on_empty_history_returns_none`</sub>
- Undo brings back a deleted note exactly as it was, even when the object its leader line pointed at is no longer on the drawing. <sub>`undo_restores_a_note_whose_leader_target_is_gone`</sub>
- Every earlier edit can still be undone down to an empty history, and redoing them all gives back the same drawing. <sub>`the_whole_history_can_be_undone_and_redone`</sub>
- Redo brings back the very same sheet that was undone, so later redo steps that draw on it still work. <sub>`redoing_an_added_sheet_brings_back_the_same_sheet`</sub>
- Redo after undoing a delete removes the same objects again. <sub>`redo_removes_the_same_entities_again`</sub>
- A new edit made after undo and redo is still checked, so a note pointing at a missing object is refused. <sub>`edits_after_undo_and_redo_are_still_checked`</sub>
- An undo that cannot be applied changes nothing, says so, and drops that edit and every older one, while what was undone before can still be redone. <sub>`a_failed_undo_drops_the_history_and_keeps_the_redo_history`</sub>
- After an undo failed and the history was dropped, reverting an older agent turn is refused instead of touching newer agent edits. <sub>`a_failed_undo_does_not_let_an_older_turn_reach_newer_edits`</sub>
- After an undo failed and the history was dropped, the older agent turn still counts its edits but its revert is refused, a turn reverted before stays reverted, and a newer turn can be reverted. <sub>`a_failed_undo_keeps_track_of_which_turns_are_left`</sub>
- When commands of a failed batch cannot be taken back, the program keeps running, takes back the rest, drops the history and advances the revision so that the screen reads the drawing again. <sub>`a_rollback_that_fails_does_not_stop_the_program`</sub>
- When a refused edit cannot be taken back, the edit is kept and recorded instead of stopping the program. <sub>`a_refused_edit_that_cannot_be_taken_back_is_kept`</sub>
- A title block edit can be undone even when the opened file held a field name that is not allowed for new edits, and that field comes back. <sub>`undo_restores_a_title_block_field_with_a_name_that_is_not_allowed`</sub>
- Changes to the annotation text height and the line weights of a sheet can be undone even when the opened file held values outside the allowed range. <sub>`undo_restores_out_of_range_sheet_sizes`</sub>
- A change of the text font can be undone even when the opened file named a font that is not included in the app. <sub>`undo_restores_a_text_font_that_is_not_included`</sub>
- Changing or removing a simulation case can be undone even when the opened file held blank or repeated case names, and the names come back exactly as they were. <sub>`undo_restores_simulation_cases_with_blank_or_repeated_names`</sub>
- A sheet that is already in the project cannot be inserted a second time. <sub>`restoring_a_sheet_that_already_exists_is_refused`</sub>
- Moving only objects that are not on the sheet is not counted as an edit, and what was undone can still be redone. <sub>`moving_nothing_adds_no_history`</sub>
- Numbering one sheet does not reuse wire numbers that are already on another sheet. <sub>`numbering_one_sheet_skips_numbers_used_on_other_sheets`</sub>
- Redoing the numbers of one sheet from scratch still skips the numbers on other sheets. <sub>`renumbering_one_sheet_from_scratch_skips_numbers_on_other_sheets`</sub>
- Copies made for comparing tidy layouts hold the same circuit as their original, so renumbering the original or one copy does not skip the numbers of the others, while numbers on unrelated sheets are still skipped. <sub>`renumbering_one_sheet_ignores_its_tidy_variant_copies`</sub>
- Redoing the numbers of the whole project starts again from the first number. <sub>`renumbering_the_whole_project_starts_from_the_first_number`</sub>
- Measures how long one edit, undo, redo and batch take on a large drawing (run by hand, it only prints times). <sub>`timing_of_history_operations_on_a_large_drawing`</sub>
- A new edit after undo clears the redo history (standard editor behavior). <sub>`new_edit_after_undo_clears_redo`</sub>
- Updating an entity that does not exist fails and does not sneak the new entity into the sheet. <sub>`updating_a_missing_entity_fails_without_inserting_it`</sub>
- Every history entry records who made the edit; plain execute() counts as a user edit. <sub>`execute_as_records_the_edit_origin`</sub>
- Reverting a range rolls back only the agent's edits in it and keeps the user's own edits, even when they were interleaved. <sub>`revert_range_rolls_back_agent_edits_and_keeps_user_edits`</sub>
- A revert is a normal edit in the history, so undoing it brings the agent's work back. <sub>`revert_range_is_itself_undoable`</sub>
- If the agent's edit cannot be undone against the current drawing (the user deleted the target), the whole revert is refused and nothing changes. <sub>`revert_range_refuses_conflicting_reverts_without_partial_changes`</sub>
- A turn in which the agent deleted an object and then a note pointing at it can be reverted, and both come back as they were. <sub>`revert_range_restores_a_note_deleted_after_its_leader_target`</sub>
- When the user already deleted an object the agent had linked to FreeCAD, the agent's turn can still be reverted: the link is already gone and the rest of the turn is rolled back. <sub>`revert_range_accepts_a_mech_link_that_is_already_gone`</sub>
- Reverting a turn whose changes are all gone already changes nothing and adds no undo step. <sub>`revert_range_with_nothing_left_to_revert_adds_no_history`</sub>
- When an agent moved, deleted or edited a PLC continuation note or its module and the user then removed a sheet, reverting the agent's turn writes the current sheet number in the note, sends it to the screen, and can be undone and redone. <sub>`reverting_an_edit_of_a_continuation_note_writes_the_current_sheet_number`</sub>
- When a batch that removes a sheet fails halfway, the PLC continuation note goes back to its number together with the sheet. <sub>`a_failed_batch_puts_the_continuation_number_back`</sub>
- Commands run as one batch become a single history entry, so one undo removes all of them at once (and one redo brings them all back). <sub>`execute_batch_is_undone_in_one_step`</sub>
- If any command in a batch fails, the whole batch is refused: the drawing is unchanged and nothing lands in the history. <sub>`execute_batch_refuses_everything_when_one_command_fails`</sub>
- An empty batch changes nothing at all: no history entry and no new document revision. <sub>`empty_batch_changes_nothing`</sub>
- Reverting a range with no edits of that origin reports "nothing to do" instead of touching the drawing. <sub>`revert_range_without_matching_edits_changes_nothing`</sub>
- Numbering the panel gives every footprint on that sheet an item number in reading order. <sub>`renumbering_a_panel_numbers_every_footprint`</sub>
- Undoing the numbering puts the previous item numbers back, including parts that had no number at all. <sub>`undoing_the_numbering_restores_the_previous_numbers`</sub>
- Numbering the same panel a second time changes nothing on the drawing: the numbers are already the ones the reading order asks for. <sub>`numbering_an_already_numbered_panel_changes_nothing`</sub>
- The numbering command is plain JSON, so agents and the CLI can send it. <sub>`the_panel_numbering_command_is_plain_json`</sub>
- Numbering a sheet that does not exist is refused instead of silently doing nothing. <sub>`numbering_an_unknown_sheet_is_refused`</sub>
- Renumbering an 8-pole terminal block from a given start writes every pin's new label in pin order. <sub>`renumbering_writes_every_terminal_number_from_the_start_value`</sub>
- On a multi-level block, renumbering keeps each pole's level letters and only changes the pole number, so every level of one pole shares the same new number. <sub>`renumbering_a_multilevel_block_keeps_the_level_letters`</sub>
- A prefix and a step greater than one both apply: the step advances the pole number and the prefix is written before every label. <sub>`renumbering_applies_the_step_and_prefix`</sub>
- Renumbering rewrites the block's jumper spec to the new labels in the same command, so a jumper between two poles still names the terminals it actually connects. <sub>`renumbering_rewrites_the_jumpers_to_the_new_labels`</sub>
- Renumbering also rewrites a pin-group range's endpoints to the new labels, since the range names terminals by number. <sub>`renumbering_rewrites_pin_group_ranges_too`</sub>
- After a renumbering, the pin-group bracket is still drawn on the drawing and the design check stays clean: the stored range is matched against the block's displayed terminal numbers. <sub>`a_pin_group_bracket_still_draws_after_renumbering_the_terminals`</sub>
- On a multi-level block, a pin-group range that names one level's terminals still draws its bracket after a renumbering, because the level letters are kept. <sub>`a_multilevel_pin_group_bracket_survives_a_renumbering`</sub>
- A jumper item the editor cannot read (or that names a terminal the block does not have) is carried through a renumbering unchanged, so the design check keeps pointing at it and undo brings the attribute back byte for byte here. <sub>`a_broken_jumper_item_survives_a_renumbering_and_comes_back_unchanged_on_undo`</sub>
- Undo restores an unreadable jumper item exactly even when the old and new terminal numbers overlap. <sub>`undoing_a_renumbering_restores_an_unreadable_item_when_old_and_new_labels_overlap`</sub>
- Undoing a renumbering restores a pin-group spec byte for byte, spacing included: the rewrite only replaces the terminal-number tokens it recognises. <sub>`undoing_a_renumbering_restores_the_pin_group_spec_byte_for_byte`</sub>
- A chain of jumpers over three terminals follows a renumbering with a step of two: both endpoints of every link get the new label and the links stay a chain. <sub>`a_jumper_chain_follows_a_renumbering_with_a_step`</sub>
- Renumbering a symbol that is not a terminal block is refused: the terminal-number override would rewrite that symbol's pin-number texts on the drawing. <sub>`renumbering_a_symbol_that_is_not_a_terminal_block_is_refused`</sub>
- Terminal numbers are stored with the surrounding spaces removed, so what the command validated is exactly what the chart reads back. <sub>`terminal_numbers_are_stored_without_their_surrounding_spaces`</sub>
- Two labels that differ only in their surrounding spaces count as a duplicate and are refused: they would collapse to the same terminal number in storage. <sub>`terminal_numbers_that_are_duplicates_once_trimmed_are_refused`</sub>
- A terminal number containing a comma is refused: the comma is the separator of the stored list, so the value would read back as a different number of terminals. <sub>`a_terminal_number_containing_a_comma_is_refused`</sub>
- Undoing a renumbering restores the previous terminal numbers exactly: a prior direct override comes back, and renumbering from the symbol's defaults undoes to no override at all. <sub>`undoing_a_renumbering_restores_the_previous_numbers`</sub>
- Undoing a renumbering restores an explicit override even when that override's value happened to equal the symbol's own default labels: the key was present, so it comes back, instead of being treated as "no override" and dropped (Task 3 ルーリング3a: had_overrideの判定はキーの有無と妥当性で決め、展開結果が既定と同じかどうかでは決めない). <sub>`undoing_a_renumbering_restores_an_override_that_matches_the_default_value`</sub>
- Setting a number list whose length does not match the pin count is refused and leaves the drawing untouched. <sub>`a_terminal_number_count_mismatch_is_refused_without_changing_the_drawing`</sub>
- A duplicate label in the number list is refused without changing the drawing. <sub>`duplicate_terminal_numbers_are_refused`</sub>
- An empty label in the number list is refused without changing the drawing. <sub>`an_empty_terminal_number_is_refused`</sub>
- Setting the numbers to `None` after a direct override returns the block to the symbol's default numbers (the `terminal_numbers` attribute itself disappears). <sub>`setting_numbers_to_none_returns_to_the_defaults`</sub>
- Renumbering an entity id that does not exist on the sheet is refused instead of silently doing nothing. <sub>`renumbering_an_unknown_entity_is_refused`</sub>
- The renumbering command is plain JSON with sensible defaults for the start and step, so agents and the CLI can send it with just an entity id. <sub>`the_terminal_renumbering_command_is_plain_json`</sub>
- Turning a single-level 4-pole terminal block into 2 levels rewrites its symbol_id and leaves the terminal_numbers attribute unset (no explicit override existed). <sub>`setting_levels_turns_a_single_level_block_into_two_levels`</sub>
- Undoing a level increase (or setting levels back to 1 directly) restores the plain single-level symbol_id, never a "_1l" alias. <sub>`setting_levels_back_to_one_restores_the_plain_single_level_id`</sub>
- Increasing levels expands an explicit terminal_numbers override into one lettered label per level, pole-major, exactly as the plan's example describes ("11,12,…" -> "11a,11b,12a,12b,…"). <sub>`increasing_levels_expands_an_explicit_terminal_numbers_override`</sub>
- A jumper written without a level letter on a single-level block moves to level a when the block gains a second level, so the existing connection is not silently dropped. <sub>`increasing_levels_moves_a_levelless_jumper_to_level_a`</sub>
- Decreasing levels is refused, and the drawing is left completely untouched, when a wire is still connected to a pin of the level that would vanish. <sub>`decreasing_levels_is_refused_when_a_wire_is_connected_to_a_vanishing_level`</sub>
- Decreasing levels is refused when a jumper still names a terminal of the level that would vanish. <sub>`decreasing_levels_is_refused_when_a_jumper_names_a_vanishing_level`</sub>
- Decreasing levels is refused when a pin-group range spans terminals of the level that would vanish. <sub>`decreasing_levels_is_refused_when_a_pin_group_spans_a_vanishing_level`</sub>
- Decreasing levels is refused when an accessory spec names a terminal of the level that would vanish (spec §1.1 accessories format, checked ahead of its own command landing in a later task). <sub>`decreasing_levels_is_refused_when_an_accessory_names_a_vanishing_level`</sub>
- When nothing references the vanishing level, decreasing levels succeeds and both the symbol_id and the terminal-number override drop that level's labels. <sub>`decreasing_levels_succeeds_and_drops_the_vanishing_levels_labels`</sub>
- Changing the level count keeps level a's terminals at exactly the same coordinates on the sheet, whatever the block's rotation or mirroring, so nothing that was drawn onto those terminals has to move. <sub>`a_level_change_keeps_level_a_terminals_at_the_same_sheet_coordinates`</sub>
- A wire drawn to terminal 1 of a single-level block is still electrically on the same terminal (now called 1a) after a second level is added, and it is not re-mapped to the new level's terminal. <sub>`a_wire_on_terminal_one_stays_on_level_a_after_adding_a_level`</sub>
- Decreasing levels is refused when the only thing sitting on a vanishing level's pin is a net label (no wire at all), the same coordinate-coincidence rule the netlist uses. <sub>`decreasing_levels_is_refused_when_a_net_label_sits_on_a_vanishing_pin`</sub>
- Going from 3 levels to 2 is refused while a jumper still names a level-c terminal, and allowed once it is gone - then only level c's labels are dropped and the remaining jumper is kept. <sub>`decreasing_three_levels_to_two_is_refused_only_while_level_c_is_referenced`</sub>
- Increasing levels rewrites the terminal label of an accessory spec the same way it rewrites jumpers, so an accessory pinned to terminal 1 follows to 1a; the kind and part number are left byte for byte. <sub>`increasing_levels_rewrites_accessory_terminal_labels`</sub>
- A terminal_numbers value that is present but invalid (its item count does not match the pin count) survives a level change untouched and comes back byte for byte after undo; the command never deletes a key it cannot restore. <sub>`a_present_but_invalid_terminal_numbers_value_survives_a_level_change`</sub>
- A level change whose relabelled bases would collide (one pole's level-a label ends in level a's own letter and strips to the same base as another pole's level-a label that never had a letter to strip) is refused before anything is written, instead of silently storing a `terminal_numbers` value with duplicate labels. <sub>`a_level_change_that_would_produce_duplicate_labels_is_refused_without_writing_anything`</sub>
- Undoing a level change restores the previous symbol_id and the instance position together, in one undo step, so the terminals land back on their original coordinates. <sub>`undoing_a_level_change_restores_the_symbol_id_and_the_position_together`</sub>
- Asking for a level count outside 1-3 is refused without touching the drawing. <sub>`setting_levels_outside_one_to_three_is_refused`</sub>
- Changing the level count of a symbol that is not a terminal block is refused, the same gate RenumberTerminals/SetTerminalNumbers already use. <sub>`setting_levels_on_a_symbol_that_is_not_a_terminal_block_is_refused`</sub>
- A symbol_id spelled with the "_1l" one-level alias is refused when placed on the drawing: a single-level terminal block has exactly one valid spelling of its symbol_id. <sub>`a_one_level_alias_symbol_id_is_refused_when_placed`</sub>
- Growing a terminal block's pole count (as inserting a spare does) never moves an existing pin's sheet coordinates — the instance is shifted the opposite way to compensate — so no wire that was attached to it comes loose. <sub>`inserting_a_spare_terminal_keeps_every_existing_pins_coordinates`</sub>
- Inserting a spare after a chosen terminal writes the renumbered label sequence and rewrites the jumper spec that used the labels which moved, so the jumper still names the same physical pair of terminals. <sub>`inserting_a_spare_after_a_terminal_renumbers_labels_and_follows_the_jumper`</sub>
- After renumbering a terminal block, each accessory stays in front of the same terminal and each swapped terminal stays swapped. <sub>`renumbering_terminals_keeps_accessories_and_swaps_on_the_same_terminals`</sub>
- Typing new terminal numbers in a different order moves each accessory and swap with its terminal. <sub>`setting_terminal_numbers_moves_accessories_and_swaps_with_their_terminals`</sub>
- One undo after renumbering terminals restores the numbers, accessories and swaps exactly, even entries that named a terminal the block did not have. <sub>`undo_of_a_terminal_renumbering_restores_accessories_and_swaps_exactly`</sub>
- Inserting spare terminals keeps a swapped terminal swapped under its new number, and accessories stay on the same terminals; one undo restores both. <sub>`inserting_spares_keeps_swaps_and_accessories_on_the_same_terminals`</sub>
- Adding a level to a terminal block keeps a swapped terminal swapped on its first level, and one undo restores it. <sub>`adding_a_level_keeps_a_swapped_terminal_swapped`</sub>
- Taking back an agent's terminal renumbering restores the numbers but leaves the block where the user moved it afterwards. <sub>`reverting_a_terminal_renumbering_keeps_a_later_move`</sub>
- A jumper the user adds after an agent's renumbering stays on the same terminals when the renumbering is taken back. <sub>`reverting_a_terminal_renumbering_keeps_a_later_jumper_on_its_terminals`</sub>
- Taking back an agent's renumbering is refused, and changes nothing, once the user has added terminals to the block. <sub>`reverting_a_renumbering_is_refused_after_terminals_were_added`</sub>
- The command that takes a renumbering back can be written as JSON and read again, and an attribute that was not there stays absent. <sub>`the_terminal_restore_command_is_plain_json`</sub>
- Decreasing levels is refused while a terminal of the level that would vanish has its inside and outside swapped. <sub>`decreasing_levels_is_refused_when_a_swap_names_a_vanishing_level`</sub>
- Undoing a level change restores swaps, jumpers and accessories exactly, even entries that named a terminal the block did not have. <sub>`undoing_a_level_change_restores_unknown_labels_exactly`</sub>
- Taking back an agent's level change leaves the block where the user moved it afterwards, and is refused while a wire the user added sits on the level that would vanish. <sub>`reverting_a_level_change_keeps_later_edits`</sub>
- A number edit can be undone even when the wire had a fixed mark without a number before. <sub>`a_number_edit_on_a_wire_with_a_stray_mark_can_be_undone`</sub>
- When one command changes the same wire's number twice, one undo brings back the number from before the command. <sub>`undo_restores_the_first_number_when_a_wire_is_listed_twice`</sub>
- Duplicating a sheet drops the fixed marks together with the wire numbers. <sub>`duplicated_wires_lose_their_fixed_marks`</sub>
- A wire without a wire number never keeps a fixed mark, whether it is added or changed that way. <sub>`a_wire_without_a_number_never_keeps_a_fixed_mark`</sub>
- A count of zero is refused without touching the drawing. <sub>`inserting_zero_spares_is_refused_without_touching_the_drawing`</sub>
- Naming a terminal the block does not have as the insertion point is refused. <sub>`inserting_after_an_unknown_terminal_is_refused`</sub>
- Inserting past the dynamic symbol family's pole cap is refused. <sub>`inserting_past_the_pole_cap_is_refused`</sub>
- Inserting a spare into a symbol that is not a terminal block is refused, the same gate the other terminal commands already use. <sub>`inserting_a_spare_on_a_symbol_that_is_not_a_terminal_block_is_refused`</sub>
- Undoing an inserted spare restores the symbol_id, the terminal numbers and the position together in one step. <sub>`undoing_an_inserted_spare_restores_symbol_id_numbers_and_position_together`</sub>
- A multi-level block's inserted spare pole adds one terminal per level ("9a","9b" for a 2-level block). <sub>`inserting_a_spare_on_a_multilevel_block_adds_one_terminal_per_level`</sub>
- The insertion command's JSON with `after` omitted (the minimal form MCP/the Link API/the CLI can send) is accepted as an append at the end. <sub>`the_insert_spare_terminals_command_accepts_after_omitted`</sub>
- Inserting a second spare into a block that already has one works, both at the end and after any terminal, because the command counts the insertion point in the order the chart shows rather than the physical pin order. <sub>`inserting_a_second_spare_into_the_same_block_succeeds`</sub>
- Inserting a spare into a block renumbered with a prefix keeps the prefix on every label and does not panic (the prefixed labels are not readable as plain pole numbers, which used to overflow the numbering arithmetic). <sub>`inserting_a_spare_into_a_prefixed_block_keeps_the_prefix`</sub>
- The "leave the spare with a vacant number" mode writes the spare into the vacant number and leaves every following terminal's number (and so every jumper naming them) untouched. <sub>`inserting_a_spare_without_renumbering_leaves_the_following_numbers_alone`</sub>
- In the "leave the numbers alone" mode an insertion whose spare number is already taken is refused without touching the drawing. <sub>`inserting_a_spare_without_renumbering_is_refused_when_the_number_is_taken`</sub>
- Inserting a spare keeps every existing terminal at exactly the same coordinates on the sheet whatever the block's rotation or mirroring, so nothing drawn onto those terminals has to move. <sub>`inserting_a_spare_keeps_pin_coordinates_at_every_rotation_and_mirroring`</sub>
- Changing a sheet's paper size and orientation (G15) keeps every existing entity at its original coordinates; nothing is moved or deleted. <sub>`changing_sheet_paper_keeps_entity_coordinates`</sub>
- Undoing a paper size change restores both the previous size and orientation. <sub>`undoing_a_paper_change_restores_size_and_orientation`</sub>
- Changing the paper leaves the sheet's own zone division alone: a sheet divided into its own number of zones keeps that division. <sub>`changing_paper_keeps_the_sheets_own_zone_division`</sub>
- Undoing a paper change puts the sheet back exactly as it was, so a cross-reference zone address computed on it points at the same zone as before. <sub>`undoing_a_paper_change_restores_the_zone_addresses`</sub>
- A paper size change on a sheet that does not exist is refused. <sub>`changing_paper_on_an_unknown_sheet_is_refused`</sub>
- `set_project_meta` sets the project name and number in one command, leaving every sheet's title block untouched when those fields are omitted. <sub>`set_project_meta_sets_name_and_number`</sub>
- `set_project_meta` writes the title-block fields (company, drawing number, title) to every sheet in the project with one undoable command. <sub>`set_project_meta_writes_title_block_to_every_sheet`</sub>
- Undoing `set_project_meta` restores each sheet's own previous title block, even when the sheets had different values beforehand (not a single shared value). <sub>`undoing_set_project_meta_restores_each_sheets_own_title_block`</sub>
- Changing the drawing number changes every sheet that shared the old number. <sub>`a_shared_drawing_number_changes_on_every_sheet`</sub>
- A project with a single sheet always takes the new drawing number. <sub>`a_single_sheet_takes_the_new_drawing_number`</sub>
- A sheet that was given its own drawing number keeps it when the shared number changes. <sub>`a_sheet_with_its_own_drawing_number_keeps_it`</sub>
- Sheets without a drawing number receive the new one. <sub>`sheets_without_a_drawing_number_receive_it`</sub>
- When every numbered sheet has a different number, only the sheets without one change. <sub>`with_all_different_drawing_numbers_only_empty_sheets_change`</sub>
- When two numbers are used equally often, the one on the earlier sheet counts as the shared number. <sub>`a_tie_between_drawing_numbers_follows_the_earlier_sheet`</sub>
- Undoing a drawing number change restores every sheet, including the empty ones. <sub>`undo_restores_the_drawing_numbers`</sub>
- Setting title block values that every sheet already has is not counted as an edit. <sub>`setting_the_same_title_block_values_adds_no_history`</sub>
- The project number command is plain JSON, so agents, the CLI and the Link API can all send it. <sub>`set_project_meta_command_is_plain_json`</sub>
- Undoing the very first project number puts the project back to having no number at all, not to an empty one. <sub>`undoing_the_first_project_number_restores_the_unset_state`</sub>
- Sending the project number as null clears it back to unset, which is how a number set by mistake is removed. <sub>`a_null_project_number_clears_it`</sub>
- Undoing a cleared project number brings the previous number back exactly as it was. <sub>`undoing_a_cleared_project_number_brings_it_back`</sub>
- Leaving the project number out of the command leaves an existing number untouched, even while other fields change. <sub>`omitting_the_project_number_leaves_it_untouched`</sub>
- Registering a FreeCAD link stores it under the wire id (a part: its device id), registering again replaces it, removing it takes it away, and each step undoes back to the previous list. <sub>`mech_links_are_upserted_removed_and_undone`</sub>
- Deleting an object also removes its FreeCAD link, and links of other objects stay. <sub>`deleting_an_entity_removes_its_mech_link`</sub>
- Undoing a delete brings back both the object and its FreeCAD link, and redo removes both again. <sub>`undo_and_redo_of_a_delete_carry_the_mech_link`</sub>
- Undoing a delete, a link removal or a link update puts the FreeCAD links back in their original order, wherever in the list they were. <sub>`undo_keeps_the_order_of_mech_links`</sub>
- A FreeCAD link can be put back at a given place in the list with plain JSON (restore_mech_link): a place past the end means last, and undo takes the link out again. <sub>`restore_mech_link_inserts_at_the_given_place`</sub>
- Putting back a FreeCAD link for an object that already has one is refused, and the existing link stays. <sub>`restore_mech_link_refuses_an_object_that_is_already_linked`</sub>
- Removing a sheet also removes the FreeCAD links of the objects on it, and undo brings the sheet and the links back. <sub>`removing_a_sheet_removes_its_mech_links_and_undo_restores_them`</sub>
- Writing measured wire lengths back sets each wire's length and marks it as measured by FreeCAD in one undo step; a write-back that changes nothing costs no undo step at all. <sub>`wire_lengths_write_back_with_their_source`</sub>
- A write-back naming a wire that is not on the sheet changes nothing: the other wires of the same batch keep their lengths and no undo step is created. <sub>`wire_lengths_write_back_is_all_or_nothing`</sub>
- Setting a sheet's wire style stores the line weight and the "hide wire notes" switch, and undo puts both back. <sub>`set_sheet_wire_style_stores_weight_and_hidden_notes_and_undoes`</sub>
- A wire weight outside 0.18 to 1.0 mm, or one that is not a number, is refused and the sheet is not changed. <sub>`set_sheet_wire_style_refuses_a_weight_out_of_range`</sub>
- A sheet that never set a wire style is saved without the two settings, so its file looks as it did before they existed. <sub>`an_unset_wire_style_is_not_written_to_the_file`</sub>
- A block whose block_caption is neither "above" nor "inside" is refused and the document is not changed. <sub>`a_block_with_an_unknown_caption_place_is_refused`</sub>
- The sheet wire style also stores the outline weight of symbols and the vivid wire colours, and undo puts all four values back. <sub>`set_sheet_wire_style_stores_outline_weight_and_vivid_colours`</sub>
- A wire whose own weight is outside 0.18 to 2.0 mm is refused; a dashed wire 2.0 mm wide is accepted and keeps both settings. <sub>`a_wire_keeps_its_dash_and_weight_and_refuses_a_bad_weight`</sub>
- A text font with a pen width is accepted between 0.1 and 1.0 mm and refused outside; the pen is saved with the project and removed again by undo. <sub>`set_text_font_takes_a_pen_width_in_range`</sub>
- A symbol whose caption_layout cannot be read is refused and the document is not changed; a readable one is accepted on any symbol, not only on blocks. <sub>`a_symbol_with_a_bad_caption_layout_is_refused`</sub>
- A letter spacing outside 0.3 to 3 is refused on the text font and on a note; a value inside is kept and saved. <sub>`letter_spacing_is_checked_on_the_font_and_on_notes`</sub>
- The sheet wire style also stores the "hide wire numbers" switch, and undo puts it back. <sub>`set_sheet_wire_style_stores_hidden_wire_numbers`</sub>
- A horizontal stretch outside 0.3 to 3 is refused on the text font and on a note; a value inside is kept and saved. <sub>`text_stretch_is_checked_on_the_font_and_on_notes`</sub>
- SetSimCase saves a new study case with the project, and undo removes it again. <sub>`set_sim_case_adds_a_case_and_undo_removes_it`</sub>
- SetSimCase with the id of an existing case replaces it in place, and undo brings the old case back. <sub>`set_sim_case_replaces_a_case_and_undo_restores_it`</sub>
- A case with an empty name, or with the name of another case, is refused and nothing changes. <sub>`set_sim_case_refuses_empty_and_duplicate_names`</sub>
- RemoveSimCase deletes a case, and undo puts it back at the same position. <sub>`remove_sim_case_and_undo_restores_the_position`</sub>
- Setting a sheet's tag destination style stores it, reports the sheet meta, and undo restores the previous style. <sub>`set_sheet_xref_style_stores_the_style_and_undoes`</sub>
- Setting the style on a sheet that does not exist is refused. <sub>`set_sheet_xref_style_refuses_an_unknown_sheet`</sub>
- SetSheetFrameTemplate gives one sheet its own frame template, leaves the project frame and the other sheets alone, and undo returns the sheet to the project's frame. <sub>`set_sheet_frame_template_is_undoable`</sub>
- An empty or blank frame name means no frame of its own, so the sheet is drawn with the project's frame. <sub>`a_blank_sheet_frame_template_means_the_project_frame`</sub>
- The command takes the snake_case style names from JSON and refuses an unknown one. <sub>`set_sheet_xref_style_reads_json_style_names`</sub>
- Size and scale change in one command, the patch carries the new sheet and one undo brings both back. <sub>`size_and_scale_change_as_one_step`</sub>
- A paper change without a scale keeps the sheet's scale. <sub>`a_paper_change_without_a_scale_keeps_it`</sub>
- A scale that is not 1, 2, 5, 10 or 20 is refused and nothing changes. <sub>`an_unlisted_scale_is_refused`</sub>
- A schematic sheet cannot be given a scale. <sub>`a_schematic_sheet_takes_no_scale`</sub>
- Duplicating a panel sheet keeps its scale. <sub>`duplicating_a_sheet_keeps_its_scale`</sub>
- Adding a sheet without an id records the id the engine chose, so the edit history holds the exact sheet that was made. <sub>`an_added_sheet_is_recorded_with_its_id`</sub>
- A sheet can be added with a chosen id, so later commands in the same batch can draw on it; an id that is already used is refused. <sub>`a_sheet_can_be_added_with_a_chosen_id`</sub>
- Adding a level to a terminal block can be undone even when a wire already lay where the new terminals appear. <sub>`adding_a_level_next_to_a_wire_can_be_undone`</sub>
- A change of the sheet's own frame can be undone even when the opened file held a blank frame name, which comes back as it was. <sub>`undo_restores_a_blank_sheet_frame_name`</sub>
- Taking back an agent's turn is refused when it would bring back a note whose leader points at an object the user has since deleted. <sub>`a_revert_that_would_leave_a_leader_without_its_target_is_refused`</sub>
- A revert is not refused for a leader that had already lost its target before the revert. <sub>`a_revert_accepts_a_leader_that_had_already_lost_its_target`</sub>
- Moving parts that lie off the grid and undoing the move puts every coordinate back exactly, however far they were moved. <sub>`undoing_a_move_restores_the_exact_coordinates`</sub>
- The internal command that takes a move back, when sent from outside as an ordinary edit, only moves the part and cannot replace its contents. <sub>`the_move_restoring_command_cannot_replace_contents_from_outside`</sub>
- Changing the number of levels of a terminal block that lies off the grid and undoing it puts the block back exactly where it was. <sub>`undoing_a_level_change_restores_the_exact_position`</sub>
- Taking back an agent's move only moves the part back by the same distance: a colour the user changed and a move the user made afterwards both stay. <sub>`reverting_a_move_keeps_later_edits_of_the_same_part`</sub>
- When one edit names the same wire or panel part twice, undoing it brings back the value from before the edit. <sub>`an_edit_that_names_one_object_twice_undoes_to_the_first_value`</sub>
- Taking back an agent's removal of a study case is refused when the user has since made another case with the same name. <sub>`a_revert_that_would_repeat_a_study_case_name_is_refused`</sub>
- A sheet id sent from outside that is not a UUID, or is the all-zero UUID, is refused and no sheet is added. <sub>`a_malformed_sheet_id_is_refused`</sub>
- Over many generated edits, made one at a time or several in one batch, undone, redone and reverted, applying only the patches keeps a copy of the drawing and its device table equal to the original. <sub>`patches_alone_keep_a_copy_of_the_drawing_and_its_devices_in_step`</sub>
- Over many generated series of edits, some of which are reverted as agent turns, every symbol with a reference stays on a device with that tag and no empty device without a part is left. <sub>`generated_edit_series_with_reverts_keep_the_device_table_consistent`</sub>
- Over many generated series of edits, each undo gives back the drawing exactly as it was before that edit and each redo exactly as it was after, ids included, down to the start and back to the end. <sub>`generated_edit_series_undo_to_the_start_and_redo_to_the_end`</sub>
- Over many generated batches that fail at their last command, the drawing stays exactly as it was, whether it is restored from a copy or by taking the commands back. <sub>`generated_batches_that_fail_leave_the_drawing_as_before`</sub>
- Over many generated drawings, a batch that fails at any position and for any reason, an undo that fails part way and a single edit that is refused all leave the drawing exactly as it was. <sub>`any_failure_leaves_a_generated_drawing_as_before`</sub>

### conn

- A layout-comparison copy of a sheet is not one of the real sheets, and the remaining sheets keep their sheet numbers. <sub>`real_sheets_skip_layout_comparison_copies`</sub>
- A terminal whose numbers were renumbered is written with its new number. <sub>`a_renumbered_terminal_is_written_with_its_new_number`</sub>
- A terminal block without renumbering, and any other symbol, keeps the pin number of its symbol. <sub>`pins_without_an_override_keep_their_number`</sub>
- A plug or socket that has a pole number is written with the pole number instead of its only pin number. <sub>`a_plug_with_a_pole_number_is_written_with_the_pole`</sub>
- On a sheet, a pin is written as reference and terminal joined by a colon, with the renumbered terminal number; an unknown entity keeps the raw pin. <sub>`pin_ref_joins_reference_and_label`</sub>

### connection_tests

- Two terminals joined by one wire are one connection, with the wire's colour, size and length. <sub>`two_terminals_give_one_connection_with_the_wire_data`</sub>
- Three terminals on a T give two connections: along the straight wire first, then the branch. <sub>`a_t_junction_chains_the_trunk_and_then_the_branch`</sub>
- n terminals of one net give n-1 connections, and every terminal is on at least one of them. <sub>`n_terminals_give_n_minus_one_connections`</sub>
- Labels join terminals on different sheets into one connection whose wires are the ones on both sheets. <sub>`a_label_joins_terminals_across_sheets`</sub>
- Terminals joined only by labels placed on their pins are connected, with no drawn wire. <sub>`labels_on_pins_alone_make_a_connection_without_a_wire`</sub>
- The inside and the outside of a strip terminal are two ends: the table never chains through them. <sub>`a_strip_terminal_splits_the_net_into_its_two_sides`</sub>
- One wire drawn through a strip terminal is two connections, one on each side, and the part inside the terminal is not a wire. <sub>`a_wire_through_a_strip_terminal_is_one_connection_per_side`</sub>
- A jumper between two strip terminals is a connection of its own kind, not a wire, and does not chain the wires of the two terminals. <sub>`a_jumper_is_a_connection_but_not_a_wire`</sub>
- Terminals placed on each other are connected directly, with no wire. <sub>`stacked_pins_are_a_direct_connection`</sub>
- A second wire between two terminals that are already connected is listed as an open wire, never dropped. <sub>`a_second_wire_between_the_same_terminals_stays_listed`</sub>
- A wire that leads to only one terminal is an open wire with that terminal and the label it ends on. <sub>`a_wire_to_a_lone_label_is_open`</sub>
- Different colours and sizes along the wires of one connection are all kept, so the report prints them and the check reports them. <sub>`mixed_colours_and_sizes_on_the_way_are_all_kept`</sub>
- Two relay contacts that share a pin number are two terminals, so none of them disappears. <sub>`relay_contacts_with_the_same_pin_number_are_not_merged`</sub>
- The same PLC terminal drawn on two sheets is one terminal. <sub>`the_same_terminal_drawn_twice_is_one_end`</sub>
- A cable core that lands on two pins is one connection of that core, with the core colour and the cable as harness. <sub>`a_cable_core_from_pin_to_pin_is_a_connection`</sub>
- A length recorded for a cable core is not added to its breakout wires, because the cable already has the length. <sub>`a_length_recorded_for_a_core_is_not_given_to_its_breakout_wires`</sub>
- A core with breakout wires at its ends is one connection from terminal to terminal that holds those wires. <sub>`a_core_with_breakout_wires_is_one_connection`</sub>
- A core with one end unassigned is listed as an open wire with its terminal. <sub>`a_core_with_one_end_is_open`</sub>
- A label written as port label dot contact connects to that contact of the port on another sheet. <sub>`a_dotted_label_reaches_the_contact_of_a_port`</sub>
- Every terminal that shares a project net with another is on a connection of the table, and no connection joins two nets. <sub>`the_table_agrees_with_the_project_netlist`</sub>
- How long the table takes for 4,800 parts and 38,000 wires (run by hand: `cargo test --release ... -- --ignored`). <sub>`measure_the_table_of_a_large_drawing`</sub>
- The check warns about a connection whose wires differ in colour or size, naming both terminals. <sub>`the_check_reports_mixed_wires_on_one_connection`</sub>
- A thin wire tapped off a thick wire gives the branch connection the colour and size of the thin wire only. <sub>`a_thin_tap_off_a_thick_wire_keeps_its_own_colour_and_size`</sub>
- When the trunk itself changes colour at a branch point, both colours stay on the trunk's connection, so no drawn colour disappears. <sub>`a_colour_change_at_a_branch_point_is_not_lost`</sub>
- When the first terminal is the thin tap and the thick wire runs on between two other terminals, each connection has its own size and nothing is reported. <sub>`a_tap_that_comes_first_does_not_take_the_thick_wire`</sub>
- The same colour written in Japanese and in English is one colour, not a difference. <sub>`one_colour_written_in_two_languages_is_not_a_conflict`</sub>
- A cable core has two ends, so when its breakout wire branches to two terminals, only one connection is the core and the other joins the two terminals. <sub>`a_core_is_never_on_two_connections`</sub>
- Drawn wires are followed before labels, so the terminals of a sheet are joined to each other and only one connection crosses to the next sheet. <sub>`a_label_to_another_sheet_comes_after_the_drawn_wires`</sub>
- A wire that is already on a connection is not listed again when another dangling wire is drawn from its loose end. <sub>`a_wire_on_a_connection_is_not_listed_as_open_too`</sub>
- A dangling wire drawn from the middle of another wire names the nearest terminal of that wire, so the row can be found on the drawing. <sub>`a_dangling_branch_names_the_nearest_terminal`</sub>
- A plug and its socket stay two nets, and the table links them pole by pole with an internal connection that is not a wire. <sub>`mated_connectors_are_linked_pole_by_pole`</sub>
- The table names the same connections with the same wires when every part and wire has another internal id. <sub>`the_table_does_not_depend_on_internal_ids`</sub>
- A wire ending on a terminal is one connection, with the wire number, the wire itself and what is at its other end. <sub>`a_wire_ending_on_the_pin_leads_to_its_other_end`</sub>
- A terminal that sits in the middle of a wire has a connection to each end of that wire. <sub>`a_pin_in_the_middle_of_a_wire_leads_to_both_ends`</sub>
- A cable core that lands directly on a terminal is a connection to the other end of that core, even though no wire is drawn. <sub>`a_cable_core_landing_on_the_pin_leads_to_its_other_end`</sub>
- When the other end of a core continues as a wire, the destination is what that wire reaches and the wire number is the one written on it. <sub>`a_core_with_a_breakout_wire_takes_its_destination_and_number_from_the_wire`</sub>
- When a terminal has two connection points, a core is found only at the point its end names. <sub>`a_core_is_found_only_at_its_own_connection_point`</sub>
- A wire that crosses one side of a terminal and ends on its other side is on the side it comes from only, and never lists the terminal itself. <sub>`a_terminal_is_never_its_own_destination`</sub>
- From the terminal where a cable core's breakout wire ends, the destination is the far end of the core, with the core and cable names. <sub>`a_breakout_wire_leads_through_the_core_to_its_other_end`</sub>
- When a core continues as a wire at both ends, each terminal leads to the terminal at the end of the other wire. <sub>`a_core_with_wires_at_both_ends_leads_from_terminal_to_terminal`</sub>
- Two terminals placed on exactly the same point are connected to each other without a wire, so there is no wire number, colour or gauge. <sub>`a_pin_stacked_on_another_pin_leads_to_that_pin`</sub>
- Terminals that are close together but not on the same point are not connected. <sub>`a_pin_next_to_another_pin_is_not_connected`</sub>
- A terminal that has both a wire and another part's terminal on it leads to the far end of the wire and to that terminal. <sub>`a_stacked_pin_with_a_wire_leads_to_both`</sub>
- The same terminal drawn twice on one point is not listed as its own destination. <sub>`a_terminal_drawn_twice_on_one_point_is_not_its_own_destination`</sub>
- A terminal placed directly on a ground mark leads to the net name of the mark. <sub>`a_pin_on_a_ground_mark_leads_to_its_net_name`</sub>
- A strip terminal joined only by labels, with no wire, is not shown as spare in the terminal chart and shows the terminal on the other sheet. <sub>`a_strip_terminal_joined_only_by_a_label_is_not_spare`</sub>
- On many random drawings, the connections of every net form exactly one tree over its terminals, and every drawn wire is listed. <sub>`every_net_of_random_drawings_is_spanned_exactly_once`</sub>
- On many random drawings with strips, jumpers, ground marks, labels and both kinds of cables, the terminals joined by the table are exactly the nets of the drawing, without a loop, and every wire colour and every core is listed. <sub>`random_drawings_with_strips_and_cables_match_the_nets`</sub>
- The wire list stays the same when all internal ids change, when the drawing is saved and opened again, and when an unrelated part is added or moved. <sub>`the_wire_list_of_random_drawings_is_stable`</sub>
- The rows of the connection list come in the same order whatever the internal ids are, also for jumpers. <sub>`the_connection_list_order_does_not_depend_on_ids`</sub>
- Jumper connections come in the order of their terminals in the table, whatever the internal ids are. <sub>`jumpers_follow_the_order_of_their_terminals`</sub>
- Saved data whose connection is gone is listed in the natural order of its terminals (R2 before R10). <sub>`orphaned_data_is_listed_in_the_natural_order_of_its_terminals`</sub>
- Saved data whose terminals print the same (blank or repeated reference designators) is listed by sheet and position, whatever the internal ids are. <sub>`orphaned_data_with_equal_names_is_listed_by_position`</sub>

### connector

- Every connector kind is read from its snake_case name (usb_a_f … jst_xh_f); only screw terminals and JST sockets are grouped, and only JST has a series. <sub>`every_connector_kind_has_its_json_name`</sub>
- Consecutive screw or JST pins with the same kind and the same name (or both unnamed) form one connector; a different name, a different kind or a pin in between starts a new one, and USB-like kinds are always one pin each. <sub>`consecutive_pins_with_the_same_kind_and_name_form_one_connector`</sub>
- A JST connector is labelled with its name and series ("J3 PH", or "XH" alone), a screw terminal block with its name, and an unnamed screw block or a USB socket gets no label. <sub>`group_labels_name_the_connector_and_its_series`</sub>
- On the left side every connector picture is exactly the drawing of the spec: sockets are an open body across the edge, plugs a housing inside with a black insert outside, and screw and JST bodies span their pins. <sub>`every_picture_matches_the_spec_on_the_left_side`</sub>
- The picture frame of each side is the right-side frame turned clockwise: a local point lands where the side faces, and an arc keeps its clockwise sweep. <sub>`side_frames_are_turns_of_the_right_side_frame`</sub>
- No picture ever leaves its envelope (1.5 mm inside to 2.5 mm outside the edge, 2 mm beyond its outer pins along the edge), on any side. <sub>`every_picture_stays_inside_its_envelope`</sub>
- A USB-C socket's opening stays a closed rounded slot on every side and at every rotation and mirror of the block: each arc ends where a straight edge of the opening ends and bulges outward. <sub>`the_usb_c_opening_stays_closed_at_every_rotation_and_mirror`</sub>

### contact_short

- A forward and a reverse contactor give two states, each with one of them open. <sub>`one_pair_gives_two_states`</sub>
- Three contactors of which only one may close give three states, each with one of them closed. <sub>`three_exclusive_contactors_give_three_states`</sub>
- Five independent pairs need only six states, and every contactor is closed in at least one of them. <sub>`independent_pairs_do_not_multiply`</sub>
- Switches worked by hand in front of the pairs change nothing: they stay closed and each contactor still closes in some state. <sub>`pairs_behind_switches_split_only_by_their_contactors`</sub>
- References are taken in number order, so K2 is opened before K10. <sub>`references_are_taken_in_number_order`</sub>
- When the limit of sixteen states is reached, the contactors that never close are listed. <sub>`contactors_beyond_the_limit_are_listed`</sub>
- A short that one device closes by itself, or that needs no contact at all, is not split. <sub>`a_short_through_one_device_is_not_split`</sub>
- A short through one device is found even when a shorter way through two devices exists. <sub>`a_one_device_short_is_found_among_others`</sub>
- Break contacts of different devices are closed together at rest, so a short through them is not split. <sub>`a_short_at_rest_is_not_split`</sub>
- A make and a break contact of one device never close together, so the device is opened in the only state. <sub>`a_make_and_break_pair_of_one_device_is_opened`</sub>
- Contacts without a reference cannot be told apart, so the short is reported as undecided. <sub>`contacts_without_a_reference_are_undecided`</sub>
- A supply shorted by the drawing does not keep another supply from being split. <sub>`supplies_are_examined_one_by_one`</sub>
- Nodes are connected when wires and closed contacts join them, and separate otherwise. <sub>`connected_follows_wires_and_contacts`</sub>

### derived

- Inside the scope of a drawing, its connection table and project netlist are each made once and then reused. <sub>`tables_are_built_once_for_the_scoped_drawing`</sub>
- A different drawing asked for inside the scope is computed afresh and never gets the remembered tables. <sub>`another_drawing_never_gets_the_remembered_tables`</sub>
- The nets behind the wire number panel and dialog are worked out once per drawing version, however often they ask. <sub>`the_nets_of_the_wire_number_screens_are_built_once`</sub>
- Outside any scope, and after a scope that ended in a panic, every request builds its own table. <sub>`nothing_is_remembered_outside_a_scope`</sub>
- The connection table and the netlist of the whole drawing are the same with and without the scope. <sub>`scoped_results_match_unscoped_ones`</sub>

### device_function_tests

- Each contact of a relay with a contact configuration takes its own terminals: 13-14, 23-24, 31-32. <sub>`each_contact_takes_its_own_terminals`</sub>
- Adding, moving or deleting a contact leaves the numbers of the other contacts as they are, and undo restores them. <sub>`other_contacts_keep_their_numbers`</sub>
- A contact beyond what the part has gets no number, keeps the symbol pins and is reported. <sub>`a_contact_beyond_the_part_gets_no_number`</sub>
- A relay without a contact configuration or part template keeps the pin numbers it printed before. <sub>`a_relay_without_a_template_is_unchanged`</sub>
- The contact configuration added after the contacts keeps the numbers that the contact map showed. <sub>`a_configuration_added_later_keeps_the_contact_map_numbers`</sub>
- A file saved without functions gets the numbers of the reading order when it is opened, and a second load changes nothing. <sub>`loading_a_file_without_functions_keeps_the_reading_order`</sub>
- A changeover pole serves a make contact as common and make terminal, and a changeover contact as all three. <sub>`a_changeover_pole_serves_make_and_changeover_contacts`</sub>
- A pasted contact takes the next free pole and the original keeps its number. <sub>`a_pasted_contact_takes_the_next_free_pole`</sub>
- A contact renamed to another relay takes a pole there, and one without a device template loses its number. <sub>`a_contact_moved_to_another_relay_takes_a_pole_there`</sub>
- A client that sends a symbol back without its device and function fields does not change its terminals. <sub>`a_client_that_drops_the_link_keeps_the_terminals`</sub>
- Contacts on a comparison sheet show the numbers of their originals and use no pole. <sub>`a_comparison_sheet_uses_no_pole`</sub>
- Terminal numbers written in the part's function list are used as they are, including the main poles of a contactor. <sub>`part_terminals_are_used_as_written`</sub>
- A part function list that cannot be read is reported and ignored. <sub>`an_unreadable_part_template_is_reported`</sub>
- Terminal numbers set by hand replace the derived ones, and undo brings the derived ones back. <sub>`manual_functions_replace_derived_ones_and_undo`</sub>
- A function list that drops a function in use, or repeats a key, is refused. <sub>`a_function_list_that_drops_a_used_function_is_refused`</sub>
- A contact can be placed on a free pole; a pole that another contact uses is refused until it is released. <sub>`a_contact_moves_to_a_free_pole`</sub>
- The wire list names each contact by its own terminals, while the nets stay the same. <sub>`the_wire_list_prints_the_terminals`</sub>
- A pin can be named by its terminal number, which also tells apart the contacts of one relay. <sub>`a_pin_is_found_by_its_terminal_number`</sub>
- An old pin key that now matches several contacts is refused with the terminal numbers to use instead. <sub>`an_ambiguous_old_pin_key_names_the_terminals`</sub>
- The netlist sent to other programs carries the terminal number beside the symbol pin, and the nets stay the same. <sub>`the_netlist_names_the_terminals`</sub>
- The unconnected pin finding names the terminals printed in the reports. <sub>`the_unconnected_pin_finding_names_the_terminals`</sub>
- An empty function list returns the device to the functions derived from the part. <sub>`an_empty_function_list_returns_to_the_derived_one`</sub>
- The device list shows each relay function with the terminals the reports print, including a part's own coil terminals. <sub>`the_device_list_shows_the_terminals_of_the_reports`</sub>
- Deleting the coil and pasting it back leaves the contacts with the terminals they had, in any order on the sheet. <sub>`contacts_keep_their_terminals_while_the_coil_is_away`</sub>
- Every edit gives the same terminals after undo and redo, and after saving and opening the file. <sub>`undo_redo_and_reopening_give_the_same_terminals`</sub>
- The terminals of an old drawing depend on where the contacts are, not on their ids. <sub>`the_terminals_do_not_depend_on_ids`</sub>
- Contacts left of the sheet origin are counted in the same order as the contact table. <sub>`contacts_at_negative_positions_follow_the_contact_table_order`</sub>
- A make contact changed into a break contact takes a break pole, and going back gives the first number again. <sub>`a_contact_changed_to_another_kind_takes_a_pole_of_that_kind`</sub>
- A larger contact configuration keeps the numbers in use; a smaller one takes the number only from contacts beyond it. <sub>`changing_the_configuration_keeps_the_numbers_that_still_exist`</sub>
- A contact beyond the configuration does not shift the numbers of the contacts that fit. <sub>`an_overflow_does_not_shift_the_other_contacts`</sub>
- Changeover contacts get their poles before make and break contacts borrow the rest. <sub>`changeover_contacts_come_before_borrowed_poles`</sub>
- The two halves of one changeover pole print the common terminal of that pole, never of another one. <sub>`a_borrowed_changeover_pole_prints_its_own_common_terminal`</sub>
- A pole that a deleted make contact had borrowed is free again for a changeover contact. <sub>`a_borrowed_pole_returns_to_a_changeover_pole`</sub>
- Changing the part moves each contact to the same pole of the new part, not to the first free one. <sub>`changing_the_part_keeps_the_order_of_the_poles`</sub>
- A part list that names the same terminals twice is refused, so two contacts never print the same numbers. <sub>`repeated_terminals_are_refused`</sub>
- The check names the relays whose terminal numbers come from the contact configuration, and not those with part data. <sub>`generated_terminals_are_reported`</sub>
- A duplicated sheet draws relays of its own, and the originals keep their terminals. <sub>`a_duplicated_sheet_has_its_own_poles`</sub>
- Adopting or discarding a comparison sheet leaves the terminals of the drawing as they were. <sub>`adopting_or_discarding_a_comparison_sheet_keeps_the_terminals`</sub>
- Two relays that end up with one reference keep one contact table that agrees with the pins on the drawing. <sub>`the_contact_table_agrees_with_the_pins_when_a_reference_is_shared`</sub>
- A pin that is one contact's symbol pin and another symbol's real terminal is refused, with specifications that work. <sub>`a_pin_that_is_also_a_real_terminal_is_refused`</sub>
- Terminals that swap the symbol's own pin numbers are never exchanged silently: the choice is asked for. <sub>`swapped_terminals_ask_for_a_choice`</sub>
- The netlist and the pin list carry a terminal only where it differs from the symbol pin. <sub>`a_terminal_equal_to_the_pin_is_not_repeated`</sub>
- A make contact on a changeover pole keeps that pole when the relay gets more poles. <sub>`a_make_contact_on_a_changeover_pole_keeps_it`</sub>
- Opening an old drawing prints exactly the contact table it had, for every small relay; only contacts beyond the configuration lose their number. <sub>`an_old_drawing_keeps_its_contact_table`</sub>
- Messages of verification, wiring and simulation name the terminal printed on the drawing, not the pin of the symbol. <sub>`messages_name_the_printed_terminal`</sub>
- A relay contact wired to a port without naming a contact is warned with the printed terminal. <sub>`the_port_warning_names_the_printed_terminal`</sub>

### electrical_tests

- A number with a prefix and unit is read into the base unit of the field. <sub>`input_with_prefix_and_unit_is_read`</sub>
- Text that holds more than one value, such as "3P 20A", is refused instead of being guessed. <sub>`input_with_several_numbers_is_refused`</sub>
- A value with the unit of another quantity is refused as a wrong unit. <sub>`input_with_another_unit_is_refused`</sub>
- A negative value, a ratio above 100 % and a fractional number of poles are refused. <sub>`input_out_of_range_is_refused`</sub>
- Values are shown with their unit, using m and k prefixes. <sub>`values_are_shown_with_their_unit`</sub>
- An entered value is stored on the device with its unit converted, and undo removes it again. <sub>`an_entered_value_is_stored_on_the_device_and_undone`</sub>
- An entry that cannot be read changes nothing. <sub>`an_unreadable_entry_changes_nothing`</sub>
- Entering a value removes the older attribute for the same item, so the attribute does not hide the entry, and undo brings both back. <sub>`an_entry_replaces_the_older_attribute`</sub>
- Removing an entered value goes back to the value of the parts database. <sub>`removing_an_entry_returns_to_the_part_value`</sub>
- An attribute written by the Link API, MCP or CLI is stronger than the entered and the part values. <sub>`an_attribute_is_stronger_than_the_stored_values`</sub>
- A direct current load with only its power and voltage gets the current from the two. <sub>`a_dc_load_current_comes_from_power_and_voltage`</sub>
- An alternating current load gets no current from its power, because AC is not calculated. <sub>`an_ac_load_current_is_not_derived`</sub>
- Copying a part under a new reference designator keeps the values entered for it. <sub>`a_copy_keeps_the_entered_values`</sub>
- The project settings are stored by a command, rejected when out of range, and restored by undo. <sub>`electrical_settings_are_stored_and_undone`</sub>
- Default settings are not written into the project file. <sub>`default_settings_are_not_saved`</sub>
- The panel shows where each value comes from, and offers the part value when the entry differs. <sub>`the_view_names_the_source_of_each_value`</sub>
- A value that could not be read stays visible as text and the item is shown as not set. <sub>`the_view_keeps_an_unreadable_old_value`</sub>
- A draft that cannot be read is marked with its reason before it is applied. <sub>`the_view_reports_a_bad_draft`</sub>
- Terminals and parts without a reference designator have no electrical section. <sub>`parts_without_an_electrical_role_have_no_view`</sub>
- With several parts of one role selected, differing values are marked as mixed; different roles show nothing. <sub>`several_parts_share_one_view`</sub>
- Opening an older drawing moves readable rating attributes to the device and leaves unreadable ones, listing what to check. <sub>`migration_moves_readable_values_and_lists_the_rest`</sub>
- After an old file is converted, a value that is read differently is listed as a change, and a value that cannot be read is listed as something to check. <sub>`the_conversion_list_separates_changes_from_values_to_check`</sub>
- Two parts that carry the same reference designator by mistake are separate devices, and each keeps its own value. <sub>`migration_keeps_each_duplicate_value`</sub>
- An AC voltage attribute is not moved into a plain voltage, so the alternating mark is not lost. <sub>`migration_keeps_an_ac_voltage_as_text`</sub>
- An older file that will change meaning keeps a copy of the original when it is saved. <sub>`saving_a_migrated_drawing_keeps_the_old_file`</sub>
- A parts database of the previous version gets the ratings column, keeps a copy, and reads typed ratings from the older columns. <sub>`an_older_parts_database_reads_typed_ratings`</sub>
- A copied or registered macro part carries the values entered for it, so pasting does not lose them. <sub>`a_macro_carries_the_entered_values`</sub>
- A drawing file of format 37 opens with its readable ratings moved to the devices and the rest listed for review. <sub>`a_format_37_file_is_migrated`</sub>
- A number is not accepted for a choice such as the kind of supply, and an empty text is not stored. <sub>`a_choice_refuses_a_number_and_text_must_not_be_empty`</sub>
- Decimal commas, thousands separators, shared units and percent in a current are refused; full-width digits are read. <sub>`input_is_never_partly_read`</sub>
- The pick-up voltage written as an attribute means the same in the panel and in the calculation. <sub>`the_panel_and_the_calculation_read_the_same_pickup`</sub>
- A value field such as "24V 5W" is shown as voltage and power, and an entered voltage is used with that power. <sub>`the_power_in_the_value_field_is_shown_and_used`</sub>
- The resistance in the value field of a resistor is shown, with or without the ohm sign. <sub>`the_resistance_comes_from_the_value_field`</sub>
- A part number in the value field is not shown as an old value that could not be read. <sub>`a_part_number_is_not_an_old_value`</sub>
- Values that differ between the selected parts are not represented by the value of the first part. <sub>`a_mixed_value_shows_no_text`</sub>
- A coil renamed away from its contacts keeps the values entered for it, and undo restores the drawing exactly. <sub>`a_renamed_coil_keeps_its_entered_values`</sub>
- A duplicated sheet keeps the entered values of every part on it. <sub>`a_duplicated_sheet_keeps_the_entered_values`</sub>
- Values carried by a copy are read back exactly, including percent, hertz and values with many digits. <sub>`carried_values_are_read_back_exactly`</sub>
- Opening an old drawing says that a part's rated current cannot be told from an entered one, and that it stays entered. <sub>`migration_says_when_the_source_is_unknown`</sub>
- An AC supply that older versions calculated as DC is listed when the drawing is opened. <sub>`migration_lists_ac_supplies`</sub>
- Every unreadable value is listed, however many there are, and opening the saved drawing again lists nothing. <sub>`migration_lists_every_unreadable_value_once`</sub>
- A part with a rating that cannot be read is refused and changes nothing; a readable text is stored as a number. <sub>`registering_a_part_checks_its_ratings`</sub>
- The AC voltage of a load in the parts database is not used as a DC voltage to work out a current. <sub>`an_ac_part_voltage_gives_no_dc_current`</sub>
- One unreadable item in the ratings copied from a part does not discard the others. <sub>`one_bad_part_rating_does_not_hide_the_others`</sub>
- A coil that joins an existing device never overwrites a value of that device; it only adds the missing ones. <sub>`joining_a_device_does_not_overwrite_its_values`</sub>
- The reference for the settings dialog holds the same ampacity table the verification uses, and the default settings. <sub>`the_reference_values_come_from_the_tables_in_use`</sub>

### Frame templates (plot frames)

- A template whose logo names a PNG next to it is listed with the image loaded as a data URI. <sub>`a_logo_png_next_to_the_template_is_loaded`</sub>
- A logo that is missing, too large or of an unknown type leaves the template listed without an image. <sub>`an_unusable_logo_leaves_the_template_listed_without_an_image`</sub>
- A JPEG logo is loaded with the image/jpeg type. <sub>`a_jpeg_logo_is_loaded_with_the_jpeg_type`</sub>
- A logo file name with an upper-case extension (LOGO.PNG) is accepted. <sub>`an_upper_case_logo_extension_is_accepted`</sub>
- Saving a template never writes the loaded image or the built-in flag into the file. <sub>`saving_does_not_write_the_loaded_image`</sub>
- A free title block field is printed where the template binds `{field.name}`; a name that is not set prints nothing. <sub>`free_fields_resolve_through_field_binds`</sub>
- The two bundled frame templates (JIS A3 landscape and JIS A4 portrait) are listed in that order with English and Japanese names, and both are valid. <sub>`the_two_bundled_frame_templates_are_listed_in_both_languages`</sub>
- Even without the resource directory, the frame templates compiled into the build are still available. <sub>`frame_templates_are_available_without_the_resource_directory`</sub>
- The jis-a3 template describes the current JIS frame: 10 mm margin, 4x6 zones with numeric columns and alphabetic rows, and a 120x32 mm title block anchored at the bottom-right corner. <sub>`the_jis_a3_template_describes_the_current_jis_frame`</sub>
- The jis-a4-portrait template is a 210x297 frame whose title block keeps the same cells as jis-a3 but is narrowed to 110 mm, with revision columns that still add up to the title-block width. <sub>`the_a4_portrait_template_narrows_the_same_title_block`</sub>
- Every documented bind resolves to its value: project name and sheet number/total, sheet name, latest revision, all title-block fields and the {date}/{scale}/{designer}/{approver} aliases. <sub>`every_documented_bind_resolves_to_its_value`</sub>
- {rev.latest} follows the newest revision row rather than the stored Rev field. <sub>`the_latest_revision_bind_follows_the_revision_table`</sub>
- An unknown bind becomes an empty string instead of an error, so a drawing with a typo in its template still prints. <sub>`an_unknown_bind_becomes_an_empty_string`</sub>
- Text with no binds is printed as is, and an unclosed brace is left alone instead of swallowing the rest of the line. <sub>`plain_text_and_unclosed_braces_are_left_alone`</sub>
- On its own, a sheet is bound as sheet 1 of 1 with an empty project name; inside a project it gets its real position. <sub>`a_lone_sheet_is_bound_as_sheet_one_of_one`</sub>
- Outside a project (a lone sheet) the project number bind is known but empty, since there is no project to read it from. <sub>`the_project_number_bind_is_empty_outside_a_project`</sub>
- Inside a project, the project number bind reads `Project::no` (G16), the same field `set_project_meta` writes. <sub>`the_project_number_bind_reads_the_project_number`</sub>
- A cell with fixed text prints it verbatim, braces included, while a cell with a bind resolves it. <sub>`a_fixed_text_cell_is_printed_verbatim`</sub>
- A template whose cell has both text and bind, or neither, is rejected with a message naming the cell. <sub>`a_cell_must_have_either_text_or_bind`</sub>
- The revision columns must be the four JIS columns and add up to the title-block width, otherwise the revision table would not line up with the title block. <sub>`the_revision_columns_must_add_up_to_the_title_block_width`</sub>
- Zero zone columns or rows, a negative margin and a zero-height title block are all rejected. <sub>`degenerate_frame_definitions_are_rejected`</sub>
- Two cells may carry the same bind and a cell may sit outside the title-block rectangle: both are normal (the company name is printed to the left of the block). <sub>`duplicate_binds_and_cells_outside_the_block_are_allowed`</sub>
- Frame templates the user drops into ~/MadakeCAD/templates/frames are listed after the bundled ones, and one with a bundled id replaces it. <sub>`user_frame_templates_are_listed_after_the_bundled_ones`</sub>
- A frame template file that is broken JSON, or valid JSON with an invalid definition, is reported with its path and reason while the other templates stay usable. <sub>`a_broken_frame_template_file_is_reported_with_its_path`</sub>
- Resolving no id at all, or an id nobody knows, both fall back to the bundled jis-a3 frame so the drawing still prints. <sub>`an_unknown_frame_template_id_falls_back_to_jis_a3`</sub>
- A sheet that names its own frame template is drawn with it, while a sheet without one follows the project's frame, and an unknown sheet frame falls back to the default. <sub>`a_sheet_frame_template_overrides_the_projects`</sub>
- A frame template is a paper-independent definition: it is drawn on whatever paper the sheet uses, so switching frames never resizes the sheet. <sub>`a_frame_template_does_not_change_the_paper_size`</sub>
- Zone labels come from the template: numeric columns count 1,2,3 and alphabetic rows run A,B,C wrapping back to A after Z. <sub>`zone_labels_follow_the_configured_style`</sub>
- The frame editor saves a user frame as {id}.json in the user folder, and the list then shows it as a user frame with the edits. <sub>`the_frame_editor_saves_a_user_frame_that_lists_back`</sub>
- Saving under the id of a bundled frame is refused and nothing is written, so the user must save under another name. <sub>`saving_over_a_bundled_frame_id_is_refused`</sub>
- A broken frame (revision columns not adding up to the title block width) or an id that cannot be a file name is refused and nothing is written. <sub>`an_invalid_frame_or_id_is_not_saved`</sub>
- Without the new items a template reports today's values: one margin on all four sides, thin rules, font sizes as written, the four classic revision columns. <sub>`a_template_without_the_new_items_keeps_todays_values`</sub>
- Margins given per side move the frame and the title block corner; the single margin is then ignored. <sub>`margins_per_side_move_the_frame_and_the_title_block`</sub>
- With capital-height sizes, a size of 3.6 mm is drawn with a 5 mm font. <sub>`capital_height_sizes_are_converted_to_font_sizes`</sub>
- The new items are optional keys: a template file written before them still loads, and saving a template that does not use them writes none of the new keys. <sub>`old_template_files_load_and_unused_items_are_not_written`</sub>
- A template that uses every new item survives a write and a read unchanged. <sub>`a_template_with_every_new_item_round_trips`</sub>
- Broken values are refused with a message that names the item. <sub>`invalid_new_items_are_refused_by_name`</sub>
- Values that are not finite numbers, too many columns, a column without width and bad mark or revision styles are refused by name. <sub>`more_invalid_items_are_refused_by_name`</sub>
- The mark and revision styles are optional too: defaults are 4 mm trim insets, 15 mm arms and an equilateral triangle 0.8 of the row high, and a template using every style item survives a write and a read. <sub>`mark_and_revision_styles_default_and_round_trip`</sub>
- The total number of sheets written in the title block does not count a layout-comparison copy, and the copy itself is never numbered above the total. <sub>`the_sheet_total_bind_ignores_layout_comparison_copies`</sub>
- The scale cell of the title block shows the sheet's scale on a panel sheet and the typed text on a schematic sheet. <sub>`the_scale_of_a_panel_sheet_fills_the_title_block`</sub>

### Geometry & coordinates

- snapped() rounds a coordinate to the nearest grid pitch (default 2.5 mm), so everything lands on the pin grid. <sub>`snapped_rounds_to_grid_pitch`</sub>
- translated() returns a shifted copy and never mutates the original point. <sub>`translated_shifts_without_mutation`</sub>
- distance_to() is the Euclidean distance (a 3-4-5 triangle measures 5). <sub>`distance_is_euclidean`</sub>
- An arc inside a symbol turns with the symbol, so the contactor's half circle keeps facing its moving contact at every rotation, and mirroring flips it without reversing the drawing direction. <sub>`arc_angles_follow_symbol_rotation_and_mirror`</sub>

### Harness boundaries

- A wire belongs to a harness only when every one of its points is inside the boundary. <sub>`a_fully_enclosed_wire_belongs_to_the_harness`</sub>
- A wire that touches the boundary line is still counted as inside (the line itself belongs to the harness). <sub>`a_wire_on_the_boundary_line_still_belongs`</sub>
- A wire that only partly overlaps the boundary does not belong to the harness. <sub>`a_partly_overlapping_wire_does_not_belong`</sub>
- A wire drawn completely outside the boundary does not belong to the harness. <sub>`a_wire_outside_the_boundary_does_not_belong`</sub>
- Looking up the harness of a wire returns the harness name, or an empty string when it belongs to none. <sub>`harness_name_lookup_is_empty_for_unassigned_wires`</sub>
- When harnesses are nested, a wire belongs to the smallest boundary that encloses it. <sub>`a_nested_harness_wins_over_the_outer_one`</sub>
- The wire count of a harness reports how many wires it currently encloses. <sub>`wire_count_reports_the_enclosed_wires`</sub>
- A new harness is named W1 on an empty sheet and takes the next free number after existing ones. <sub>`the_next_harness_name_continues_the_w_series`</sub>
- A rectangle drag produces four corner points regardless of the direction it was dragged in. <sub>`rect_points_normalize_the_drag_direction`</sub>

### history

- Only the newest 200 edits can be undone; the oldest one is dropped, and redo brings all 200 back. <sub>`only_the_newest_edits_can_be_undone`</sub>
- Commands run as one batch count as one edit toward the limit. <sub>`a_batch_counts_as_one_edit`</sub>
- The undo depth keeps growing by one per edit after old edits are dropped, so agent turns still know which edits are theirs. <sub>`the_depth_keeps_counting_past_the_limit`</sub>
- An agent turn made after old edits were dropped can still be undone as one, and only that turn. <sub>`a_later_agent_turn_can_still_be_reverted`</sub>
- An agent turn whose oldest edits were already dropped is not undone in part; the drawing stays as it is. <sub>`a_turn_with_dropped_edits_is_refused`</sub>
- Dropped edits of the user do not stop the revert of the agent edits that are still in the history. <sub>`dropped_user_edits_do_not_block_a_revert`</sub>
- Opening another drawing starts the history and its depth again from zero. <sub>`a_replaced_project_starts_from_zero`</sub>
- After the user took an agent turn back with undo, reverting that turn from the chat does not touch a newer agent edit. <sub>`reverting_an_undone_turn_keeps_newer_agent_edits`</sub>
- When only the end of an agent turn was undone, reverting the turn takes back what is left of it and keeps newer agent edits. <sub>`reverting_a_partly_undone_turn_takes_back_only_what_is_left`</sub>
- An agent turn that was undone and then redone can still be reverted from the chat. <sub>`a_redone_turn_can_still_be_reverted`</sub>
- The number of agent edits left of a turn goes down with each undo, comes back with each redo, and does not count edits by hand or later edits. <sub>`the_edits_left_of_a_turn_follow_undo_and_redo`</sub>
- An edit that was reverted through one turn is skipped by the revert of an overlapping turn, until the first revert is undone. <sub>`an_edit_is_reverted_only_once`</sub>
- When a later edit already brought the drawing back, reverting the turn changes nothing and the turn counts as reverted; undoing that later edit makes the turn count again. <sub>`a_revert_without_any_change_still_settles_the_turn`</sub>
- Edits dropped by the 200-edit limit still count as left in the drawing, and reverting their turn is refused. <sub>`dropped_edits_still_count_as_left`</sub>
- A reverted turn stays reverted when its edits, and later the revert itself, are dropped by the 200-edit limit. <sub>`a_reverted_turn_stays_reverted_past_the_limit`</sub>
- Opening another drawing during a turn leaves only the edits made after it in the turn. <sub>`a_turn_keeps_only_the_edits_made_after_the_drawing_was_replaced`</sub>

### Project file I/O (.mdkproj)

- The hash of a drawing matches the hash of the text that saving it writes, so a saved drawing is recognised as unchanged. <sub>`the_hash_of_a_drawing_matches_the_saved_text`</sub>
- Every file format version from 2 to the current one has exactly one entry in the table of format changes, in order, with a description. <sub>`every_format_version_has_one_migration_step`</sub>
- Opening an older file runs the steps after its version, first on the file's raw contents and then on the loaded drawing, and reports what could not be placed and which version was opened. <sub>`an_older_file_runs_the_raw_part_and_then_the_typed_part`</sub>
- A file edited by hand to a wire number format that cannot work (step 0) opens with the default format and a message, its numbers stay, and numbering then finishes. <sub>`a_file_with_an_unusable_wire_number_format_opens_with_the_default`</sub>
- A file already at the current version runs no conversion and has nothing to report. <sub>`a_current_file_runs_no_step`</sub>
- A conversion that fails stops the opening with its error instead of giving a half converted drawing. <sub>`a_failing_step_refuses_to_open_the_file`</sub>
- A file saved in a newer format is refused and the message names both versions. <sub>`a_newer_file_is_refused_before_its_contents_are_read`</sub>
- The first save after a conversion that changes meaning keeps the old file under a name with its version, and later saves leave that copy alone. <sub>`the_first_save_after_a_meaning_changing_step_keeps_the_old_version`</sub>
- Saving after a conversion that keeps the meaning makes no extra copy of the old file. <sub>`a_step_that_keeps_the_meaning_makes_no_versioned_backup`</sub>
- When the copy of the old version cannot be written, the save is refused and the old file stays as it was. <sub>`a_versioned_backup_that_cannot_be_written_refuses_the_save`</sub>
- Reading a file through the step that changes its raw contents gives exactly the same drawing as reading it directly, down to the last digit of every coordinate. <sub>`reading_through_the_raw_part_keeps_every_digit`</sub>
- A file in which the same item is written twice (for example after a bad merge) is refused instead of silently keeping only one of them. <sub>`a_file_with_an_item_written_twice_is_refused`</sub>
- A file whose format version is missing or is not a whole number is refused. <sub>`a_file_without_a_usable_version_is_refused`</sub>
- The version of the file about to be replaced is read from its first lines, and a file written in another order is still understood. <sub>`the_version_of_the_file_on_disk_is_read_from_its_head`</sub>
- When a copy with the same name was left by another drawing, the old file is kept under a numbered name and the other copy is not touched. <sub>`a_versioned_backup_of_another_drawing_is_not_mistaken_for_this_one`</sub>
- Saving over a file that is not a project, or that is in a newer format, makes no copy with a version, and its contents stay in the usual .bak file. <sub>`overwriting_a_file_without_an_older_version_keeps_only_the_usual_backup`</sub>
- A refused save over a read-only file of an older version leaves the folder as it was. <sub>`a_refused_save_over_a_read_only_old_file_leaves_no_copy`</sub>
- Saving through a link keeps the copy of the old version next to the real file, and the link stays a link. <sub>`a_versioned_backup_through_a_link_is_kept_next_to_the_real_file`</sub>
- A version 19 project file opens in this build and becomes the current version, with no revision or title block data lost. <sub>`a_version_19_project_migrates_to_the_current_version`</sub>
- A project saved to .mdkproj and loaded back is identical, including all entities. <sub>`project_file_roundtrip`</sub>
- The name shown for the copy of the old file is the name the first save really creates, also when an older copy already has the usual name. <sub>`the_planned_copy_name_is_the_one_the_first_save_creates`</sub>
- No copy of the old file is announced when the conversion keeps the meaning, so no copy will be made. <sub>`no_copy_is_planned_for_a_conversion_that_keeps_the_meaning`</sub>
- Wire numbers that start printing on unnumbered wires of other sheets are reported as a change, with nothing for the user to enter. <sub>`borrowed_wire_numbers_are_reported_as_a_change`</sub>
- Saving over an existing file keeps the previous content next to it as a .bak file. <sub>`saving_over_a_file_keeps_the_previous_content_as_a_backup`</sub>
- Saving in two steps (make the file text first, write it later) writes the same file as a normal save and keeps the previous content as a .bak file. <sub>`saving_prepared_text_writes_the_same_file_as_a_normal_save`</sub>
- The text made for a two-step save is a snapshot: edits made after it was taken are not in the saved file. <sub>`prepared_text_does_not_follow_later_edits`</sub>
- Only one backup is kept: the third save replaces the backup with the second content. <sub>`only_the_latest_previous_content_is_kept_as_a_backup`</sub>
- The first save of a new file makes no backup and leaves no other file in the folder. <sub>`the_first_save_makes_no_backup_and_leaves_no_temporary_file`</sub>
- A save that cannot finish leaves the existing file exactly as it was and no half-written file beside it. <sub>`a_save_that_fails_leaves_the_existing_file_untouched`</sub>
- A read-only drawing is not replaced: the save is refused and the file and its folder stay as they were. <sub>`a_read_only_file_is_not_replaced`</sub>
- When the backup cannot be written, the error names the backup file and suggests saving under another name. <sub>`a_backup_that_cannot_be_written_is_named_in_the_error`</sub>
- Saving through a symbolic link replaces the file the link points to and keeps the link. <sub>`saving_through_a_link_replaces_the_file_it_points_to`</sub>
- A saved file keeps the access rights the file had before the save. <sub>`a_saved_file_keeps_its_access_rights`</sub>
- A storage that cannot flush to disk is not a reason to refuse a save, but a full disk is. <sub>`only_an_unsupported_flush_is_ignored`</sub>
- Saving into a folder that does not exist is refused with an error instead of creating anything. <sub>`saving_into_a_missing_folder_is_refused`</sub>
- The saved .mdkproj file is pretty-printed JSON with a format_version field, so it diffs well in git. <sub>`saved_file_is_pretty_json_with_format_version`</sub>
- Loading a missing file returns an error instead of panicking. <sub>`loading_missing_file_is_an_error`</sub>
- A project file saved before the PLC assignment table existed still opens: it gets an empty table and is brought up to the current format version. <sub>`an_old_project_file_opens_with_an_empty_plc_assignment_table`</sub>
- A project file saved before frame templates existed opens with no frame template set, which means it is drawn with the default JIS A3 frame exactly as before. <sub>`an_old_project_file_opens_with_the_default_frame_template`</sub>
- A project file saved before panel layouts existed opens with every sheet as a schematic sheet and is brought up to the current format version. <sub>`an_old_project_file_opens_with_schematic_sheets`</sub>
- A project file saved before shapes existed opens exactly as it was, with no shapes on its sheets, and is brought up to the current format version. <sub>`an_old_project_file_opens_without_any_shapes`</sub>
- A project file from the version that introduced shapes still opens with its shapes intact, so a drawing made back then looks the same today. <sub>`a_project_file_from_the_version_that_introduced_shapes_keeps_them`</sub>
- A project file saved before the note leader line existed opens with every note's leader target unset, so no note draws a leader line, and is brought up to the current format version. <sub>`an_old_project_file_opens_with_no_leader_targets`</sub>
- A shape drawn on a sheet survives a save and reload with its kind, points and look unchanged. <sub>`a_shape_survives_a_save_and_reload`</sub>
- A panel sheet and the panel entities on it survive a save and reload unchanged. <sub>`a_panel_sheet_survives_a_save_and_reload`</sub>
- A project file saved before text styling existed opens with every note unstyled (left-aligned, default colour, not bold) and is brought up to the current format version. <sub>`an_old_project_file_opens_with_unstyled_notes`</sub>
- Unnumbered block pins, spacer and caption rows and the block text size arrived in file format version 29, so a version 28 file is brought up to the current version. <sub>`block_pin_rows_arrived_in_version_twenty_nine`</sub>
- The fixed mark on wire numbers arrived in file format version 33: an older file opens with no wire number fixed, and a fixed mark survives save and load while unmarked wires are written as before. <sub>`the_fixed_wire_number_mark_survives_save_and_load`</sub>
- Opening a file clears a fixed mark that sits on a wire without a wire number, and keeps the mark of a numbered wire. <sub>`loading_clears_a_fixed_mark_without_a_number`</sub>
- A version 28 file opens as the current version with its blocks drawn exactly as before, and a block with unnumbered pins, spacer and caption rows and a text size survives save and load with the same drawing. <sub>`block_rows_and_text_size_survive_save_and_load`</sub>
- A project that uses the power rail and the connector contact is saved and loaded back unchanged, and these symbols need no new file format because symbol definitions live in the library, not in the project. <sub>`drawing_aid_symbols_need_no_new_file_format`</sub>
- A version 27 file opens as version 28 with sheets in the zone style, the style survives save and load, and the default style is not written to the file. <sub>`xref_style_loads_from_old_files_and_round_trips`</sub>
- A version 29 file opens in this build with its cross-reference style unchanged, and a sheet set to show no cross-references keeps that setting through save and load. <sub>`hidden_cross_references_round_trip`</sub>
- A version 30 file opens in the current version with every sheet following the project frame, and a sheet's own frame template survives save and load; a sheet without one writes nothing. <sub>`a_sheet_frame_template_round_trips`</sub>
- A version 23 project file opens in this build and becomes the current version; its sheets get the default wire weight and still show their wire notes. <sub>`a_version_23_file_opens_as_the_current_version`</sub>
- A version 22 project file opens in this build and becomes the current version; its blocks keep their attributes and pins unchanged. <sub>`a_version_22_file_opens_as_the_current_version`</sub>
- A version 21 project file opens in this build and becomes the current version; its blocks keep their attributes and their 5 mm pins. <sub>`a_version_21_file_opens_as_the_current_version`</sub>
- A project with a stroke font round-trips through the file; a project without one writes no text_font key. <sub>`text_font_round_trips_and_is_omitted_when_unset`</sub>
- A version 17 file without ports loads unchanged apart from being moved up to the current version. <sub>`a_version_17_file_loads_unchanged`</sub>
- A cable with a single-line run is saved under the entity kind "run_cable" and comes back with its run and core ends; such a file has no entity of kind "cable". <sub>`a_run_cable_is_saved_as_run_cable_and_round_trips`</sub>
- A "run_cable" entry whose run is empty (for example after hand-editing the file) opens as a plain definition-line cable and is written back with the kind "cable". <sub>`a_run_cable_without_a_run_opens_as_a_plain_cable`</sub>
- A file saved by a newer MadakeCAD (a higher format version) is refused with a message naming both versions, instead of being opened with parts missing. <sub>`a_file_from_a_newer_app_is_refused`</sub>
- A cable with its definition line, core assignments, shield and length survives a save and reload unchanged. <sub>`a_cable_round_trips_through_a_saved_file`</sub>
- A version-13 file, written before PLC drawing settings could be saved, opens with no saved settings. <sub>`a_version_13_file_opens_without_saved_plc_settings`</sub>
- A project file saved before tidy variants existed opens with every sheet an ordinary sheet (no variant mark), and is brought up to the current format version. <sub>`an_old_project_file_opens_with_no_variant_marks`</sub>
- A project file saved before the wire part-number legend block existed opens with no legend blocks at all, and is brought up to the current format version. <sub>`an_old_project_file_opens_without_any_wire_legends`</sub>
- A wire part-number legend block placed on a sheet survives a save and reload with its place unchanged. <sub>`a_wire_legend_survives_a_save_and_reload`</sub>
- A project file saved before the project number existed opens with no project number set, so the `{project.no}` title-block bind stays blank exactly as before, and is brought up to the current format version. <sub>`an_old_project_file_opens_with_no_project_number`</sub>
- A drawing saved before the annotation text height existed opens at the default 2.0mm, so its notes look exactly as before. <sub>`an_old_project_file_opens_with_the_default_annotation_text_height`</sub>
- The annotation text height set on a sheet is saved to the file and comes back on reload. <sub>`the_annotation_text_height_survives_a_save_and_reload`</sub>
- A panel drawn before item numbers existed opens with no balloons at all: the footprints keep their place and can be numbered whenever the drawing is next tidied up. <sub>`an_old_panel_file_opens_without_item_numbers`</sub>
- The frame template chosen for a project is saved to the file and comes back on reload. <sub>`the_frame_template_survives_a_save_and_reload`</sub>
- A format 2 file (no FreeCAD links, wires without a length source) opens with an empty link list and every wire length marked as manual. <sub>`a_format_2_file_opens_with_empty_mech_links_and_manual_lengths`</sub>
- A format 3 file whose FreeCAD links have no placement opens with those links unplaced, and a link with a placement round-trips through save and load. <sub>`a_format_3_file_opens_with_unplaced_links_and_placements_round_trip`</sub>
- A file written by the cloud build (its own format 4, with FreeCAD links and a wire length measured in FreeCAD) opens with those fields intact and is rewritten as the current merged format version. <sub>`a_cloud_format_4_file_keeps_its_mech_links_and_length_source`</sub>
- A block with port contacts is saved under the kind "port_block" and comes back as a symbol with its contacts, while the same project sent over IPC/MCP still says "symbol". <sub>`a_port_block_is_saved_as_port_block`</sub>
- A project without port contacts is written byte for byte as serde writes it (no key reordering), with plain blocks still "symbol". <sub>`a_project_without_ports_is_written_unchanged`</sub>
- A "port_block" entry without contacts (hand-edited) opens as a plain symbol. <sub>`a_port_block_without_contacts_opens_as_a_symbol`</sub>
- A block whose contacts were all removed again is saved with the kind "symbol", so older builds can open the file again. <sub>`a_block_whose_contacts_were_removed_is_saved_as_symbol_again`</sub>
- Regression test (already passes): a version 18 file with a port block opens unchanged apart from being moved up to the current version. <sub>`a_version_18_file_loads_unchanged`</sub>
- A block whose pins have only connectors (no contacts) is also saved under the kind "port_block" and comes back with its connectors, IPC/MCP JSON still says "symbol", and once its connectors are removed it is saved as "symbol" again. <sub>`a_block_with_connectors_is_saved_as_port_block`</sub>
- A version 24 project file opens in this build and becomes the current version; wires stay solid at the sheet's weight, outlines keep their weight and the text font has no fixed pen. <sub>`a_version_24_file_opens_as_the_current_version`</sub>
- A version 26 project file opens as version 27 with no study cases, and study cases survive save and load. <sub>`sim_cases_load_from_old_files_and_round_trip`</sub>
- A version 31 project file, whose study cases have no operated devices, opens as the current version with an empty list; the operated devices arrived in version 32. <sub>`a_version_31_study_case_loads_without_operated_devices`</sub>
- The devices a study case operates survive save and load. <sub>`operated_devices_of_a_study_case_round_trip`</sub>
- A file from before panel sheets had a scale opens with every sheet at 1:1. <sub>`a_project_without_a_scale_opens_at_one_to_one`</sub>

### leader

- A leader line drawn from a note above its target starts at the midpoint of the note's bottom edge and ends at the nearest point on the target's top edge. <sub>`a_leader_above_its_target_runs_from_the_bottom_edge_to_the_top`</sub>
- A leader line drawn from a note beside its target runs horizontally from the note's near vertical edge to the target's bounding box. <sub>`a_leader_beside_its_target_runs_horizontally`</sub>
- leader_for follows a note that is moved: recomputing after the note's position changes yields a different geometry without touching the model. <sub>`leader_for_recomputes_after_the_note_moves`</sub>
- leader_for returns None when leader_to is unset, so an ordinary note draws no leader line. <sub>`leader_for_is_none_without_a_leader_target`</sub>
- A leader aimed at a symbol ends on exactly the outline the drawing shows: the placement point is always inside it, and a text mark inside the symbol counts as its own reference point, not as a box of letters. <sub>`a_leader_targets_exactly_the_outline_the_drawing_shows`</sub>
- A leader aimed at a symbol carrying pin-group brackets stops outside the caption beside them, not on the symbol body, because the brackets and captions are drawn with the symbol and a line ending on top of them would be harder to read. <sub>`a_leader_stops_outside_a_symbols_pin_group_caption`</sub>
- entity_bounds resolves a symbol instance's bounding box from its definition, so a leader can target a symbol. <sub>`entity_bounds_resolves_a_symbol_instance`</sub>
- The box of a note turned 90, 180 or 270 degrees is turned about its anchor with the text, so selection and leaders follow what is drawn; an unturned note keeps its box. <sub>`the_box_of_a_turned_note_turns_about_its_anchor`</sub>

### Circuit macros

- Saving a macro stores every coordinate relative to the base point, which is the pin closest to the bottom-left of the selection. <sub>`saving_a_macro_uses_the_bottom_left_pin_as_the_base_point`</sub>
- When the selection has no symbol pins at all, the base point falls back to the bottom-left corner of the bounding box. <sub>`the_base_point_falls_back_to_the_bounding_box_corner_without_pins`</sub>
- Wire numbers are dropped when a macro is saved (they are renumbered per drawing), while net labels are kept as part of the circuit. <sub>`saving_a_macro_drops_wire_numbers_but_keeps_net_labels`</sub>
- Saving refuses an empty selection, and an entity id that is not on the sheet is reported instead of silently skipped. <sub>`saving_a_macro_refuses_an_empty_or_unknown_selection`</sub>
- A macro saved without an id gets a stable one derived from its name, so the save dialog only has to ask for a name. <sub>`a_macro_without_an_id_derives_one_from_its_name`</sub>
- Macros whose names differ only in Japanese text get different ids and different files, so saving one does not overwrite the other. <sub>`macros_with_different_japanese_names_do_not_share_a_file`</sub>
- Characters that cannot be part of a file name are replaced in the macro's file name, so a name like "A/B: 1" cannot leave the macros folder. <sub>`a_macro_file_name_never_leaves_the_folder`</sub>
- Inserting a macro puts its base point exactly under the cursor position. <sub>`inserting_a_macro_lands_the_base_point_on_the_cursor`</sub>
- Inserting a macro rotated turns the whole circuit around the insertion point and turns each symbol with it. <sub>`inserting_a_macro_rotated_turns_the_whole_circuit`</sub>
- Inserting a macro renumbers its reference designators from the highest one already used in the project, keeping the macro's own relations (K1/K2 stay two different relays, and a coil and its contact keep sharing one designator). <sub>`inserting_a_macro_renumbers_references_after_the_existing_ones`</sub>
- Any wire number left in a hand-written macro file is cleared on insert, so numbering always belongs to the drawing it lands in. <sub>`wire_numbers_in_a_macro_file_are_cleared_on_insert`</sub>
- A macro can be inserted mirrored left-right or up-down, mirroring before rotating, and its parts stay wired. <sub>`inserting_a_macro_mirrored_keeps_the_circuit_wired`</sub>
- A macro can hold alternative variants: the default commands are variant "A" and any other key picks its own circuit. <sub>`a_variant_can_be_chosen_when_inserting`</sub>
- An unknown variant key is refused with an error naming the key, and the drawing is left untouched. <sub>`an_unknown_variant_key_is_refused`</sub>
- Inserting a macro is one edit: a single undo takes the whole circuit back out, and a single redo brings it back. <sub>`inserting_a_macro_is_undone_in_one_step`</sub>
- Saving a circuit as a macro and inserting it back at its base point reproduces the drawing exactly: same pins, wires, junctions and labels at the same coordinates. <sub>`a_saved_macro_reproduces_the_drawing_when_inserted_back`</sub>
- A motor circuit saved as a macro can be inserted twice into another sheet: the two copies never share a reference designator and the drawing still passes verification with no errors or ERC warnings. <sub>`a_macro_inserted_twice_keeps_references_unique_and_passes_verification`</sub>
- Macros are written to and listed from the user's macros folder, and a file that is not a valid macro is reported with its path and reason while the others stay usable. <sub>`macros_round_trip_through_the_user_folder_and_broken_files_are_reported`</sub>
- A macro file written before value sets existed still loads and inserts: it simply has no placeholders and no value sets. <sub>`a_macro_file_without_placeholders_still_loads_and_inserts`</sub>
- Choosing a value set on insert writes its values into the value field of the symbols the placeholder points at. <sub>`a_chosen_value_set_fills_in_the_value_field_of_its_targets`</sub>
- A placeholder can point at a named attribute (attrs.<name>) instead of the value field, so ratings and part numbers land in their own slots. <sub>`a_placeholder_can_write_into_a_named_attribute`</sub>
- One value of a value set reaches every target of its placeholder at once, across several symbols and fields, and a value set can carry several keys. <sub>`one_value_set_updates_every_target_of_every_key_at_once`</sub>
- Inserting without choosing a value set leaves every field exactly as it was saved. <sub>`inserting_without_a_value_set_keeps_the_saved_values`</sub>
- An unknown value set id is refused with the id in the message, and nothing is placed. <sub>`an_unknown_value_set_id_is_refused_and_places_nothing`</sub>
- A value set that points at an entity the macro does not contain is refused, and none of its other values are applied either (no half-filled circuit). <sub>`a_target_that_is_not_in_the_macro_is_refused_without_applying_anything`</sub>
- A value set naming a placeholder key the macro does not declare is refused with the key in the message. <sub>`a_value_set_key_without_a_placeholder_is_refused`</sub>
- Saving refuses a placeholder that points outside the selection or writes into a field that does not exist, so a macro can never be saved with a target it cannot reach. <sub>`saving_refuses_a_placeholder_target_outside_the_selection_or_an_unknown_field`</sub>
- Inserting with a value set is still one edit: a single undo takes the whole circuit, values and all, back out. <sub>`inserting_with_a_value_set_is_still_undone_in_one_step`</sub>
- Placeholders and value sets survive the round trip through the macros folder, so a macro saved with them can be inserted later with any of its value sets. <sub>`placeholders_and_value_sets_round_trip_through_the_user_folder`</sub>
- Inserting into a sheet that is not in the project is refused, and an unknown macro id is refused by name. <sub>`inserting_into_an_unknown_sheet_or_by_an_unknown_id_is_refused`</sub>
- Saving a selection under an existing macro with a new variant key adds that variant and keeps the default and the other variants as they were. <sub>`saving_with_a_new_variant_key_adds_a_variant_to_the_existing_macro`</sub>
- Saving under a variant key that is already registered replaces only that variant; key A replaces the default circuit. <sub>`saving_over_a_registered_variant_replaces_only_that_variant`</sub>
- A variant key must be a single letter from A to Z; an empty key, two letters or a digit is refused. <sub>`a_variant_key_must_be_one_letter`</sub>
- A placeholder follows a new variant to the symbol with the same designator, so inserting that variant with a value set fills it in too. <sub>`placeholders_follow_a_new_variant_by_designator`</sub>
- Without a variant key, or when no existing macro is given, saving makes a new macro exactly as before. <sub>`saving_without_a_variant_or_existing_macro_makes_a_new_macro`</sub>
- A harness copied with the cable selected before its wires and part is saved with the cable last, pastes in one edit, and the pasted cable's cores point at the pasted wires and part. <sub>`a_cable_selected_first_pastes_after_its_wires`</sub>
- Tags with leading zeros such as K01 are renumbered too and keep their zero padding, so inserting a macro twice never repeats a tag. <sub>`zero_padded_tags_are_renumbered_with_their_padding`</sub>
- When the next number needs more digits than the padding, the tag simply grows (K009 becomes K010). <sub>`a_padded_tag_grows_past_its_padding`</sub>
- K1 and K01 written in one macro are two different devices and get two different new tags. <sub>`tags_that_differ_only_in_padding_stay_two_devices`</sub>
- A coil and its contact that share one zero-padded tag still share the new tag after insertion. <sub>`a_coil_and_contact_keep_sharing_a_padded_tag`</sub>
- Cable tags are renumbered on insert, so inserting a macro twice does not create two cables with the same tag. <sub>`cable_tags_are_renumbered_on_insert`</sub>
- A cable already in the drawing raises the starting number of the inserted cable. <sub>`an_existing_cable_raises_the_starting_number`</sub>
- A connector that names its mating connector (mates_with) still points at its partner after both are renumbered. <sub>`a_mating_connector_reference_follows_the_new_tags`</sub>
- Net labels used only inside a macro get their own name per copy, so two inserted copies are never wired together, while each copy stays connected inside. <sub>`internal_labels_get_a_different_name_in_each_copy`</sub>
- A label whose name already names a net in the drawing keeps that name and joins it. <sub>`a_label_that_exists_in_the_drawing_keeps_its_name`</sub>
- A wire number in the drawing also counts as an existing net name, so a label with that name keeps it. <sub>`a_label_matching_a_wire_number_keeps_its_name`</sub>
- A power mark in the drawing also counts as an existing net name, so inserted labels with that name keep it and join the power net. <sub>`a_label_matching_a_power_mark_in_the_drawing_keeps_its_name`</sub>
- When the macro itself holds a power mark, its labels with the same name are not renamed, so they stay on that power net. <sub>`a_label_matching_a_power_mark_in_the_macro_keeps_its_name`</sub>
- When the drawing already has the port name or one of its contact names, the inserted port label and contact labels all keep their names and join it. <sub>`port_and_contact_labels_keep_their_names_when_the_drawing_has_one_of_them`</sub>
- A new port name skips numbers whose contact names are already in the drawing. <sub>`a_new_port_name_skips_numbers_used_by_contact_labels`</sub>
- A label used only once in the macro is a connection to the outside, so its name is kept. <sub>`a_label_used_once_keeps_its_name`</sub>
- A new internal label name skips numbers already taken by the drawing or by another label of the macro. <sub>`a_new_label_name_skips_names_already_taken`</sub>
- When a sheet is left out of the comparison, its label names do not count as existing nets (they are still avoided as new names), while its tags still count as used. <sub>`renaming_can_leave_one_sheet_out_of_the_label_comparison`</sub>

### Manufacturing outputs (harness table / mark tubes / wire cut)

- A row of the wire cut list carries the part number, size, Japanese colour name, length and both terminations of one connection. <sub>`a_cut_row_has_part_size_colour_length_and_both_terminations`</sub>
- A connection without a length leaves the length blank, never 0, and the list says how many are missing. <sub>`a_missing_length_stays_blank_and_is_counted`</sub>
- Cable cores and terminal strip jumpers are not cut as single wires, so the cut list leaves them out. <sub>`the_cut_list_leaves_out_cable_cores_and_jumpers`</sub>
- Wires on two sheets joined by a net label are one wire to cut, not one per sheet. <sub>`a_connection_across_sheets_is_one_wire`</sub>
- A wire of a supply or ground net shows the net name in place of a number, and a wire with neither stays blank. <sub>`supply_names_stand_in_for_numbers`</sub>
- Rows are sorted by wire number as numbers (2 before 10), and rows without a number come last. <sub>`cut_rows_are_sorted_by_wire_number`</sub>
- The sheets made to compare panel layouts are copies and do not add wires to the manufacturing outputs. <sub>`check_variant_sheets_are_left_out`</sub>
- A wire that makes no connection (a loose end) is not listed, and the list says how many there are. <sub>`a_loose_wire_is_counted_not_listed`</sub>
- The harness table lists the connections of each harness with ends, length and terminations, in natural order of the harness names (H2 before H10). <sub>`the_harness_table_lists_connections_by_harness`</sub>
- Boundaries with the same name, also on different sheets, are one harness. <sub>`harnesses_with_one_name_are_one_group`</sub>
- Connections outside every harness are not listed in the harness table, and their number is shown. <sub>`connections_in_no_harness_are_counted`</sub>
- A cable reference is not a harness: a core is listed in the harness table only when a harness boundary encloses its drawn wire. <sub>`a_cable_reference_is_not_a_harness`</sub>
- The mark tube data has one row for each end of a connection, with the wire number, the terminal, the far end and a quantity of 1. <sub>`mark_tubes_have_one_row_per_connection_end`</sub>
- Both ends of a cable core get a mark tube row with the core name, and a jumper gets none. <sub>`mark_tubes_cover_cores_but_not_jumpers`</sub>
- The CSV writes the notes after the rows, and protects a value that a spreadsheet would run as a formula while keeping +24V as typed. <sub>`the_csv_protects_formulas_and_ends_with_the_notes`</sub>
- A drawing without connections gives the three outputs with headings only. <sub>`an_empty_drawing_gives_headings_only`</sub>
- A connection whose wires run through two harnesses is one row naming both, so its length is not counted twice. <sub>`a_connection_through_two_harnesses_is_one_row`</sub>
- A wire inside a harness that makes no connection is counted in the harness table's notes. <sub>`a_loose_wire_inside_a_harness_is_counted`</sub>
- A wire inside a harness counts for every connection that runs through it, also when a branch shares it with another connection. <sub>`every_connection_through_a_harness_wire_is_listed`</sub>
- A connection in a harness without a name is listed last as (名前なし), not counted as being outside every harness. <sub>`a_harness_without_a_name_is_visible`</sub>
- A wire that only crosses a harness boundary, with a part of it outside, does not belong to the harness, and nested boundaries give the inner name. <sub>`a_crossing_wire_is_outside_and_the_inner_boundary_wins`</sub>
- A cable core without a wire of its own takes the wire number of its net, also from a wire on another sheet. <sub>`a_cable_core_takes_the_wire_number_of_its_net`</sub>
- A second wire between the same two terminals is a wire to cut and mark too, with its own length and the termination of the rules. <sub>`a_parallel_wire_has_its_own_rows`</sub>
- The length of a wire that two connections share is printed once, for the connection that uses all of it; the other one needs a length recorded on the connection. <sub>`the_length_of_a_shared_wire_is_printed_once`</sub>

### mate

- Two connectors that declare each other as their mate, with matching pole counts, produce no ERC finding at all. <sub>`a_reciprocated_matching_pair_has_no_erc_findings`</sub>
- A connector that declares a mate with a different pole count gets a pole-mismatch warning. <sub>`a_pole_count_mismatch_is_a_warning`</sub>
- A connector that declares a mate the other side does not declare back gets an informational one-sided-declaration finding. <sub>`a_one_sided_declaration_is_info`</sub>
- Declaring an unknown reference designator as a mate is a warning, and so is declaring oneself. <sub>`an_unknown_or_self_reference_is_a_warning`</sub>
- A connector with no `mates_with` attribute produces no mate-related finding at all. <sub>`a_connector_with_no_declaration_is_silent`</sub>
- A terminal block, even though it shares the "connector" category, is not treated as a mating connector (no mate diagnostics, even with the attribute set). <sub>`a_terminal_block_is_not_a_mating_connector`</sub>
- Two mated connectors on the same sheet within 50mm produce exactly one drawn mate link. <sub>`a_close_pair_on_one_sheet_produces_one_mate_link`</sub>
- Two mated connectors more than 50mm apart on the same sheet produce no drawn mate link (the reports still carry the pair). <sub>`a_far_pair_produces_no_mate_link`</sub>
- The mate declared on a connector instance is what the wire list / from-to report's mate column reads. <sub>`declared_mate_reads_the_attribute`</sub>

### Document model

- Field names are short lower-case identifiers; anything else is refused. <sub>`free_field_names_are_lower_case_identifiers`</sub>
- A revision row written before the new fields loads with them empty, and empty ones are not written back. <sub>`old_revision_rows_load_with_empty_new_fields`</sub>
- Paper sizes follow ISO A-series dimensions, and portrait orientation swaps width and height. <sub>`paper_sizes_match_iso_and_orientation_swaps`</sub>
- A new project starts with one sheet named "Sheet1", the current file format version, an empty PLC assignment table and no explicit frame template (so it uses the default JIS A3 frame). <sub>`new_project_has_one_default_sheet`</sub>
- Entity::translate moves every coordinate of the entity: all wire points, or the anchor of symbols/labels/text. <sub>`translate_moves_all_coordinates`</sub>
- A new sheet is a schematic sheet, and a panel-layout sheet is a separate sheet kind recorded in the file. <sub>`a_new_sheet_is_schematic_and_a_panel_sheet_is_a_separate_kind`</sub>
- A sheet saved before panel layouts existed carries no sheet kind, and it opens as an ordinary schematic sheet. <sub>`a_sheet_without_a_kind_opens_as_a_schematic_sheet`</sub>
- The sheet kind travels as JSON in snake_case ("schematic" / "panel"). <sub>`the_sheet_kind_is_serialized_in_snake_case`</sub>
- Moving a panel sheet moves its panel entities too: outline, duct and footprint move by their top-left corner, and a DIN rail moves along both axes. <sub>`translate_moves_panel_entities`</sub>
- Panel entities travel as JSON under their own kind tags, so any client can send them. <sub>`panel_entities_have_their_own_json_kind_tags`</sub>
- A note written before text styling existed opens with the look it always had: left-aligned, plain black, not bold. <sub>`an_old_note_opens_with_the_previous_look`</sub>
- The text anchor travels as JSON in snake_case ("start" / "middle" / "end"). <sub>`the_text_anchor_is_serialized_in_snake_case`</sub>
- A styled note keeps its anchor, colour token and bold flag through a JSON round trip. <sub>`a_styled_note_survives_a_json_round_trip`</sub>
- Moving a shape shifts every one of its points, so a rectangle keeps its size and a polyline keeps its bends. <sub>`translate_moves_every_point_of_a_shape`</sub>
- A shape travels as JSON under the kind tag "shape", with its own kind of shape in snake_case, so any client can send one. <sub>`a_shape_is_serialized_under_the_shape_kind_tag`</sub>
- The four kinds of shape all travel in snake_case. <sub>`the_shape_kinds_are_serialized_in_snake_case`</sub>
- A shape sent without the optional look fields opens plain: default colour, hairline stroke, no fill, solid line. <sub>`a_shape_without_look_fields_opens_plain`</sub>
- Entity::id() returns the inner entity's UUID regardless of the entity kind. <sub>`entity_id_is_uniform_across_kinds`</sub>
- A run cable lists the wires and parts its cores land on as in-sheet references, and remapping (sheet duplication) points every core end at the copies; ends with no copy are dropped. <sub>`a_run_cable_remaps_its_core_ends`</sub>
- Moving a run cable moves every point of its single-line run. <sub>`translating_a_run_cable_moves_its_run`</sub>
- A sheet is at 1:1 unless a scale is set, and 1:1 is not written to the file. <sub>`a_sheet_without_a_scale_is_one_to_one`</sub>
- At 1:5 the paper covers five times as many millimetres of the sheet. <sub>`the_paper_of_a_panel_sheet_grows_with_the_scale`</sub>
- A schematic sheet is never scaled, and a value that is not in the list counts as 1:1. <sub>`only_a_panel_sheet_with_a_listed_value_is_scaled`</sub>

### net_tag

- A net label with tag "right" is drawn as a five-cornered flag whose point sticks out to the right of the label position. <sub>`tag_right_points_to_the_right`</sub>
- A net label with tag "left" is drawn as the mirrored flag, with the point sticking out to the left. <sub>`tag_left_points_to_the_left`</sub>
- The body of the flag never covers the label's own position: it grows away from the point, so the wire the label sits on stays readable. <sub>`the_flag_body_grows_away_from_the_point`</sub>
- The label position is the root of the point, so a left flag and a right flag are exact mirror images of each other. <sub>`the_label_position_is_the_root_of_the_point`</sub>
- The tag text always sits inside the flag, and the flag grows with the length of the net name. <sub>`tag_box_follows_the_text_width`</sub>
- Both tag directions produce a flag of the very same size, so left and right labels line up. <sub>`both_directions_have_the_same_size`</sub>
- The cross-sheet reference is pushed out on the body side of the flag, so it never lands on the point or on the wire. <sub>`the_cross_reference_escapes_on_the_body_side`</sub>
- A smaller annotation text height shrinks the whole flag - text, padding and point - keeping its shape. <sub>`a_smaller_annotation_height_shrinks_the_whole_flag`</sub>
- A net label without the tag attribute keeps the plain text look it has always had. <sub>`label_without_tag_attribute_stays_plain_text`</sub>
- An unknown tag value (a typo, or "up") is ignored and the label falls back to plain text instead of failing. <sub>`unknown_tag_value_is_ignored`</sub>
- In the zone style a destination changes nothing: the flag and the text are exactly the same as without it. <sub>`the_zone_style_ignores_a_destination`</sub>
- In the sheet-name style the flag grows to hold the destination after the bold name, at 0.8 of the label size and one label height apart. <sub>`the_sheet_name_style_widens_the_flag_for_the_destination`</sub>
- A blank destination counts as none, and the flag with only a name is the same size as the plain tag. <sub>`a_blank_destination_is_no_destination`</sub>
- With tag_flow out the flat side stays on the label point and the pointed end is at the far end of the body, so the flag points away from the wire. <sub>`flow_out_moves_the_point_to_the_far_end`</sub>
- Any tag_flow value other than out leaves today's shape. <sub>`other_flow_values_keep_the_old_shape`</sub>

### Netlist extraction

- A wire whose endpoints touch two symbol pins joins those pins into one net. <sub>`wires_connect_symbol_pins_into_one_net`</sub>
- A wire that meets a block pin joins that pin to the net under the pin's own name, not a number. <sub>`block_pins_join_nets_under_their_own_names`</sub>
- Wires drawn to the pins of a 2.5 mm block connect: two blocks placed on the grid, one of them turned 90 degrees, joined pin to pin by two wires, give two nets with two pins each and no unconnected pin. <sub>`wires_to_the_pins_of_a_fine_block_connect`</sub>
- Wires that merely cross do NOT connect; a net label attached to a wire names its net. <sub>`crossing_without_junction_stays_separate_and_label_names_net`</sub>
- A junction dot connects crossing wires, and same-named labels merge distant nets into one. <sub>`junction_connects_crossing_wires_and_same_labels_merge`</sub>
- A net label placed exactly on a symbol pin connects that pin to the net of the same name elsewhere, without a wire stub. <sub>`a_label_on_a_pin_joins_that_pin_to_the_net_of_the_same_name`</sub>
- The attachment test used by the netlist accepts a label on a wire vertex, in the middle of a wire segment, or on a symbol pin, and rejects one that floats even slightly off. <sub>`the_label_attachment_test_accepts_vertices_segments_and_pins`</sub>
- Unnamed nets receive deterministic sequential names (N001, N002, ...). <sub>`unnamed_nets_get_deterministic_sequential_names`</sub>
- Two connection points of the same symbol sharing a pin number (a feed-through terminal) are internally shorted, and appear once in the net's pin list. <sub>`same_pin_number_points_short_internally`</sub>
- A block with a feed-through pin 1 and a plain pin 2: the wires on the left and right of pin 1 are one net that names pin 1 once, and pin 2 is not in it. <sub>`a_block_feedthrough_pin_joins_its_two_wires_into_one_net`</sub>
- A block with feed-through pins 1 and 2: each pair is its own net, so the two pairs are never shorted together. <sub>`two_block_feedthrough_pins_make_two_separate_nets`</sub>
- A multi-level terminal block never shorts its levels together: level a and level b of the same pole end up on two separate nets, even though each level's own left and right connection points are still shorted internally (through-terminal). <sub>`each_level_of_a_multilevel_terminal_block_is_an_independent_net`</sub>
- A wire number written on the wires becomes the net's displayed name when the net has no net label. <sub>`wire_number_names_a_net_without_a_label`</sub>
- A net label always wins over the wire number, which in turn wins over the automatic N001 name. <sub>`net_name_prefers_label_then_wire_number_then_auto_name`</sub>
- Pin positions honor the symbol's rotation (clockwise in the Y-down paper coordinate system) and placement. <sub>`pin_positions_apply_rotation_and_translation`</sub>
- Mirroring flips pins across the vertical axis before rotation is applied. <sub>`pin_positions_apply_mirror_before_rotation`</sub>
- The LTE harness (four board wires breaking out of a single line that lands on the USB plug) gives four separate nets, each joining one board pin to the matching plug pin through its cable core. <sub>`a_run_cable_keeps_each_core_its_own_net`</sub>
- A single line lying across every pin of a connector joins none of them: a cable's run never connects by position. <sub>`a_run_over_a_pin_column_joins_nothing`</sub>
- A single-line cable between two connectors (3.5 mm AUX: L, R, GND) gives one net per core even though no wire is drawn. <sub>`a_connector_to_connector_run_gives_one_net_per_core`</sub>
- Nets made only of cable cores are named after the nets that have wires, so adding such a cable does not rename existing nets. <sub>`core_only_nets_are_named_after_wire_nets`</sub>
- Moving the part a single line lands on keeps every core connected to the same pin: connectivity follows the assignment, not the drawing. <sub>`moving_the_landing_part_keeps_core_connectivity`</sub>
- Two port pins joined by one wire give one net per contact, named N001.<contact> in contact order, each holding both pins with that contact and the shared wire. <sub>`two_ports_joined_by_one_wire_split_into_one_net_per_contact`</sub>
- The unsplit view keeps one net for the USB wire, and a drawing without ports gives exactly the same nets (and JSON, with no contact keys) from both functions. <sub>`without_ports_nothing_changes`</sub>
- A mate half passes every contact through inside its own net, but plug and socket are still not joined: port → socket | plug → label … port gives two groups of contact nets. <sub>`a_mate_half_passes_contacts_through_but_does_not_conduct`</sub>
- In a port net a plain pin named like a contact joins that contact; a plain pin with another name goes to a residual net named like the base and is listed in the port report. <sub>`a_plain_pin_joins_the_contact_with_its_name`</sub>
- The LTE harness drawn as four board wires into one run that ends on the single port pin 39.U3 gives four nets, each one board pin and one contact of the port. <sub>`the_lte_harness_lands_on_one_port_pin`</sub>
- A label named <port label>.<contact> on a plain wire joins that one contact of the port net. <sub>`a_dotted_label_taps_one_contact`</sub>
- A single-line run between two port pins with no wire at all still gives one net per core, each with both ports. <sub>`a_run_between_two_ports_gives_one_net_per_core`</sub>
- Two ports with different contact sets join only the shared contacts; the others stay alone on their port, with no residual net, and the report lists them. <sub>`ports_with_different_contacts_join_only_the_shared_ones`</sub>
- When a core joins two port clusters, the contact net takes the base name a cluster already has from an earlier net, and no new number is used for it. <sub>`a_contact_net_across_two_port_clusters_reuses_the_earlier_base`</sub>
- A net pin prints as REF:PIN, with /CONTACT added when it carries a port contact. <sub>`a_net_pin_prints_with_its_contact`</sub>
- Wires drawn to the off-grid connection points of a free-pin symbol connect: two wires ending on its two points 3.3 mm apart give two separate nets, each with that symbol's pin. <sub>`wires_connect_to_off_grid_pins_of_a_free_pin_symbol`</sub>
- Symbols whose definition carries a net name (a ground mark) join their pins into one net of that name even with no wire between them. <sub>`symbols_with_a_net_name_join_into_one_net`</sub>
- Without a net name the same marks stay separate: each wire is its own net. <sub>`symbols_without_a_net_name_stay_separate`</sub>
- A symbol's net name also joins a plain net label of the same name placed elsewhere. <sub>`a_symbol_net_name_joins_a_label_of_the_same_name`</sub>
- Two power rail marks with the same value join into one net named after that value, with no wire between them. <sub>`two_power_rails_with_the_same_value_join_into_one_net`</sub>
- Power rails with different values stay separate nets, each named by its own value. <sub>`power_rails_with_different_values_stay_separate`</sub>
- A power rail with a blank value has no net name: it joins nothing, and a value of only spaces counts as blank. <sub>`a_power_rail_with_a_blank_value_joins_nothing`</sub>
- A power rail joins a net label of the same name and a fixed-net mark of the same name into one net. <sub>`a_power_rail_joins_a_label_and_a_fixed_net_mark_of_the_same_name`</sub>
- A connector contact on a wire is a pass-through: the wires on its left and right are one net, and the net lists the contact once under its designator and pole. <sub>`a_connector_contact_passes_the_wire_through_and_is_listed_once`</sub>
- Two contacts of one connector on different nets are listed by their poles, so the netlist shows J7:2 on one net and J7:5 on the other instead of J7:1 twice. <sub>`two_contacts_of_one_connector_are_listed_by_their_poles`</sub>
- A contact whose value is empty or only spaces keeps the pin key 1, as before. <sub>`a_contact_without_a_pole_keeps_the_key_one`</sub>
- The pole is written with the spaces around it removed, so " 5 " and "5" are the same pole. <sub>`spaces_around_a_pole_are_ignored`</sub>
- Every pin of a rotated two-pin symbol with a net name joins that net at its rotated position. <sub>`a_rotated_two_pin_net_symbol_joins_both_pins`</sub>
- A net-name symbol that touches no wire does not pull any other part's pin into a net. <sub>`a_lone_net_symbol_joins_no_other_part`</sub>
- A plain wire labelled J7.2 on a sheet that also has a port labelled J7 stays an ordinary net named J7.2 when the port has no contact 2, and the port's nets do not take its pins. <sub>`a_dotted_label_with_no_matching_contact_is_an_ordinary_net_name`</sub>
- When the port labelled J7 does have a contact named 2, a plain wire labelled J7.2 taps that contact and joins its net. <sub>`a_dotted_label_on_a_real_port_net_still_taps_the_contact`</sub>
- A block whose only pins have no numbers joins nets under the pin names, so a wire to such a pin is a named net pin and not an unconnected one. <sub>`unnumbered_block_pins_join_nets_under_their_names`</sub>
- A jumper between two terminals of a terminal block joins the wires on both terminals into one net. <sub>`a_terminal_jumper_joins_the_two_terminals_into_one_net`</sub>
- A jumper written with renumbered terminal numbers joins those terminals. <sub>`a_jumper_on_renumbered_terminals_joins_them`</sub>
- A jumper between terminals that are not next to each other joins them. <sub>`a_jumper_between_distant_terminals_joins_them`</sub>
- A jumper to a terminal the block does not have joins nothing. <sub>`a_jumper_to_a_missing_terminal_joins_nothing`</sub>
- The list of jumpers on a sheet names the terminal block and the two terminals each jumper shorts. <sub>`jumper_links_list_the_shorted_terminals`</sub>
- Spaces before or after a net label name are ignored, so "P24 " and "P24" are the same net. <sub>`net_label_names_ignore_surrounding_spaces`</sub>
- Net labels with a blank name neither join wires nor name a net. <sub>`blank_net_labels_are_ignored`</sub>
- When wires with different numbers are joined, the numerically smaller number is used ("9" before "10", "W9" before "W10"). <sub>`the_numerically_smaller_wire_number_wins`</sub>
- A hand-written name wins over a plain number when wires are joined. <sub>`a_hand_written_wire_name_wins_over_a_number`</sub>
- A net that has two different wire numbers written on it is reported, with the number that is used listed first. <sub>`a_net_with_two_wire_numbers_is_reported`</sub>
- A net whose wires all carry the same number is not reported. <sub>`a_net_with_one_wire_number_is_not_reported`</sub>
- A jumper between two levels of one pole of a multi-level terminal block joins those two terminals into one net. <sub>`a_jumper_between_levels_joins_the_two_terminals`</sub>
- Two pins placed on exactly the same point are connected, even without a wire. <sub>`two_pins_on_one_point_form_one_net`</sub>
- Three pins stacked on one point form a single net. <sub>`three_pins_on_one_point_form_one_net`</sub>
- A wire that reaches two stacked pins joins its far end to both of them. <sub>`a_wire_to_stacked_pins_joins_one_net`</sub>
- Two different pins of one part that sit on the same point are connected. <sub>`pins_of_one_symbol_on_one_point_are_connected`</sub>
- Pins that are 2.5 mm apart are not connected without a wire. <sub>`pins_one_grid_apart_are_not_connected`</sub>
- A net made only of stacked pins is numbered after the wired nets, so their automatic names do not change. <sub>`a_stacked_pin_net_is_named_after_the_wired_nets`</sub>
- A net label placed on stacked pins gives the net its name. <sub>`a_label_on_stacked_pins_names_the_net`</sub>
- Stacked pins give the same pins per net as the same drawing with a zero-length wire, in every kind of netlist. <sub>`stacked_pins_need_no_zero_length_wire`</sub>
- A terminal that only has a net label on it, with no wire, belongs to the project net of that name, together with the parts on other sheets. <sub>`a_label_on_an_unwired_pin_joins_the_net_across_sheets`</sub>
- The net cross-reference table lists a terminal that only has a net label on it, with its sheet. <sub>`the_cross_reference_table_lists_a_pin_that_only_has_a_label`</sub>
- The wire list follows a label to the terminal on another sheet that only has that label on it. <sub>`the_wire_list_reaches_a_pin_that_only_has_a_label`</sub>
- A net label on a jumpered terminal names the whole jumpered net on the other sheets too, not only on its own sheet. <sub>`a_label_on_a_jumpered_terminal_joins_across_sheets`</sub>
- Two different labels on one net are reported even when one of them sits on a terminal that no wire reaches. <sub>`a_label_conflict_through_a_jumper_is_reported_for_the_project`</sub>
- Wire numbers that differ on two sheets are reported when the sheets are joined by a label on a jumpered terminal. <sub>`wire_numbers_are_compared_through_a_label_on_a_jumpered_terminal`</sub>
- A label of a USB port net placed on a jumpered terminal of another sheet gets the warning that the sheets are not connected. <sub>`a_port_label_on_a_jumpered_terminal_is_warned`</sub>
- Terminals with the same net label are joined even when no wire is drawn on any sheet, and the cross-reference table lists that net. <sub>`labels_join_terminals_across_sheets_without_any_wire`</sub>
- Two terminals of one sheet that have the same net label and no wire form a net; the names of the other nets stay the same. <sub>`labels_join_unwired_terminals_of_one_sheet`</sub>
- A label on a single unwired terminal, and power marks with no device, connect nothing and form no net. <sub>`a_lone_label_and_lone_power_marks_form_no_net`</sub>
- A label with no partner on jumpered terminals forms no net, so the terminals are still reported as unconnected; a partner on another sheet joins them all. <sub>`a_lone_label_on_jumpered_terminals_forms_no_net`</sub>
- A label of a USB port net placed on a terminal without a wire on another sheet gets the same warning that the sheets are not connected. <sub>`a_port_label_on_an_unwired_terminal_is_warned`</sub>
- Checking one sheet alone reports two different labels on one net also when a label sits on a jumpered terminal without a wire. <sub>`a_label_conflict_through_a_jumper_is_reported_for_one_sheet`</sub>
- Checking the project does not call a terminal unconnected when its label joins it to a terminal of another sheet; a label with no partner is still reported. <sub>`a_terminal_joined_by_a_label_to_another_sheet_is_not_reported_as_unconnected`</sub>
- A project net holds every net of each sheet exactly as the netlist of that sheet lists it. <sub>`the_netlist_of_a_sheet_is_a_view_of_the_project_netlist`</sub>
- A terminal jumper and a cable core keep their terminals in one net of the project netlist. <sub>`jumpers_and_cable_cores_join_in_the_project_netlist`</sub>
- Points less than 0.01 mm apart are the same point for wire ends, pins and labels; points 0.02 mm apart are not connected. <sub>`wire_ends_pins_and_labels_share_one_tolerance`</sub>
- A wire that ends in the middle of another wire is not joined to it without a junction dot. <sub>`a_wire_ending_on_the_middle_of_a_wire_does_not_join`</sub>

### ngspice runner

- The ngspice 'print all' output parses into node voltages (v(n1) -> n1) and branch currents (v1#branch), ignoring noise lines. <sub>`parse_print_all_reads_nodes_and_branches`</sub>
- Values printed with many digits are read without losing them. <sub>`parse_print_all_keeps_all_digits`</sub>
- The ngspice executable is located by priority: MADAKE_NGSPICE env var, then PATH, then OS default install paths; a missing env path falls through. <sub>`find_in_prefers_env_then_path_then_candidates`</sub>
- Running a DC operating point on a 24 V / 6+6 ohm divider yields 12 V at the midpoint and 2 A of source current (requires ngspice; skipped otherwise). <sub>`run_op_solves_a_divider_when_ngspice_is_installed`</sub>
- A drop of a few millionths of a volt on a 200 V circuit survives in the result, so the current of a very short wire can be calculated. <sub>`small_drops_on_a_high_voltage_are_kept`</sub>
- A result that has a value for every node of the circuit is accepted. <sub>`a_complete_solution_is_accepted`</sub>
- A result that lacks the value of a node is an error that names the node. <sub>`a_solution_missing_a_node_is_an_error`</sub>
- An empty result for a circuit that has nodes is an error. <sub>`an_empty_solution_is_an_error`</sub>
- A value that is not a finite number is an error. <sub>`a_value_that_is_not_finite_is_an_error`</sub>
- A solver that ends normally but prints only some of the nodes is an error, not a result. <sub>`a_partial_output_with_a_normal_exit_is_an_error`</sub>

### number_table

- The sheets of a large drawing are examined side by side, and the results always come back in the order of the sheets. <sub>`sheets_examined_side_by_side_come_back_in_order`</sub>
- When examining one sheet fails, the whole examination fails instead of returning a drawing with a missing sheet. <sub>`a_failure_on_one_sheet_is_not_hidden`</sub>

### panel

- A footprint occupies the rectangle of its own size, and turning it 90 degrees swaps width and height. <sub>`a_rotated_footprint_swaps_width_and_height`</sub>
- The panel outline draws the enclosure and, inset inside it, the mounting plate that parts are screwed onto. <sub>`the_panel_outline_carries_a_mounting_plate_inside_it`</sub>
- A panel outline smaller than the inset on both sides has no mounting plate (there is nothing left to draw). <sub>`a_tiny_panel_outline_has_no_mounting_plate`</sub>
- A DIN rail is drawn as a horizontal band centred on its mounting line, so parts snapped to the line sit on the rail. <sub>`a_din_rail_is_a_band_centred_on_its_mounting_line`</sub>
- A rail drawn from right to left covers the same span as one drawn from left to right. <sub>`a_rail_drawn_backwards_covers_the_same_span`</sub>
- A duct is filled with 45-degree hatch lines that stay inside it, spaced on a fixed pitch so neighbouring ducts line up. <sub>`a_duct_is_filled_with_45_degree_hatch_lines`</sub>
- A duct with no width or height has nothing to hatch. <sub>`a_flat_duct_has_no_hatch_lines`</sub>
- Every part on the schematic that has no footprint on a panel sheet yet is listed as unplaced, with its part number and outline size. <sub>`parts_without_a_footprint_are_listed_as_unplaced`</sub>
- A part whose type number has no size in the parts database is still placeable: it comes with the default rectangle, which can be adjusted afterwards. <sub>`an_unknown_type_number_falls_back_to_the_default_footprint_size`</sub>
- With no panel sheet in the project, every part of the schematic is unplaced. <sub>`without_a_panel_sheet_every_part_is_unplaced`</sub>
- One device is listed once even when it appears on the schematic several times (a relay coil and its contacts share one reference). <sub>`a_device_drawn_several_times_is_listed_once`</sub>
- Symbols with no reference designator yet (nothing to place on the panel) are left out of the unplaced list. <sub>`symbols_without_a_reference_are_not_listed`</sub>
- A footprint whose reference does not exist on the schematic is reported as an orphan, so a renamed or deleted part is not forgotten on the panel. <sub>`a_footprint_with_no_matching_part_is_reported`</sub>
- A footprint that is not linked to a reference designator (a panel-only part) is not reported as an orphan. <sub>`a_footprint_without_a_reference_is_not_reported`</sub>
- Item numbers are handed out in reading order: the upper row first, and within a row from left to right. <sub>`item_numbers_follow_reading_order`</sub>
- Parts mounted on the same DIN rail form one row even when their outlines have different heights. <sub>`parts_on_the_same_rail_form_one_row`</sub>
- Renumbering gives 1..N in reading order, so the numbers on the drawing read from the top left down. <sub>`renumbering_hands_out_one_to_n`</sub>
- A footprint with no item number yet has no balloon (nothing is drawn until the parts are numbered). <sub>`an_unnumbered_footprint_has_no_balloon`</sub>
- The balloon is a small circle just outside the top-left corner of the footprint, joined to that corner by a short leader line. <sub>`the_balloon_sits_outside_the_top_left_corner`</sub>
- Every reference designator placed on a panel carries its item number, so the parts list can show the same numbers. <sub>`item_numbers_can_be_looked_up_by_reference`</sub>
- The legend lists the numbered parts of its own sheet in item-number order, as item number, reference and part number. <sub>`the_legend_lists_the_numbered_parts_in_order`</sub>
- Parts that have not been numbered yet still appear at the end of the legend with an empty number column, so nothing on the panel is silently left out. <sub>`unnumbered_parts_come_last_in_the_legend`</sub>
- The legend table grows downwards one row at a time, and its width is fixed by the column widths. <sub>`the_legend_table_grows_with_its_rows`</sub>
- The panel placement table lists every footprint with its item number, reference, part number, position and rail. <sub>`the_placement_table_lists_position_and_rail`</sub>
- A part hung between the rails leaves the rail column empty in the placement table. <sub>`a_part_off_the_rail_has_an_empty_rail_column`</sub>
- Rails are numbered from the top of the panel down, so "rail 1" means the same thing in the placement table and in the properties panel. <sub>`rails_are_numbered_from_the_top_down`</sub>
- Two footprints that overlap on the mounting plate are reported, because the parts cannot both be screwed there. <sub>`overlapping_footprints_are_reported`</sub>
- Footprints that only touch along an edge are not reported: parts standing side by side on a rail are normal. <sub>`footprints_that_only_touch_are_not_reported`</sub>
- A part that sits on no DIN rail is reported as a note, so a part left hanging between the rails is noticed. <sub>`a_part_hanging_off_the_rails_is_noted`</sub>
- On a panel drawn without any DIN rail nothing is reported as hanging: everything on that panel is mounted directly on the plate. <sub>`a_panel_without_rails_reports_nothing_as_hanging`</sub>
- Every DIN rail reports how much of its length is taken up by parts. <sub>`each_rail_reports_how_full_it_is`</sub>
- A rail packed beyond 80 percent is raised to a warning: there is no room left to fit or to service the parts. <sub>`a_rail_packed_over_eighty_percent_becomes_a_warning`</sub>
- The checks only look at panel sheets, so a schematic never produces panel diagnostics. <sub>`the_panel_checks_ignore_schematic_sheets`</sub>
- A nameplate tied to a footprint sits centred under it with a small gap, or above it when asked; a standalone one stays where it was put. <sub>`a_tied_nameplate_sits_centred_under_its_footprint`</sub>
- When it follows the description, a tied nameplate's first line is the schematic description of the same designator; otherwise it keeps its own text. <sub>`a_nameplate_can_follow_the_schematic_description`</sub>
- A dimension between two footprints measures the distance between their centres along its axis, and follows when a footprint moves. <sub>`a_dimension_measures_between_footprint_centres_and_follows_them`</sub>
- Moving a dimension moves its line (the measured ends stay on their parts). <sub>`moving_a_dimension_moves_its_line`</sub>
- Nameplates with a part number are counted per part number in the BOM. <sub>`nameplates_are_counted_in_the_bom`</sub>
- The printed panel sheet draws the nameplate text and the dimension value. <sub>`the_printed_panel_sheet_draws_nameplates_and_dimensions`</sub>
- A nameplate tied to a footprint that is not on the sheet, or a dimension end pointing at a missing part, is refused. <sub>`nameplates_and_dimensions_must_point_at_footprints_on_the_sheet`</sub>
- Aligning moves the other selected footprints so their edge or centre lines up with the first one, in one undoable command. <sub>`aligning_lines_footprints_up_with_the_first_one`</sub>
- Vertical alignment leaves a footprint mounted on a DIN rail where it is, so nothing is pulled off its rail. <sub>`vertical_alignment_keeps_rail_mounted_footprints_on_their_rail`</sub>
- Distributing spaces the footprints evenly between the outer two, or at a given centre pitch from the first. <sub>`distributing_spaces_footprints_evenly_or_at_a_pitch`</sub>
- Aligning fewer than two footprints, distributing fewer than three without a pitch, or a non-positive pitch is refused. <sub>`too_few_footprints_or_a_bad_pitch_is_refused`</sub>
- The item numbers used by the parts list ignore layout-comparison copies of a panel sheet. <sub>`item_numbers_ignore_layout_comparison_copies`</sub>
- The panel placement table does not list the parts of layout-comparison copies a second time. <sub>`the_placement_table_ignores_layout_comparison_copies`</sub>
- Device descriptions for nameplates are not taken from layout-comparison copies of a circuit sheet. <sub>`device_descriptions_ignore_layout_comparison_copies`</sub>

### Parts database

- Opening a new database creates the schema and seeds sample parts exactly once; reopening never re-seeds. <sub>`open_creates_schema_and_seeds_samples_once`</sub>
- Parts can be inserted, updated by part number, fetched, and searched by partial name match or exact category. <sub>`upsert_get_and_search`</sub>
- Registering a 3D model changes only the model path of that part and leaves every other field as it was. <sub>`setting_the_3d_model_changes_nothing_else`</sub>
- Saving an empty path removes the registered 3D model. <sub>`an_empty_path_unregisters_the_3d_model`</sub>
- A 3D model cannot be registered for a part number that is not in the parts database, and no part is added. <sub>`a_3d_model_needs_a_registered_part_number`</sub>
- Wire parts are registered and looked up by exact color + gauge combination. <sub>`wire_parts_crud_and_lookup`</sub>
- An old schema-v1 database migrates to v2 on open, preserving existing rows and gaining the spice_model column. <sub>`v1_database_migrates_to_v2_preserving_data`</sub>
- An old schema-v2 database migrates to v3 on open, preserving existing rows and gaining the contact_config column. <sub>`v2_database_migrates_to_v3_preserving_data`</sub>
- The bundled sample relay carries its contact configuration, so a freshly placed relay can be checked for contact overflow. <sub>`sample_relay_part_has_a_contact_configuration`</sub>
- An old schema-v3 database migrates to v4 on open, preserving existing rows and gaining the plc_module column. <sub>`v3_database_migrates_to_v4_preserving_data`</sub>
- Opening an older parts database adds the bundled PLC module samples, so PLC I/O drawings can be generated without registering a module by hand. <sub>`an_older_database_gains_the_bundled_plc_module_samples`</sub>
- The bundled samples include PLC modules covering the Mitsubishi, Siemens and Allen-Bradley address styles. <sub>`sample_plc_modules_cover_the_three_address_styles`</sub>
- The PLC module list contains only parts that carry a module definition, so ordinary parts never show up in the module library. <sub>`the_plc_module_list_contains_only_parts_with_a_module_definition`</sub>
- An old schema-v5 database migrates to v6 on open, preserving existing rows and gaining the footprint size columns used by panel layouts. <sub>`v5_database_migrates_to_v6_preserving_data`</sub>
- The bundled sample parts carry footprint sizes, so a part placed on a panel sheet gets its own outline instead of the fallback rectangle. <sub>`sample_parts_have_footprint_sizes`</sub>
- Opening an older parts database fills in the footprint sizes of the bundled samples that have none yet, without touching sizes someone entered by hand. <sub>`an_older_database_gains_the_bundled_footprint_sizes`</sub>
- A part with only one of the two footprint dimensions filled in has no usable footprint size, because both width and height are needed to draw the outline. <sub>`a_half_filled_footprint_size_is_not_used`</sub>
- The database path defaults to the OS app-data folder and can be overridden with MADAKE_PARTS_DB. <sub>`default_path_respects_env_override`</sub>
- A schema-v7 parts database gains the terminal definition column, and a part keeps the definition it is saved with. <sub>`a_terminal_definition_is_stored_and_read_back`</sub>
- Saving the terminal capacity of a part changes only those two values, and empty values clear them. <sub>`the_terminal_capacity_is_saved_on_its_own`</sub>
- A wire count of zero, a wire size that is not above zero and an unknown part number are refused and nothing changes. <sub>`an_impossible_terminal_capacity_is_refused`</sub>
- A part keeps the number of wires and the wire size its terminals take, and an older database gets the columns empty. <sub>`a_part_keeps_the_capacity_of_its_terminals`</sub>
- Saving a part whose terminal definition cannot be read is refused. <sub>`an_unreadable_terminal_definition_is_refused`</sub>
- An old schema-v6 database migrates to v7 on open, keeping its rows, gaining the terminal kind column, filling the bundled terminal block's kind and adding the terminal accessory samples. <sub>`v6_database_migrates_to_v7_with_terminal_kinds_and_accessory_samples`</sub>
- The BOM lookup table built from the parts database holds the maker, name, price, currency and purchase link of every listed part number it knows, and leaves unknown part numbers out. <sub>`the_bom_catalog_holds_only_registered_part_numbers`</sub>
- A freshly created parts database already holds the terminal block sample with its kind and the three terminal accessory samples. <sub>`a_new_database_has_terminal_kinds_and_accessory_samples`</sub>
- Updating the parts database for a new version keeps the user's parts and leaves a copy of the old file beside it. <sub>`updating_the_database_keeps_a_copy_of_the_old_file`</sub>
- If updating the parts database fails halfway, the file stays exactly at the old version. <sub>`a_failed_update_leaves_the_database_at_the_old_version`</sub>
- An older version of the app opens a newer parts database and, when it edits a part, keeps the terminal definition it does not know. <sub>`an_older_app_keeps_the_terminal_definition`</sub>

### pin_groups

- A single "range:caption" item, and a single-pin item with no dash, both parse to one group each. <sub>`a_range_and_a_single_pin_each_parse_to_one_group`</sub>
- A range written back to front (end before start in chart order) is reported as invalid and produces no group. <sub>`a_backwards_range_is_reported_as_invalid`</sub>
- A range naming a pin the instance does not have is reported with the unknown-pin code and produces no group. <sub>`a_range_with_an_unknown_pin_is_reported`</sub>
- Unparseable text (no colon, or an empty range) is reported as invalid instead of panicking, and the rest of the spec still parses. <sub>`unparseable_text_is_reported_without_panicking`</sub>
- Two groups whose chart-order ranges overlap are both reported and neither produces a group, while a third, non-overlapping group is kept. <sub>`overlapping_groups_are_both_rejected`</sub>
- A multi-level terminal block's chart order runs level by level (1a,2a,…,1b,2b,…), so a range like "1a-4a" names a contiguous run within one level. <sub>`a_multilevel_range_within_one_level_parses`</sub>
- Wrapping a caption splits it into chunks of at most 4 characters, in order, approximating vertical writing with stacked horizontal lines. <sub>`wrap_caption_splits_into_chunks_of_four`</sub>
- A bracket over pins on the left side of a symbol is a vertical bar to the left of the pins, spanning from the topmost to the bottommost pin, with its caption further left still. <sub>`a_bracket_on_left_pins_is_a_vertical_bar_further_left`</sub>
- A pin whose own number contains a hyphen cannot be named in a pin group, and says so instead of being reported as a pin that does not exist. <sub>`a_pin_number_containing_a_hyphen_is_refused_with_its_own_reason`</sub>
- On a multi-level terminal block, a group over the second level's terminals brackets the outside of that level's own column, never the gap between the columns. <sub>`a_multilevel_group_brackets_the_outside_of_its_own_column`</sub>
- When a terminal block's numbers are overridden, a pin-group range written with the displayed labels still finds its pins and draws its bracket, and reports no unknown pin. <sub>`a_range_written_with_the_displayed_labels_still_draws_its_bracket`</sub>
- On a multi-level block whose numbers are overridden, a range over one level's terminals brackets that level's own column just as it does without the override. <sub>`a_multilevel_range_still_brackets_its_own_column_after_an_override`</sub>
- A range that spans two levels of a multi-level terminal block is reported instead of quietly drawing nothing, because the two levels face opposite sides and no single bracket can hold them. <sub>`a_range_across_two_levels_is_reported_instead_of_silently_skipped`</sub>
- A bracket spans pins from two different sides of a symbol (mixed pin direction) is refused: the shape would not be a straight bracket. <sub>`a_bracket_across_mixed_pin_directions_is_refused`</sub>

### pin_wiring

- A plug's pin is reported at its paper position, and its direction follows rotation and mirror. <sub>`pin_direction_follows_rotation_and_mirror`</sub>
- A connector contact is reached by its pole: "J7.5#1" is the contact whose value is 5, and get_pins lists that contact's pins under the key 5. <sub>`connect_pins_reaches_a_contact_by_its_pole`</sub>
- A block's named pins are reported with their numbers, names, outside positions and the rounded outline. <sub>`block_pins_and_outline_are_reported`</sub>
- Looking up a reference returns every part that carries it, and an entity id finds exactly that part. <sub>`parts_are_found_by_reference_or_entity_id`</sub>
- A pin specifier finds the pin by number first and by name second, splitting at the last dot. <sub>`a_pin_is_resolved_by_number_then_by_name`</sub>
- A wrong specifier is refused with what the agent needs to fix it: the format, similar references, the part's pins, or the entity ids to choose from. <sub>`a_wrong_specifier_is_refused_with_candidates`</sub>
- Two left/right pins are joined with a Z whose vertical leg sits midway on the 2.5 mm grid. <sub>`horizontal_pins_get_a_z_route`</sub>
- Two up/down pins are joined with a Z whose horizontal leg sits midway. <sub>`vertical_pins_get_a_z_route`</sub>
- A left/right pin and an up/down pin are joined with an L, each end leaving in its own direction. <sub>`mixed_pins_get_an_l_route`</sub>
- Pins that are already aligned get one straight segment, whatever their directions. <sub>`aligned_pins_get_a_straight_wire`</sub>
- Pins off the grid keep their exact end points while the bend snaps to the grid. <sub>`off_grid_pins_keep_their_ends`</sub>
- With via points the wire passes each one in order, adding a horizontal-first corner where two points are not aligned. <sub>`via_points_are_passed_in_order`</sub>
- A mate pair puts the plug and the socket 5 mm apart facing each other, in both orientations and with the male part on either side; both carry the designator and the socket carries the value. <sub>`a_mate_pair_faces_each_other_in_every_layout`</sub>
- A route that would run over a third pin is refused, because the netlist would join that pin to the wire; the message names the pin. <sub>`a_route_that_passes_over_another_pin_is_refused`</sub>
- Wiring a pin to itself is refused, whether it is named by number or by name. <sub>`wiring_a_pin_to_itself_is_refused`</sub>
- When one part has the same pin number twice (a through terminal), the bare number is refused with both choices, and "#n" picks one. <sub>`a_through_terminal_side_is_chosen_with_an_occurrence`</sub>
- On a block with a feed-through pin, the bare number is refused with both choices; "#1" is the left pin and "#2" the right pin. <sub>`a_block_feedthrough_pin_is_chosen_with_an_occurrence`</sub>
- A mate pair sits on the 2.5 mm grid and its two halves only touch, so the tidy metrics count no overlap and no off-grid point for it. <sub>`a_mate_pair_is_tidy`</sub>
- The plug half of a mate pair hides its designator, so the shared designator is printed once, on the socket. <sub>`the_plug_hides_the_shared_designator`</sub>
- get_pins shows a port pin's contacts and leaves them out for plain pins. <sub>`part_pins_show_contacts`</sub>
- A block of unnumbered pins is wired by pin name (get_pins reports the name as the key, connect_pins accepts it), and spacer and caption rows are not pins. <sub>`unnumbered_block_pins_are_reported_and_wired_by_name`</sub>

### PLC I/O

- Mitsubishi-style addresses count up in octal, so the eighth point of an X module is X10 rather than X8. <sub>`mitsubishi_addresses_count_up_in_octal`</sub>
- Siemens-style addresses are written as byte.bit with eight bits per byte, so the ninth point is %I1.0. <sub>`siemens_addresses_are_written_as_byte_and_bit`</sub>
- Allen-Bradley-style addresses are written as word/bit with sixteen bits per word, so the seventeenth point is I:1/0. <sub>`allen_bradley_addresses_are_written_as_word_and_bit`</sub>
- Auto-numbering can start from a point offset, so a second module continues where the first one ended. <sub>`auto_addresses_can_start_from_a_point_offset`</sub>
- A module definition knows which dynamic symbol to place: input modules use plc_di_{n}p and output modules plc_do_{n}p. <sub>`a_module_definition_names_its_drawing_symbol`</sub>
- A module definition survives the round trip through the parts-database JSON column. <sub>`a_module_definition_round_trips_through_json`</sub>
- The assignment table is written to CSV as address, signal name and comment, and reading it back gives the same rows. <sub>`the_assignment_table_round_trips_through_csv`</sub>
- A signal name or comment that starts with a minus or equals sign comes back unchanged after writing the assignment table to CSV and reading it again. <sub>`names_starting_with_a_sign_survive_the_csv_round_trip`</sub>
- A CSV without a header row is read as data, so a spreadsheet exported without titles still loads. <sub>`a_csv_without_a_header_row_is_still_read`</sub>
- Importing a CSV replaces only the target module's rows and leaves other modules untouched; one undo puts the old table back. <sub>`importing_a_csv_replaces_only_the_target_module`</sub>
- A CSV row without the three columns is refused, and the drawing keeps its old assignment table. <sub>`a_malformed_csv_row_is_refused_without_changing_the_table`</sub>
- Each point of the assignment table picks up the connected device and the wire number from the drawing. <sub>`each_point_picks_up_its_target_and_wire_number_from_the_drawing`</sub>
- The modules placed on the drawing are listed with their point count and I/O kind, so the editor can offer them for selection. <sub>`placed_modules_are_listed_with_their_point_count_and_kind`</sub>
- Generating an I/O drawing adds one new sheet whose ladder has one rung per point of the module. <sub>`generating_an_io_drawing_makes_one_rung_per_point`</sub>
- Making the I/O sheet of the same module again gives the new sheet a free name, so no two sheets share a name. <sub>`a_second_io_sheet_of_a_module_gets_a_free_name`</sub>
- Wiring a field device onto a generated rung makes that device the target of the matching point in the assignment table. <sub>`a_device_wired_onto_a_generated_rung_becomes_that_points_target`</sub>
- Rungs sit at the requested vertical spacing, and the requested number of leading rung positions is left empty. <sub>`rungs_follow_the_requested_spacing_and_leading_skip`</sub>
- The whole generated page is a single edit, so one undo removes the sheet and everything on it. <sub>`a_generated_io_page_is_undone_in_one_step`</sub>
- Generating twice adds a second sheet instead of overwriting the first one. <sub>`generating_twice_adds_a_second_sheet`</sub>
- A generated I/O page has no ERC complaints: every point is wired and every wire end lands on something. <sub>`a_generated_io_page_passes_the_electrical_rule_check`</sub>
- Generating for a module with no assignments fills the table with auto-numbered addresses in the same single edit. <sub>`generating_fills_an_empty_assignment_table_with_auto_addresses`</sub>
- Existing signal names are kept when the page is generated: the assignment table stays the master of names and comments. <sub>`generating_keeps_the_signal_names_already_in_the_table`</sub>
- The horizontal-bus style lays the bus along the top and drops one vertical rung per point to the module lying below it, points running left to right; the page passes the ERC. <sub>`the_horizontal_bus_style_drops_vertical_rungs_left_to_right`</sub>
- With "share if it fits", a module that fits in the rungs left on the last generated page goes onto that page instead of a new one. <sub>`share_if_fits_puts_a_small_module_on_the_last_page`</sub>
- With "share if it fits", a module too big for the rungs left goes onto a new page whole. <sub>`share_if_fits_starts_a_new_page_when_the_module_does_not_fit`</sub>
- With "share and split", the rungs left on the last page are filled in whole split units and the rest of the module continues on a new page, each piece drawn as a split module with continuation references; one undo removes everything. <sub>`share_or_split_fills_the_last_page_and_continues_on_a_new_one`</sub>
- With "share and split", a module larger than a whole page is spread over as many pages as it needs, each piece no longer than a page. <sub>`share_or_split_spreads_a_big_module_over_several_pages`</sub>
- Splitting is refused for a split unit of zero, and a start skip that leaves no rung on a page is refused too; the drawing is not touched. <sub>`a_zero_split_unit_or_an_oversized_start_skip_is_refused`</sub>
- Only a page generated with the same ladder style and rung spacing can be shared; otherwise the next module starts a new page. <sub>`a_page_of_another_style_or_spacing_is_not_shared`</sub>
- A rung spacing that is not a positive multiple of the 2.5 mm grid is refused, so generated pages stay on grid. <sub>`an_off_grid_rung_spacing_is_refused`</sub>
- The I/O report lists every point as address, signal name, target, wire number and comment, with the module reference in front for the whole project. <sub>`the_io_report_lists_address_signal_target_wire_number_and_comment`</sub>
- A point wired by a cable core gets the core's other end as its target and the number of the wire the core continues as. <sub>`a_point_fed_by_a_cable_core_gets_its_target_and_wire_number`</sub>
- A module on a layout-comparison copy of a sheet is neither listed again nor read a second time. <sub>`a_layout_copy_does_not_double_the_module_or_its_targets`</sub>
- A layout-comparison copy added after the last I/O page does not receive the next module; it still shares the real page. <sub>`a_layout_copy_is_not_chosen_as_the_page_to_share`</sub>
- A CSV saved by Excel with a byte-order mark at the start is read the same as one without it. <sub>`a_csv_starting_with_a_byte_order_mark_is_read_like_any_other`</sub>
- A point wired to a cable core's breakout wire gets the part at the other end of the cable as its target. <sub>`a_point_on_a_breakout_wire_gets_the_other_end_of_the_cable`</sub>
- Values with signs, commas, quotation marks and Japanese come back unchanged after writing the table to CSV and reading it again. <sub>`special_characters_survive_the_csv_round_trip`</sub>
- A comment with a line break is still one row after writing it to CSV and reading it again. <sub>`a_line_break_inside_a_cell_survives_the_csv_round_trip`</sub>
- A CSV with a quotation mark that is never closed is refused with the line where it opened. <sub>`an_unclosed_quote_is_refused`</sub>
- Two separate modules with the same reference on different sheets are both listed and marked as duplicates. <sub>`two_modules_with_one_reference_are_marked_as_duplicates`</sub>
- An input module and an output module sharing one reference are duplicates even when their point numbers differ. <sub>`an_input_and_an_output_module_with_one_reference_are_duplicates`</sub>
- Pieces of one module that cover different points are not duplicates. <sub>`pieces_of_one_module_are_not_duplicates`</sub>
- The module on a generated I/O page is the same module as the one already placed, not a duplicate. <sub>`a_generated_page_is_not_a_duplicate_of_the_placed_module`</sub>
- The I/O report marks the module name of every row whose reference is used by two modules. <sub>`the_io_report_marks_a_duplicated_module_reference`</sub>
- Moving a generated page updates the sheet numbers written in the continuation notes of a split module. <sub>`moving_a_sheet_updates_the_continuation_numbers`</sub>
- Removing a sheet in front of the generated pages updates the continuation numbers, and undo puts the old numbers back. <sub>`removing_a_sheet_updates_the_continuation_numbers_and_undo_restores_them`</sub>
- A continuation note that the user rewrote is left as it is when sheets move. <sub>`a_rewritten_continuation_note_is_not_touched`</sub>
- Undoing and redoing a sheet move keeps the continuation numbers equal to the current sheet order every time. <sub>`undo_and_redo_of_a_sheet_move_keep_the_continuation_numbers_right`</sub>
- Undoing and redoing a sheet removal keeps the continuation numbers equal to the current sheet order every time. <sub>`undo_and_redo_of_a_sheet_removal_keep_the_continuation_numbers_right`</sub>
- A copy of a split page continues to the same next page as the original, and undo and redo of the copy keep every number right. <sub>`a_copied_page_continues_to_the_same_next_page_as_the_original`</sub>
- The note on a copied page keeps following its next page when sheets are removed later. <sub>`the_note_on_a_copied_page_follows_later_sheet_changes`</sub>
- A sheet put back at a different position gets the numbers of its new position, and undo and redo still work. <sub>`a_sheet_restored_at_another_position_gets_the_current_numbers`</sub>
- After a split page and a blank sheet are removed, reverting only the page removal can itself be undone, and the older edits can be undone too. <sub>`reverting_the_removal_of_a_split_page_can_be_undone`</sub>
- Reverting a sheet move keeps a continuation note that the user rewrote afterwards. <sub>`reverting_a_sheet_move_keeps_a_note_the_user_rewrote`</sub>
- Repeating undo and redo sends the same number of changes to the screen every time. <sub>`repeated_undo_and_redo_do_not_grow_the_changes`</sub>
- Moving a sheet behind the split pages changes no continuation number, so only the move itself is sent to the screen. <sub>`a_move_that_changes_no_number_rewrites_no_note`</sub>
- A continuation note pasted onto another sheet through a macro keeps its text when sheet numbers change, and the original still follows. <sub>`a_continuation_note_pasted_by_a_macro_is_left_alone`</sub>
- A long CSV with a stray quotation mark near the top is refused with the line of that mark, without a long wait. <sub>`a_long_csv_with_a_stray_quote_is_refused`</sub>
- Escaped quotation marks next to a line break inside a cell do not end the cell. <sub>`escaped_quotes_around_a_line_break_stay_inside_the_cell`</sub>
- A PLC point placed directly on a device's pin lists that pin as its target, although there is no wire and so no wire number. <sub>`a_point_stacked_on_a_device_pin_gets_that_pin_as_its_target`</sub>

### port

- A plain pin wired to a port whose name matches no contact is a warning that names the pin, the port and its contacts; a pin named like a contact is not. <sub>`a_plain_pin_on_a_port_is_a_warning`</sub>
- A contact on only one of two joined ports is reported as info; a port wired only to a mate half gives no such info. <sub>`a_contact_on_only_one_of_two_ports_is_reported_as_info`</sub>
- A run-cable core whose contact is no longer on the port pin (the block was edited after) is reported as an unassigned core naming the contact. <sub>`a_core_on_a_removed_contact_is_reported`</sub>
- A core that names a contact on a pin edited to have no contacts at all is reported as unassigned with that contact named, not silently put on the plain pin. <sub>`a_core_on_a_pin_without_contacts_is_reported`</sub>
- A label that is a port label on one sheet but sits on a net without a port on another sheet is a project warning, because those sheets are not joined. <sub>`a_port_label_without_a_port_on_another_sheet_is_a_warning`</sub>
- A label written as port label dot contact that joins the port on another sheet is reported as info, so a signal name that only looks like that is noticed. <sub>`a_dotted_label_joining_a_port_on_another_sheet_is_reported`</sub>

### potential_tests

- A battery gives its positive net its voltage and its negative net 0 V, as a DC supply. <sub>`a_battery_gives_two_dc_potentials`</sub>
- A single-phase AC source gives a phase net and a neutral net. <sub>`an_ac_source_gives_a_phase_and_a_neutral`</sub>
- A three-phase source gives L1, L2, L3 with the line voltage, the neutral and the protective earth. <sub>`a_three_phase_source_gives_three_phases`</sub>
- A potential entered on a label is the potential of the whole net on every sheet, and a power symbol carries one the same way. <sub>`an_entered_potential_applies_to_the_whole_net`</sub>
- Names alone never give a potential: L1, N, E, P10 and COM stay unknown. <sub>`a_name_alone_gives_no_potential`</sub>
- Two entered voltages on one net are an error that names both values and both sheets. <sub>`two_entered_potentials_on_one_net_are_an_error`</sub>
- Joining the two poles of one source, a DC and an AC supply, or two phases is an error. <sub>`joining_different_supply_potentials_is_an_error`</sub>
- Batteries in series or in parallel with the same polarity, and a protective earth on the 0 V side, are not errors. <sub>`ordinary_dc_arrangements_are_not_errors`</sub>
- Voltages entered on both sides of a source must differ by its voltage. <sub>`entered_voltages_must_match_the_source_between_them`</sub>
- A phase follows a breaker to the net behind it, and two supplies that could reach one net through switches are not an error. <sub>`a_potential_follows_protective_devices_without_raising_errors`</sub>
- A rectifier or a transformer in a drawing never raises a conflict by itself. <sub>`a_rectifier_or_transformer_raises_no_conflict`</sub>
- A potential whose fields do not fit its kind is refused. <sub>`a_potential_definition_is_checked`</sub>
- Setting a potential writes it on the label, undo puts the label back, and clearing removes it. <sub>`set_potential_is_one_undo_step`</sub>
- A potential is refused on a part that is not a label or a power symbol, and when its fields do not fit. <sub>`set_potential_refuses_other_targets_and_bad_fields`</sub>
- Verification reports a potential conflict once, for one sheet and for the whole project. <sub>`verification_reports_the_conflict_once`</sub>
- The neutral and the protective earth joined at the source, an earthed 0 V beside an earthed neutral, and an earthed inverter output are not errors. <sub>`ordinary_earthing_is_not_an_error`</sub>
- Without an earth on it, a net that joins a DC 0 V to an AC neutral is an error, and so is an earth on a phase or on an entered 24 V. <sub>`wrong_joins_with_earth_or_neutral_are_errors`</sub>
- An entered voltage that differs from the AC source on the net is an error, and an entered single-phase L agrees with any phase. <sub>`an_entered_ac_voltage_must_match_the_source`</sub>
- An entered voltage on the positive net alone is checked against the DC source, but not when the source may be one of several in series. <sub>`an_entered_positive_voltage_is_checked_without_the_negative_one`</sub>
- Sources of different voltage in parallel are a warning that names both. Equal voltages, or a voltage that is not entered, are not. <sub>`parallel_sources_of_different_voltage_are_a_warning`</sub>
- The outputs of an AC converter may be earthed, but joining the two output terminals is an error. <sub>`an_ac_converter_output_may_be_earthed_but_not_shorted`</sub>
- A net with a conflict stays unknown and does not take the potential of the net behind a breaker. <sub>`a_net_with_a_conflict_stays_unknown`</sub>
- A potential reaches the net behind a terminal jumper and a cable core on another sheet, so a wrong join there is reported. <sub>`jumpers_and_cable_cores_carry_a_potential`</sub>
- Copies of a label, a duplicated sheet and a tidy variant repeat the same potential, so none of them is a conflict. <sub>`copies_of_a_potential_are_not_conflicts`</sub>
- Undoing and redoing a potential on a power symbol restores the project exactly, and the same potential again adds no undo step. <sub>`undo_and_redo_of_a_potential_are_exact`</sub>
- A single-phase source drawn between two phases takes the phase entered on its second terminal instead of N. <sub>`an_entered_phase_overrides_the_neutral_of_a_single_phase_source`</sub>
- A net whose potentials disagree is marked as conflicted. <sub>`a_conflicted_net_is_marked`</sub>

### project_sim_tests

- A lamp on the second sheet is fed by the battery on the first one through the net labels. <sub>`a_label_carries_the_supply_to_another_sheet`</sub>
- Jumpers and cable cores conduct on a sheet that has no source of its own. <sub>`a_jumper_and_a_cable_core_conduct_on_another_sheet`</sub>
- Asking for one sheet returns only that sheet's parts and nets, taken from the calculation of the whole project. <sub>`a_sheet_filters_the_project_result`</sub>
- Two DC systems that share no conductor are each calculated from their own source. <sub>`two_isolated_systems_keep_their_own_voltages`</sub>
- A coil on one sheet operates its contact on another sheet. <sub>`a_coil_operates_its_contact_on_another_sheet`</sub>
- A coil cut by its own break contact on another sheet has no stable state, and every sheet view says so. <sub>`a_self_interrupting_relay_is_reported_on_every_view`</sub>
- An operated coil stays operated while its voltage is above the drop-out ratio (10 % by default), even below pick-up. <sub>`an_operated_coil_holds_above_the_drop_out_voltage`</sub>
- A coil whose entered drop-out ratio is above the holding voltage releases again. <sub>`a_coil_releases_below_its_entered_drop_out_voltage`</sub>
- A sheet whose circuit reaches no source is an error for that sheet, not a result of 0 V. <sub>`a_sheet_with_no_path_to_a_source_is_an_error`</sub>
- A sheet fed only through a contact that is open in the drawing is calculated, and its lamp is off. <sub>`a_sheet_behind_an_open_contact_is_still_calculated`</sub>
- A project without any source says so instead of naming one sheet. <sub>`a_project_without_a_source_is_an_error`</sub>
- An AC supply on another sheet does not stop the DC calculation, and its sheet shows the calculation by formula. <sub>`an_ac_supply_elsewhere_does_not_stop_the_dc_calculation`</sub>
- A study case that operates a switch on one sheet applies when another sheet is shown. <sub>`case_conditions_apply_across_sheets`</sub>
- The voltage drop of wires on three sheets is added up from the source to the load: each wire is within the limit, together they are over it. <sub>`voltage_drop_adds_up_across_sheets`</sub>
- Lamps on a sheet that no source reaches do not stop the calculation of the other sheets, and the project result says they are not calculated instead of showing 0 V as a result. <sub>`an_unfed_sheet_is_reported_in_the_project_result`</sub>
- A lamp whose supply label is mistyped is reported even when its other end is on the common 0 V. <sub>`a_lamp_connected_only_to_the_common_zero_volts_is_not_judged`</sub>
- A sheet that holds only the return side of a lamp on another sheet is part of the circuit. <sub>`a_sheet_on_the_return_side_of_a_load_is_fed`</sub>
- A replaced value applies when the program checks whether a sheet behind an open contact has a source. <sub>`a_replaced_supply_value_reaches_a_sheet_behind_an_open_contact`</sub>
- A coil on an AC supply does not operate its relay, and the message says that the contacts stay as drawn. <sub>`parts_on_an_ac_supply_are_named_as_not_calculated`</sub>
- A power supply with an input voltage limit keeps its DC output when a closed path connects it to an AC supply, because the AC side is not calculated. <sub>`a_power_supply_fed_by_ac_keeps_its_output`</sub>
- A power supply whose input reaches no source gives 0 V, and the result says why. <sub>`a_power_supply_without_an_input_supply_is_named`</sub>
- A coil without a rated voltage is compared with the supply of its own circuit, even when that circuit is in series with another part. <sub>`an_unrated_coil_uses_the_supply_of_its_own_system`</sub>
- Relays that lock each other out are reported as unsettled, whichever sheet comes first. <sub>`an_interlock_does_not_depend_on_the_sheet_order`</sub>
- A chain of relays spread over the sheets settles however long it is, and a contact forced open stops the chain there. <sub>`a_long_relay_chain_settles_and_stops_at_a_forced_open_contact`</sub>
- Nets with the same automatic name on two sheets are not joined; shorting that name says which sheet was shorted, and the name shown in the result selects the other one. <sub>`a_repeated_net_name_is_not_joined_and_a_short_names_its_sheet`</sub>
- An open contact without a reference is still named by its symbol when one sheet is shown. <sub>`an_unnamed_open_contact_is_listed_on_its_sheet`</sub>
- Labels without a name do not join the points they are placed on. <sub>`labels_without_a_name_do_not_connect_sheets`</sub>
- Parts that touch no source do not stop the calculation even when no load has a current. <sub>`floating_parts_without_currents_do_not_stop_the_calculation`</sub>
- A net that no supply feeds has no voltage, while the return side of a fed supply stays at 0 V, on a normal sheet and on a tidy variant. <sub>`an_unfed_net_has_no_voltage_and_the_return_side_is_zero`</sub>
- A net behind an open contact is calculated, because closing the contact feeds it. <sub>`a_net_behind_an_open_contact_keeps_its_voltage`</sub>
- A fuse in a circuit without a supply is not shown as within its rating. <sub>`a_fuse_in_an_unfed_circuit_is_not_judged`</sub>
- The input pins of a power supply on an AC line have no voltage, and its output pins keep theirs. <sub>`the_input_pins_of_a_power_supply_on_ac_have_no_voltage`</sub>
- A supply whose value cannot be read is named with its sheet, and the other circuits are still calculated. <sub>`an_unreadable_supply_is_named_with_its_sheet`</sub>
- A supply whose value cannot be read and that is the only supply stops the calculation. <sub>`an_unreadable_only_supply_stops_the_calculation`</sub>
- A circuit shared by an unreadable supply and a readable one gives no values. <sub>`a_circuit_shared_with_an_unreadable_supply_has_no_values`</sub>
- An AC battery on the shown sheet does not stop the DC results of that sheet. <sub>`an_ac_battery_on_the_shown_sheet_is_left_out`</sub>
- A converter whose input reaches no supply gives no value on its output, also through a second converter. <sub>`a_dead_converter_output_has_no_value`</sub>
- A power supply fed by AC through a transformer keeps its output. <sub>`a_power_supply_behind_a_transformer_keeps_its_output`</sub>
- A sheet fed only by a supply on another sheet whose value cannot be read is told so, not that it has no supply. <sub>`a_sheet_fed_by_an_unreadable_supply_elsewhere_names_it`</sub>
- When the only supplies are an AC supply and one whose value cannot be read, the error names both. <sub>`an_ac_supply_and_an_unreadable_supply_are_both_named`</sub>
- When every supply is AC, the result is calculated by formula and names what it cannot judge. <sub>`only_ac_supplies_are_calculated_by_formula`</sub>
- Loads that are not calculated are listed one by one with the reason, without a limit on their number. <sub>`every_part_that_is_not_calculated_is_listed_with_its_reason`</sub>
- A sheet view lists only that sheet's parts that are not calculated. <sub>`a_sheet_view_keeps_only_its_parts_that_are_not_calculated`</sub>
- Without a usable supply the plain call still fails, and the screen's call returns a result that is not calculated, with the parts and the supply to fix. <sub>`without_a_usable_supply_only_the_screen_gets_a_result`</sub>
- A drawing with loads and no supply at all is reported as not calculated, with every load not connected to one. <sub>`a_drawing_without_any_supply_lists_its_loads`</sub>
- A coil that opens through its own contact is reported with the passes and the device, and fixing its state removes the report. <sub>`unstable_contacts_name_the_passes_and_the_device`</sub>

### protection_tests

- A wire behind a protective device rated above the wire's ampacity is reported, naming the wire and the device. <sub>`a_wire_thinner_than_its_protective_device_is_reported`</sub>
- A circuit whose wires, including the return to the source, carry at least the fuse rating raises nothing. <sub>`wires_that_carry_the_rating_pass_including_the_return_wire`</sub>
- The return wire of a single fused circuit is compared with that fuse. <sub>`the_return_wire_is_compared_with_the_device_that_feeds_the_load`</sub>
- Only the nearest device upstream counts: behind a small fuse fed from a large one, a thin wire passes. <sub>`only_the_nearest_upstream_device_counts`</sub>
- A circuit without a protective device, next to a protected one, is reported as not judged with a wire count. <sub>`wires_without_a_protective_device_are_not_judged`</sub>
- The lead between the source and the first device has nothing upstream, so it is reported as not judged, in one entry. <sub>`the_lead_from_the_source_to_the_first_device_is_not_judged`</sub>
- A drawing without any protective device says in one entry per sheet that no wire was compared with a rating. <sub>`a_drawing_without_protective_devices_says_nothing_was_compared`</sub>
- A three-phase motor with a breaker in only two phases has an unprotected third phase, which is never passed. <sub>`a_phase_without_a_breaker_is_not_passed`</sub>
- A fuse only in the 0 V side does not make the wire on the supply side count as protected. <sub>`a_device_only_in_the_return_does_not_protect_the_supply_side`</sub>
- Behind a two-pole main breaker, the return wire of a branch is compared with the branch fuse, not the main breaker. <sub>`a_branch_return_behind_a_two_pole_main_breaker_is_compared_with_the_branch_fuse`</sub>
- A return wire that also serves a connector may carry the current of the unseen side, so it is not passed. <sub>`a_return_wire_shared_with_a_connector_is_not_judged`</sub>
- A wire from an output of a block, such as a PLC output, is said to be fed through a part, not to lack a device. <sub>`a_wire_fed_through_a_part_is_named_as_such`</sub>
- Poles of one breaker wired in parallel can pass more than its rating, so a wire is passed only for the sum. <sub>`parallel_poles_of_one_breaker_are_added_up`</sub>
- When contacts can join the fused side to 0 V, as in a reversing circuit, the wires are still reported as not judged. <sub>`wires_of_a_reversing_circuit_are_not_silently_passed`</sub>
- A copied layout variant gets the same wire comparison, whether it is checked alone or with the project. <sub>`a_layout_variant_is_compared_in_both_checks`</sub>
- Checking one sheet alone applies the same wire comparison as the project check. <sub>`a_single_sheet_check_compares_the_wires_too`</sub>
- Two fuses in parallel whose ratings add up to more than the wire's ampacity are not judged; a sum within it passes. <sub>`parallel_devices_are_judged_only_when_their_sum_fits`</sub>
- With two parallel fuses, one rated above the wire is already an excess. <sub>`one_parallel_device_above_the_ampacity_is_an_excess`</sub>
- A return wire shared by two fused circuits carries both currents, so it is never reported as an excess from one fuse. <sub>`a_shared_return_wire_is_not_judged_against_one_fuse`</sub>
- A device without a rating is named as not judged for the wires behind it, and no excess is claimed. <sub>`a_device_without_a_rating_is_not_judged`</sub>
- An open push button between the fuse and the wire does not hide the wire from the check. <sub>`open_contacts_do_not_hide_a_wire`</sub>
- A disconnector is not a protective device, so the wire behind it is compared with the fuse before it. <sub>`a_disconnector_is_not_a_protective_device`</sub>
- A fuse on the primary side of a transformer does not judge the wires on the secondary side. <sub>`a_device_before_a_transformer_does_not_protect_the_secondary`</sub>
- The output limit of a power supply is not treated as a protective device. <sub>`a_current_limit_of_a_supply_is_not_a_protective_device`</sub>
- The project's reduction factor lowers the ampacity used for the comparison. <sub>`the_reduction_factor_applies`</sub>
- A size outside the ampacity table and a missing size are each reported once as not judged. <sub>`a_size_that_cannot_be_judged_is_reported_once`</sub>
- Each cable core is compared with the device using the core's own size. <sub>`a_cable_core_is_judged_with_its_own_size`</sub>
- A device on one sheet protects wires on another sheet joined by a net label. <sub>`devices_apply_across_sheets`</sub>
- The assumptions state that coordination and trip curves are not judged. <sub>`the_assumptions_say_coordination_is_not_judged`</sub>
- A circuit breaker rated below the load current of a direct current circuit is reported like a fuse. <sub>`a_breaker_below_its_load_current_is_reported`</sub>
- A circuit breaker without a readable rating is reported as not judged. <sub>`a_breaker_without_a_rating_is_not_judged`</sub>
- A breaking capacity below the short-circuit value entered for the source is an error; at or above it passes. <sub>`a_breaking_capacity_below_the_short_circuit_value_is_reported`</sub>
- Breaking capacity and short-circuit value written as symbol attributes, for example by the Link API or an agent, are <sub>`a_breaking_capacity_written_as_an_attribute_is_compared`</sub>
- With only one of the two values entered the breaking capacity is not judged; with neither nothing is said. <sub>`a_breaking_capacity_with_one_value_is_not_judged`</sub>
- A breaker behind a rectifier that only shares 0 V with another source is not compared with that source. <sub>`a_shared_zero_volt_does_not_make_a_source_feed_the_breaker`</sub>
- A thermal relay does not interrupt a short circuit, so it is not asked for a breaking capacity. <sub>`a_thermal_relay_has_no_breaking_capacity_check`</sub>
- Devices without a breaking capacity are gathered into one entry per sheet, naming the first five. <sub>`missing_breaking_capacities_are_one_entry_per_sheet`</sub>
- An AC supply and a DC coil on the same net are reported as mixed voltage classes, once. <sub>`alternating_and_direct_parts_on_one_net_are_reported`</sub>
- Different voltages of the same kind on one net are not called a mix, because no voltage bands are defined. <sub>`different_voltages_of_one_kind_are_not_a_mix`</sub>
- A contact rating written on a coil, such as AC250V 5A, is not read as the coil's supply. <sub>`a_contact_rating_on_a_coil_is_not_a_voltage_class`</sub>
- A part with a PE pin that reaches no protective earth is reported. <sub>`a_pe_pin_without_protective_earth_is_reported`</sub>
- A PE pin wired to the protective earth mark passes. <sub>`a_pe_pin_on_the_protective_earth_passes`</sub>
- A net only named PE, with no earth mark or potential, is not judged rather than passed. <sub>`a_net_only_named_pe_is_not_judged`</sub>
- An AC supply in a drawing with no protective earth anywhere is reported. <sub>`an_ac_supply_without_any_protective_earth_is_reported`</sub>
- Protective conductors are not compared with protective devices. <sub>`protective_conductors_are_left_out_of_the_wire_check`</sub>
- The protection table lists each device with its rating, the wires behind it and the smallest ampacity. <sub>`the_protection_table_lists_the_device_and_its_thinnest_wire`</sub>
- A device whose wires all carry its rating is listed as passing, and one without a rating as not judged. <sub>`the_protection_table_tells_passing_from_not_judged`</sub>
- Without the circuit solver the load table still lists direct-current loads and says they are not judged. <sub>`the_load_table_without_a_solver_says_why_it_is_not_judged`</sub>
- With wire lengths entered, the load table gives the current, the voltage at the load and the drop. <sub>`the_load_table_gives_the_direct_current_drop`</sub>
- A load whose wires have no length is not judged for its drop, never passed. <sub>`a_load_behind_wires_without_length_is_not_passed`</sub>
- An alternating-current load is listed with its drop, without the circuit solver. <sub>`the_load_table_gives_the_alternating_current_drop`</sub>
- The protection table judges wires and breaking capacity in separate columns, each never passed without its values. <sub>`the_protection_table_judges_wires_and_breaking_capacity_apart`</sub>
- A device whose return wire is shared with an unprotected circuit is listed as not judged, with the reason. <sub>`the_protection_table_does_not_pass_a_device_with_unjudged_wires`</sub>
- A load behind a second load, with almost no current, is not listed as passing. <sub>`a_load_without_current_is_not_passed`</sub>
- A current worked out from the power is shown as calculated; the rated current stays blank when it was not entered. <sub>`a_rated_current_that_was_not_entered_is_blank`</sub>
- A part number in the value field is not listed as a rated voltage, while a written voltage is. <sub>`a_part_number_is_not_listed_as_a_rated_voltage`</sub>
- A device without a rating and without wires says both in the protection table. <sub>`a_device_without_rating_or_wires_gives_both_reasons`</sub>

### rating

- A number without a unit is read in the unit of the field. <sub>`a_bare_number_is_in_the_expected_unit`</sub>
- 500mA is read as 0.5 A. <sub>`milliamperes_are_converted`</sub>
- The number of poles in "3P 20A" is not taken as the rated current. <sub>`a_pole_count_is_not_the_rated_current`</sub>
- A text with voltage and current gives the value of the unit that is asked for. <sub>`each_unit_is_picked_from_a_combined_rating`</sub>
- DC or AC written before or after the voltage or current does not matter. <sub>`dc_and_ac_marks_are_accepted`</sub>
- Prefixes such as k and the units V, W, ohm and sq are read. <sub>`prefixes_and_other_units_are_read`</sub>
- Volt-amperes are read as power, and are not mistaken for a voltage or a current. <sub>`volt_amperes_are_power`</sub>
- The direct voltage is the only voltage unless it is marked AC, or the one marked DC among several. <sub>`the_direct_voltage_is_chosen_by_its_mark`</sub>
- A diameter such as φ22 is not taken for the number of phases. <sub>`a_diameter_is_not_a_phase_count`</sub>
- Full-width characters are read like half-width ones. <sub>`full_width_characters_are_read`</sub>
- Digits inside a part number are not read as a rating. <sub>`part_numbers_are_refused`</sub>
- Two different currents in one text are refused. <sub>`two_values_are_ambiguous`</sub>
- An upper-case M before A, V or W is refused, because it usually means milli typed in capitals. <sub>`an_upper_case_m_before_ampere_volt_or_watt_is_refused`</sub>
- Mega-ohms are read when written with the ohm sign or as Mohm. <sub>`mega_ohms_are_read`</sub>
- MOHM in capitals only is refused, because milli and mega cannot be told apart. <sub>`an_all_capitals_mohm_is_refused`</sub>
- A current written as a fraction is refused. <sub>`fractions_are_refused`</sub>
- Two voltages that share one unit, such as AC100/200V, are refused, while the current next to them is still read. <sub>`two_voltages_sharing_a_unit_are_refused`</sub>
- A number split by a space, such as 1 500A, is refused. <sub>`a_number_split_by_a_space_is_refused`</sub>
- A rating multiplied by a count is refused, whichever side the count is on. <sub>`a_rating_with_a_multiplier_is_refused`</sub>
- Text beside a rating that is not a number, such as poles or a series name, does not prevent reading it. <sub>`words_beside_a_rating_do_not_matter`</sub>
- A voltage is not accepted where a current is expected. <sub>`another_unit_is_refused`</sub>
- A ratio such as the efficiency accepts only a number. <sub>`a_ratio_is_only_a_bare_number`</sub>
- Each wire size of the table has its allowable current. <sub>`each_size_has_its_allowable_current`</sub>
- A 14 sq wire allows 83 A. <sub>`a_14_sq_wire_allows_83_a`</sub>
- A size between two rows uses the thinner one. <sub>`a_size_between_rows_uses_the_thinner_row`</sub>
- Wires thinner than 0.3 sq or thicker than 325 sq are not evaluated. <sub>`sizes_outside_the_table_have_no_value`</sub>
- A size of zero or less, or a size that is not a number, is not evaluated. <sub>`invalid_sizes_have_no_value`</sub>
- An attribute with two values names the device and asks for one value. <sub>`an_ambiguous_attribute_is_reported`</sub>
- An empty attribute is not reported. <sub>`an_empty_attribute_is_not_reported`</sub>
- A negative current is reported, because a load with it would otherwise be calculated as an unknown load. <sub>`a_negative_current_is_reported`</sub>
- A negative voltage, resistance or efficiency is reported the same way, and zero is accepted. <sub>`other_negative_ratings_are_reported`</sub>
- A converter whose output voltage cannot be read from its value is not calculated. <sub>`an_unreadable_converter_value_is_reported`</sub>
- The value of a power source is not checked when the voltage attribute is set. <sub>`a_source_with_a_voltage_attribute_ignores_its_value`</sub>
- Pico, nano and giga prefixes are read. <sub>`pico_nano_and_giga_prefixes_are_converted`</sub>
- A load whose value holds two currents is reported, because it would otherwise be left out without a reason. <sub>`a_load_value_with_two_currents_is_reported`</sub>
- An unreadable efficiency or internal resistance stops the circuit calculation, and an unreadable limit does not. <sub>`only_values_of_the_calculation_block_it`</sub>
- The assumptions name the allowable current table that is used. <sub>`the_ampacity_table_is_named`</sub>
- AC100V/DC24V on a power supply is read as a 24 V DC output, because it names one DC voltage beside an AC input. <sub>`an_ac_input_and_one_dc_output_give_the_output`</sub>
- AC100-240V/DC24V 5A is read as a 24 V output, and the input range is not taken for a voltage. <sub>`an_ac_input_range_does_not_hide_the_dc_output`</sub>
- DC24V 5A is read as 24 V for a supply and as 5 A for a fuse or a load. <sub>`a_dc_voltage_with_a_current_is_read_for_each_part`</sub>
- AC200V is not used as a DC voltage, neither for a power source nor as a converter output. <sub>`an_ac_voltage_alone_is_not_a_direct_voltage`</sub>
- 24V 5W is read as a 24 V supply, and as about 0.21 A for a load. <sub>`a_voltage_with_a_power_is_read_for_each_part`</sub>
- Part numbers such as RLY-24V give no voltage and no current. <sub>`a_part_number_gives_no_value_for_any_part`</sub>
- Two voltages of which the output cannot be told are not read. <sub>`an_unclear_pair_of_voltages_is_not_read`</sub>
- 3P 20A and 2P1E 30AF/20AT give 20 A as a breaker rating, and the frame size (AF) is never used. <sub>`a_breaker_rating_is_the_trip_and_not_the_frame`</sub>
- Japanese words directly beside a value do not prevent reading it. <sub>`japanese_words_beside_a_value_do_not_matter`</sub>
- Unit characters such as ㎟ and ㎃ are read like mm2 and mA. <sub>`single_character_units_are_read`</sub>
- A minus sign or a range written with a dash of another shape is treated like a hyphen. <sub>`other_dashes_are_hyphens`</sub>
- A converter without any output voltage is reported and not calculated with an assumed voltage. <sub>`a_converter_without_an_output_voltage_is_reported`</sub>
- An efficiency that is not above 0 and at most 1 is reported and stops the calculation. <sub>`an_impossible_efficiency_is_reported`</sub>
- A fuse with two currents or a negative current in its value is reported. <sub>`a_fuse_value_with_two_or_negative_currents_is_reported`</sub>
- A coil value is AC when all its voltages are marked AC, also as a range, in full-width letters or as 交流, and a lower-case a counts contacts. With a contact current, or with any DC voltage, it is not AC. <sub>`an_ac_coil_is_read_from_ordinary_value_texts`</sub>
- A supply written as 交流100V is an AC supply and is never calculated as 100 V DC. <sub>`a_supply_written_in_japanese_as_ac_is_ac`</sub>

### relay_xref

- A coil and the contacts that carry the same reference designator form one relay device. <sub>`same_reference_groups_coil_and_contacts_into_one_device`</sub>
- Symbols that are not relay coils or contacts never become part of a relay device. <sub>`non_relay_symbols_are_not_relay_devices`</sub>
- The contacts of a device are ordered by sheet, then by zone, so the numbering follows the reading order of the drawing. <sub>`contacts_are_ordered_by_sheet_then_zone`</sub>
- Terminal pairs follow IEC 60947-1: the leading digit is the contact position, the last digits are 3/4 for make contacts and 1/2 for break contacts. <sub>`terminal_pairs_follow_iec_position_and_function_digits`</sub>
- The contact map under a coil lists every placed contact with its terminal pair and its drawing address. <sub>`contact_map_lists_used_contacts_with_their_addresses`</sub>
- When the part's contact configuration is known, the unused contacts are listed too, with a dash instead of an address. <sub>`contact_map_shows_dash_for_unused_contacts`</sub>
- Without a contact configuration only the contacts actually drawn are listed; no empty rows are invented. <sub>`contact_map_omits_unused_rows_without_contact_config`</sub>
- Each contact shows the address of the coil that drives it, in parentheses. <sub>`contact_shows_the_location_of_its_coil`</sub>
- A contact whose coil is missing shows no coil location at all. <sub>`contact_without_a_coil_shows_no_location`</sub>
- The per-sheet contact maps are keyed by the coil entity, so only coils on that sheet carry a table. <sub>`sheet_contact_maps_are_keyed_by_the_coil_on_that_sheet`</sub>
- A contact configuration like "2NO+2NC" is read as the number of make and break contacts the part actually has. <sub>`contact_config_parses_make_and_break_counts`</sub>
- An unreadable contact configuration is ignored instead of guessing a number of contacts. <sub>`unreadable_contact_config_is_ignored`</sub>
- Using more contacts than the assigned part provides is an error, naming the type that ran out. <sub>`using_more_contacts_than_the_part_has_is_an_error`</sub>
- A contact with no coil of the same reference anywhere in the project is an error. <sub>`a_contact_without_a_coil_is_an_error`</sub>
- A coil that drives no contact at all is only a warning, because the contact may still be planned. <sub>`a_coil_without_contacts_is_a_warning`</sub>
- A contact configuration that cannot be read is reported as a warning, because it silently disables the contact count check. <sub>`an_unreadable_contact_config_is_a_warning`</sub>
- A correctly wired relay (coil plus contacts within the part's configuration) produces no cross-reference diagnostics. <sub>`a_correct_relay_produces_no_diagnostics`</sub>
- The whole-project verification includes the relay cross-reference checks. <sub>`project_verification_includes_relay_checks`</sub>
- A changeover contact counts as a contact of its relay, exactly like a make or a break contact. <sub>`a_changeover_contact_belongs_to_its_relay`</sub>
- A relay drawn with changeover contacts is no longer reported as a coil that drives nothing. <sub>`a_relay_with_changeover_contacts_is_not_reported_as_contactless`</sub>
- The terminals of a changeover contact are written as three numbers - common, break, make - like "11-12-14". <sub>`changeover_terminals_are_written_common_break_make`</sub>
- The contact map under the coil lists changeover contacts with their three terminals and their address. <sub>`contact_map_lists_changeover_contacts`</sub>
- A contact configuration like "2CO" is read as two changeover poles. <sub>`contact_config_parses_changeover_poles`</sub>
- The unused poles of a "2CO" relay with one contact drawn are listed as the remaining changeover contact. <sub>`contact_map_shows_the_remaining_changeover_poles`</sub>
- A changeover pole may be drawn as a plain make or break contact, so a "2CO" relay accepts two make contacts. <sub>`a_changeover_pole_can_be_used_as_a_make_or_break_contact`</sub>
- Using more poles than the part has is still an error, and the message names the changeover contact. <sub>`using_more_changeover_contacts_than_the_part_has_is_an_error`</sub>
- A make contact cannot borrow a changeover pole that a changeover contact already uses. <sub>`a_make_contact_cannot_borrow_a_pole_already_in_use`</sub>
- The contact map table is centred under the coil and grows downwards, one row per contact. <sub>`contact_map_table_is_centred_under_the_coil`</sub>
- The contact map hangs below the coil symbol's outline, and the coil location text sits to the right of the contact symbol. <sub>`annotations_are_anchored_to_the_symbol_outline`</sub>
- A changeover contact's coil location moves off the wire note above it, reproducing the collision described in G22. <sub>`coil_location_moves_off_a_colliding_wire_note`</sub>
- When even the space above is occupied, the coil location falls back to below the outline. <sub>`coil_location_falls_back_below_when_above_is_also_occupied`</sub>
- When the contact carries a part number of its own, the coil location does not escape onto that text: it goes on past it, to the other side of the outline. <sub>`coil_location_does_not_escape_onto_the_instances_own_value_label`</sub>
- The escape measures the wire note at the height that sheet actually draws it, so a sheet with taller annotation text still moves the coil location out of the way. <sub>`coil_location_measures_the_wire_note_at_the_sheets_own_text_height`</sub>
- A coil is only shown as a physical device block when its "device_block" attribute is exactly "true"; any other value, including empty, keeps the distributed placement. <sub>`device_block_attribute_selects_the_display_mode`</sub>
- The device block's contact image lists each contact with its terminal pair and drawing address, in the same order as the contact map. <sub>`device_block_lists_the_same_contacts_as_the_contact_map`</sub>
- A blank part number produces a device block with no part number line, rather than an empty one. <sub>`device_block_has_no_part_number_line_when_blank`</sub>
- Only the coils whose instance has "device_block" set are collected into the sheet's device blocks; a coil left in the default distributed placement is not. <sub>`sheet_device_blocks_only_includes_flagged_coils`</sub>
- A coil shown as a device block no longer gets the separate hanging contact map, because its contacts are already listed inside the block. <sub>`device_block_coils_are_excluded_from_the_separate_contact_map`</sub>
- The device block's outline is at least as wide as the coil's pin span, so its A1/A2 pins land exactly on the outline's left and right edge and no lead line is needed. <sub>`device_block_layout_is_no_narrower_than_the_pin_span`</sub>
- The device block's minimum width is exactly the relay coil symbol's own pin span, so the narrowest block reaches both of the coil's pins. <sub>`device_block_min_width_is_the_coil_symbols_pin_span`</sub>
- A part number adds a second header row, and pins still reach the outline through a lead when the content widens the box past the pin span. <sub>`device_block_layout_grows_for_the_part_number_and_keeps_the_pins_reachable`</sub>
- The row dividers never sit at the height the coil's leads attach, so the two leads are never joined into one line across the block. <sub>`device_block_rows_keep_clear_of_the_lead_height`</sub>
- However wide the outline grows, an unturned coil's leads stay horizontal and end on the left and right edge at the pin's own height, where its wires come in. <sub>`device_block_leads_run_along_the_pin_axis_however_wide_the_block`</sub>
- A coil turned 90 or 270 degrees sends its leads straight up and down to the top and bottom edge, and they never run through a line of the contact image, however many contacts the block lists. <sub>`a_turned_device_blocks_leads_run_vertically_without_crossing_the_rows`</sub>
- The device block stays upright whatever the rotation: the outline keeps its size and position, and only the pins turn, so the leads reach the turned pins along their own axis. <sub>`device_block_bounds_stay_upright_when_the_instance_turns`</sub>
- The device block's contact rows sit directly under the header rows, and the outline's total height covers every row with no gap. <sub>`device_block_layout_stacks_contact_rows_under_the_header`</sub>
- Relays on a layout-comparison copy sheet are not counted a second time. <sub>`layout_comparison_copies_are_not_counted_as_relay_parts`</sub>
- A layout-comparison copy sheet shows the same contact table and coil location as its original. <sub>`a_layout_comparison_copy_shows_its_own_contact_table`</sub>
- The coils and contacts on a copy sheet are also treated as already labelled, so no second location note is added to them. <sub>`copied_coils_and_contacts_count_as_annotated`</sub>
- Contacts in the same zone are numbered from top to bottom, then from left to right, no matter what internal ids they have. <sub>`contacts_in_one_zone_are_ordered_by_position`</sub>
- Zones are compared by their column number, so a contact in column 2 comes before one in column 10. <sub>`zone_columns_are_ordered_numerically`</sub>
- Each pin pair stays with the same position on a duplicated sheet, although every copied part gets a new id. <sub>`pin_pairs_keep_their_positions_on_a_duplicated_sheet`</sub>
- Contacts drawn on exactly the same spot are ordered make, break, changeover, so their pin pairs do not depend on ids. <sub>`stacked_contacts_are_ordered_by_kind`</sub>
- A sheet set to no cross-references draws neither the contact table under a coil nor the coil location beside a contact. <sub>`a_sheet_without_cross_references_shows_no_relay_address`</sub>
- Other sheets still list the contacts that sit on a sheet without cross-references. <sub>`contacts_on_a_sheet_without_cross_references_are_still_listed_elsewhere`</sub>
- On a sheet without cross-references a device block keeps its terminals and the dash for unused contacts, but the addresses of the used contacts are blank. <sub>`a_device_block_without_cross_references_has_blank_addresses`</sub>

### Reports (BOM / wire list)

- The BOM groups symbols by part number and counts quantities per group. <sub>`bom_groups_by_value_and_counts`</sub>
- Ground marks (symbols whose definition carries a net name) are not parts, so the parts list leaves them out; ordinary symbols stay. <sub>`bom_leaves_out_ground_marks`</sub>
- A symbol whose net name is only blanks is an ordinary part, so the parts list still counts it. <sub>`bom_keeps_a_symbol_whose_net_name_is_blank`</sub>
- The parts list leaves out power rails, and counts the contacts of one connector designator as one connector (several designators, several rows' worth). <sub>`bom_counts_contacts_of_one_designator_as_one_connector`</sub>
- In the wire list, a wire end on a ground mark is written as the mark's net name, not as an empty reference with a pin number. <sub>`a_wire_end_on_a_ground_mark_is_written_as_its_net_name`</sub>
- In the wire list, a wire end on a power rail is written as the rail's value (its net name). <sub>`a_wire_end_on_a_power_rail_is_written_as_its_value`</sub>
- A wire that ends on a ground mark follows the net to the one device on another mark of the same name, and the marks themselves are not counted as devices. <sub>`a_ground_mark_end_follows_the_net_to_the_one_device_beyond_the_other_mark`</sub>
- The parts list carries the panel item number as its first column, so the balloons on the panel drawing and the parts list line up. <sub>`bom_starts_with_the_panel_item_number`</sub>
- Parts that are not on a panel yet leave the item number column empty; the rest of the parts list is unaffected. <sub>`bom_leaves_the_item_number_empty_for_unplaced_parts`</sub>
- The BOM has no wire roll-up rows at all when the project has no wires (a project with only components is unaffected). <sub>`bom_has_no_wire_rollup_rows_without_any_wires`</sub>
- After the component rows, the BOM adds one row per wire part number with the project-wide total length (in metres, 2 decimals) in the quantity column. <sub>`bom_rolls_up_wires_by_part_number_after_the_component_rows`</sub>
- Wires whose part number cannot be resolved roll up under a single "(unassigned)" row, instead of being invented or dropped. <sub>`bom_rolls_up_unresolved_wires_under_one_unassigned_row`</sub>
- Each BOM row looks its part number up in the parts catalog and shows the maker, name, unit price, currency, amount (quantity times unit price) and where to buy it. <sub>`bom_fills_maker_name_price_and_amount_from_the_catalog`</sub>
- A part number the catalog does not know keeps its BOM row; only the catalog columns stay empty. <sub>`a_part_missing_from_the_catalog_keeps_its_row_with_empty_catalog_columns`</sub>
- A wire's unit price is per metre: the amount of a wire roll-up row is its total length in metres times the unit price. <sub>`a_wire_roll_up_row_is_priced_per_metre`</sub>
- When at least one row has a price, the BOM ends with one total row per currency, and says how many rows were left out for having no price. <sub>`the_bom_ends_with_a_total_per_currency_noting_rows_without_a_price`</sub>
- The part numbers looked up in the parts catalog are every non-empty part number in the BOM, once each, without the "(unassigned)" wire row. <sub>`the_part_numbers_to_look_up_skip_blanks_and_the_unassigned_wire_row`</sub>
- The BOM CSV has the same eleven columns as the BOM drawing sheet, with the catalog columns filled in. <sub>`the_bom_csv_carries_the_catalog_columns`</sub>
- Terminal block accessories appear in the BOM as one row per part number with how many are used, listing the terminal blocks that use them, after the wire roll-up rows. <sub>`bom_counts_terminal_accessories_by_part_number`</sub>
- An accessory without a part number, or one the terminal check cannot read, adds no row to the BOM. <sub>`bom_skips_accessories_without_a_part_number_or_that_cannot_be_read`</sub>
- When the only wires whose part number cannot be resolved have no length, the BOM adds no "(unassigned) 0.00 m" row. <sub>`bom_adds_no_unassigned_row_when_those_wires_have_no_length`</sub>
- BOM fields containing commas are quoted so the CSV stays valid. <sub>`bom_escapes_fields_with_commas`</sub>
- A wire end that lands on a connector contact is written with the connector and the pole (for example J7:5), not always J7:1. <sub>`the_wire_list_names_a_contact_by_its_pole`</sub>
- The wire list is a From-To list: every row starts with the sheet name and the two ends of the wire, followed by the mate and remark columns (G14/G18), and the older column order (sheet, wire number, harness, ...) is no longer produced. <sub>`wire_list_is_a_from_to_list`</sub>
- An end of a wire that lands on a symbol pin is written as "reference:pin number" (for example K1:A1). <sub>`a_wire_end_on_a_pin_is_written_as_reference_and_pin_number`</sub>
- A wire end on a block pin is written with the pin's name (for example CTRL1:OUT1), and the block itself is counted in the parts list. <sub>`a_wire_end_on_a_block_pin_uses_the_pin_name_and_the_block_is_in_the_parts_list`</sub>
- An end of a wire that carries a net label is written as the label name. <sub>`a_wire_end_with_a_net_label_is_written_as_the_label_name`</sub>
- A wire end on a net label resolves through the net to the single device pin on the other side (G18), when exactly one other pin belongs to that net. <sub>`a_label_end_resolves_to_the_one_to_one_device`</sub>
- The net still resolves correctly when it is stitched together purely by two same-named net label instances with no direct wire between them (a chain through two labels), and both wires in the chain independently resolve to the device across the chain. <sub>`the_net_chains_through_two_same_named_labels`</sub>
- Three devices on one label give two rows from terminal to terminal, so no row ends on the label name. <sub>`three_devices_on_a_label_give_two_rows_between_terminals`</sub>
- A net that is entirely label-to-label with no device pin anywhere leaves the label name in place on both ends and remarks `none` (nothing to reach), which is a different reason from the multi-ended one. <sub>`a_label_to_label_net_with_no_device_keeps_the_label_name`</sub>
- A wire ending on a connector that declares a mate carries the mate's reference designator in the wire list's mate column (G14). <sub>`wire_list_carries_the_declared_mate`</sub>
- A wire whose two ends are both connectors with their own declared mates lists both mates in the same order however the wire was drawn (G14). <sub>`the_mate_column_does_not_depend_on_the_direction_the_wire_was_drawn`</sub>
- A wire between two devices that neither is a connector with a declared mate leaves the mate column empty. <sub>`wire_list_mate_column_is_empty_without_a_declaration`</sub>
- An end of a wire that touches nothing is left empty in the list. <sub>`an_unconnected_wire_end_is_empty`</sub>
- Of the two ends, the one whose text sorts first alphabetically becomes From, so the same wire always yields the same From and To no matter which end was drawn first. <sub>`from_is_the_alphabetically_smaller_of_the_two_ends`</sub>
- When only one end is connected, that end is always From and the empty one is always To. <sub>`a_connected_end_becomes_from_and_the_unconnected_end_becomes_to`</sub>
- Both sides of a feed-through terminal share one terminal number, so wires on the inside and the outside of the same terminal are both written as "TB1:1". <sub>`both_sides_of_a_feed_through_terminal_use_the_same_terminal_number`</sub>
- The wire list keeps the wire-number column introduced with wire numbering: it holds the number written on the wire, or is empty when the wire is not numbered yet. <sub>`wire_list_has_a_wire_number_column`</sub>
- The wire list keeps the harness column: it carries the name of the harness boundary that fully encloses the wire, and stays empty for wires outside every harness. <sub>`wire_list_has_a_harness_column`</sub>
- The symbol column of the parts list prints each symbol's Japanese name, not its library key. <sub>`bom_prints_the_japanese_symbol_name`</sub>
- A symbol without a Japanese name is printed with its English name, without any name with its key, and an unknown symbol with its key. <sub>`bom_symbol_cell_falls_back_to_the_name_and_then_the_key`</sub>
- Two different symbols that happen to share a name stay on separate rows of the parts list. <sub>`bom_keeps_two_symbols_with_the_same_name_on_separate_rows`</sub>
- The colour column of the wire list prints the Japanese name of a standard colour and leaves any other text as typed. <sub>`wire_list_prints_japanese_colour_names`</sub>
- A wire stored as light_blue still finds its part number in a table row written as 水色. <sub>`wire_list_finds_the_part_number_from_a_japanese_table_row`</sub>
- The wire list contains each wire's color, gauge, length and part number. <sub>`wire_list_contains_attributes`</sub>
- The part-number column of the wire list is filled from the project's wire-part table (colour + gauge), so wires never have to be given a part number one by one. <sub>`wire_list_part_number_comes_from_the_wire_part_table`</sub>
- A combination that is not in the wire-part table leaves the part-number column empty. <sub>`wire_list_part_number_is_empty_when_the_table_has_no_match`</sub>
- A part number written on the wire itself is kept in the list even when the table says otherwise. <sub>`wire_list_keeps_a_part_number_written_on_the_wire`</sub>
- A wire with no measured length leaves the length column empty (lengths come back from the 3D routing later). <sub>`wire_list_length_is_empty_until_it_is_known`</sub>
- Rows are sorted by From then To within each sheet, so exporting the same drawing twice gives byte-identical files. <sub>`rows_are_sorted_by_from_then_to`</sub>
- A single-line cable gives one From-To row per core, end to end: the board pin reached through the breakout wire, the plug pin the core lands on, the core colour, the cable gauge, length and part, the cable as harness and the "cable/core" column; its breakout wires get no rows of their own. <sub>`a_run_cable_gives_one_wire_list_row_per_core`</sub>
- When a breakout wire ends on a net label and nothing else on the sheet carries that label (the continuation is on another sheet), the core's row shows the label name and the "none" remark. <sub>`a_breakout_wire_ending_on_a_label_shows_the_label`</sub>
- Wires that are cores of a cable (breakout wires of a single-line cable, and wires crossed by a definition line) are not added again to the BOM wire roll-up, since the cable row already counts them. <sub>`cable_core_wires_are_not_counted_as_loose_wire`</sub>
- A static plug or socket carrying a pole number shows it in the wire list (X44A:2) instead of its only pin 1; one without a pole is unchanged. <sub>`wire_list_shows_the_pole_of_a_mate_half`</sub>
- A run-cable core that lands on a port pin shows its contact in the From-To row (39:U3/VBUS). <sub>`a_core_on_a_port_pin_shows_its_contact`</sub>
- The wire list keeps one row for a wire between two USB ports, from port pin to port pin, with no contact in the text. <sub>`a_usb_wire_is_one_wire_list_row`</sub>
- Views of one reference on several sheets are one part in the parts list: the reference is listed once and the quantity is 1, while a view of another reference with the same part number adds one more. <sub>`views_on_two_sheets_count_once_in_the_bom`</sub>
- The parts list takes the part number of a unit from the first view, in sheet order, that has a non-blank one. <sub>`the_bom_takes_the_part_number_from_the_first_view_that_has_one`</sub>
- Blocks that are not views still count one each, even with the same reference and part number. <sub>`plain_blocks_still_count_one_each_in_the_bom`</sub>
- A wire on a renumbered terminal is written with the terminal's new number. <sub>`wire_ends_on_a_renumbered_terminal_use_the_new_number`</sub>
- Blanks around a net label name are not written in the wire list. <sub>`blanks_around_a_label_name_are_not_listed`</sub>
- A T of three devices is the trunk first and then the branch, from the last device of the trunk. <sub>`a_branch_on_a_junction_is_chained_after_the_trunk`</sub>
- Without a junction dot, a wire ending in the middle of another wire is not connected, so that end stays blank. <sub>`an_end_on_the_middle_of_a_wire_without_a_junction_stays_empty`</sub>
- When one connection is drawn as two wires, it is one row from terminal to terminal. <sub>`a_wire_drawn_in_two_pieces_is_one_row`</sub>
- A joined end with no other device on the connection is written as the connection's label name. <sub>`a_joined_end_without_a_device_lists_the_label_name`</sub>
- A wire end that is joined to nothing stays blank and has no remark. <sub>`a_dangling_end_stays_empty_without_a_remark`</sub>
- A wire ending on a label lists the only device on the same label even when that device is on another sheet. <sub>`a_label_end_reaches_the_only_device_on_another_sheet`</sub>
- When several devices on other sheets share the label, they are chained terminal to terminal in reading order. <sub>`devices_sharing_a_label_on_other_sheets_are_chained`</sub>
- The mate column also shows the mate declared by a connector that is reached through a label on another sheet. <sub>`the_mate_of_a_connector_on_another_sheet_is_listed`</sub>
- A wire without a wire number shows the label name of its connection in the wire number column. <sub>`a_wire_without_a_number_shows_the_label_name_as_its_number`</sub>
- Layout-comparison copies of a sheet do not add to the parts quantities. <sub>`the_bom_quantity_ignores_layout_comparison_copies`</sub>
- Layout-comparison copies of a sheet do not add to the total wire length. <sub>`the_wire_total_length_ignores_layout_comparison_copies`</sub>
- Layout-comparison copies of a sheet do not add rows to the wire list. <sub>`the_wire_list_ignores_layout_comparison_copies`</sub>
- Layout-comparison copies of a sheet do not add to the terminal block accessory count. <sub>`the_accessory_count_ignores_layout_comparison_copies`</sub>
- A relay drawn as a coil and several contacts is one part in the parts list, with the coil's part number. <sub>`a_relay_coil_and_its_contacts_count_as_one_part`</sub>
- Two relays with the same part number share one parts list row with quantity 2. <sub>`two_relays_of_the_same_part_number_share_a_row`</sub>
- Contacts of one relay without a drawn coil still count as one part. <sub>`contacts_without_a_coil_count_as_one_part`</sub>
- A coil and contacts drawn on different sheets count as one relay. <sub>`a_coil_and_contacts_on_different_sheets_count_as_one_part`</sub>
- Single-pole plugs and sockets that share one reference designator count as one connector. <sub>`connector_halves_of_one_reference_count_as_one_part`</sub>
- Reference designators in a parts list row are listed in number order (K2 before K10). <sub>`bom_references_are_listed_in_number_order`</sub>
- Terminal blocks in an accessory row are listed in number order. <sub>`accessory_references_are_listed_in_number_order`</sub>
- A CSV field containing a carriage return is wrapped in quotes. <sub>`a_field_with_a_carriage_return_is_quoted`</sub>
- Text that a spreadsheet would run as a formula is written with a leading single quote. <sub>`a_field_that_looks_like_a_formula_is_neutralised`</sub>
- Plain numbers and ordinary text are written unchanged. <sub>`numbers_and_ordinary_text_are_not_changed`</sub>
- A neutralised field that contains a comma is still wrapped in quotes. <sub>`a_neutralised_field_with_a_comma_is_still_quoted`</sub>
- Files meant to be imported again keep their text exactly, without the added quote. <sub>`the_raw_row_keeps_the_text_as_it_is`</sub>
- A CSV file starts with the UTF-8 byte order mark so that Excel reads Japanese text correctly. <sub>`a_csv_file_starts_with_a_byte_order_mark`</sub>
- Text that already starts with the byte order mark does not get a second one. <sub>`the_byte_order_mark_is_not_doubled`</sub>
- A plug and a socket that share a reference but have different part numbers are listed as two rows. <sub>`connector_halves_with_different_part_numbers_keep_both_rows`</sub>
- Connector halves of one reference whose part numbers agree are counted as one connector. <sub>`connector_halves_with_the_same_part_number_count_as_one`</sub>
- A wire between a label and a joint keeps the label name when the only device is the one already written at the joint end. <sub>`a_label_end_does_not_repeat_the_device_of_the_joined_end`</sub>
- Three wires joined end to end between two devices are one row. <sub>`a_wire_between_two_joints_lists_the_device_on_each_side`</sub>
- When both ends of a wire lead only to the same terminal, it is written once and the other end stays blank. <sub>`a_wire_whose_both_ends_lead_to_one_pin_lists_it_once`</sub>
- A wire between two labels that touches no terminal is listed with the label names, not with a device it does not reach. <sub>`a_wire_between_two_labels_is_listed_with_the_label_names`</sub>
- A branch follows the drawn wires to the device they reach, not to a neighbouring terminal joined by a jumper. <sub>`a_branch_end_follows_the_wires_and_not_a_terminal_jumper`</sub>
- A label end of a wire on a jumpered terminal lists the only other device on the label, not the jumpered neighbour. <sub>`a_label_end_does_not_count_the_terminals_joined_by_a_jumper`</sub>
- A label with no device other than the jumpered terminal block keeps the label name and is marked "none". <sub>`a_label_end_with_only_the_jumpered_block_is_marked_none`</sub>
- When a connection on one sheet carries two labels, another sheet that uses either of them reaches its device. <sub>`a_label_end_reaches_a_device_through_any_label_of_the_connection`</sub>
- A terminal drawn on two sheets is one terminal, so a wire from it to a label does not lead back to itself. <sub>`a_pin_drawn_on_two_sheets_is_not_its_own_destination`</sub>
- A terminal drawn on two sheets counts once, so the single push button on the label is still found. <sub>`a_pin_drawn_on_two_sheets_counts_once_as_a_destination`</sub>
- Blanks around a wire number are not written in the wire number column. <sub>`blanks_around_a_wire_number_are_not_listed`</sub>
- When a cable core continues as a wire that is joined to another wire, the joined wire is part of the core's row. <sub>`a_core_whose_breakout_wire_is_joined_lists_the_device_beyond`</sub>
- The part number of a branch row belongs to the branch wire, like its colour, and not to the trunk wire it leaves. <sub>`a_branch_row_has_the_part_number_of_the_branch_wire`</sub>
- Parts list rows are ordered by reference designator, letters first and then the number, so K2 comes before K10 whatever the part numbers are. <sub>`bom_rows_are_ordered_by_reference_in_number_order`</sub>
- A row holding several parts is placed by its smallest reference designator, so the row "R1, R5" comes before the row "R2". <sub>`a_grouped_row_is_ordered_by_its_smallest_reference`</sub>
- A row without any reference designator comes after the rows that have one. <sub>`a_row_without_a_reference_comes_last`</sub>
- Rows that start with the same reference designator are ordered by part number. <sub>`rows_with_the_same_reference_are_ordered_by_part_number`</sub>
- Rows with the same reference designator and part number are ordered by symbol. <sub>`rows_with_the_same_reference_and_part_number_are_ordered_by_symbol`</sub>
- Wire rows stay after the part rows even though they carry no reference designator. <sub>`wire_rows_stay_after_the_part_rows`</sub>
- Text starting with an equals sign or an at sign is always written with a leading single quote. <sub>`a_field_starting_with_equals_or_at_is_guarded`</sub>
- Text starting with a tab is written with a leading single quote. <sub>`a_field_starting_with_a_tab_is_guarded`</sub>
- Text starting with a carriage return is written with a leading single quote and wrapped in quotes. <sub>`a_field_starting_with_a_carriage_return_is_guarded`</sub>
- A lone plus or minus sign is written unchanged. <sub>`a_lone_sign_is_not_changed`</sub>
- Electrical values made of a sign, a digit, and then only letters, digits and dots are written unchanged. <sub>`signed_electrical_values_are_not_changed`</sub>
- Text with a sign followed by anything else, which a spreadsheet could calculate, is written with a leading single quote. <sub>`signed_text_that_could_be_a_formula_is_guarded`</sub>
- Text starting with a line feed is written with a leading single quote and wrapped in quotes. <sub>`a_field_starting_with_a_line_feed_is_guarded`</sub>
- A line feed inside the text, not at its start, only wraps the field in quotes. <sub>`a_line_feed_inside_a_field_adds_no_single_quote`</sub>
- Text starting with a full-width equals sign or at sign is always written with a leading single quote. <sub>`a_field_starting_with_full_width_equals_or_at_is_guarded`</sub>
- A lone full-width sign, or a full-width sign followed by a digit and then only letters, digits and dots, is written unchanged. <sub>`full_width_signed_values_are_not_changed`</sub>
- A full-width sign followed by anything else is written with a leading single quote, as with a half-width sign. <sub>`full_width_signed_text_that_could_be_a_formula_is_guarded`</sub>
- A wire end on two stacked terminals lists the alphabetically first one, and the remark "multi" tells that there is more than one. <sub>`a_wire_end_on_stacked_pins_is_marked_multi`</sub>
- The same terminal drawn twice on one point counts as one destination, so no remark is added. <sub>`a_terminal_drawn_twice_on_one_point_is_one_destination`</sub>
- When a wire runs from two stacked terminals to a label, neither of the two is taken as the device behind the label. <sub>`stacked_pins_are_not_the_destination_of_their_own_label`</sub>
- Parts, terminal blocks and cables without a reference are counted in the BOM, but leave no gap or comma in the reference column. <sub>`blank_references_are_counted_but_not_printed_in_the_bom`</sub>

### rollback

- When any command of a batch fails, the commands before it are taken back and the drawing is exactly as before. <sub>`a_failure_at_any_position_leaves_the_drawing_as_before`</sub>
- Editing, undoing and redoing parts and wires changes the drawing where it is, without copying the whole drawing first. <sub>`common_edits_do_not_copy_the_drawing`</sub>
- Taking back a batch that failed after adding a part keeps a FreeCAD link that already named that part. <sub>`taking_back_an_added_part_keeps_the_link_that_named_it`</sub>
- Taking back an edit of a wire writes back exactly what was there, even a "fixed" mark on a wire without a number. <sub>`taking_back_a_wire_edit_restores_a_mark_without_a_number`</sub>
- When wire numbers are kept per connection and one of several numbers cannot be set, none of them is set. <sub>`wire_numbers_of_connections_are_all_set_or_none`</sub>
- Setting a cable's list of cores with a repeated name is refused before anything is written, even when the cable has no device yet. <sub>`a_refused_core_list_does_not_leave_a_new_device`</sub>

### search

- One search covers all five targets at once: reference designators, part numbers, net names, wire numbers and free text. <sub>`search_covers_all_five_targets`</sub>
- The query matches any part of a word and ignores upper/lower case, so "my2" finds the part number "MY2N". <sub>`search_is_case_insensitive_and_partial`</sub>
- Ticking only some filter chips narrows the results to those targets, so searching "K1" with the reference filter drops the text note. <sub>`kinds_filter_narrows_the_targets`</sub>
- An empty query finds nothing at all (it never dumps the whole drawing), and blank fields are never matched. <sub>`empty_query_finds_nothing`</sub>
- Results come back in reading order — sheet number, then zone, then entity — so the same drawing always lists them the same way. <sub>`results_are_in_reading_order`</sub>
- Each hit knows where it lives — sheet, zone and the entity to select — and prints its address as "/sheet.zone". <sub>`hit_carries_its_location`</sub>
- A part-number hit shows which device it belongs to, and a reference hit shows that device's part number. <sub>`hits_carry_the_partner_field_as_detail`</sub>
- A hit on a symbol also says what that symbol does in its device, so the result list can read "relay contact 13-14". <sub>`symbol_hits_say_what_the_symbol_does`</sub>
- Attribute values such as the contact configuration are searched together with the part number. <sub>`attribute_values_are_searched_as_part_numbers`</sub>
- A relay device lists its coil first and then its contacts, using the same terminal numbers as the contact map. <sub>`relay_device_lists_coil_then_contacts`</sub>
- A relay lists the contacts of its contact configuration that are not drawn yet as unplaced functions, numbered like the unused rows of the contact map, with the symbol to place for each. <sub>`a_relay_lists_its_undrawn_contacts_as_unplaced`</sub>
- A relay without a readable contact configuration, and any device that is not a relay, has no unplaced functions. <sub>`devices_without_a_contact_configuration_have_nothing_unplaced`</sub>
- A terminal block appears as one "terminals" row covering every pole, with the pole count on the device. <sub>`terminal_block_device_shows_its_terminal_range`</sub>
- A multi-level terminal block counts its poles, not its terminals: a 4-pole 2-level block is 4 poles over 2 levels, and its terminal row spans the first to the last terminal number (1a-4b). <sub>`multilevel_terminal_block_device_counts_poles_not_terminals`</sub>
- An ordinary part that has no separable functions shows up as a single "body" row, named after its symbol. <sub>`plain_part_is_a_single_body_row`</sub>
- Devices are keyed by reference designator, so the same designator on several sheets is one device, and symbols without a designator are not devices at all. <sub>`devices_group_by_reference_across_sheets`</sub>
- An empty project has no devices, and the tree is ordered by reference designator. <sub>`device_tree_is_ordered_and_can_be_empty`</sub>
- Every function row knows the sheet and zone to jump to, which is what the navigator and the reference surfer use to reveal it. <sub>`every_function_knows_where_to_jump`</sub>
- Filter names travel over the API as snake_case strings, and unknown names are rejected rather than guessed. <sub>`filter_names_parse_from_the_api`</sub>
- A hit on a single-line cable (which has no definition line) is placed at the start of its run, not at the sheet origin. <sub>`a_run_cable_hit_is_at_its_run`</sub>

### shape

- A new shape starts in the default colour, with a hairline stroke, no fill and a solid line, so a rectangle drawn without touching any property looks exactly like the frame lines. <sub>`a_new_shape_starts_plain`</sub>
- A rectangle is two diagonal corners, and it normalises to the same rectangle whichever way it was dragged. <sub>`a_rectangle_is_two_diagonal_corners`</sub>
- A circle is a centre point plus a point on its edge, so its radius is the distance between the two. <sub>`a_circle_is_a_centre_and_a_point_on_its_edge`</sub>
- A polyline keeps every point it was drawn with, in order. <sub>`a_polyline_keeps_every_point`</sub>
- A rectangle, line or circle with anything other than two points is rejected, and a polyline needs at least two. <sub>`the_number_of_points_must_match_the_shape_kind`</sub>
- A shape colour is a named token, never a raw colour code, so a shape can never print in a colour the paper cannot show. <sub>`a_shape_colour_must_be_a_token`</sub>
- The stroke width has to stay between the thinnest line A3 can print and the thickest line that does not swamp a 2.5 mm grid. <sub>`the_stroke_width_has_a_printable_range`</sub>
- A coordinate that is not a real number is rejected, so a broken shape can never make the drawing unpaintable. <sub>`a_non_finite_coordinate_is_rejected`</sub>
- Shapes print in the colour their token stands for, and a shape with no fill is not painted at all. <sub>`shapes_print_in_their_token_colour`</sub>
- Shapes carry no electrical meaning: adding them changes neither the netlist nor the ERC result, even when a shape lies exactly on top of a wire. <sub>`shapes_are_invisible_to_the_netlist_and_the_checks`</sub>
- Shapes never appear in the parts list or the wire list, and a wire inside a shape keeps an empty harness column — which is why an enclosure is drawn with a shape and not with a harness boundary (G11). <sub>`shapes_never_reach_the_parts_list_or_the_wire_list`</sub>
- Shapes are left out of the tidy metrics, so drawing an annotation off the grid never counts against the drawing. <sub>`shapes_are_left_out_of_the_tidy_metrics`</sub>
- Listing the shapes of a sheet returns only shapes, never wires, notes or harness boundaries. <sub>`only_shapes_are_listed`</sub>
- A line or polyline with an arrow at its end gets a triangle whose tip is the last point and which points along the last segment; its length is 2 mm plus twice the stroke width. Without the switch, and on rectangles and circles, there is no arrow. <sub>`an_arrow_sits_at_the_end_of_a_line`</sub>

### sheet_names

- A new sheet name is saved without the spaces before and after it. <sub>`spaces_around_a_sheet_name_are_removed`</sub>
- An empty name, or one made of spaces only, is refused and nothing changes. <sub>`an_empty_sheet_name_is_refused`</sub>
- A name that another sheet already has is refused, also when it only differs in surrounding spaces. <sub>`a_sheet_name_in_use_is_refused`</sub>
- Giving a sheet the name it already has changes nothing and adds nothing to undo. <sub>`renaming_to_the_same_name_is_not_an_edit`</sub>
- Sheets of an old file that share a name can be renamed, and undo brings the shared name back. <sub>`duplicate_names_of_an_old_file_stay_editable`</sub>
- A name given to a duplicated sheet follows the same rule as renaming. <sub>`a_duplicate_cannot_take_a_name_in_use`</sub>
- A new sheet follows the same rule as renaming: spaces around the name are removed, and an empty name or one in use is refused. <sub>`an_added_sheet_follows_the_name_rule`</sub>
- The last sheet cannot be removed, and a batch that would leave no sheet changes nothing. <sub>`the_last_sheet_cannot_be_removed`</sub>
- A sheet added to a file that has no sheet can still be taken back with undo. <sub>`adding_the_first_sheet_can_be_undone`</sub>
- Taking back the agent's edits is refused when it would leave no sheet, and the drawing stays as it is. <sub>`a_revert_that_would_leave_no_sheet_is_refused`</sub>
- Taking back the agent's rename is refused when another sheet has taken the old name since. <sub>`a_revert_that_would_repeat_a_sheet_name_is_refused`</sub>
- The automatic name of a copy skips a number that an old file uses with spaces around it. <sub>`the_automatic_name_of_a_copy_is_free_when_spaces_are_ignored`</sub>

### DC simulation

- A coil whose entered voltage is a bare number takes AC or DC from the value field. <sub>`a_bare_coil_voltage_takes_the_kind_from_the_value`</sub>
- Simulation with an invalid ngspice binary fails with an explicit error (no silent fallback). <sub>`missing_ngspice_is_an_explicit_error`</sub>
- With the switch operated, the DC operating point reports per-net voltages (0-24 V here) and per-component current and power (a 2 A lamp shows ~2 A / ~48 W). <sub>`op_reports_net_voltages_and_component_currents`</sub>
- Declaring an operated switch open in the what-if analysis drops the load current to zero, and the result notes which switches were opened. <sub>`open_switch_cuts_the_current`</sub>
- A wire between two ports is one net in the voltage list, not one per contact with the same copied voltage, because SPICE does not know ports. <sub>`a_port_wire_is_one_net_in_the_voltages`</sub>
- A user symbol marked as a source drives a user symbol marked as a load: the load draws exactly its current_a (2 A) and the source and fuse carry the same current. <sub>`a_user_source_feeds_a_user_load_at_its_current`</sub>
- A load without current_a only marks its presence (a tiny placeholder current), as before. <sub>`a_user_load_without_current_draws_almost_nothing`</sub>
- A current above the fuse's rating_a is reported as a fuse finding with the measured current and the rating. <sub>`a_current_above_the_fuse_rating_is_a_finding`</sub>
- A fuse without rating_a takes its rating from the value text (for example "5A"). <sub>`a_fuse_without_rating_uses_its_value_text`</sub>
- An override replaces a part's attribute for one run only (here a stalled load drawing 9 A), the result names the override, and the fuse finding follows the new current. <sub>`an_override_changes_a_load_for_one_run`</sub>
- An override for a reference that is not on the sheet is reported as a warning instead of being silently ignored. <sub>`an_override_for_an_unknown_reference_is_a_warning`</sub>
- Shorting the load's supply net to ground makes the source's internal resistance limit the current, so the fuse sees the fault current; an unknown net name is a warning. <sub>`a_short_to_ground_shows_the_fault_current`</sub>
- A source carrying more than its i_max_a is reported as a source overload. <sub>`a_source_above_its_maximum_current_is_a_finding`</sub>
- A load whose terminal voltage falls below its v_min because of long thin wires is reported with the voltage it actually gets. <sub>`a_load_below_its_minimum_voltage_is_a_finding`</sub>
- A converter makes a second supply voltage: its output holds v_out for the load, and its input draws output power divided by efficiency and input voltage. <sub>`a_converter_feeds_a_second_voltage_and_loads_its_input`</sub>
- A connector symbol with no role still passes current through its same-numbered pins, and a pin current above pin_rating_a is reported with the pin number. <sub>`a_connector_pin_above_its_rating_is_a_finding`</sub>
- A wire carrying more than the ampacity of its size is an error; a wire outside the ampacity table is not judged and is noted as information. <sub>`wire_currents_are_checked_against_their_size`</sub>
- Simulation options can be sent with any field left out; an empty object means "the drawing as it is". <sub>`simulation_options_default_to_the_drawing_as_it_is`</sub>
- An isolated converter output (its return not tied to the input side) is referenced to ground at its minus, so its nets read 0 V and 12 V instead of floating values, and the result says so. <sub>`an_isolated_converter_output_is_referenced_to_ground`</sub>
- A converter without eta uses 90 % efficiency, and the assumptions say so. <sub>`a_converter_without_an_efficiency_uses_ninety_percent`</sub>
- A converter with an efficiency outside 0 to 1, or without an output voltage, is not simulated. <sub>`a_converter_with_unusable_values_stops_the_simulation`</sub>
- A fuse that carries current but has no rating is listed as not judged. <sub>`a_fuse_without_a_rating_is_listed_as_not_judged`</sub>
- Opening a part with the fuse role (a blown fuse or an open breaker) cuts the load current. <sub>`opening_a_fuse_role_part_cuts_the_current`</sub>
- An override reaches every part that shares the reference (for example a relay coil and its contact drawn apart). <sub>`an_override_reaches_every_part_with_the_reference`</sub>
- The built-in battery's voltage can be overridden too (attribute voltage), for example to run at a low state of charge. <sub>`the_built_in_battery_voltage_can_be_overridden`</sub>
- A part whose role names a pin the placed symbol does not have is left out with a warning instead of vanishing silently. <sub>`a_role_pin_that_is_missing_is_a_warning`</sub>
- A converter with i_limit_a holds its output current at the limit when its output is shorted, instead of an ideal source driving an endless current; below the limit it behaves as before. <sub>`a_current_limited_converter_stops_at_its_limit`</sub>
- A converter with v_in_min stops (no output, no input current) when its input voltage is below that value, like a real converter's undervoltage lockout. <sub>`a_converter_below_its_minimum_input_voltage_stops`</sub>
- Each wire reports its current, the voltage at both ends and, from its size, the ampacity limit and the load ratio. <sub>`a_wire_load_has_current_end_voltages_and_ampacity`</sub>
- A wire without a size, or outside the ampacity table, still reports its current but has no limit and no ratio. <sub>`a_wire_without_a_known_ampacity_has_no_limit`</sub>
- A fuse reports its rating as the limit, and the voltage at each of its pins in pin order. <sub>`a_fuse_load_uses_its_rating`</sub>
- A connector without a role still gets a load entry, limited by its pin rating, because current flows through its same-numbered pins. <sub>`a_connector_load_uses_its_pin_rating`</sub>
- A source reports its maximum current as the limit and a converter its rated output current. <sub>`source_and_converter_loads_use_their_ratings`</sub>
- A part with several limits (a fuse that also has a pin rating) reports the one it is closest to exceeding. <sub>`the_highest_ratio_limit_wins`</sub>
- Exactly the parts whose ratio exceeds 1 have a fuse, pin, source or converter finding. <sub>`loads_over_one_match_the_findings`</sub>
- A short chosen on a wire joins that wire to ground, so the fuse in front of it carries the fault current. <sub>`a_short_on_a_wire_gives_the_fault_current`</sub>
- A short chosen on a part's pin joins that pin to ground the same way. <sub>`a_short_on_a_pin_gives_the_fault_current`</sub>
- A break chosen on a wire removes it from the circuit, so the load behind it gets no current. <sub>`an_open_wire_stops_the_current`</sub>
- A fault whose wire, part or pin no longer exists is skipped with a warning and the run still succeeds. <sub>`faults_on_missing_targets_are_skipped_with_warnings`</sub>
- Applying a study case adds its switches, overrides and faults; values given explicitly in the same request win over the case. <sub>`a_study_case_is_applied_on_top_of_explicit_options`</sub>
- A study case's operated devices are added to the ones given in the request, without duplicates. <sub>`a_study_case_adds_its_operated_devices`</sub>
- A simulation request naming a study case uses that case's conditions, and an unknown case id is an error. <sub>`options_for_case_applies_the_named_case`</sub>
- A study case's faults that sit on another sheet of the project are left out when simulating this sheet (no "not found" warning); faults whose target is on no sheet are kept so the simulation can warn about them. <sub>`faults_on_other_sheets_are_left_out`</sub>
- Devices of a study case that are on another sheet are left out for this sheet; a device on no sheet is kept so a warning can be given. <sub>`devices_on_other_sheets_are_left_out`</sub>
- A solver that returns only part of the circuit makes the simulation fail instead of showing 0 V. <sub>`a_partial_solution_fails_the_simulation`</sub>
- A successful simulation says that it was solved and lists the assumptions of the calculation. <sub>`a_solved_result_states_its_status_and_assumptions`</sub>
- On a 200 V circuit a wire without a length that is split by a junction close to its end carries the load current in every segment. <sub>`a_short_wire_segment_on_a_high_voltage_has_the_load_current`</sub>
- A 14 sq wire carrying 60 A has no finding. <sub>`a_14_sq_wire_at_60_a_has_no_finding`</sub>
- A 14 sq wire carrying 90 A is an error that states the conditions of the allowable current. <sub>`a_14_sq_wire_at_90_a_is_a_finding_with_the_conditions`</sub>
- A 400 sq wire carrying current is noted as not judged and has no limit. <sub>`a_400_sq_wire_is_unchecked_and_has_no_limit`</sub>
- A source whose voltage cannot be read is not simulated with a guessed voltage. <sub>`an_unreadable_source_voltage_stops_the_simulation`</sub>
- When the only supply is AC, the message says that the AC supply is not calculated and does not blame an unreadable rating. <sub>`an_ac_only_circuit_is_refused_with_the_real_reason`</sub>
- A replaced rating that cannot be read is an error with the device name, and the rating is not judged. <sub>`an_unreadable_replaced_rating_is_a_finding`</sub>
- A lamp behind a make pushbutton draws no current until the pushbutton is operated. <sub>`a_make_pushbutton_passes_current_only_when_operated`</sub>
- A lamp behind an emergency stop draws current until the emergency stop is operated. <sub>`an_emergency_stop_cuts_the_current_when_operated`</sub>
- The result names the devices that were operated. <sub>`the_result_names_the_operated_devices`</sub>
- The assumptions of a simulation say which state the switches and contacts are calculated in. <sub>`the_assumptions_state_the_contact_positions`</sub>
- The result names the make contact that is open in the drawing, so the user knows why no current flows. <sub>`a_make_contact_open_at_rest_is_named`</sub>
- A contact that is operated is no longer named as open. <sub>`an_operated_contact_is_not_named_as_open`</sub>
- A break contact is closed in the drawing and is not named as open. <sub>`a_break_contact_is_not_named_as_open`</sub>
- A changeover contact is named because its make side is open in the drawing. <sub>`a_changeover_at_rest_is_named`</sub>
- Up to twenty open contacts are named, and the rest are given as a number. <sub>`many_open_contacts_are_shortened`</sub>
- When the only source names a pin that does not exist, the simulation error names the device and the pin. <sub>`a_source_with_a_missing_pin_is_named_in_the_simulation_error`</sub>
- Each source, fuse and load gets one result with its voltage, current and the rating it was compared with. <sub>`each_rated_device_has_voltage_current_and_rating`</sub>
- A load whose current is unknown has no current value and is not judged. <sub>`a_load_without_current_has_no_current_value_and_is_not_judged`</sub>
- A device with no rating to compare with is not judged. <sub>`a_device_without_a_rating_is_not_judged`</sub>
- A rated device that is not wired has no values and is not judged. <sub>`an_unwired_device_has_no_values`</sub>
- A load wired backwards shows the same negative voltage as its low voltage finding. <sub>`a_reversed_load_shows_the_voltage_of_its_finding`</sub>
- A pin rating on a part without a current path through a pin or a contact is not compared, so the part is not judged. <sub>`a_pin_rating_without_a_pin_current_is_not_judged`</sub>
- A fuse with a pin rating but no fuse rating is not judged, also when no current flows. <sub>`a_fuse_with_only_a_pin_rating_is_not_judged`</sub>
- A connector with one pin number wired on both sides is in the circuit, and its pin rating is compared. <sub>`a_pass_through_connector_is_compared_with_its_pin_rating`</sub>
- A converter shows its output current, the one compared with its rating, even when its input current is larger. <sub>`a_converter_shows_the_output_current_that_is_compared`</sub>
- A wired fuse that is set open is not judged, and the reason is that it is open. <sub>`an_open_fuse_gives_open_as_the_reason`</sub>
- Two terminals joined only by a terminal block jumper carry the current to the lamp behind them. <sub>`a_terminal_jumper_carries_current`</sub>
- A lamp fed only through a core of a run cable lights: the supply voltage reaches it. <sub>`a_run_cable_core_feeds_a_lamp`</sub>
- A cable with a length and a wire size drops voltage by its copper resistance (100 m of 0.75 sq at 2 A drops about 4.67 V). <sub>`a_run_cable_drops_voltage_by_its_length_and_size`</sub>
- A core that is thinner than the rest of the cable drops voltage by its own size. <sub>`a_thin_core_drops_voltage_by_its_own_size`</sub>
- The allowable current of a core comes from its own size, not from the size of the cable. <sub>`a_thin_core_is_judged_by_its_own_size`</sub>
- A core end that points at a pin that does not exist is skipped silently, and the calculation still succeeds. <sub>`a_core_with_an_unresolvable_end_is_ignored`</sub>
- Cores that land on a port pin are not calculated, and one warning is given for the cable however many such cores it has. <sub>`a_core_on_a_port_pin_is_a_warning`</sub>
- A core that lands on an ordinary pin of a block is calculated like any other pin. <sub>`a_core_on_a_block_pin_is_calculated`</sub>
- A cable core carrying more than the allowable current of its size is an error on the cable, naming the cable and the core. <sub>`a_cable_core_above_its_ampacity_is_an_error`</sub>
- A cable core thicker than the allowable current table is reported as not judged, not as passed. <sub>`a_cable_core_outside_the_table_is_unchecked`</sub>
- A run cable is listed among the loads with its core current and the allowable current of its size. <sub>`a_cable_has_a_load_entry`</sub>
- Pressing the button energizes the coil, and the make contact with the same reference closes and lights the lamp. <sub>`an_energized_coil_closes_its_contact`</sub>
- With nothing operated, no coil is energized and the lamp stays dark. <sub>`nothing_operates_at_rest`</sub>
- The warning about open contacts lists only the contacts that are still open after the coils have acted. <sub>`the_open_contact_warning_lists_the_final_state`</sub>
- A self-holding relay operated by hand keeps its coil energized through its own contact. <sub>`a_self_holding_relay_stays_energized`</sub>
- An interlock works: while K1 is energized its break contact keeps K2 from picking up. <sub>`a_break_contact_interlocks_another_coil`</sub>
- A coil that gets only half of its rated voltage does not operate its contact. <sub>`a_coil_at_half_voltage_does_not_operate`</sub>
- Verification warns about a coil below its pick-up voltage exactly when the simulation does not switch it. <sub>`verification_and_simulation_use_the_same_pickup_voltage`</sub>
- A drawing fed only by an AC source is not simulated, and the message names the source as not calculated. <sub>`an_ac_source_is_named_instead_of_a_missing_source`</sub>
- An AC source beside a DC circuit is listed as not judged, so the result is not taken for the whole drawing. <sub>`an_ac_source_beside_a_dc_circuit_is_listed`</sub>
- A supply whose kind says AC in any wording is never calculated as DC. <sub>`a_supply_marked_ac_is_never_dc`</sub>
- The rated voltage is read from the value field: a 48 V coil does not operate on a 24 V supply. <sub>`a_coil_rated_above_the_supply_does_not_operate`</sub>
- A coil operates at exactly 85 % of its rated voltage (25.5 V on a 30 V coil). <sub>`a_coil_operates_at_eighty_five_percent_of_its_rating`</sub>
- Only a direct voltage in the value is the coil rating. An alternating voltage next to a current is the contact rating and is ignored, and an alternating voltage alone makes it an AC coil. <sub>`the_coil_rating_is_the_direct_voltage`</sub>
- A coil that has some voltage but less than it needs is named in a warning with both voltages. <sub>`a_coil_below_its_pickup_voltage_is_a_warning`</sub>
- A coil that operates, one without voltage, and one operated by hand get no pickup warning. <sub>`a_coil_that_needs_no_notice_has_no_pickup_warning`</sub>
- Twelve relays that switch on one after another all operate, and the result is not called unstable. <sub>`a_chain_of_twelve_relays_settles`</sub>
- When the limit is reached before any state repeats, the notice says how many times it was calculated. <sub>`reaching_the_limit_without_a_repeat_has_its_own_text`</sub>
- A reference that is not on the sheet is a warning and is not listed among the operated devices. <sub>`unknown_references_are_warnings`</sub>
- A coil fed through its own break contact never settles: the run stops, keeps the last result and says so. <sub>`a_buzzer_circuit_stops_with_an_unstable_finding`</sub>
- An AC coil in a DC circuit does not move its contacts and is told as not judged. <sub>`an_ac_coil_is_not_operated_by_direct_current`</sub>
- A coil whose type is entered as DC is operated even when its value text mentions AC. <sub>`a_coil_entered_as_dc_is_operated`</sub>
- Operating by hand a relay whose coil has no voltage is calculated as asked, with a warning. <sub>`operating_an_unpowered_relay_is_a_warning`</sub>
- A device listed both as operated and as open stays open. <sub>`open_wins_over_an_energized_coil`</sub>
- A device operated by its drawing attribute is listed among the operated ones. <sub>`a_device_operated_by_attribute_is_listed`</sub>
- The assumptions say that contacts follow their coil once it has the pick-up voltage, 85 % by default. <sub>`the_assumptions_describe_the_coil_rule`</sub>
- A lamp with a wattage in its value draws the watts divided by the volts. <sub>`a_lamp_draws_the_current_of_its_wattage`</sub>
- A lamp with a current in its value draws that current. <sub>`a_lamp_draws_the_current_in_its_value`</sub>
- A part number in the value draws nothing and is not reported as an unreadable rating. <sub>`a_part_number_in_the_value_is_not_a_rating`</sub>
- The bundled battery reports an overload when the load draws more than its maximum current. <sub>`a_bundled_battery_above_its_maximum_current_is_a_finding`</sub>
- A bundled lamp below its minimum voltage at the end of a long thin wire is a finding. <sub>`a_bundled_load_below_its_minimum_voltage_is_a_finding`</sub>
- A bundled lamp has no polarity, so connecting it the other way round with enough voltage is not a finding. <sub>`a_reversed_bundled_load_is_compared_by_absolute_voltage`</sub>

### SPICE netlist generation

- A series circuit with its switch operated converts to a SPICE deck: one voltage source, ground at the battery minus pin, one resistor per wire (rho*L/A) plus component bridges, and a current source that draws the load's current_a. <sub>`series_circuit_builds_deck_with_source_ground_and_resistors`</sub>
- A junction resting mid-wire splits that wire's resistance proportionally to the geometric length on each side. <sub>`junction_splits_wire_resistance_proportionally`</sub>
- Same-named net labels in different places are one node, with no resistance between them. <sub>`same_name_labels_are_one_node`</sub>
- Spaces around a label name do not make another net: " P24 " and "P24" are one node, as in the netlist. <sub>`spaces_around_a_label_name_do_not_split_the_node`</sub>
- Forty 1 A lamps connected through net labels each see the full source voltage, however many labels there are. <sub>`many_labelled_loads_see_the_source_voltage`</sub>
- Two batteries joined in parallel by labels placed directly on their terminals are still calculated. <sub>`batteries_in_parallel_through_labels_are_solved`</sub>
- A wire whose two ends carry the same net label is short-circuited by the label and does not stop the calculation. <sub>`a_wire_between_two_labels_of_one_name_is_harmless`</sub>
- Two separate circuits of 24 V and 12 V on one drawing each give their lamp its own current. <sub>`a_lamp_draws_its_own_current_whatever_the_other_supply`</sub>
- A lamp draws its current whichever of its two terminals is on the plus side. <sub>`a_lamp_has_no_polarity`</sub>
- Two lamps in series are solved, and the current of the smaller lamp flows through both. <sub>`lamps_in_series_are_solved`</sub>
- A return path through two ground marks (symbols with a net name) with no wire between them is one connected node in the deck. <sub>`a_return_path_through_two_ground_marks_is_one_node`</sub>
- Two power rails with the same value and no wire between them are one node in the deck, like two ground marks; a different value is not joined. <sub>`power_rails_with_the_same_value_are_one_node_in_the_deck`</sub>
- A connector contact on a wire is a zero-ohm pass-through in the deck: the wire beyond it is in the same node cluster as the wire before it. <sub>`a_connector_contact_is_a_pass_through_in_the_deck`</sub>
- Parts the simulator has no model for (transistor, photocoupler, op-amp, TVS diode) put no element in the deck, as every role-less part does today: current does not flow through them. <sub>`parts_without_a_model_add_no_elements`</sub>
- A drawing without a power source cannot be converted (explicit NoSource error). <sub>`no_battery_is_an_error`</sub>
- A drawing whose only source is a user symbol with the source role can be converted: the source's minus pin is ground, the load becomes a constant current source, and every node gets a high-value shunt so isolated parts still solve. <sub>`a_user_source_and_load_become_spice_sources`</sub>
- When a built-in battery and a user source are both on the sheet, ground is the battery's minus pin. <sub>`a_built_in_battery_is_ground_before_a_user_source`</sub>
- A drawing of built-in symbols without a load that has a current gets no shunt option. <sub>`a_built_in_only_drawing_gets_no_shunt_option`</sub>
- A two-pole breaker with the fuse role and pins numbered 1 to 4 conducts per pole (1-2 and 3-4), never between the poles, as built-in multi-pole devices do. <sub>`a_two_pole_protective_device_conducts_per_pole`</sub>
- A symbol with the "none" role takes no part in the circuit: it neither bridges its pins nor acts as a load. <sub>`a_symbol_with_no_role_adds_no_element`</sub>
- Deck output is deterministic across runs, and the ground node 0 is the battery's minus pin. <sub>`node_names_are_deterministic_and_ground_is_battery_minus`</sub>
- The deck lists every node the solver has to give a value for, and ground is not in the list. <sub>`the_deck_lists_its_nodes_without_ground`</sub>
- The nodes inside a current-limited converter are in the list too. <sub>`the_nodes_inside_a_limited_converter_are_listed`</sub>
- In the calculation a changeover contact that is not operated connects only the common terminal and the break side. <sub>`a_changeover_at_rest_bridges_the_break_side`</sub>
- In the calculation an operated changeover contact connects only the common terminal and the make side. <sub>`an_operated_changeover_bridges_the_make_side`</sub>
- A make contact is open in the calculation until the device is operated. <sub>`a_make_contact_closes_only_when_operated`</sub>
- Replacing the attribute sim_state with operated for one run also operates the device. <sub>`a_sim_state_override_operates_the_device`</sub>
- Operating one symbol of a reference through its attribute operates every symbol with that reference, such as a relay coil and its contacts. <sub>`symbols_sharing_a_reference_move_together`</sub>
- A break contact is closed in the calculation until the device is operated. <sub>`a_break_contact_opens_when_operated`</sub>
- A device given as open stays open even when it is also operated. <sub>`an_open_switch_wins_over_the_operated_state`</sub>
- When contacts are all taken as closed, both make and break contacts connect. <sub>`all_closed_closes_make_and_break_contacts`</sub>
- When contacts are all taken as closed, a changeover contact is calculated on the side that was asked for. <sub>`all_closed_keeps_one_side_of_a_changeover`</sub>
- When contacts are all taken as closed, a three-position switch is calculated on the side that was asked for: terminal 3 or terminal 2. <sub>`all_closed_picks_a_side_of_a_three_position_switch`</sub>
- When contacts are all taken as closed, both the make and the break auxiliary contact of a contactor connect. <sub>`all_closed_closes_both_kinds_of_auxiliary_contact`</sub>
- A changeover contact whose three pins are all named in the simulation setting still connects only one side at a time. <sub>`a_changeover_with_all_pins_named_connects_one_side`</sub>
- A changeover contact of which only the common and make terminals are named is open until it is operated. <sub>`a_changeover_with_the_make_side_named_is_open_at_rest`</sub>
- When the only source names a pin that it does not have, the error says which device and pin are wrong. <sub>`a_source_with_a_missing_pin_is_named_in_the_error`</sub>
- A device whose terminals cannot be paired connects nothing and the result warns about it by name. <sub>`an_undecidable_device_is_left_open_with_a_warning`</sub>
- Terminals named in the symbol's simulation setting still follow the contact type: a switch stays open until operated. <sub>`explicit_pins_still_follow_the_contact_type`</sub>
- The deck lists the output terminals of the battery, of a user power supply and of a converter, and the terminals of plain lamps. <sub>`the_deck_lists_supplies_and_lamp_terminals`</sub>
- A converter whose input is not wired on the sheet draws no current, so no voltage becomes absurd. <sub>`an_unfed_converter_input_keeps_voltages_sane`</sub>
- The current_a attribute wins over what the value field says. <sub>`the_current_attribute_wins_over_the_value`</sub>
- An unreadable current_a gives no current; the value field is not used instead. <sub>`an_unreadable_current_attribute_does_not_fall_back`</sub>
- A blank current_a counts as not entered, so the value field is used. <sub>`a_blank_current_attribute_uses_the_value`</sub>
- Watts or volt-amperes are divided by the direct voltage written next to them. <sub>`watts_use_the_voltage_in_the_value`</sub>
- Watts without a voltage give no current, because the voltage they are meant for is not known. <sub>`watts_without_a_voltage_give_no_current`</sub>
- Watts of an alternating current device give no current. <sub>`watts_of_an_ac_device_give_no_current`</sub>
- Amperes in the value of a relay coil are contact ratings or contact counts, never the coil current. <sub>`a_coil_never_reads_amperes_from_its_value`</sub>
- The current of a relay coil comes from its attribute, or from its power and direct voltage. <sub>`a_coil_current_comes_from_its_attribute_or_power`</sub>
- A load reads a current written with an upper-case A or with a prefix such as mA. <sub>`a_load_reads_amperes_with_an_upper_case_a`</sub>
- A lower-case a is a contact count, and two currents in one value cannot be told apart, so neither is read. <sub>`a_load_ignores_contact_counts_and_double_currents`</sub>
- A bare number, a part number, zero or a negative value gives no current. <sub>`values_without_a_positive_rating_give_no_current`</sub>
- Bundled parts without a simulation role are still judged as a source, fuse, load or conductor. <sub>`bundled_symbols_have_an_effective_role`</sub>
- A rating that cannot be read, or is negative, is not replaced by the value field or by a default. <sub>`an_unreadable_rating_is_not_replaced`</sub>

### stroke_font

- Each kind of CSF/1 command moves or draws the pen as the format describes, and a space ends the definition. <sub>`csf1_commands_move_and_draw_the_pen`</sub>
- Font records are read by their hexadecimal address, comment lines are skipped, and the bundled font has 7514 records. <sub>`kst_records_are_read_by_address`</sub>
- Addresses map to characters: ASCII and half-width kana are half width, ISO 8859-15 is shifted into its own block, JIS X 0208 cells are full width, and the free cells of row 3 hold the full-width forms of the ASCII symbols at the same position. <sub>`addresses_map_to_unicode`</sub>
- The bundled font is registered as kst32b, covers JIS level 1 and level 2 kanji, kana and Latin letters, and has a space; capitals stand on row 3 and reach row 28. <sub>`the_bundled_font_is_registered`</sub>
- A half-width capital is 0.72 of the font size high and advances 0.432 of it; a full-width character advances twice as far. <sub>`layout_scales_glyphs_to_the_font_size`</sub>
- With full-width Latin letters ASCII is drawn with the font's full-width forms; spacing widens the gaps between letters but not after the last one. <sub>`full_width_latin_and_spacing`</sub>
- A character whose full-width form the font lacks is drawn with its half-width glyph instead of failing the string. <sub>`full_width_falls_back_to_half_width`</sub>
- A string with any character the font does not have is not laid out at all; an empty string and spaces are laid out without strokes. <sub>`missing_characters_and_empty_strings`</sub>
- The stroke is 0.07 of the font size thick but never thinner than 0.13 mm, and bold is half as thick again. <sub>`stroke_width_follows_the_size`</sub>
- The glyph data sent to the canvas holds every glyph keyed by its character, with the strokes flattened to x, y pairs. <sub>`glyph_data_for_the_canvas`</sub>
- The reserved bytes 0x27, 0x5C and 0x5D end a definition as a space does, and nothing after them is read. <sub>`reserved_bytes_end_a_definition`</sub>
- 0x7E moves the pen to row 0 and takes a pending x like the other y moves. <sub>`tilde_moves_to_row_zero_with_a_pending_x`</sub>
- The layout gives the numbers listed in the shared case file, which the canvas layout is checked against too. <sub>`layout_matches_the_shared_cases`</sub>

### SVG output (JIS frame)

- The exported SVG contains the JIS frame, the title block text, wires and reference designators. <sub>`svg_contains_frame_wire_and_symbol`</sub>
- The connector contact is drawn as a circle of radius 1 mm with its designator and pole number, and a power rail prints its value (the net name) next to the bar; neither prints the other's text. <sub>`svg_draws_the_connector_contact_and_the_power_rail`</sub>
- Writes one SVG with every drawing-aid symbol for a visual check (run by hand: cargo test -p madake-base draws_every_drawing_aid -- --ignored). <sub>`draws_every_drawing_aid_symbol_for_a_proof_image`</sub>
- A block symbol is drawn with its outline, its pin numbers and its pin names, taken from the instance attributes. <sub>`svg_draws_block_outline_with_pin_numbers_and_names`</sub>
- Regression test for Task 5 (already passes): a plug's black insert is drawn as one more black-filled polygon than the same block without the connector, so PDF and PNG, which are made from this SVG, show it too. <sub>`svg_draws_a_plug_insert_as_a_black_polygon`</sub>
- A revision table with its own columns prints the template's header words and each revision field in its column, with the row height the table states. <sub>`a_configured_revision_table_prints_its_own_columns`</sub>
- With a fixed number of rows the table is ruled at full height even without any revision, and shows only the newest rows when there are more. <sub>`fixed_rows_are_ruled_even_when_empty_and_show_the_newest`</sub>
- When fewer rows are fixed than there are revisions, the table is exactly that many rows plus the header tall and the oldest revisions are left out. <sub>`fewer_fixed_rows_than_revisions_cut_the_oldest`</sub>
- A description longer than its column is shrunk to the column, and a two-line description is drawn as two lines inside the row. <sub>`long_and_two_line_descriptions_stay_inside_the_cell`</sub>
- A three-line description that would not fit a 7 mm row is reduced by row height / (lines x font x 1.25), so that the three lines fill exactly the row. <sub>`a_three_line_description_is_reduced_to_fit_the_row`</sub>
- With the triangle mark shape, each revision mark is drawn centred inside an upright triangle. <sub>`a_triangle_is_drawn_around_each_revision_mark`</sub>
- A template that only says text sizes are cap heights keeps the classic four columns with their Japanese headers, drawn with every font divided by 0.72. <sub>`cap_text_size_alone_draws_the_classic_columns_with_scaled_fonts`</sub>
- With margins per side the border is drawn from (left, top) to (paper − right, paper − bottom). <sub>`margins_per_side_set_the_border_rectangle`</sub>
- With zone labels hidden, the frame has no zone letters or digits and no zone ticks. <sub>`hidden_zones_draw_no_labels_and_no_ticks`</sub>
- Trim marks are an L at each paper corner, 4 mm in from the edge with 15 mm arms: eight lines. <sub>`trim_marks_are_an_l_at_each_paper_corner`</sub>
- Centre marks run outwards from the middle of each border side, as long as that side's margin but at most 10 mm. <sub>`centre_marks_run_outwards_from_the_middle_of_each_side`</sub>
- A rule marked medium is drawn 0.5 mm wide and one marked heavy 1 mm wide; unmarked rules stay 0.25 mm. <sub>`rule_weights_set_the_stroke_width`</sub>
- A plain cell is written exactly as before: one text element at the cell position with the cell size. <sub>`a_plain_cell_is_written_as_before`</sub>
- With capital-height sizes the font is the size divided by 0.72. <sub>`a_capital_height_cell_uses_a_larger_font`</sub>
- A fitted cell shrinks its font so that the estimated text width equals the cell width; a text that already fits keeps its size. <sub>`a_fitted_cell_shrinks_long_text_only`</sub>
- A fitted two-line cell is shrunk by its widest line, and both lines use the shrunk size. <sub>`a_fitted_two_line_cell_shrinks_by_its_widest_line`</sub>
- A value with a line break is drawn as two text elements, the second 1.25 font sizes below the first. <sub>`a_two_line_cell_is_drawn_as_two_lines`</sub>
- A cell rotated by 90 is turned clockwise about its anchor point. <sub>`a_rotated_cell_turns_about_its_anchor`</sub>
- A boxed cell gets a thin rectangle 0.8 mm outside its estimated text box. <sub>`a_boxed_cell_gets_a_rectangle_around_the_text`</sub>
- A boxed cell with middle or end alignment gets its box around the text, not around the anchor point. <sub>`a_boxed_cell_follows_the_alignment`</sub>
- Drawing the jis-a3 frame template produces exactly the JIS frame this program has always printed, down to the last character of the SVG (frame, zone ticks, revision table and every title-block cell). <sub>`the_jis_a3_template_reproduces_the_previous_frame_exactly`</sub>
- An empty A4 sheet with no revisions also prints exactly the frame it always did: no revision table, and the title-block cells left blank rather than dropped. <sub>`an_empty_sheet_reproduces_the_previous_frame_exactly`</sub>
- The A4 portrait template prints a 190x277 frame with its 110 mm title block in the bottom-right corner, and the same 4x6 zone ticks. <sub>`the_a4_portrait_template_draws_a_narrower_frame_and_title_block`</sub>
- The frame template is what the drawing follows: switching the project to A4 portrait changes every sheet's frame, and it goes back on undo. <sub>`switching_the_project_frame_template_changes_the_output`</sub>
- A sheet with its own frame template is exported with that frame, while the other sheets of the project keep the project's frame. <sub>`a_sheet_frame_template_changes_only_that_sheet`</sub>
- A project pointing at a frame template nobody knows still prints, using the default JIS A3 frame. <sub>`an_unknown_frame_template_still_prints_with_the_default_frame`</sub>
- Title-block cells print the resolved binds: the sheet number out of the total, the project name and the latest revision all land in the block. <sub>`title_block_cells_print_resolved_binds`</sub>
- A logo with a loaded image is drawn as that image inside the logo box, without the placeholder rectangle. <sub>`a_loaded_logo_is_drawn_as_an_image`</sub>
- A frame template with a logo frame draws an empty rectangle where the logo goes, so the space is reserved even before an image is set. <sub>`a_logo_frame_is_drawn_as_an_empty_rectangle`</sub>
- Special characters in titles (<, >, &, quotes) are XML-escaped in the SVG. <sub>`svg_escapes_xml_special_chars`</sub>
- Two revisions draw a table right above the title block, oldest at the bottom and newest on top, with a column header row. <sub>`svg_draws_revision_table_above_title_block`</sub>
- A sheet with no revisions draws no revision table at all, not even an empty frame. <sub>`svg_omits_revision_table_when_no_revisions`</sub>
- The Rev field of the title block shows the mark of the newest revision, and falls back to the stored value when there are no revisions. <sub>`svg_title_block_rev_follows_latest_revision`</sub>
- With seven revisions only the newest six rows are drawn; the oldest row is dropped from the drawing while the data keeps it. <sub>`svg_revision_table_shows_only_newest_six_rows`</sub>
- A note with no styling is exported exactly as notes have always been exported: left-aligned, black, normal weight. <sub>`an_unstyled_note_is_exported_exactly_as_before`</sub>
- Choosing the default colour token explicitly changes nothing in the exported drawing. <sub>`the_default_colour_token_changes_nothing_in_the_export`</sub>
- A note's anchor, colour token and bold flag all reach the exported drawing. <sub>`a_styled_note_is_exported_with_its_anchor_colour_and_weight`</sub>
- A note with no leader target draws exactly as many lines as the frame and title block alone (no leader line is added), exactly like drawings made before the feature existed. <sub>`a_note_without_a_leader_target_draws_no_leader_line`</sub>
- A note placed directly above its target draws a straight line from the midpoint of its bottom edge down to the top edge of the target's bounding box, with a filled dot at the target end, the same dot the wire junction uses. <sub>`a_note_with_a_leader_target_draws_a_leader_line_to_it`</sub>
- A symbol's function label (its third text field) is printed under the symbol outline, centred, alongside the designator and the type number above it. <sub>`the_function_label_is_printed_under_the_symbol`</sub>
- A symbol with no function label is drawn exactly as before, with only its designator and type number. <sub>`a_symbol_without_a_function_label_is_drawn_as_before`</sub>
- The wire number of a horizontal wire is printed in a monospaced font 2.5 mm above the middle of the wire. <sub>`svg_draws_wire_number_above_a_horizontal_wire`</sub>
- The wire number of a vertical wire is printed 2.5 mm to the left of the middle of the wire. <sub>`svg_draws_wire_number_left_of_a_vertical_wire`</sub>
- One net is labelled once, at the middle of its longest segment, however many wires it is drawn with. <sub>`svg_draws_the_wire_number_once_on_the_longest_segment`</sub>
- A net without a wire number gets no number text at all. <sub>`svg_omits_wire_number_for_unnumbered_nets`</sub>
- A harness boundary is drawn as a dashed rectangle (IEC 61082-1 group enclosure) around the wires it holds. <sub>`svg_draws_a_harness_as_a_dashed_rectangle`</sub>
- The harness name is printed just outside the top-left corner of the boundary. <sub>`svg_labels_the_harness_at_its_top_left_corner`</sub>
- Two mated connectors on the same sheet within 50mm are joined by a short dashed line between their outlines (G14). <sub>`svg_draws_a_dashed_line_between_a_mated_pair_on_one_sheet`</sub>
- The mate link of two 3-pole connectors 30mm apart runs between the facing edges of their outlines, at the height of their placement points (G14). <sub>`the_mate_link_runs_between_the_facing_outline_edges`</sub>
- A mated pair exactly 50mm apart is still drawn: the distance limit includes 50mm itself. <sub>`the_mate_link_distance_limit_includes_exactly_fifty_millimetres`</sub>
- A point inside a symbol's outline is pushed out onto the nearest edge of that outline, so the mate link never starts inside the symbol. <sub>`a_point_inside_the_outline_is_pushed_out_to_the_nearest_edge`</sub>
- A mated pair more than 50mm apart on the same sheet draws no line at all (the reports carry the pair instead). <sub>`svg_draws_no_line_for_a_mated_pair_more_than_50mm_apart`</sub>
- A harness with no name draws only its dashed boundary, without a label. <sub>`svg_omits_the_label_of_an_unnamed_harness`</sub>
- A rectangle shape is drawn as a plain rectangle at the two corners it was given. <sub>`svg_draws_a_rectangle_shape`</sub>
- A line shape is drawn as a straight line between its two points, and a polyline shape follows every point in order. <sub>`svg_draws_line_and_polyline_shapes`</sub>
- A circle shape is drawn at its centre with the radius reaching the point on its edge. <sub>`svg_draws_a_circle_shape`</sub>
- A shape prints in the colour its token stands for, at the stroke width it was given, dashed when it is set to dashed and shaded when it has a fill. <sub>`svg_honours_the_colour_width_dash_and_fill_of_a_shape`</sub>
- Shapes are drawn behind the wires, so a filled highlight box never hides the circuit on top of it. <sub>`svg_draws_shapes_behind_the_wires`</sub>
- Rotated symbols are drawn with their shapes actually rotated (90 deg makes a resistor body vertical). <sub>`svg_renders_rotated_symbol_primitives`</sub>
- A sheet exported as part of its project shows, next to each net label, the "/sheet.zone" address of the same-named label on the other sheet. <sub>`svg_draws_cross_reference_address_next_to_net_label`</sub>
- A sheet set to no cross-references is exported without the "/sheet.zone" address, although the other sheet has the same label. <sub>`svg_omits_cross_reference_on_a_sheet_that_hides_them`</sub>
- A net label with no counterpart on another sheet gets no cross-reference text. <sub>`svg_omits_cross_reference_when_there_is_no_counterpart`</sub>
- Exporting a single sheet on its own (no project context) never draws cross-references. <sub>`svg_of_a_lone_sheet_has_no_cross_reference`</sub>
- The sheet holding the coil shows a contact map under it: one row per contact with its terminal pair and its address. <sub>`svg_draws_the_contact_map_under_the_coil`</sub>
- The sheet holding the contact shows the coil's address in parentheses beside it. <sub>`svg_draws_the_coil_location_beside_the_contact`</sub>
- Exporting a single sheet on its own draws no contact map, because the counterpart sheets are unknown. <sub>`svg_of_a_lone_sheet_has_no_contact_map`</sub>
- A symbol whose "hide_reference" attribute is "true" keeps its designator in the data but does not print it, so one half of a mated plug/socket pair does not draw the same designator twice. <sub>`svg_does_not_print_a_hidden_designator`</sub>
- A coil whose "device_block" attribute is "true" is drawn as one outline with its designator, part number and contact image, instead of the small coil symbol and the separate hanging contact map. <sub>`svg_draws_a_device_block_for_a_flagged_coil`</sub>
- However a device-block coil is turned or mirrored, each lead line still starts exactly on one of the coil's A1/A2 pin points, so the wires attached there stay connected. <sub>`a_turned_device_block_keeps_its_leads_on_the_coil_pins`</sub>
- However a device-block coil is turned or mirrored, its table is drawn upright: every line of text stays inside the outline and no two lines are drawn on top of each other. <sub>`a_turned_device_block_keeps_its_lettering_upright_and_inside_the_outline`</sub>
- A device-block coil still prints its function label under the outline, the same as a coil in the ordinary distributed placement. <sub>`a_device_block_keeps_the_function_label_under_its_outline`</sub>
- Toggling "device_block" off keeps the previous distributed placement: the small coil symbol with its own separate contact map underneath. <sub>`svg_keeps_the_distributed_placement_without_the_attribute`</sub>
- A non-relay designator drawn on two sheets gets an automatic "(/2.B3)"-style cross-reference beside it, on both sheets (G13). <sub>`svg_draws_a_device_cross_reference_for_a_designator_on_two_sheets`</sub>
- A panel-layout sheet is exported with the same drawing frame as a schematic, plus the enclosure and its mounting plate. <sub>`svg_of_a_panel_sheet_draws_the_enclosure_and_its_mounting_plate`</sub>
- A duct is drawn as a rectangle filled with 45-degree hatch lines. <sub>`svg_of_a_panel_sheet_hatches_the_duct`</sub>
- A DIN rail is drawn as a horizontal band centred on its mounting line. <sub>`svg_of_a_panel_sheet_draws_the_din_rail`</sub>
- A footprint is drawn as its outline rectangle with the reference designator and the type number inside. <sub>`svg_of_a_panel_sheet_draws_the_footprint_with_its_reference`</sub>
- A footprint turned 90 degrees is drawn lying down (its width and height swap). <sub>`svg_draws_a_rotated_footprint_lying_down`</sub>
- A numbered footprint carries a balloon: a white circle holding the item number, joined to the part by a short leader line. <sub>`svg_draws_a_balloon_on_a_numbered_footprint`</sub>
- A footprint that has not been numbered yet has no balloon on the drawing. <sub>`svg_draws_no_balloon_before_numbering`</sub>
- The legend table is drawn where it was placed, listing the item number, the reference and the type number of every part on the sheet. <sub>`svg_draws_the_legend_table`</sub>
- The wire part-number legend block is drawn where it was placed, listing the colour, gauge, part number and summed length of the sheet's wires. <sub>`svg_draws_the_wire_legend_block`</sub>
- A sheet with no wires at all still draws the wire legend block's header row. <sub>`svg_draws_the_wire_legend_header_even_with_no_wires`</sub>
- The wire legend block resolves a blank part number from the project's wire-part table, the same way the wire list does. <sub>`svg_wire_legend_resolves_part_number_from_the_project_table`</sub>
- Exporting one sheet on its own also fills the legend's part numbers, as long as the caller hands over the project's wire-part table. <sub>`svg_wire_legend_resolves_part_number_on_the_sheet_only_export`</sub>
- Every wire prints its gauge, colour and cut length under the wire, which is what the shop needs to make the harness. <sub>`svg_annotates_each_wire_with_gauge_colour_and_length`</sub>
- The wire note is part of the exported drawing itself, so it comes out in SVG and PDF without turning anything on. <sub>`wire_notes_are_exported_by_default`</sub>
- Hiding a class on screen never changes the exported file: the export always draws the whole drawing. <sub>`export_ignores_screen_only_view_classes`</sub>
- A wire with no gauge, colour or length is drawn without any note next to it. <sub>`svg_omits_the_note_of_a_bare_wire`</sub>
- A net label tagged "right" is drawn as a flag outline pointing right, with the net name inside the body that runs to the left of the label position. <sub>`svg_draws_a_directional_flag_around_a_tagged_net_label`</sub>
- A sheet with a smaller annotation text height exports smaller wire numbers, wire notes and net tags, and nothing else changes size. <sub>`svg_follows_the_sheet_annotation_text_height`</sub>
- A net label with no tag keeps the plain text look, with no outline drawn around it. <sub>`svg_draws_no_outline_for_an_untagged_net_label`</sub>
- An unknown tag value is ignored and the label falls back to plain text rather than breaking the export. <sub>`svg_ignores_an_unknown_tag_value`</sub>
- A jumper bar is always drawn clear of every terminal number, whatever jumpers the block carries and however it is turned or mirrored, so the numbers stay readable. <sub>`a_jumper_bar_never_covers_a_terminal_number`</sub>
- A jumper between two adjacent terminals is drawn on the schematic as one short thick bar filling the gap between their two round marks, and nothing else is drawn around it. <sub>`svg_draws_a_jumper_bar_between_adjacent_terminals`</sub>
- On a multi-level terminal block, a jumper written with level letters ("1a-1b") is drawn on that pole's row as a bar in the gap between the two level columns' marks. <sub>`svg_draws_a_jumper_bar_across_the_levels_of_a_multilevel_block`</sub>
- A jumper bar is part of its terminal block's symbol, so it is drawn or hidden with the symbol and never on its own: the export, which has no per-view-class visibility at all, always writes it out, however the block is turned. <sub>`svg_export_always_draws_the_jumper_bar_with_its_symbol`</sub>
- A jumper bar turns with its terminal block, so on a block rotated a quarter turn the bar lies between the rotated terminals instead of staying upright. <sub>`svg_draws_the_jumper_bar_turned_with_a_rotated_terminal_block`</sub>
- The lettering inside a symbol (a motor's "M", for instance) is drawn at the place the symbol definition gives it and stays there whatever the symbol's rotation or mirroring, because the letters themselves are always written horizontally. <sub>`the_lettering_inside_a_symbol_stays_put_when_the_symbol_is_turned`</sub>
- A jumper bar between two renumbered terminals is attributed to the terminals whose printed labels it actually connects, matched by the label text rather than by mere geometric proximity — closing the phase-6 follow-up where a nearest-mark test could not detect swapped terminal numbers. <sub>`a_jumper_bar_is_attributed_to_its_terminals_by_label_text_after_renumbering`</sub>
- A terminal number of one or two characters sits wholly inside its own round mark, centred on it, however the block is turned or mirrored, so a rotated terminal block still reads terminal by terminal. <sub>`a_turned_terminal_block_keeps_a_short_number_inside_its_own_mark`</sub>
- In the exported drawing (SVG/PDF) an unturned terminal block writes each terminal number with its baseline exactly half the character height (1.0 mm at the 2.0 mm terminal-number height) below the centre of its own mark, single-level and multi-level blocks alike; the on-screen canvas uses a smaller offset of its own. <sub>`a_terminal_number_sits_half_a_character_below_its_mark_centre`</sub>
- A three-character terminal number (a multi-level block's "10a") is as wide as its own mark, so it is centred on the mark and hangs at most three tenths of a millimetre over it, while still never running into a jumper bar or into a neighbouring terminal's mark. <sub>`a_three_character_terminal_number_hangs_at_most_a_little_over_its_own_mark`</sub>
- `attrs["terminal_numbers"]` overrides which label is drawn on each mark: the symbol definition's raw pin number text never appears, and every overridden label appears exactly once. <sub>`svg_draws_the_overridden_terminal_number_instead_of_the_raw_pin_number`</sub>
- A three-character overridden label (a renumbered multi-level pole like "11a", or a prefixed pole like "P12") stays inside the legibility bounds already proven for a symbol-default three-character number: centred on its own mark, hanging over it by at most the same tolerance, and clear of the jumper bar and neighbouring marks. <sub>`an_overridden_three_character_label_hangs_at_most_a_little_over_its_own_mark`</sub>
- A jumper bar is drawn at least twice as thick as an ordinary symbol line, so that the short bar in the narrow gap between two terminal marks still reads as a shorting bar when the sheet is printed. <sub>`the_jumper_bar_is_at_least_twice_as_thick_as_a_symbol_line`</sub>
- A jumper between two terminals that are not adjacent connects them, but the drawing shows no bar for it. <sub>`svg_draws_no_bar_for_a_jumper_between_non_adjacent_terminals`</sub>
- A terminal block with several jumpers gets one bar per jumper. <sub>`svg_draws_one_bar_per_jumper_when_there_are_several`</sub>
- A terminal block with no jumpers draws no bar, and a symbol that is not a terminal block never gets one even if it happened to carry a "jumpers" attribute. <sub>`svg_draws_no_bar_without_jumpers_or_on_a_non_terminal_block`</sub>
- A pin_groups range draws one square-bracket polyline and its caption text on the sheet. <sub>`svg_draws_a_bracket_and_caption_for_a_pin_group`</sub>
- After the terminal numbers are renumbered, the pin-group bracket keeps being drawn: the range is matched against the block's displayed numbers, which is what the renumbering rewrote it to. <sub>`svg_still_draws_the_bracket_after_the_terminals_are_renumbered`</sub>
- A symbol with no pin_groups attribute, or an empty one, draws no bracket polyline. <sub>`svg_draws_no_bracket_without_pin_groups`</sub>
- Overlapping pin_groups items are reported by verify (tested in verify.rs) and draw no bracket at all, while an unrelated valid item on the same instance still draws. <sub>`svg_draws_nothing_for_overlapping_pin_groups_but_keeps_the_rest`</sub>
- Pin group brackets and their captions never land on a pin number, a pin name or the symbol's designator, type or function label, for a block, a terminal block and a connector, at every rotation and mirrored. <sub>`svg_pin_group_boxes_never_land_on_any_label_at_any_rotation`</sub>
- No two pieces of a pin group - the bracket and each caption line - ever overlap each other, so a caption split over several lines stays readable at every rotation and mirrored. <sub>`svg_pin_group_pieces_never_overlap_each_other_at_any_rotation`</sub>
- A caption split over several lines is always stacked downwards on the paper - the lines share one centre line and step down one after another - because lettering stays horizontal however the symbol is turned. <sub>`svg_pin_group_caption_lines_stack_downwards_on_paper`</sub>
- A pin group's caption block sits wholly beyond its bracket: no caption line touches the bracket, and every line is further from the symbol than the bracket bar, at every rotation and mirrored. <sub>`svg_pin_group_caption_block_sits_wholly_beyond_its_bracket`</sub>
- A coil shown as a device block reserves no room for pin-group brackets even if it carries the attribute, because none are drawn there: its outline, and so its designator and contact map, sit exactly where they would without the attribute. <sub>`a_device_block_coil_reserves_no_room_for_brackets_it_never_draws`</sub>
- The dot at the target end of a note's leader line is drawn exactly the size of a wire junction dot, so the two read as the same mark. <sub>`svg_leader_dot_is_the_size_of_a_wire_junction_dot`</sub>
- A block with top pins draws its reference and value right-aligned (text-anchor end) at the box's top-left corner; a block without top pins keeps the centred caption. <sub>`svg_puts_top_pin_block_captions_in_the_top_left_corner`</sub>
- Trim marks follow the insets given per side: each corner of the trim rectangle gets its two arms. <sub>`trim_marks_follow_insets_per_side`</sub>
- Centre marks that reach the trim line run from the middle of each border side to the trim line, in the stated weight, and end in an open arrow head there. <sub>`centre_marks_reach_the_trim_line_with_an_arrow_head`</sub>
- A centre mark on a side without any margin is not drawn at all. <sub>`a_centre_mark_without_room_is_not_drawn`</sub>
- The revision table's own text sizes are used for the rows and the header, and every column boundary is ruled from the top of the table to the title block. <sub>`revision_text_sizes_and_column_rules`</sub>
- A styled mark triangle is as high as the row, as wide as its aspect says, starts at the column edge, leaves the middle of its two sides open, and is also drawn in rows without a revision. <sub>`a_styled_mark_triangle_is_drawn_in_every_row`</sub>
- A column's suffix field is printed in the same cell, with no rule between: beside the triangle in the mark column, and after the main text elsewhere. <sub>`a_suffix_field_shares_the_cell`</sub>
- A mark longer than the triangle is wide is shrunk to fit inside it. <sub>`a_long_mark_is_fitted_to_the_triangle`</sub>
- A boxed cell whose value is empty draws no box. <sub>`a_boxed_cell_without_text_draws_no_box`</sub>
- A column whose header alignment is given separately prints its header with that alignment and its rows with the column's own. <sub>`a_header_can_be_aligned_apart_from_its_rows`</sub>
- With a stroke font every text of the sheet, frame and title block included, becomes a stroked path and no text element is left. <sub>`a_stroke_font_turns_all_text_into_paths`</sub>
- Selecting a stroke font changes nothing but the text: every other element of the exported sheet is identical. <sub>`a_stroke_font_moves_no_geometry`</sub>
- A stroked text starts at its anchor, scaled so that capitals are 0.72 of the font size, in the text colour and with the stroke width of the size. <sub>`a_stroked_text_sits_on_its_anchor`</sub>
- Bold text is stroked half as thick again. <sub>`bold_stroked_text_is_thicker`</sub>
- Text with a character the font lacks keeps its text element, an empty text writes nothing, and the active font does not outlive its scope. <sub>`missing_glyphs_fall_back_and_the_scope_ends`</sub>
- The width used to fit text is the stroke width while a stroke font is active, and the estimate otherwise. <sub>`text_advance_follows_the_active_font`</sub>
- A frame template that asks for full-width Latin letters draws its cells with them, while the rest of the sheet keeps the project's setting. <sub>`a_frame_template_can_use_full_width_latin`</sub>
- Letter spacing on a cell widens the gaps between its letters, and fitting uses the stroke width with that spacing. <sub>`cell_spacing_and_fitting_use_the_stroke_width`</sub>
- Wires are drawn 0.35 mm wide on a sheet that set no wire weight, and at the sheet's weight once it is set. <sub>`wires_are_drawn_at_the_weight_of_the_sheet`</sub>
- A sheet that hides wire notes draws a coloured wire in its colour but without the colour word; the same sheet without the switch writes the word. <sub>`a_sheet_can_hide_the_wire_notes`</sub>
- A note turned 90, 180 or 270 degrees is drawn inside a rotation about its own anchor point; a note that is not turned is written exactly as before, with no rotation around it. <sub>`a_turned_note_is_rotated_about_its_anchor`</sub>
- A block with block_caption "inside" writes its reference and its value centred inside the outline, the two lines centred on the middle of the box; without the attribute they stay above the box. <sub>`a_block_can_write_its_caption_inside_the_outline`</sub>
- With only a reference, or only a value, the single line of an inside caption is centred on the middle of the box. <sub>`a_single_inside_caption_line_is_centred`</sub>
- The junction dot keeps its 0.6 mm radius at the default wire weight and grows to 0.9 times the weight on a sheet with thick wires, so it stays visible. <sub>`the_junction_dot_grows_with_a_thick_wire`</sub>
- The outline of a symbol is drawn 0.3 mm wide on a sheet that set no outline weight, and at the sheet's weight once it is set. <sub>`symbol_outlines_are_drawn_at_the_weight_of_the_sheet`</sub>
- A sheet with vivid wire colours draws a yellow wire in pure yellow; without the switch it uses the darker paper colour. The colour name of the wire is not changed. <sub>`a_sheet_can_draw_wires_in_vivid_colours`</sub>
- A wire can be dashed and can have its own weight: such a wire is drawn with a dash pattern and at its own weight, while a plain wire on the same sheet stays solid at the sheet's weight. <sub>`a_wire_can_be_dashed_with_its_own_weight`</sub>
- A line shape with an arrow at its end is drawn with a filled triangle in the line's colour; the same line without the arrow has none. <sub>`a_line_shape_can_end_in_an_arrow`</sub>
- With a text pen set on the font, every text is stroked at that width whatever its size, and bold text at 1.5 times it; without a pen the width follows the size. <sub>`a_text_pen_fixes_the_stroke_width`</sub>
- A symbol with a caption layout writes its reference at the given offset from the placement point, with the given size and alignment; the value line, which the layout leaves out, stays where it was; a hidden line is not written. <sub>`a_caption_layout_places_each_line`</sub>
- The letter spacing of the font tightens every text, and a note's own spacing multiplies it: with the font at 0.5 a note at 2.0 is as wide as plain text. <sub>`font_and_note_spacing_multiply`</sub>
- The line of an arrow stops at the base of the triangle, not at its tip, so a thick line does not stick out beside the tip. <sub>`the_line_of_an_arrow_stops_at_the_base_of_the_head`</sub>
- A wire with an explicit net name shows that name as its wire number; a sheet that hides wire numbers does not write it, and the name stays on the wire. <sub>`a_sheet_can_hide_the_wire_numbers`</sub>
- The horizontal stretch of the font narrows the glyphs and the width together and leaves the height alone; a note's own stretch multiplies it. <sub>`the_text_stretch_scales_glyphs_and_width`</sub>
- The horizontal stretch of the font does not reach the frame: inside the frame's text scope a text is as wide as without any stretch, and after the scope the stretch applies again. <sub>`the_frame_text_ignores_the_font_stretch`</sub>
- In the sheet-name style a tagged label draws the name in bold and the destination sheet name inside the flag at 0.8 of the size, and nothing monospace outside the flag. <sub>`the_sheet_name_style_draws_the_destination_inside_the_flag`</sub>
- In the zone style the same tagged label draws its zone address outside the flag, as it always has. <sub>`the_zone_style_keeps_the_address_outside_the_flag`</sub>
- A tag_dest replaces the outside text in the zone style and the inside text in the sheet-name style, also when drawing the sheet alone. <sub>`tag_dest_replaces_the_text_in_both_styles`</sub>
- With no other sheet carrying the name, the sheet-name flag shows only the name, and an untagged label keeps its outside zone address in that style. <sub>`a_flag_without_a_destination_shows_only_the_name`</sub>
- A sheet with no tags and the default style renders byte-identical SVG to the sheet rendered with the zone style set explicitly, and the flow-out flag moves only the polygon. <sub>`the_default_style_renders_as_before_and_flow_out_only_moves_the_polygon`</sub>
- A block's caption row is drawn in bold inside the box, an unnumbered pin prints its name once and no number, and a spacer row draws nothing. <sub>`svg_draws_block_captions_in_bold_and_unnumbered_pins_by_name`</sub>
- block_pin_text sets the font size of the pin names, captions and numbers in the drawing, and writing the default size explicitly changes nothing. <sub>`svg_draws_block_texts_at_the_block_pin_text_size`</sub>
- With block_number_align "edge" a long outside pin number ends 0.5 mm outside the box edge on its side and runs away from the box (left and right side); without the attribute it stays centred on the lead. <sub>`svg_ends_outside_numbers_at_the_box_edge_with_block_number_align_edge`</sub>
- A block without block_number_align, or with any value other than "edge", renders byte-identical SVG to before, so old files do not change. <sub>`a_block_without_edge_alignment_renders_byte_identical_svg`</sub>
- A format-27 file (tagged and plain labels on three sheets, blocks of every older kind, ground marks) opens in this build and every sheet renders byte-identical SVG to what the format-27 build drew. <sub>`a_format_27_file_renders_byte_identical_svg_after_migration`</sub>
- A sheet exported as part of its project draws no "/sheet.zone" text beside a view of a unit whose other views are on another sheet. <sub>`svg_draws_no_location_text_beside_views`</sub>
- When a jumper joins wires numbered 5 and 6, the SVG prints both numbers, each on its own wire. <sub>`svg_prints_both_wire_numbers_of_a_jumpered_net`</sub>
- When two wires that are not connected both carry number 5, the SVG prints 5 on each of them. <sub>`svg_prints_the_same_wire_number_on_each_unconnected_net`</sub>
- Wires joined only by a jumper are separate sides, so number 5 written on both sides is printed on both. <sub>`svg_prints_the_same_wire_number_on_both_sides_of_a_jumper`</sub>
- Two pieces of wire joined by the same net label are one net, so their number is printed once. <sub>`svg_prints_a_wire_number_once_across_equal_net_labels`</sub>
- Exporting a drawing with repeated wire numbers twice gives exactly the same file. <sub>`svg_with_repeated_wire_numbers_is_the_same_every_time`</sub>
- At 1:5 the panel is drawn in real millimetres inside a group scaled down to one fifth. <sub>`svg_at_one_to_five_scales_the_panel_content`</sub>
- The frame and the title block are the same at every scale, except the scale text. <sub>`the_frame_does_not_change_with_the_scale`</sub>
- The engraved text of a nameplate is real size: it is not enlarged with the scale. <sub>`nameplate_text_stays_real_size`</sub>

### Symbol library

- Every bundled symbol has a unique id and at least one pin. <sub>`builtin_symbols_have_unique_ids_and_pins`</sub>
- A parametric terminal block (e.g. 8 poles) has one left and one right connection point per terminal, all on the 2.5 mm grid and vertically centered. <sub>`dynamic_terminal_block_has_through_pins_on_grid`</sub>
- A multi-level terminal block (8 poles, 2 levels) numbers its pins with a level letter (1a, 1b, 2a, ... 8b), one pin number per terminal and two connection points each, like a single-level block. <sub>`dynamic_multilevel_terminal_block_numbers_pins_with_level_letters`</sub>
- A multi-level terminal block is drawn as side-by-side terminal columns, one column per level, so a 3-level block has three columns of terminals evenly spaced left to right. <sub>`a_multilevel_terminal_block_draws_one_terminal_column_per_level`</sub>
- Every terminal of the same pole sits on one row across all levels, so 1a and 1b share a row and the rows keep the 5 mm pitch of a single-level block. <sub>`every_level_of_the_same_pole_sits_on_one_row`</sub>
- Every connection point of a multi-level terminal block sits on the 2.5 mm grid, and no two terminals share a connection point, so a wire can always reach each terminal on its own. <sub>`multilevel_terminal_block_pins_are_on_the_grid_and_never_coincide`</sub>
- A terminal block asking for 0 or 4 levels (outside the 1-3 range) is rejected as an unknown symbol, the same way an out-of-range pole count is. <sub>`multilevel_terminal_block_rejects_level_count_outside_one_to_three`</sub>
- "terminal_block_8p_1l" is rejected as an unknown symbol, not accepted as an alias of "terminal_block_8p": a single-level terminal block has exactly one spelling of its symbol_id (Task 3). <sub>`multilevel_terminal_block_rejects_the_one_level_alias_spelling`</sub>
- The single-level terminal block id keeps its plain numeric pin numbers (1, 2, ...) exactly as before, unaffected by the new multi-level id shape, so existing projects stay valid. <sub>`single_level_terminal_block_id_is_unaffected_by_multilevel_support`</sub>
- connector_2p generated dynamically has exactly the same pin coordinates as the old static definition, so existing drawings are unaffected. <sub>`dynamic_connector_2p_matches_legacy_static_def`</sub>
- resolve_symbol finds built-in ids, and rejects malformed or out-of-range dynamic ids (0 poles, 51 poles, missing count). <sub>`resolve_symbol_rejects_invalid_ids_and_finds_builtins`</sub>
- sheet_symbol_defs returns the built-in library plus definitions for every dynamic symbol actually used on the sheet. <sub>`sheet_symbol_defs_includes_dynamic_ids_in_use`</sub>
- Only a drawing with a part that is neither built in nor made on the fly depends on the user's symbol folder, even if that symbol is missing there. <sub>`only_a_drawing_with_user_symbols_reads_the_library`</sub>
- A PLC input module symbol (e.g. 16 points) is a tall box with one connection point per I/O point on its left side, all on the 2.5 mm grid. <sub>`a_plc_input_module_has_one_connection_point_per_io_point`</sub>
- A split piece of a PLC module, plc_di_{n}p_s{start}, numbers its points from the start point, so its pins carry the module's own point numbers. <sub>`a_split_plc_module_piece_numbers_its_points_from_the_start`</sub>
- PLC modules come in an input and an output flavour, and both carry the PLC reference prefix. <sub>`plc_modules_come_in_input_and_output_flavours`</sub>
- PLC module symbols exist from 1 to 64 points; anything outside that range is not a symbol. <sub>`plc_module_point_counts_are_limited_to_one_through_sixty_four`</sub>
- The relay coil symbol carries the JIS coil terminal names A1 and A2 and the reference prefix K. <sub>`relay_coil_has_a1_a2_terminals`</sub>
- Both relay contact types (make and break) exist, share the coil's reference prefix, and have their two connection points on the 2.5 mm grid. <sub>`relay_contacts_come_in_make_and_break_types`</sub>
- Symbol definitions serialize to JSON and back without loss. <sub>`symbol_json_roundtrip`</sub>
- The bundled library covers the JIS C 0617 main symbols at a 50-symbol scale, with unique ids. <sub>`library_covers_the_main_jis_symbols`</sub>
- Every pin sits on the 2.5 mm grid, has a unique number per connection point, and points away from the body of the symbol. <sub>`every_pin_is_on_the_grid_and_points_outwards`</sub>
- Every symbol carries the four attribute slots (reference, part number, description, rating) placed clear of its outline. <sub>`every_symbol_exposes_the_standard_attribute_slots`</sub>
- Symbols are listed grouped by category in the display order used by the insert dialog, and every symbol is searchable by English and Japanese keywords. <sub>`symbols_are_grouped_by_category_in_display_order`</sub>
- The symbols shipped in the first version keep their id, category, reference prefix, pin numbers and pin positions, so drawings made before the library grew still render identically. <sub>`legacy_symbols_keep_their_definition`</sub>
- The three-pole contactor draws one make contact per pole with the contactor半円, terminals 1/2, 3/4, 5/6 and a dashed mechanical link. <sub>`contactor_3p_has_three_ganged_main_contacts`</sub>
- The single-pole circuit breaker (MCB) is a make contact whose fixed contact carries the breaker cross, with terminals 1 and 2. <sub>`circuit_breaker_1p_marks_the_fixed_contact_with_a_cross`</sub>
- The two- and three-pole circuit breakers repeat the pole at a 5 mm pitch and number the terminals 1/2, 3/4 (and 5/6). <sub>`circuit_breaker_multipole_numbers_terminals_by_pole`</sub>
- The disconnector marks its fixed contact with a short bar at right angles to the blade instead of the breaker cross. <sub>`disconnector_marks_the_fixed_contact_with_a_bar`</sub>
- The three-pole disconnector gangs three blades with terminals 1/2, 3/4, 5/6. <sub>`disconnector_3p_gangs_three_blades`</sub>
- The break-contact pushbutton keeps the two connection points of the make type and adds the button actuator. <sub>`pushbutton_nc_is_a_break_contact_with_a_button_actuator`</sub>
- The emergency stop is a break contact with the mushroom head actuator, so it opens the circuit when hit. <sub>`emergency_stop_is_a_break_contact_with_a_mushroom_head`</sub>
- The changeover switch has one common terminal and two fixed contacts, with the blade resting on the break side while it is not operated. <sub>`switch_spdt_has_a_common_and_two_fixed_contacts`</sub>
- The three-position switch shows the blade in the neutral centre position, touching neither fixed contact. <sub>`switch_3pos_shows_the_blade_in_neutral`</sub>
- The limit switch comes as a make and a break type, both driven by the position-switch actuator (a filled square on the rod). <sub>`limit_switch_comes_in_make_and_break_types`</sub>
- The relay changeover contact uses the IEC terminal numbers 11 (common), 12 (break) and 14 (make). <sub>`relay_contact_co_uses_iec_terminal_numbers`</sub>
- The two-winding transformer draws both windings as arcs on either side of the core, with primary terminals 1/2 and secondary 3/4. <sub>`transformer_has_two_windings_around_a_core`</sub>
- The AC source is a circle with a sine wave inside and two connection points. <sub>`ac_source_is_a_circle_with_a_sine_wave`</sub>
- The three-phase supply is a plain box marked "3~" with the terminals L1, L2, L3, N and PE on the 2.5 mm grid, each with its name beside it. <sub>`the_three_phase_source_has_five_terminals_on_the_grid`</sub>
- The bridge rectifier is a diamond with a diode inside, the AC terminals on the left and right and the DC terminals on top (+) and bottom (-). <sub>`rectifier_bridge_has_ac_and_dc_terminals`</sub>
- Protective earth encloses the earth symbol in a circle, while functional (frame) earth uses the chassis symbol; both have a single connection point. <sub>`earth_symbols_distinguish_protective_and_frame_earth`</sub>
- The zener diode keeps the diode outline and bends both ends of the cathode bar. <sub>`zener_diode_bends_the_cathode_bar`</sub>
- The polarized capacitor draws one plate solid and marks the positive terminal. <sub>`capacitor_polarized_marks_the_positive_plate`</sub>
- The inductor is drawn as a row of half circles on the conductor. <sub>`inductor_is_a_row_of_half_circles`</sub>
- The variable resistor adds an arrow across the resistor body. <sub>`resistor_variable_adds_an_arrow_across_the_body`</sub>
- The varistor is a resistor crossed by an oblique line and labelled U, marking it as voltage dependent. <sub>`varistor_is_a_voltage_dependent_resistor`</sub>
- The three-phase motor has the three phase terminals U, V and W leaving the top of the circle. <sub>`motor_3ph_has_u_v_w_terminals`</sub>
- The single-phase and DC motors share the motor circle and are told apart by the 1~ and DC marks inside. <sub>`motor_1ph_and_dc_are_told_apart_by_the_mark_inside`</sub>
- The bell is a dome (half circle on its base line) with two connection points. <sub>`bell_is_a_dome_with_two_terminals`</sub>
- The loudspeaker is a coil box joined to a widening cone, with two connection points on its flat (coil) side. <sub>`loudspeaker_is_a_coil_box_joined_to_a_cone`</sub>
- The buzzer is a half circle whose flat edge faces its two connection points, distinguishing it from the bell's dome (flat edge on the base, not the side). <sub>`buzzer_is_a_half_circle_facing_its_terminals`</sub>
- The siren is a right triangle, with its two connection points below the triangle's base corners. <sub>`siren_is_a_right_triangle`</sub>
- The fan is a square housing around a 3-blade pinwheel, with two connection points on either side. <sub>`fan_is_a_pinwheel_in_a_square_housing`</sub>
- The voltmeter and ammeter are circles marked V and A, wired in the circuit like any two-terminal instrument. <sub>`voltmeter_and_ammeter_are_circles_marked_v_and_a`</sub>
- The current transformer has the primary conductor passing through the core and two secondary terminals S1/S2. <sub>`current_transformer_has_primary_through_and_secondary_terminals`</sub>
- The plug and the socket of a connector pair face each other: the plug is a wedge, the socket the cup that receives it. <sub>`connector_plug_and_socket_face_each_other`</sub>
- A multi-pole device conducts pole by pole (terminals 1-2, 3-4, 5-6), so the phases are never treated as connected to each other. <sub>`multipole_devices_conduct_pole_by_pole`</sub>
- A changeover contact that is not operated connects the common terminal to the break side only. <sub>`a_changeover_at_rest_conducts_to_the_break_side`</sub>
- An operated changeover contact connects the common terminal to the make side only. <sub>`an_operated_changeover_conducts_to_the_make_side`</sub>
- The paths a changeover contact can take are two separate ones, so the make side and the break side are never connected to each other. <sub>`a_changeover_never_joins_its_two_fixed_contacts`</sub>
- Changeover contacts numbered the IEC way (11/12/14, 21/22/24) switch pole by pole. <sub>`iec_numbered_changeover_contacts_switch_per_pole`</sub>
- A device with terminals R, S, T, U, V, W connects R-U, S-V and T-W, never one phase to another. <sub>`rst_uvw_terminals_pair_by_phase`</sub>
- A device with terminals L1, L2, L3, T1, T2, T3 connects each L terminal to the T terminal of the same number. <sub>`line_and_load_terminals_pair_by_number`</sub>
- Terminals written like 1/L1 and 2/T1 are paired by the part after the slash. <sub>`terminals_with_a_number_prefix_pair_by_label`</sub>
- Main poles 1 to 6 and an auxiliary contact 13-14 are paired separately, and the coil terminals A1 and A2 are left alone. <sub>`main_poles_and_an_auxiliary_contact_pair_separately`</sub>
- A contactor has main poles, a make auxiliary contact 13-14 and a break auxiliary contact 21-22: at rest only 21-22 conducts, and operating it reverses all of them. <sub>`auxiliary_contact_numbers_decide_make_or_break`</sub>
- Terminals 11 and 12 of a device numbered from 1 to 12 without gaps are its sixth pole, not an auxiliary break contact. <sub>`terminals_numbered_in_sequence_are_main_poles`</sub>
- When the terminals of a three-terminal device cannot be paired, nothing is connected. <sub>`an_unknown_three_pin_device_has_no_pairs`</sub>
- Each built-in switch, contact and protective device behaves as a make, break, changeover, centre-off or always-closed contact. <sub>`built_in_devices_have_a_contact_kind`</sub>
- A three-position switch is open in the centre and connects the common terminal to the first contact when operated. <sub>`a_three_position_switch_is_open_at_rest`</sub>
- The drawing-aid symbols exist with the pins a reader expects: transistors B C E, photocoupler A K C E, op-amp - + OUT V+ V-, two-pin TVS diode, one-pin power rail, two same-numbered contact pins. <sub>`the_drawing_aid_symbols_have_their_pins`</sub>
- Every pin of the drawing-aid symbols is on the 2.5 mm grid and is the end of a drawn lead line (no pin floats away from the outline). <sub>`drawing_aid_symbol_pins_are_on_the_grid_and_at_lead_ends`</sub>
- Definition properties: the power rail takes its net name from the value, the connector contact is a pass-through, and both are in their natural categories; nothing else uses these properties. <sub>`net_from_value_and_through_belong_only_to_the_new_marks`</sub>
- A placed power rail takes its net name from its own value: two instances give two different names, and a blank value gives none. <sub>`a_placed_power_rail_is_named_by_its_value`</sub>

### User symbol library

- A folder with no symbol files yields an empty user library that still reports where the user should drop their JSON files. <sub>`an_empty_symbols_folder_lists_nothing_but_its_path`</sub>
- A saved user symbol is written as one JSON file named after its id and comes back from the listing unchanged (shapes, pins and attribute slots). <sub>`a_saved_user_symbol_round_trips_through_the_folder`</sub>
- Whatever category the file declares, a user symbol is always listed under the single "user" category so it appears as its own group in the insert dialog. <sub>`a_user_symbol_is_always_filed_under_the_user_category`</sub>
- The insert list is the bundled library first and the user symbols after it, so the user's own group never breaks the bundled category order. <sub>`the_insert_list_puts_user_symbols_after_the_bundled_ones`</sub>
- A file that is not valid JSON does not stop the listing: the rest of the library still loads and the broken file is reported with its path and the reason. <sub>`a_broken_json_file_is_reported_with_its_path_and_reason`</sub>
- A file whose content is valid JSON but not a usable symbol (here: a pin off the 2.5 mm grid) is reported as an issue instead of being listed. <sub>`a_symbol_file_that_fails_validation_is_reported_instead_of_listed`</sub>
- A user symbol may not take the id of a bundled symbol: otherwise dropping a file would silently change every drawing that already uses that symbol. <sub>`a_user_symbol_may_not_take_the_id_of_a_bundled_symbol`</sub>
- A user symbol may not take the id of a parametric symbol either (for example terminal_block_8p), because that name is generated on demand. <sub>`a_user_symbol_may_not_take_a_parametric_symbol_id`</sub>
- Two files declaring the same id keep the first one (file name order) and report the second, so which symbol wins never depends on the order the folder is read in. <sub>`two_files_with_the_same_id_keep_the_first_and_report_the_second`</sub>
- Saving reports every problem at once and writes no file at all, so a half-fixed symbol never lands in the library. <sub>`saving_an_invalid_symbol_reports_every_problem_and_writes_nothing`</sub>
- Connection points must sit on the 2.5 mm grid, so wires drawn on the grid always meet them exactly. <sub>`pins_must_sit_on_the_grid`</sub>
- The same pin number at two different points is allowed: that is how a through terminal (internally shorted left and right side) is drawn. <sub>`the_same_pin_number_at_two_points_is_a_through_terminal`</sub>
- Two connection points with the same number at the same place are rejected: the second one can never be reached. <sub>`the_same_pin_number_at_the_same_point_is_rejected`</sub>
- Two connection points with different numbers at the same place are rejected: a wire ending there would not know which terminal it touches. <sub>`two_different_pin_numbers_at_the_same_point_are_rejected`</sub>
- A connection point needs a number (it is what the netlist and the terminal chart print), but its name is optional. <sub>`a_pin_needs_a_number_but_not_a_name`</sub>
- A symbol must carry the reference-designator slot (TAG): without it the placed part could never show its K1 / PB2 label. <sub>`a_symbol_without_a_tag_slot_is_rejected`</sub>
- An attribute slot key the renderer does not know (a typo, say) is rejected instead of silently drawing nothing. <sub>`an_unknown_attribute_slot_key_is_rejected`</sub>
- A symbol needs at least one shape and at least one connection point, otherwise there is nothing to see and nothing to wire. <sub>`a_symbol_needs_at_least_one_shape_and_one_pin`</sub>
- The id is used as the file name, so only letters, digits, underscore and hyphen are allowed. <sub>`an_id_with_unusable_characters_is_rejected`</sub>
- A symbol named only in Japanese is accepted and the Japanese name is copied into the English field, so it still shows up in an English UI. <sub>`a_japanese_only_name_fills_both_name_fields`</sub>
- Duplicating a bundled symbol gives a draft with a new free id, a "copy" name and the user category, and writes nothing to disk yet. <sub>`duplicating_a_bundled_symbol_gives_a_free_id_and_a_copy_name`</sub>
- Duplicating the same symbol twice never reuses an id: the second copy is numbered. <sub>`duplicating_twice_never_reuses_an_id`</sub>
- A user symbol can be duplicated too (that is how a family of variants is built), and a parametric symbol can be the starting point as well. <sub>`a_user_symbol_and_a_parametric_symbol_can_both_be_duplicated`</sub>
- Duplicating a symbol that does not exist fails instead of creating an empty one. <sub>`duplicating_an_unknown_symbol_fails`</sub>
- Deleting a user symbol removes its file from the folder; deleting an unknown id fails and touches nothing. <sub>`deleting_a_user_symbol_removes_its_file`</sub>
- The usage count tells how many placements of a symbol the project has, across every sheet, so the UI can warn before a symbol is deleted. <sub>`the_usage_count_counts_placements_across_every_sheet`</sub>
- A user symbol marked free_pins may place its connection points off the 2.5 mm grid and is listed like any other; without the mark the same symbol is refused for its off-grid point. <sub>`a_free_pin_symbol_may_leave_the_grid`</sub>
- A free-pin symbol still needs real coordinates: a connection point that is not a finite number is refused. <sub>`a_free_pin_symbol_still_needs_finite_coordinates`</sub>
- A symbol that does not use free_pins is saved without the mark, so existing symbol files stay as they are. <sub>`free_pins_is_written_only_when_set`</sub>
- A symbol's net name is kept through save and load, and a symbol without one is written without the field. <sub>`a_net_name_is_kept_and_written_only_when_set`</sub>
- A symbol's simulation role (for example "load on pins 1 and 2") is kept through save and load, and a symbol without one is written without the field. <sub>`a_simulation_role_is_kept_and_written_only_when_set`</sub>
- A simulation role is refused when it names the wrong number of pins (a load needs two, a converter four) or a pin the symbol does not have. <sub>`a_simulation_role_with_wrong_pins_is_refused`</sub>
- net_from_value and through are kept through save and load, and a symbol without them is written without the fields, so existing symbol files stay as they are. <sub>`net_from_value_and_through_are_written_only_when_set`</sub>
- A user symbol may not set both a fixed net name and net_from_value; each alone is fine. <sub>`a_fixed_net_and_net_from_value_conflict`</sub>
- A through symbol needs at least two connection points with the same number; without a pair it is refused. <sub>`a_through_symbol_needs_a_pair_of_same_numbered_pins`</sub>
- A through user symbol saved to a symbol file loads back from it with the through mark kept. <sub>`a_saved_through_symbol_loads_back_with_its_marks`</sub>

### Start templates

- The three bundled templates (24 V control basics, motor starter, emergency stop) are listed in that order, each with an English and a Japanese name and description. <sub>`the_three_bundled_templates_are_listed_in_both_languages`</sub>
- Even without the resource directory, the templates bundled into the build are still available. <sub>`templates_are_available_without_the_resource_directory`</sub>
- Applying "24 V control basics" puts its parts on the sheet: the DC source, the fuse, the 4-pole terminal block and the 24V/0V net labels. <sub>`applying_the_24v_template_places_its_parts_on_the_sheet`</sub>
- A template is applied as one edit: a single undo empties the drawing again, and a single redo brings the whole template back. <sub>`applying_a_template_is_undone_in_one_step`</sub>
- Every bundled template passes verification with zero errors and zero ERC warnings: they are fully wired starting points, not sketches with loose pins. <sub>`every_bundled_template_verifies_without_errors_or_erc_warnings`</sub>
- The motor starter draws both rails from the battery on and the motor circuit at 2 sq, because both carry the motor current, and every control wire at 0.75 sq. <sub>`the_motor_starter_rails_are_two_square_on_both_sides`</sub>
- On the 0 V side of the motor starter the motor is wired to the battery at 2 sq throughout, and the contactor coil is a separate connection at 0.75 sq. <sub>`the_motor_starter_return_has_one_size_per_connection`</sub>
- The same template can be applied twice: the second copy gets fresh entity ids instead of colliding with the first. <sub>`the_same_template_can_be_applied_twice`</sub>
- A template lands on the sheet it was asked for, even when the project has several sheets. <sub>`a_template_lands_on_the_requested_sheet`</sub>
- An unknown template id is refused with an error naming the id, and the drawing is left untouched. <sub>`an_unknown_template_id_is_refused`</sub>
- Templates the user drops into their own templates folder are listed after the bundled ones and can be applied the same way. <sub>`user_templates_are_listed_after_the_bundled_ones`</sub>
- A template file that is not valid JSON (or holds an unknown command) is reported with its path and reason, and the other templates stay usable. <sub>`a_broken_template_file_is_reported_with_its_path`</sub>
- A user template may replace a bundled one by reusing its id (the drawing office's own version wins). <sub>`a_user_template_replaces_the_bundled_one_with_the_same_id`</sub>

### Terminal block charts

- The chart of a terminal block has exactly one row per terminal, listed in terminal-number order. <sub>`the_chart_has_one_row_per_terminal_in_number_order`</sub>
- What is wired to the left of a terminal is the inside (inside the panel) and what is wired to the right is the outside. <sub>`the_left_side_is_the_inside_and_the_right_side_is_the_outside`</sub>
- Turning a terminal block upside down (180 degrees) swaps its sides too: the inside is still whatever is drawn to the left of it on the paper. <sub>`a_terminal_block_rotated_180_degrees_still_takes_the_paper_left_as_the_inside`</sub>
- When a terminal block is laid sideways (90 degrees) its two connection points sit one above the other, and the upper one is taken as the inside. <sub>`a_sideways_terminal_block_takes_the_upper_connection_as_the_inside`</sub>
- A terminal with no wire on either side stays in the chart as a spare row with both sides empty. <sub>`an_unwired_terminal_stays_as_a_spare_row`</sub>
- A row shows the wire number written on the wire and the wire itself (color, gauge and part number). <sub>`a_row_shows_the_wire_number_and_the_wire_specification`</sub>
- A run-cable breakout wire has no colour or gauge of its own, so the row shows the core's colour and the cable's gauge and part number. <sub>`a_breakout_wire_row_shows_the_core_and_cable_specification`</sub>
- When the wire on the inside differs from the wire on the outside, the row lists both. <sub>`both_wires_are_listed_when_the_inside_and_outside_differ`</sub>
- Besides the combined wire column, each row keeps the wire of the inside and of the outside separately. <sub>`a_row_keeps_the_wire_of_each_side_separately`</sub>
- A row keeps the stored colour keys, while the terminal chart CSV prints the Japanese colour names. <sub>`rows_keep_the_stored_colour_and_the_csv_prints_the_japanese_name`</sub>
- Two wires whose colours are stored differently but print the same name are printed once. <sub>`wires_that_print_alike_are_printed_once`</sub>
- Each row records the harness the wire of that side belongs to, and stays empty for a wire in no harness. <sub>`a_row_records_the_harness_of_each_side`</sub>
- Jumper text is normalized: each pair is written smaller-larger, duplicates are dropped and the pairs come out in ascending order. <sub>`jumpers_are_normalized`</sub>
- A jumper may join terminals that are not next to each other, and a jumper from a terminal to itself is rejected. <sub>`a_jumper_joins_non_adjacent_terminals_but_not_one_terminal`</sub>
- Jumper text that is not a pair of terminal numbers is reported instead of crashing. <sub>`unreadable_jumper_text_is_reported`</sub>
- A jumper pointing at a terminal the block does not have is reported as such. <sub>`a_jumper_to_a_terminal_that_does_not_exist_is_reported`</sub>
- An empty jumper attribute simply means no jumpers. <sub>`no_jumper_text_means_no_jumpers`</sub>
- A jumper appears in the jumper column of both terminals it connects. <sub>`a_jumper_is_shown_on_both_of_its_terminals`</sub>
- The terminal chart CSV has the columns terminal, level, inside, wire number, wire, outside, jumper, and one line per terminal. <sub>`the_terminal_chart_csv_has_the_designed_columns`</sub>
- A multi-level terminal block shows its level letter in the chart's Lv column, and its terminal column carries the full pin number ("1a"), so the two levels never look like the same terminal. <sub>`a_multilevel_terminal_block_shows_its_level_letter_in_the_lv_column`</sub>
- When `attrs["terminal_numbers"]` overrides the default numbers, the chart's rows, jumper column and CSV all show the overridden labels instead of the symbol's default pin numbers. <sub>`an_overridden_terminal_number_shows_up_in_the_chart_and_csv`</sub>
- A number list is judged on its trimmed values: spaces around a label are ignored, two labels that differ only in their spacing count as a duplicate, and a label carrying the list's own separator (a comma) is refused. <sub>`a_number_list_is_validated_on_its_trimmed_values`</sub>
- The label map converts a raw pin number to the block's displayed label and back again, and it is the identity map when the block carries no override (so every caller can pass it through without a branch). <sub>`the_label_map_converts_a_raw_pin_number_both_ways`</sub>
- A symbol that is not a terminal block never gets a label map, even if a hand-edited file left a `terminal_numbers` attribute on it: the override only applies to terminal blocks. <sub>`a_symbol_that_is_not_a_terminal_block_has_no_label_map`</sub>
- Rewriting a jumper spec replaces only the terminal numbers it recognises and leaves everything else (spacing, separators, items it cannot read) exactly as it was, so the same rewrite run backwards restores the original text. <sub>`rewriting_a_jumper_spec_only_touches_the_numbers_it_recognises`</sub>
- An override that swaps the terminal count is invalid (too few/many labels), so the chart falls back to the symbol's default numbers instead of losing rows or panicking. <sub>`an_invalid_override_falls_back_to_the_default_numbers`</sub>
- On a multi-level block, an override that changes only the pole (keeping the step at more than 1, e.g. "11a" and "13a") still recognises its jumpers as adjacent, because adjacency is decided from the symbol's raw pin layout, not from the arithmetic difference between the displayed labels. <sub>`adjacency_after_an_override_is_based_on_the_raw_pin_layout_not_the_label_arithmetic`</sub>
- On a multi-level terminal block a jumper is written with the level letter, so "1a-1b" links the two levels of the same pole and is accepted. <sub>`a_jumper_can_link_the_two_levels_of_one_pole`</sub>
- On a multi-level terminal block a jumper between neighbouring poles of the same level ("1a-2a") is accepted just like on a single-level block. <sub>`a_jumper_can_link_neighbouring_poles_of_one_level`</sub>
- A jumper written without the level letter ("1-2") on a multi-level terminal block is refused, because it does not say which level it is on. <sub>`a_jumper_without_a_level_letter_is_refused_on_a_multilevel_block`</sub>
- A jumper pointing at a level the multi-level terminal block does not have ("1a-1c" on a 2-level block) is refused as a terminal that does not exist. <sub>`a_jumper_to_a_level_the_block_does_not_have_is_refused`</sub>
- A jumper across a pole and a level at once ("1a-2b") is accepted. <sub>`a_jumper_across_a_pole_and_a_level_is_accepted`</sub>
- The jumper column of a multi-level chart shows a jumper only on the two rows it actually links, never on the other levels of the same poles. <sub>`a_multilevel_jumper_is_shown_only_on_the_rows_it_links`</sub>
- The terminal block check reports a jumper written without its level letter on a multi-level block as an error, so the drawing and the report can never disagree about it. <sub>`the_check_reports_a_jumper_without_a_level_letter_as_an_error`</sub>
- Asking for the chart of something that is not a terminal block gives nothing. <sub>`only_terminal_blocks_have_a_chart`</sub>
- The terminal block check reports every unwired terminal as information, so spares are visible without being treated as mistakes. <sub>`the_check_reports_unwired_terminals_as_information`</sub>
- The terminal block check reports a jumper from a terminal to itself as an error. <sub>`the_check_reports_an_invalid_jumper_as_an_error`</sub>
- The terminal block check reports a jumper to a terminal that does not exist as an error. <sub>`the_check_reports_a_jumper_to_a_missing_terminal_as_an_error`</sub>
- A terminal block with every terminal wired and correct jumpers passes the check with nothing to report. <sub>`a_fully_wired_terminal_block_passes_the_check`</sub>
- The editor lists every terminal block of the project with its sheet, its pole count and its jumpers, sheet by sheet and in reference-designator order. <sub>`the_editor_lists_every_terminal_block_with_its_sheet_poles_and_jumpers`</sub>
- The summary of a multi-level terminal block tells its pole count and its level count apart from its terminal count: a 4-pole 2-level block has 4 poles, 2 levels and 8 terminals. <sub>`a_multilevel_terminal_block_summary_separates_poles_levels_and_terminals`</sub>
- A single-level terminal block reports one level, so its pole count and its terminal count are the same number. <sub>`a_single_level_terminal_block_summary_has_one_level`</sub>
- Turning a single-level 8-pole terminal block into 2 levels changes its symbol_id to the 2-level dynamic id. <sub>`multilevel_id_turns_a_single_level_block_into_two_levels`</sub>
- Undoing multi-level (setting levels back to 1) returns the plain single-level id, never a "_1l" alias. <sub>`multilevel_id_normalises_one_level_to_the_plain_single_level_id`</sub>
- Asking for 0 levels or more levels than the symbol library supports is rejected, not silently clamped. <sub>`multilevel_id_rejects_zero_and_too_many_levels`</sub>
- A non terminal-block symbol_id is rejected outright: level count only makes sense for terminal blocks. <sub>`multilevel_id_rejects_a_symbol_that_is_not_a_terminal_block`</sub>
- Going from 2 levels to 3 keeps the pole count read from the current symbol_id. <sub>`multilevel_id_keeps_the_pole_count_when_changing_between_multilevel_counts`</sub>
- Increasing levels expands each pole's plain label into one label per level, pole-major with level letters appended ("11,12" -> "11a,11b,12a,12b"). <sub>`relabel_for_levels_expands_plain_labels_into_lettered_levels_pole_major`</sub>
- Decreasing levels back to 1 drops the vanishing level's labels and strips the level letter from what remains. <sub>`relabel_for_levels_drops_vanishing_levels_and_strips_the_letter_at_one_level`</sub>
- Going from 2 levels to 3 keeps the existing level-a/level-b labels and adds a fresh level-c label per pole. <sub>`relabel_for_levels_adds_a_new_level_on_top_of_existing_ones`</sub>
- Only a trailing letter that matches level a's own letter is stripped from the base; an override whose level-a label happens to end in some other letter (part of the user's own text, not a level letter this mechanism appended) keeps that letter, so two poles overridden to labels ending in different letters never collapse onto the same base (Task 3 re-review carry-over: previously any trailing alphabetic character was stripped, which could both destroy part of a hand-set label and produce duplicate bases). <sub>`relabel_for_levels_only_strips_a_trailing_letter_that_matches_level_as_own_letter`</sub>
- Inserting one spare after a chosen terminal appends the pole at the end of the symbol (so existing pins never move) while the returned number sequence shows every later pole's number pushed up by one and the vacated number handed to the new spare. <sub>`inserting_a_spare_pushes_the_numbers_after_the_chosen_terminal`</sub>
- Inserting a spare with no chosen terminal (append) simply continues the numbering: the new pole is physically last and numerically last too, so nothing already on the block is renumbered. <sub>`inserting_a_spare_at_the_end_does_not_renumber_anything`</sub>
- The row the pure function's numbers put in place for the new spare comes out of the chart as an ordinary spare row: both sides unconnected, `spare` set, nothing about it distinguishes it from a symbol-default terminal. <sub>`the_inserted_spares_row_is_unconnected_in_the_chart`</sub>
- A count of zero is refused instead of producing a no-op symbol change. <sub>`inserting_zero_spares_is_refused`</sub>
- Naming a terminal the block does not have as the insertion point is refused, not silently treated as "append at the end". <sub>`inserting_after_an_unknown_terminal_is_refused`</sub>
- Inserting spares beyond the dynamic symbol family's pole cap is refused. <sub>`inserting_past_the_pole_cap_is_refused`</sub>
- On a multi-level block, one inserted spare pole grows into one terminal per level (two new labels "3a"/"3b" for a 2-level block), keeping every level's own letter. <sub>`inserting_a_spare_on_a_multilevel_block_adds_one_terminal_per_level`</sub>
- A second and a third spare insertion into the same block both work, because the insertion point is counted in the order the chart shows (the numbers), not in the physical pin order the first insertion deliberately left out of step. <sub>`inserting_a_second_spare_counts_the_position_in_the_charts_order`</sub>
- Every insertion point offered after a first mid-block insertion is accepted, including the popover's default 末尾 — the position named is looked up among the displayed numbers, so none of them collides with the number the first spare took. <sub>`every_insertion_point_still_works_after_a_mid_block_insertion`</sub>
- A second insertion on a multi-level block also works and again adds one terminal per level, numbered after the pole that is last in the chart's order. <sub>`inserting_a_second_spare_on_a_multilevel_block_adds_one_terminal_per_level`</sub>
- Spare labels are derived by bumping only the numeric part of the neighbouring label, so a block renumbered with a prefix keeps its prefix (and never overflows on the "unreadable number" sentinel). <sub>`inserting_a_spare_keeps_a_prefixed_labels_prefix`</sub>
- A label with no digits at all cannot be numbered from, so the insertion is refused with a reason instead of panicking or silently destroying the label. <sub>`inserting_a_spare_next_to_a_label_without_digits_is_refused`</sub>
- Leaving the following numbers alone (the "leave the spare with a vacant number" mode) changes no existing label and hands the spare the vacant number after the chosen terminal. <sub>`leaving_the_following_numbers_alone_gives_the_spare_the_vacant_number`</sub>
- In the "leave the numbers alone" mode an insertion that would give the spare a number another terminal already uses is refused with a reason, instead of writing duplicate labels. <sub>`leaving_the_following_numbers_alone_is_refused_when_the_number_is_taken`</sub>
- The chart shows the spare exactly where its number says it belongs, not where its physical pole happens to sit: default (number) order re-sorts by the parsed pole number, so an insertion in the middle of the block reads as inserted in the middle of the chart too. <sub>`the_chart_shows_the_spare_after_its_chosen_terminal_not_at_the_physical_end`</sub>
- Rewriting an accessory spec touches only the leading terminal-number token of each item; the kind, the part number, the "end" sentinel and any item naming an unknown terminal stay byte for byte. <sub>`rewrite_accessory_labels_only_replaces_the_terminal_number_token`</sub>
- A terminal_numbers override that happens to equal the symbol's default labels is still reported as an override, because the key is present and valid (not judged only by whether the expanded value differs from the default). <sub>`terminal_numbers_override_reports_a_key_that_matches_the_default_value`</sub>
- An invalid terminal_numbers value (wrong element count) is not treated as an override: the display already falls back to the default, and there is nothing valid to restore. <sub>`terminal_numbers_override_is_none_for_an_invalid_value`</sub>
- With no terminal_numbers key at all, there is no override. <sub>`terminal_numbers_override_is_none_when_the_key_is_absent`</sub>
- Naming a sheet narrows the list to the terminal blocks drawn on that sheet. <sub>`naming_a_sheet_narrows_the_terminal_block_list_to_that_sheet`</sub>
- Symbols that are not terminal blocks never show up in the list. <sub>`other_symbols_never_show_up_in_the_terminal_block_list`</sub>
- The chart and the check of a terminal block can be looked up by entity id alone, without knowing which sheet it sits on. <sub>`a_terminal_block_can_be_looked_up_by_id_across_sheets`</sub>
- The jumper bar between the two levels of one pole lies on that pole's row, in the gap between the two level columns' marks. <sub>`a_cross_level_jumper_bar_lies_on_the_row_between_the_two_marks`</sub>
- Each end of a jumper bar sits exactly on the edge of its own terminal's round mark, and every other terminal of the block is farther away, so a jumper always reads as joining the right pair. <sub>`each_jumper_bar_end_sits_on_the_edge_of_its_own_terminal_mark`</sub>
- A jumper bar is exactly as long as the gap between the two terminal marks it joins, that is the terminals' own spacing less one mark radius at each end. <sub>`a_jumper_bar_is_exactly_as_long_as_the_gap_between_the_two_marks`</sub>
- A jumper between two terminals of one column is drawn entirely in the gap between their two marks, so it never runs over a wire connection point of the terminal block. <sub>`a_column_jumper_stays_in_the_gap_between_the_two_marks`</sub>
- Several jumpers on the same terminal block each produce their own bar segment. <sub>`multiple_jumpers_each_produce_their_own_bar_segment`</sub>
- A jumper referencing a terminal number the block does not have produces no segment instead of panicking. <sub>`a_jumper_to_a_missing_terminal_produces_no_bar_segment`</sub>
- Jumpers are set with the ordinary update_entity command, so the chart follows the change and undo takes it back. <sub>`setting_jumpers_through_update_entity_is_undoable`</sub>
- An unset, empty or unrecognised `row_order` attribute falls back to number order. <sub>`an_unset_or_unknown_row_order_falls_back_to_number_order`</sub>
- Number order (the default) sorts poles as integers, so it stays correct past nine poles. <sub>`number_order_sorts_poles_as_integers`</sub>
- Number order sorts by the parsed pole number of the displayed label, not by the physical (raw pin) order the rows started in — so an override whose labels are not physically monotonic (as spare insertion produces, Task 4) still comes out numerically ascending. <sub>`number_order_sorts_by_the_parsed_label_even_when_the_physical_order_disagrees`</sub>
- Alphanumeric order compares terminal numbers as text, so past nine poles it disagrees with number order ("10" sorts before "2"). <sub>`alnum_order_compares_terminal_numbers_as_text`</sub>
- Page order sorts poles by where their wiring first appears on the sheet in reading order (top-to-bottom, then left-to-right) — even against numeric order — and puts unwired (spare) poles last, in pole-number order. <sub>`page_order_follows_where_the_wiring_first_appears_on_the_sheet`</sub>
- Cable order gathers the poles of each external harness together in the order that harness name first appears (not alphabetically), putting poles with no harness last in pole-number order. <sub>`cable_order_groups_poles_by_their_external_harness_in_first_seen_order`</sub>
- Jumper order brings every pole that has any jumper to the front (in pole-number order), followed by the poles with no jumper (also in pole-number order). <sub>`jumper_order_brings_every_jumpered_pole_to_the_front`</sub>
- On a 3-level terminal block, whichever row order is chosen, the three levels of one pole always stay next to each other in the resulting order. <sub>`every_row_order_keeps_the_three_levels_of_one_pole_adjacent`</sub>
- The terminal chart CSV always lists rows in the same order as the chart (the editor), for every row order. <sub>`the_csv_row_order_always_matches_the_chart_row_order`</sub>
- An accessory spec lists each accessory as "terminal:kind:part number"; "end" places it after the last terminal, and the part number may be left out. <sub>`accessories_are_read_in_order_with_end_and_optional_part_number`</sub>
- An accessory item with an unknown kind, a terminal the block does not have, or a broken format is skipped on its own and reported, while the other items still count. <sub>`a_bad_accessory_item_is_skipped_alone_and_reported`</sub>
- In the terminal chart an accessory gets its own row right before the terminal it names, and "end" accessories come after the last terminal. <sub>`accessory_rows_sit_before_their_terminal_and_end_rows_come_last`</sub>
- The terminal check reports a broken accessory item as a warning and names the item. <sub>`the_terminal_check_warns_about_a_broken_accessory_item`</sub>
- Swapping a terminal's inside and outside exchanges only that terminal's two sides in the chart; the other terminals keep theirs. <sub>`swapping_a_terminal_exchanges_only_its_inside_and_outside`</sub>
- An empty swap setting means no terminal is swapped. <sub>`an_empty_swap_setting_swaps_nothing`</sub>
- A swap setting naming a terminal the block does not have ignores just that item and the terminal check warns about it. <sub>`an_unknown_swapped_terminal_is_ignored_and_warned_about`</sub>
- On a three-level block, swapping and sorting at the same time keep the sorted row order and swap only the named terminals. <sub>`swapping_and_sorting_a_three_level_block_work_together`</sub>
- A terminal fed only by a cable core is not a spare: the chart shows where the core goes, the core's colour and gauge, and the cable. <sub>`a_cable_fed_terminal_shows_the_core_destination_and_specification`</sub>
- The terminal check does not report a terminal as unconnected when a cable core lands on it. <sub>`the_check_does_not_report_a_cable_fed_terminal_as_unconnected`</sub>
- A cable core landing on the second connection point of a terminal is shown on that side (the outside). <sub>`a_core_on_the_second_connection_point_is_on_the_outside`</sub>
- A wire that runs through a terminal's connection point without bending or ending there is connected to it. <sub>`a_wire_passing_through_a_connection_point_is_connected`</sub>
- One wire drawn straight across both connection points of a terminal shows the left end on the inside and the right end on the outside. <sub>`a_wire_across_both_connection_points_splits_into_inside_and_outside`</sub>
- Terminal blocks on a layout-comparison copy of a sheet are not listed a second time. <sub>`a_layout_copy_does_not_list_its_terminal_blocks_again`</sub>
- A wire that crosses the inside point of a terminal and ends on its outside point is listed on the inside only. <sub>`a_wire_ending_on_the_far_side_of_a_terminal_is_listed_on_the_side_it_comes_from`</sub>
- A wire that leaves a terminal on the outside and turns back to the left still shows its far end on the outside. <sub>`a_wire_that_doubles_back_keeps_its_far_end_on_the_side_it_leaves`</sub>
- A wire that only loops from one side of a terminal to its other side leaves the terminal in use, without a destination. <sub>`a_wire_looping_back_to_the_same_terminal_has_no_destination`</sub>
- A terminal wired to a cable core's breakout wire shows the part at the other end of the cable and the cable name. <sub>`a_terminal_on_a_breakout_wire_shows_the_other_end_of_the_cable`</sub>
- A terminal strip with every terminal wired and no faulty setting has no check messages. <sub>`a_clean_terminal_strip_has_no_check_messages`</sub>
- Swapping the sides of a terminal keeps each side's wire text whole, also when a connection has wires of two colours. <sub>`swapping_a_terminal_keeps_a_mixed_colour_cell_whole`</sub>
- A jumper that cannot be read is listed as an error naming the strip and the text entered. <sub>`an_unreadable_jumper_is_listed_with_its_message`</sub>
- A jumper to a terminal the strip does not have is listed as an error. <sub>`a_jumper_to_a_missing_terminal_is_listed`</sub>
- An accessory setting that cannot be read is listed as a warning. <sub>`a_broken_accessory_is_listed_as_a_warning`</sub>
- Swapping inside and outside for a terminal the strip does not have is listed as a warning with that terminal number. <sub>`an_unknown_swapped_terminal_is_listed_with_its_number`</sub>
- Each terminal without any wire is listed as information with its number. <sub>`each_spare_terminal_is_listed`</sub>
- Messages are sorted by strip name and then by terminal number, counting numbers by value so TB2 comes before TB10. <sub>`check_messages_are_ordered_by_strip_then_terminal`</sub>
- Strips on a layout-comparison copy sheet are not checked a second time. <sub>`copy_sheets_are_not_checked_twice`</sub>
- Project verification reports faulty jumper settings of terminal strips. <sub>`project_verification_reports_terminal_strip_problems`</sub>
- Project verification does not repeat unwired terminals, which the unconnected pin check already reports. <sub>`project_verification_does_not_repeat_spare_terminals`</sub>
- A terminal placed directly on another part's pin is not a spare: the chart shows that pin on the side where it touches, with no wire. <sub>`a_terminal_stacked_on_another_pin_shows_that_pin`</sub>
- The terminal check does not report a terminal as unconnected when another part's pin is placed on it. <sub>`the_check_does_not_report_a_stacked_terminal_as_unconnected`</sub>

### text_style

- Every note colour is a named token with a print colour, and the default token prints black. <sub>`every_colour_token_has_a_print_colour`</sub>
- A raw colour code is not a colour token, so it can never sneak into a drawing. <sub>`a_raw_colour_code_is_not_a_colour_token`</sub>
- A note with no colour is drawn in the default colour, and a note with a token is drawn in that token's print colour. <sub>`a_note_without_a_colour_uses_the_default_colour`</sub>
- The three anchors map to the three SVG text-anchor values, and the default anchor is the one drawings have always used. <sub>`anchors_map_to_svg_text_anchor`</sub>
- A symbol with no function label attribute has nothing extra to draw. <sub>`a_symbol_without_a_function_label_draws_nothing_extra`</sub>
- A blank function label counts as no label, so a stray space does not print an empty line. <sub>`a_blank_function_label_counts_as_no_label`</sub>
- With a bundled symbol (which defines no function slot) the function label lands just below the symbol outline, centred on the placement point. <sub>`the_function_label_sits_below_a_symbol_that_defines_no_slot`</sub>
- When the symbol definition does place a FUNCTION slot, the label follows the slot (rotation and all) instead of the automatic position. <sub>`the_function_label_follows_a_slot_defined_by_the_symbol`</sub>

### Tidy metrics (crossings / overlaps / grid)

- Two wires laid across each other in an X count as one crossing. <sub>`two_wires_laid_across_each_other_count_as_one_crossing`</sub>
- Wires that never meet have no crossings. <sub>`wires_that_never_meet_have_no_crossings`</sub>
- Two wires joined at a shared endpoint are a connection, not a crossing. <sub>`wires_joined_at_a_shared_endpoint_are_not_a_crossing`</sub>
- A T branch, where one wire ends on the middle of another, is a connection point and is not a crossing. <sub>`a_t_branch_landing_on_another_wire_is_not_a_crossing`</sub>
- The corner of one polyline wire is not a crossing: consecutive segments of the same wire are skipped. <sub>`the_corner_of_a_polyline_wire_is_not_a_crossing`</sub>
- A wire routed back over itself so that two of its own separate segments cross does count as a crossing. <sub>`a_wire_crossing_its_own_route_counts_as_a_crossing`</sub>
- Two wires drawn on top of each other along part of their length count as one crossing (the overlap is one place to fix). <sub>`wires_drawn_on_top_of_each_other_count_as_one_crossing`</sub>
- Two wires that lie on the same line but only meet end to end are a connection, not an overlap. <sub>`wires_meeting_end_to_end_on_one_line_are_not_a_crossing`</sub>
- Two notes printed over each other count as one label overlap. <sub>`two_notes_printed_over_each_other_overlap`</sub>
- Two notes whose boxes only touch along an edge are not counted as overlapping. <sub>`notes_that_only_touch_along_an_edge_do_not_overlap`</sub>
- Notes placed well apart do not overlap. <sub>`notes_placed_well_apart_do_not_overlap`</sub>
- A note printed on top of a symbol's outline counts as a label overlap. <sub>`a_note_printed_over_a_symbol_outline_overlaps`</sub>
- A note that stops exactly at the top edge of a symbol is touching, not overlapping. <sub>`a_note_stopping_at_the_symbol_edge_does_not_overlap`</sub>
- Symbols placed on top of each other are counted separately from label overlaps. <sub>`symbols_placed_on_top_of_each_other_are_counted_separately`</sub>
- A symbol's own reference designator never counts as overlapping the symbol it belongs to. <sub>`a_reference_designator_never_overlaps_its_own_symbol`</sub>
- A pin group's caption (G8) is one of the text boxes measured on a sheet, so a caption that overlaps another label is caught by the overlap metric. <sub>`a_pin_group_caption_is_measured_as_a_text_box`</sub>
- The measured text of a tagged net label sits inside its flag, so the overlap count follows what is actually printed. <sub>`a_tagged_net_label_is_measured_inside_its_flag`</sub>
- A smaller annotation text height makes the measured net label and wire number smaller too. <sub>`measured_annotation_text_follows_the_sheet_setting`</sub>
- Symbol origins and wire vertices sitting on the 2.5 mm grid report no off-grid points. <sub>`entities_on_the_grid_report_no_off_grid_points`</sub>
- A point shifted by 0.1 mm off the grid is counted, and each stray vertex counts once. <sub>`a_point_shifted_a_tenth_of_a_millimetre_is_off_grid`</sub>
- A hidden designator takes no space in the tidy metrics, because it is not printed. <sub>`a_hidden_designator_has_no_text_box`</sub>
- An empty sheet is perfectly tidy: every metric is zero. <sub>`an_empty_sheet_scores_zero_on_every_metric`</sub>
- tidy_metrics gathers the four counts of one sheet in a single value. <sub>`tidy_metrics_gathers_the_four_counts`</sub>
- Measuring the same sheet twice gives exactly the same numbers, so the agent can compare before and after. <sub>`measuring_the_same_sheet_twice_gives_the_same_numbers`</sub>
- tidy_issues lists every counted problem with its kind, the entities involved, the text and where it is, one entry per count, so the agent can find and fix each one. <sub>`tidy_issues_name_each_counted_problem`</sub>
- A run cable's text (label, core count, fan core names) is measured as text boxes owned by the cable, so a label lying over a block's outline is a label overlap that shows up in the issue details, while an unobstructed one is not. <sub>`run_cable_text_is_measured_and_can_overlap`</sub>
- A symbol with free connection points placed off the grid, and a wire that ends on one of its points, are not counted as off-grid; a wire that touches no such point still is. <sub>`free_pin_symbols_and_their_wires_are_not_off_grid`</sub>
- On a sheet that hides wire numbers, a hidden wire number is not counted as text that overlaps something. <sub>`hidden_wire_numbers_are_not_counted_as_text`</sub>
- In the sheet-name style a tagged label's destination is measured as its own text box and the name box moves with the wider flag; automatic destinations come in by label name. <sub>`the_destination_inside_a_flag_is_measured`</sub>
- An own tag_dest is measured too, without any automatic destination. <sub>`an_own_tag_dest_is_measured_without_automatic_ones`</sub>
- When a jumper joins wires numbered 5 and 6, both printed numbers are measured, each at its own place. <sub>`both_wire_numbers_of_a_jumpered_net_are_measured`</sub>
- When two unconnected wires both carry number 5, both printed numbers are measured. <sub>`the_same_number_on_two_nets_is_measured_twice`</sub>
- A note placed over the second number of a jumpered net is reported as overlapping text. <sub>`a_note_over_the_second_number_of_a_jumpered_net_is_an_overlap`</sub>

### transform_tests

- Moving shifts a point by the given amount. <sub>`translating_shifts_a_point`</sub>
- Rotating turns a point by 90 degrees around the pivot, in the same direction a part's rotation grows. <sub>`rotating_turns_a_point_around_the_pivot`</sub>
- Mirroring left-right moves X, and mirroring up-down moves Y, to the other side of the pivot. <sub>`mirroring_reflects_a_point_across_the_pivot`</sub>
- Rotating or mirroring a part in any orientation puts every pin exactly where the old pin position is carried to. <sub>`every_pin_follows_the_transform_of_its_old_position`</sub>
- A net label turns by 90 degrees when rotated, and mirroring swaps the direction it points to. <sub>`a_net_label_changes_its_direction`</sub>
- Rotating a text moves only its place; the letters keep their direction. <sub>`a_text_only_moves_its_place`</sub>
- Shapes, harness boundaries and cables are rotated and mirrored point by point. <sub>`shapes_harnesses_and_cables_turn_with_all_their_points`</sub>
- Rotating a duct or a panel outline swaps its width and height and keeps its centre where the rotation carries it. <sub>`boxes_swap_width_and_height_when_rotated`</sub>
- Rotating a footprint switches it between 0 and 90 degrees around its centre, and mirroring only moves it. <sub>`a_footprint_toggles_its_rotation`</sub>
- A table block (parts legend or wire part legend) keeps its upright form and moves as a whole box. <sub>`a_table_block_keeps_its_upright_form`</sub>
- A rail-bound nameplate is left as it is (it follows its footprint), and a free one moves with its centre. <sub>`a_nameplate_moves_only_when_it_stands_alone`</sub>
- Rotating a dimension line swaps the direction it measures and carries its points and its line along. <sub>`a_dimension_swaps_its_axis_when_rotated`</sub>
- A DIN rail can be mirrored but not rotated, because rails are only horizontal. <sub>`a_din_rail_cannot_be_rotated`</sub>
- When only one part is selected, its placement point is the centre of the rotation. <sub>`the_pivot_of_one_part_is_its_place`</sub>
- When several things are selected, the grid-snapped centre of everything is the pivot. <sub>`the_pivot_of_many_things_is_their_snapped_centre`</sub>
- With nothing selected the pivot is the origin. <sub>`the_pivot_of_nothing_is_the_origin`</sub>
- A selection of shapes only turns around its own centre instead of the sheet corner. <sub>`the_pivot_of_shapes_is_their_centre`</sub>
- Moving a part along its wire keeps a two-point wire and only changes its length. <sub>`a_straight_wire_changes_length`</sub>
- Moving a part across its wire bends the wire into a Z shape with horizontal ends, and the far end stays. <sub>`a_straight_wire_bends_into_a_z_shape`</sub>
- The corner of an L-shaped wire slides so the wire stays three points long. <sub>`an_l_shaped_wire_slides_its_corner`</sub>
- A wire ending in a vertical segment bends into a Z shape with vertical exits. <sub>`a_vertical_wire_bends_with_vertical_exits`</sub>
- A wire attached by its first point keeps the order of its points. <sub>`a_wire_attached_by_its_first_point_keeps_its_direction`</sub>
- A following wire keeps its colour, size and net name. <sub>`a_following_wire_keeps_its_other_fields`</sub>
- A wire ending in a slanted segment just moves its end to the new pin place. <sub>`a_slanted_wire_moves_its_end_straight`</sub>
- When the moved end lands on the far end, the wire keeps two points. <sub>`a_collapsed_wire_keeps_two_points`</sub>
- A wire between two selected parts moves as it is. <sub>`a_wire_between_two_selected_parts_moves_rigidly`</sub>
- A selected wire is simply part of the things that move. <sub>`a_selected_wire_moves_with_the_selection`</sub>
- With following turned off, wires that are not selected do not change. <sub>`wires_stay_when_following_is_off`</sub>
- A wire that is not on a pin does not change. <sub>`an_unconnected_wire_is_not_touched`</sub>
- A movement of zero rewrites no wire. <sub>`a_zero_movement_changes_no_wire`</sub>
- When two wires meet on the moved pin, one of them grows to the pin and passes the old meeting place, so they stay joined. <sub>`two_wires_meeting_on_a_moved_pin_stay_joined`</sub>
- A wire stays on a junction that sits on the moved pin. <sub>`a_wire_keeps_passing_a_junction_on_the_moved_pin`</sub>
- After rotating a part its wire ends on the new pin and uses only horizontal and vertical segments. <sub>`a_wire_follows_a_rotated_part_at_right_angles`</sub>
- After mirroring a part its wire ends on the mirrored pin and uses only horizontal and vertical segments. <sub>`a_wire_follows_a_mirrored_part_at_right_angles`</sub>
- A wire with both ends on the selected part rotates together with the part. <sub>`a_loop_wire_rotates_with_its_part`</sub>
- When mirroring moves a pin to the far side, the wire goes around the part without touching the other pin. <sub>`a_wire_goes_around_a_mirrored_part`</sub>
- After a quarter turn the following wire does not touch the other pin. <sub>`a_following_wire_avoids_the_other_pin_after_a_turn`</sub>
- With nothing in the way, the wire keeps the shortest shape. <sub>`the_shortest_shape_is_kept_when_nothing_is_in_the_way`</sub>
- A following wire still passes through a junction on its middle, so the branch does not come off. <sub>`a_following_wire_keeps_a_junction_on_its_middle`</sub>
- A net label placed on the middle of a wire stays on it, so the net name is not lost. <sub>`a_following_wire_keeps_a_net_label_on_its_middle`</sub>
- A following wire does not run over a pin of a neighbouring part. <sub>`a_following_wire_avoids_neighbouring_pins`</sub>
- A wire between two moved parts is carried along together with the junction and the branch on it. <sub>`a_carried_wire_takes_its_junction_and_branch`</sub>
- A wire of zero length between two touching pins stretches again when one part moves away. <sub>`a_zero_length_wire_stretches_between_parting_pins`</sub>
- The pin places after the edit include both the moved and the unmoved parts. <sub>`the_plan_reports_every_pin_after_the_edit`</sub>
- Pins of a part with an unknown definition are not counted. <sub>`a_part_without_a_definition_has_no_pins`</sub>
- Moving a part with the transform command drags its wire, and one undo restores everything. <sub>`moving_a_part_drags_its_wire_in_one_undo_step`</sub>
- The wires are dragged by default when the command does not say otherwise, and a missing pivot is chosen from the selection. <sub>`following_is_the_default_and_the_pivot_is_optional`</sub>
- With following turned off the part moves alone. <sub>`following_can_be_turned_off`</sub>
- When a moved wire end lands on the middle of another wire a junction is added; undo removes it and redo brings back the same one. <sub>`a_junction_is_added_where_a_moved_end_lands_on_a_wire`</sub>
- A dragged wire that shrinks to nothing is removed, and undo restores it. <sub>`a_wire_dragged_down_to_nothing_is_removed`</sub>
- An unknown id or sheet is refused and the drawing stays as it was. <sub>`unknown_ids_and_sheets_are_refused`</sub>
- A movement of zero or an empty selection is not an edit, so no undo step appears. <sub>`doing_nothing_adds_no_undo_step`</sub>
- Rotating a selection that contains a DIN rail is refused as a whole, naming the rail. <sub>`a_selection_with_a_rail_is_not_rotated_partially`</sub>
- A dimension that measures parts cannot be rotated without them, but turns together with them. <sub>`a_dimension_rotates_only_with_the_parts_it_measures`</sub>
- Four quarter turns of a drawing with every kind of schematic drawing element return it to where it was. <sub>`four_turns_bring_drawing_elements_back`</sub>
- Moving a part whose pin sits on the corner of a wire leaves that wire alone and adds a wire from the corner to the pin, so the connections stay the same; one undo removes it and redo brings back the same wire. <sub>`a_part_on_a_wire_corner_stays_connected_when_moved`</sub>
- Rotating or mirroring a part whose pin sits on a wire corner also keeps the connections, and the added wire goes around the part's other pin. <sub>`a_part_on_a_wire_corner_stays_connected_when_turned`</sub>
- A pin on the middle of a straight wire gets a wire when it moves off the wire, and nothing is added while it only slides along the wire. <sub>`a_part_on_the_middle_of_a_wire_stays_connected`</sub>
- When a wire ends on a pin in the middle of another wire, moving the part stretches the ending wire and keeps all three connected with a junction. <sub>`a_tee_on_a_moved_pin_stays_connected`</sub>
- A wire that ends on one moved pin and passes another moved pin on the way keeps both pins connected. <sub>`a_wire_ending_on_one_moved_pin_and_passing_another_keeps_both`</sub>

### Tidy variants (sheet copies / adopt)

- A variant copy keeps the paper, title block, revision rows, sheet kind and note height of the original and every entity, with a new sheet id, new entity ids, the label in its name, a mark saying which sheet it copies, and a complete old-to-new id map. <sub>`duplicate_keeps_content_with_fresh_ids_and_a_full_map`</sub>
- A leader note in the copy points at the copy of its target, so the copy is a valid sheet on its own: the target exists, nothing points outside the sheet, and the project's own verification finds no missing leader target. <sub>`duplicate_repoints_leader_lines_inside_the_copy`</sub>
- While variant copies exist, the cross-reference addresses (`/2.B3`) of neither the original nor the copies change, because the copies do not count as another sheet carrying the same reference. <sub>`variant_copies_do_not_grow_cross_reference_addresses`</sub>
- Starting a run with N variants yields N RestoreSheet commands appended after the existing sheets, each with its own label and id map; N outside 1..=4 is rejected. <sub>`start_builds_one_restore_sheet_per_variant`</sub>
- Adopting a variant writes moved entities back under their original ids, deletes what the variant removed, adds what it created with fresh ids, leaves untouched entities alone, and finally removes every variant sheet. <sub>`adopt_maps_changes_back_to_original_ids`</sub>
- Adopting an unchanged variant only removes the variant sheets: the leader note counts as unchanged although its target id differs between the copy and the original. <sub>`adopting_an_unchanged_variant_only_removes_sheets`</sub>
- Adopting a variant that repointed a leader to another entity, and one that added a new note with a leader, writes both back with original-side targets and succeeds through the engine; the target of an entity the variant deleted is dropped instead of left dangling. <sub>`adopt_repoints_leaders_to_original_side_ids`</sub>
- When the variant deletes the entity a leader pointed at, adopting drops that leader instead of writing back a target that will not exist. <sub>`adopt_drops_a_leader_whose_target_the_variant_deleted`</sub>
- finish rejects a run whose original or variant sheets are gone, whose variant sheets are not copies of that original, whose id map points back at the original's own ids, whose adopt target is not one of the copies, or whose original sheet was hand-edited since the comparison started; discarding after a hand edit is still allowed. <sub>`finish_validates_the_run_against_the_current_drawing`</sub>
- Through the engine, start → edit a variant → adopt leaves the original sheet with the variant's placement and no variant sheets, and each of the three steps is one undo. <sub>`engine_round_trip_is_one_undo_per_step`</sub>

### Verification (ERC & electrical)

- A fully wired circuit produces no ERC findings. <sub>`fully_wired_pair_has_no_erc_findings`</sub>
- An entity that sits well inside the sheet's paper produces no `erc.outside_paper` warning. <sub>`an_entity_inside_the_paper_has_no_outside_paper_warning`</sub>
- An entity whose bounds sit exactly on the paper edge is not flagged (only crossing the edge counts). <sub>`an_entity_exactly_on_the_paper_edge_has_no_warning`</sub>
- An entity that falls outside the sheet's current paper bounds is reported as `erc.outside_paper`, without being moved or removed from the drawing. <sub>`an_entity_outside_the_paper_is_reported`</sub>
- Unconnected pins are reported as one warning per symbol, listing the affected pin numbers. <sub>`unconnected_pins_are_reported_per_symbol`</sub>
- Unconnected pins of a block are listed by their pin names, so a controller's dangling input is named, not numbered. <sub>`unconnected_block_pins_are_listed_by_pin_name`</sub>
- Regression test for Task 5 (already passes): a wired pin that gets a connector moves 2.5 mm outward and ERC says so: a straight wire still reaches the pin but leaves a dangling end, and a wire that left sideways leaves the pin named as unconnected. <sub>`a_wired_pin_that_gets_a_connector_is_flagged_by_erc`</sub>
- A terminal-block terminal counts as connected if either its left or right side is wired. <sub>`terminal_block_terminal_counts_connected_if_either_side_wired`</sub>
- Missing and duplicate reference designators are flagged, but relay coil + contacts legitimately share one designator. <sub>`empty_and_duplicate_references_are_flagged_but_relays_allowed`</sub>
- A plug and a socket that share one designator are one mated connector, so they raise no duplicate error, while a plug sharing a designator with an unrelated part still does. <sub>`a_plug_and_socket_may_share_a_designator`</sub>
- A pin_groups attribute that overlaps another group, or names a pin the terminal block does not have, is reported as an ERC error naming the terminal block and the bad item, instead of being silently ignored. <sub>`a_bad_pin_groups_item_is_reported_as_an_erc_error`</sub>
- A coil drawn as a device block cannot carry pin group brackets, and says so as an ERC error instead of dropping them without a word. <sub>`pin_groups_on_a_device_block_coil_are_reported_instead_of_silently_dropped`</sub>
- A note whose leader target was deleted afterwards is reported, so the drawing never keeps a leader pointing at nothing without saying so. <sub>`a_note_whose_leader_target_was_deleted_is_reported`</sub>
- Wire ends attached to nothing are flagged, including an endpoint resting mid-wire without a junction dot. <sub>`dangling_wire_end_is_flagged_including_missing_junction`</sub>
- A healthy series circuit (source, fuse, switch, lamp) raises no electrical findings. <sub>`healthy_series_circuit_has_no_elec_findings`</sub>
- A load cut off from the power source (broken wire or open path) is reported as unreachable. <sub>`load_cut_off_from_source_is_unreachable`</sub>
- A load current exceeding the wire's ampacity is an error, and exceeding the fuse rating is a warning. <sub>`overloaded_wire_and_fuse_are_flagged`</sub>
- With ngspice, a user symbol with the fuse role is checked like the built-in fuse: a simulated current above its rating_a is a fuse warning. <sub>`a_user_fuse_is_checked_in_the_simulation`</sub>
- A total voltage drop from the source to the load and back above 3 % of the supply voltage is flagged; short wires pass. <sub>`excessive_voltage_drop_is_flagged`</sub>
- A load without a current_a attribute is excluded from current checks and reported as an Info note. <sub>`load_without_current_attr_gets_info_and_no_current_checks`</sub>
- With ngspice installed, electrical findings carry solver-measured values and no approximate-mode note appears. <sub>`simulation_mode_reports_measured_values_when_ngspice_installed`</sub>
- Without a solver result, checks fall back to a graph approximation and say so with an Info note. <sub>`fallback_mode_emits_approximate_info`</sub>
- Two different net labels on one net (a short between potentials) is an error. <sub>`conflicting_net_labels_on_one_net_are_an_error`</sub>
- A ground mark (a symbol whose definition carries a net name) without a reference designator is not flagged, while an ordinary symbol without one still is. <sub>`a_ground_mark_needs_no_reference_designator`</sub>
- Ground marks that happen to share a reference designator are not reported as duplicates, because a mark is not a part. <sub>`ground_marks_sharing_a_reference_are_not_duplicates`</sub>
- A symbol whose net name is only blanks is an ordinary symbol, so a missing reference designator is still reported. <sub>`a_blank_net_name_still_needs_a_reference_designator`</sub>
- A power rail with a blank value (or only spaces) gets one erc.empty_net_name warning; with a value it gets none. <sub>`a_power_rail_without_a_value_is_warned`</sub>
- Power rails need no reference designator and may share one: they are marks, not parts. <sub>`power_rails_need_no_reference_and_may_share_one`</sub>
- Several connector contacts of one designator are not duplicates, a contact with no designator is still reported, and a contact sharing a designator with an ordinary part is a duplicate. <sub>`connector_contacts_share_one_designator`</sub>
- Two contacts of one connector with the same pole on different nets are an error that names both contacts, because J7:2 would then mean two different places. <sub>`the_same_pole_on_two_nets_is_reported`</sub>
- The same pole drawn twice on one net is the same contact shown twice, so it is not reported. <sub>`the_same_pole_twice_on_one_net_is_allowed`</sub>
- Contacts of one connector with different poles on different nets are fine, and so is the same pole of two different connectors. <sub>`different_poles_or_different_connectors_are_not_reported`</sub>
- A wire joining a ground mark (net name GND) to a net label with a different name is reported as a label conflict. <sub>`a_ground_mark_and_a_different_label_on_one_net_conflict`</sub>
- A wire joining two marks with different net names (GND and PE) is reported as a label conflict. <sub>`two_marks_with_different_net_names_on_one_net_conflict`</sub>
- A ground mark and a net label of the same name on one net are not a conflict. <sub>`a_ground_mark_and_a_same_named_label_do_not_conflict`</sub>
- A net label that sits on a wire vertex, in the middle of a wire, or on a symbol pin is properly attached and is not reported. <sub>`a_net_label_on_a_wire_or_a_pin_is_not_reported`</sub>
- A net label placed even half a millimetre off a wire is reported as a warning naming the label, because it silently fails to join the net. <sub>`a_net_label_that_floats_off_the_wire_is_reported`</sub>
- A net label within the 0.01 mm connection tolerance still counts as attached, so ordinary rounding never triggers the warning. <sub>`a_net_label_within_the_connection_tolerance_is_still_attached`</sub>
- A single-sheet label conflict is reported exactly once when the whole project is verified. <sub>`project_verification_reports_a_single_sheet_label_conflict_once`</sub>
- Nets joined across sheets by a shared label name are checked as one net, so a conflict spanning two sheets is reported once with all offending labels. <sub>`project_verification_merges_label_conflicts_across_sheets`</sub>
- A net continued onto another sheet with the same label name is not a conflict. <sub>`project_verification_accepts_a_net_continued_onto_another_sheet`</sub>
- A multi-pole breaker conducts pole by pole, so a load fed from an unwired pole is still reported as unreachable from the source. <sub>`multipole_breaker_does_not_connect_its_poles_to_each_other`</sub>
- A panel-layout sheet is not checked against the schematic rules: it carries no wiring, so nothing there counts as an unconnected pin or a dangling wire. <sub>`a_panel_sheet_is_not_checked_against_the_schematic_rules`</sub>
- A part placed on the panel whose reference designator is nowhere on the schematic is reported as a warning, and the whole-project check reports it together with the schematic findings. <sub>`an_orphan_footprint_is_reported_by_the_project_check`</sub>
- Two USB ports joined by one wire have no unconnected pin and no other ERC finding. <sub>`a_wired_usb_link_has_no_erc_findings`</sub>
- On a port net the label USB_MIC and a dotted label USB_MIC.VBUS on a tapped wire are one name, not a label conflict. <sub>`a_dotted_label_is_not_a_label_conflict`</sub>
- The same pole of one connector drawn on two sheets on two different nets is reported once by the project check, and it names both contacts. <sub>`the_same_pole_on_two_sheets_on_different_nets_is_reported`</sub>
- The same pole on two sheets is fine when a net label joins the two wires into one net, because it is one contact drawn twice. <sub>`the_same_pole_on_two_sheets_on_one_net_is_allowed`</sub>
- A repeated pole on one sheet is reported once by the project check, not once by the sheet check and again by the project check. <sub>`a_repeated_pole_on_one_sheet_is_reported_once_by_the_project_check`</sub>
- Views of one reference on one sheet are one part, so the duplicate reference check stays quiet. <sub>`views_of_one_reference_on_one_sheet_are_not_duplicates`</sub>
- A view that shares its reference with an ordinary symbol is still a duplicate. <sub>`a_view_and_a_plain_symbol_of_one_reference_are_duplicates`</sub>
- A view on one sheet and an ordinary symbol of the same reference on another sheet are one duplicate, reported once by the project check with both entities. <sub>`a_view_and_a_plain_symbol_on_two_sheets_are_one_duplicate`</sub>
- A PLC module placed on a drawing and the same module on its generated I/O drawing share one reference without a duplicate report. <sub>`a_placed_plc_module_and_its_io_drawing_are_not_duplicates`</sub>
- An input module and an output module that use one reference are a duplicate. <sub>`an_input_and_an_output_plc_module_of_one_reference_are_a_duplicate`</sub>
- A PLC module and an ordinary symbol that use one reference are a duplicate. <sub>`a_plc_module_and_a_plain_symbol_of_one_reference_are_a_duplicate`</sub>
- When one sheet already holds a view and an ordinary symbol of one reference, a further view on another sheet does not add a second report. <sub>`a_mixed_reference_is_reported_once_even_across_sheets`</sub>
- Views of one reference spread over several sheets, with no ordinary symbol of that reference, are not a duplicate. <sub>`views_on_several_sheets_are_not_duplicates`</sub>
- Two plain blocks of one reference (not views) are still duplicates. <sub>`two_plain_blocks_of_one_reference_are_still_duplicates`</sub>
- The same pin shown by two views on one sheet is an error that names both views. <sub>`a_pin_shown_by_two_views_on_one_sheet_is_reported`</sub>
- The same pin shown by views on two different sheets is an error too. <sub>`a_pin_shown_by_two_views_on_two_sheets_is_reported`</sub>
- Views that show different pins of one reference, or the same pin key under two different references, are not reported. <sub>`views_with_different_pins_or_different_references_are_not_reported`</sub>
- Views of one reference that carry two different part numbers are reported as a warning that names both views. <sub>`views_that_disagree_on_the_part_number_are_reported`</sub>
- A view with a blank part number does not disagree with one that has it, and equal part numbers agree. <sub>`a_blank_part_number_does_not_disagree`</sub>
- When ngspice ends normally but returns only part of the result, a warning says the calculation failed. <sub>`a_partial_solution_is_reported_as_a_failed_calculation`</sub>
- When ngspice stops with an error, a warning says the calculation failed and gives the reason. <sub>`a_solver_error_is_reported_with_its_reason`</sub>
- When the calculation fails, currents are still checked by the approximate method. <sub>`a_failed_calculation_still_checks_by_approximation`</sub>
- Without ngspice the check says that it used the approximate method, and reports that no calculation ran. <sub>`without_a_solver_the_report_says_it_did_not_run`</sub>
- A solved circuit is marked as solved and states the assumptions of the calculation. <sub>`a_solved_circuit_states_the_assumptions`</sub>
- A sheet with a load but no power source says that current and voltage were not calculated. <sub>`a_load_without_a_source_is_not_evaluated`</sub>
- A sheet with neither a load nor a power source gets no note about the calculation. <sub>`a_sheet_without_load_and_source_has_no_calculation_note`</sub>
- A power source that is placed but not wired yet is calculated without a failure warning. <sub>`an_unwired_source_is_not_a_failed_calculation`</sub>
- The reason of a failed calculation is the fatal error line of ngspice, not a follow-on message. <sub>`the_fatal_error_line_is_the_reason`</sub>
- A 14 sq wire carrying about 60 A is within its allowable current. <sub>`a_14_sq_wire_at_60_a_is_not_an_error`</sub>
- A 14 sq wire carrying about 90 A is an error that states the conditions of the allowable current. <sub>`a_14_sq_wire_at_90_a_is_an_error_with_the_conditions`</sub>
- A wire outside the allowable current table is only noted as not judged. <sub>`a_wire_outside_the_table_is_noted_as_unchecked`</sub>
- The assumptions of the calculation include the conditions of the allowable current. <sub>`the_assumptions_include_the_allowable_current_conditions`</sub>
- A load entered as 500mA draws 0.5 A. <sub>`a_load_in_milliamperes_draws_half_an_ampere`</sub>
- A fuse valued "3P 20A" is judged against 20 A. <sub>`a_fuse_with_a_pole_count_is_judged_against_its_current`</sub>
- A fuse whose value is a part number is reported by name and is not judged. <sub>`a_fuse_with_a_part_number_is_reported_as_unreadable`</sub>
- A load current that is not a number is reported with the device name. <sub>`an_unreadable_load_current_is_reported`</sub>
- A battery whose value is a part number is an error, and the circuit is not calculated with a guessed voltage. <sub>`an_unreadable_source_voltage_is_not_guessed`</sub>
- Without a readable source voltage the allowable current is still judged from the entered load currents. <sub>`the_allowable_current_is_judged_without_a_source_voltage`</sub>
- A load whose value holds two currents is an error and is not also reported as having no current. <sub>`a_load_with_two_currents_in_its_value_is_an_error`</sub>
- A failure of the solver is told apart from a circuit that could not be built. <sub>`a_solver_failure_has_its_own_cause`</sub>
- Loads on either side of a changeover contact count as reachable from the source. <sub>`loads_on_both_sides_of_a_changeover_are_reachable`</sub>
- A wire that is overloaded only when the changeover contact is operated is reported once, and the common wire is not charged with both sides at once. <sub>`each_side_of_a_changeover_is_checked_separately`</sub>
- A finding that does not depend on the changeover position is listed only once. <sub>`a_finding_common_to_both_sides_is_listed_once`</sub>
- When only the second calculation of a changeover contact fails, the sheet is still reported as a failed calculation. <sub>`a_failure_on_either_side_of_a_changeover_is_a_failed_calculation`</sub>
- A changeover contact that selects between the two source terminals does not short the source. <sub>`a_changeover_between_the_source_terminals_is_not_a_short`</sub>
- A switch whose conducting pins are set in the symbol passes power to the load behind it. <sub>`a_switch_with_explicit_pins_reaches_its_load`</sub>
- Verification takes a make pushbutton as closed, so a thin wire to the load behind it is still reported. <sub>`a_load_behind_a_make_pushbutton_is_still_checked`</sub>
- The assumptions of a verification say that switches and contacts are calculated closed and changeover contacts on both sides. <sub>`the_verification_assumptions_state_closed_contacts`</sub>
- A load fed from another sheet through net labels is checked as part of one circuit. <sub>`a_load_fed_from_another_sheet_is_reachable_in_the_project_check`</sub>
- A thin wire on a sheet fed from another sheet is reported on the sheet that holds the wire. <sub>`a_finding_of_the_project_check_belongs_to_the_sheet_of_the_wire`</sub>
- Checking a sheet without a source on its own calculates nothing and says so. <sub>`a_sheet_without_a_source_is_not_judged_on_its_own`</sub>
- On one sheet, a load between net labels that are not fed there is not reported, but a load on unlabelled dead-end wires is. <sub>`a_labelled_load_is_left_to_the_project_check`</sub>
- A user power supply symbol with the source role feeds its load, so the load is not reported as unreachable. <sub>`a_role_source_feeds_its_load`</sub>
- A project with one schematic sheet has the same electrical findings as that sheet checked on its own. <sub>`a_one_sheet_project_matches_the_sheet_check`</sub>
- A tidy-up variant copy of a sheet is not added to the circuit of the project check. <sub>`a_variant_copy_does_not_double_the_load`</sub>
- The project report tells whether the circuit was solved and which assumptions were used. <sub>`the_project_report_has_the_solve_status_and_assumptions`</sub>
- Five series wires that each stay under 3 % are reported once for the load, with the total of the whole way there and back. <sub>`the_voltage_drop_is_summed_from_source_to_load_and_back`</sub>
- Without a circuit calculation the voltage drop is the same and is marked as approximate. <sub>`the_approximate_voltage_drop_matches_the_solved_one`</sub>
- A total voltage drop under 3 % is not reported. <sub>`a_small_total_drop_is_not_reported`</sub>
- The wire back to the source counts as much as the wire to the load. <sub>`the_return_wire_counts_in_the_voltage_drop`</sub>
- Current-carrying wires with no length are listed, because their voltage drop cannot be calculated. <sub>`wires_without_a_length_are_listed`</sub>
- A load that no current reaches because the way back is broken gets no voltage drop finding. <sub>`a_load_without_current_has_no_voltage_drop`</sub>
- A switch whose conducting pins cannot be decided is reported as left out of the calculation. <sub>`a_device_left_out_of_the_calculation_is_reported`</sub>
- Separate circuits with their own batteries on different sheets are calculated together without a failure. <sub>`separate_circuits_on_two_sheets_are_solved_together`</sub>
- A sheet whose only supply is a converter fed from another sheet is calculated from the converter output. <sub>`a_sheet_fed_only_by_a_converter_is_calculated`</sub>
- The same reference designator used once on each of two sheets is an error that names both sheets. <sub>`a_reference_used_on_two_sheets_is_a_duplicate`</sub>
- A reference repeated on one sheet and used again on another is reported once by the project check. <sub>`a_duplicate_is_reported_once_by_the_project_check`</sub>
- Two relay coils with one reference on one sheet are an error. <sub>`two_coils_of_one_reference_are_a_duplicate`</sub>
- Two relay coils with one reference on different sheets are an error too. <sub>`two_coils_on_two_sheets_are_a_duplicate`</sub>
- One coil and two contacts of one reference spread over sheets are one relay, so nothing is reported. <sub>`a_coil_and_its_contacts_on_other_sheets_are_allowed`</sub>
- Contacts of one reference on two sheets without a coil are not a duplicate. <sub>`contacts_without_a_coil_are_not_duplicates`</sub>
- A resistor that shares its reference with a relay contact on another sheet is a duplicate. <sub>`a_resistor_sharing_a_relay_reference_is_a_duplicate`</sub>
- A tidy-up variant sheet is a copy of its source sheet, so its references are not counted again. <sub>`a_variant_copy_does_not_count_as_a_duplicate`</sub>
- A plug and socket, or connector contacts, may share one reference across sheets. <sub>`mate_halves_and_contacts_may_share_a_reference_across_sheets`</sub>
- One wire number on two unconnected wires is an error that names both wires. <sub>`one_wire_number_on_two_nets_is_an_error`</sub>
- The same number on two wires of one net is normal and is not reported. <sub>`one_wire_number_on_one_net_is_allowed`</sub>
- Wires on two sheets joined by the same net label may carry the same number. <sub>`one_number_on_a_labelled_net_across_sheets_is_allowed`</sub>
- The same number on unconnected wires of two sheets is one error in the project check. <sub>`one_number_on_unconnected_nets_of_two_sheets_is_an_error`</sub>
- One net whose wires carry two different numbers is a warning that lists them. <sub>`two_numbers_on_one_net_are_a_warning`</sub>
- Different numbers on two sheets of one labelled net are one warning in the project check. <sub>`two_numbers_on_a_net_across_sheets_are_a_warning`</sub>
- Wires without a number (empty or blank) give no wire number findings. <sub>`unnumbered_wires_give_no_wire_number_findings`</sub>
- Wire number problems inside one sheet are reported once by the project check. <sub>`wire_number_findings_are_reported_once_by_the_project_check`</sub>
- A wire drawn straight across a resistor pin is warned, naming the reference and the pin. <sub>`a_wire_passing_over_a_pin_is_warned`</sub>
- A junction on the pin shows that the connection is intended, so nothing is warned. <sub>`a_junction_on_the_pin_allows_the_wire`</sub>
- A wire that ends on a pin is a normal connection and is not warned. <sub>`a_wire_ending_on_a_pin_is_not_warned`</sub>
- A wire that turns a corner exactly on a pin is warned. <sub>`a_wire_corner_on_a_pin_is_warned`</sub>
- A connector contact is meant to sit on a wire, so it is not warned. <sub>`a_connector_contact_on_a_wire_is_not_warned`</sub>
- A load that draws no current in any calculated contact position is listed as not judged. <sub>`a_load_that_is_never_energized_is_listed`</sub>
- A load that is energized on one side of a changeover contact only is not listed as carrying no current. <sub>`a_load_energized_on_one_side_is_not_listed`</sub>
- A load that is already reported as unreachable is not listed again as carrying no current. <sub>`an_unreachable_load_is_reported_only_once`</sub>
- On one sheet, a load between net labels that are fed elsewhere is not listed as carrying no current. <sub>`a_load_fed_from_elsewhere_is_not_listed_on_one_sheet`</sub>
- A load fed by two batteries in series has no single supply to compare with, and the check says so. <sub>`a_load_on_two_batteries_in_series_is_listed`</sub>
- Forty labelled loads on one supply get no voltage drop finding, because net labels add no resistance. <sub>`labels_alone_cause_no_voltage_drop_finding`</sub>
- A 24 V sheet and a 12 V sheet checked together each use their own lamp current. <sub>`sheets_with_different_voltages_use_their_own_load_current`</sub>
- A user symbol with the fuse role passes power to the load behind it and is judged against its rating, also without a circuit calculation. <sub>`a_user_fuse_is_checked_on_both_paths`</sub>
- A changeover contact with all three pins named does not pass power from the break side to the make side. <sub>`a_named_changeover_does_not_feed_across_its_fixed_contacts`</sub>
- Current-carrying wires whose size is not entered are listed as not judged. <sub>`wires_without_a_size_are_listed`</sub>
- When a wire is overloaded in both positions of a changeover contact, the larger current is shown. <sub>`the_larger_overload_of_the_two_positions_is_shown`</sub>
- When the only source has a wrong pin in its simulation setting, the check names the device instead of only saying that there is no source. <sub>`a_source_with_a_missing_pin_is_reported`</sub>
- Tidy-up variant sheets add no notes about the calculation to the project check, but their real findings stay. <sub>`variant_sheets_add_no_calculation_notes`</sub>
- A load without a current is described as not entered, the same word the assumptions use. <sub>`a_missing_current_is_called_not_entered`</sub>
- A circuit drawn on two sheets that are joined by net labels gets the same electrical findings as the circuit drawn on one sheet. <sub>`two_joined_sheets_give_the_findings_of_one_sheet`</sub>
- A supply with net labels and power marks placed directly on its terminals feeds a load on another sheet. <sub>`a_supply_labelled_on_its_terminals_feeds_another_sheet`</sub>
- Joining the nets of each sheet by name gives the same nets as one drawing that holds all sheets, also for ports and for terminals without wires. <sub>`joined_nets_match_the_nets_of_one_drawing`</sub>
- The time to check a project of 30 sheets with 300 wires each is printed (run by hand, not part of the normal tests). <sub>`the_time_to_check_a_large_project_is_printed`</sub>
- A forward and reverse circuit is calculated one contactor at a time, so no false overcurrent is reported. <sub>`a_reversing_circuit_reports_no_false_overcurrent`</sub>
- A note says that the contacts that never close together were calculated separately, and the assumptions say the same. <sub>`a_reversing_circuit_says_it_was_calculated_separately`</sub>
- A short circuit that exists with nothing operated is still reported as an overcurrent. <sub>`a_short_at_rest_is_still_an_overcurrent`</sub>
- Three contactors of which only one may close at a time are calculated without a false overcurrent. <sub>`three_exclusive_contactors_are_calculated_separately`</sub>
- A wire joined to the wrong side behind a main switch is a real short, so the overcurrent is reported. <sub>`a_short_behind_a_main_switch_is_an_overcurrent`</sub>
- A single make contact of a relay across the supply shorts it when the relay acts, so the overcurrent is reported. <sub>`a_single_relay_contact_across_the_supply_is_an_overcurrent`</sub>
- Two make contacts of the same relay in series close together, so they are a short too. <sub>`two_contacts_of_one_relay_across_the_supply_are_an_overcurrent`</sub>
- A switch and a push button are worked by hand and may close together, so a short through both is reported. <sub>`a_switch_and_a_push_button_across_the_supply_are_an_overcurrent`</sub>
- Two break contacts of different relays behind a switch are both closed at rest, so the switch shorts the supply. <sub>`break_contacts_behind_a_switch_are_an_overcurrent`</sub>
- A make and a break contact of one relay in series never close together, so no overcurrent is reported. <sub>`a_make_and_a_break_contact_of_one_relay_are_not_a_short`</sub>
- A real short next to a forward and reverse circuit is still reported as an overcurrent. <sub>`a_real_short_beside_a_reversing_circuit_is_an_overcurrent`</sub>
- An H-bridge behind a main switch and a fuse is split by its relays, and the main switch stays closed throughout. <sub>`an_h_bridge_behind_a_main_switch_keeps_the_switch_closed`</sub>
- Three or five reversing motors behind two switches always report a thin forward feed, whatever order the parts were placed in. <sub>`a_thin_forward_feed_of_reversing_motors_is_always_reported`</sub>
- With more reversing motors than can be calculated, a warning and the assumptions name the contactors that were left out. <sub>`contactors_left_out_of_the_calculation_are_named`</sub>
- When the contacts that short the supply cannot be told apart, a warning says everything was calculated closed. <sub>`contacts_without_a_reference_are_reported_as_undecided`</sub>
- A sheet whose contacts never short the supply gets no note and is checked as before. <sub>`a_sheet_without_a_contact_short_has_no_note`</sub>
- The project check also separates a forward and reverse circuit drawn on two sheets joined by net labels. <sub>`a_reversing_circuit_on_two_sheets_is_calculated_separately`</sub>
- A lamp that gives its power and voltage only in the value is included in the current calculation. <sub>`a_load_current_is_read_from_the_value`</sub>
- A power written without a voltage gives no current: the load is reported as not entered and no wire is blamed. <sub>`a_power_without_a_voltage_is_not_a_current`</sub>
- A relay coil without a known current is told to enter its power and voltage, because amperes in its value are contact ratings. <sub>`a_coil_without_a_current_is_told_to_enter_its_power`</sub>
- A load with neither a current attribute nor a current in the value is told how to enter one. <sub>`a_load_without_any_current_is_told_how_to_enter_it`</sub>
- A lamp fed through a terminal jumper is connected to the supply and carries current. <sub>`a_lamp_behind_a_terminal_jumper_is_fed`</sub>
- A lamp fed only through a run cable is connected to the supply and carries current. <sub>`a_lamp_behind_a_run_cable_is_fed`</sub>
- A core with its own size is checked against that size, not against the size of the cable. <sub>`a_thin_core_is_checked_by_its_own_size`</sub>
- A cable core above the allowable current of its size is an error that names the cable and the core. <sub>`an_overloaded_cable_core_is_an_error`</sub>
- A cable core outside the allowable current table, or without a size, is reported as not judged. <sub>`a_cable_core_without_a_usable_size_is_unchecked`</sub>
- The voltage drop includes the resistance of a run cable that has a length. <sub>`a_long_run_cable_causes_a_voltage_drop`</sub>
- Wires joined by a terminal jumper may carry the same wire number, on one sheet and in the project check. <sub>`jumpered_wires_may_share_a_number`</sub>
- Different numbers on wires joined by a terminal jumper are a warning, because they are one net. <sub>`jumpered_wires_with_two_numbers_are_a_warning`</sub>
- When ngspice is missing, the reason for not calculating is that there is no solver. <sub>`a_missing_solver_is_its_own_cause`</sub>
- Without a power source the reason is that there is no source, even when ngspice is also missing. <sub>`a_missing_source_is_its_own_cause`</sub>
- A panel layout sheet, or a project without schematic sheets, is outside the calculation. <sub>`a_panel_is_not_applicable_to_the_calculation`</sub>
- The calculation state is written for the screen with its cause in words a program can read. <sub>`the_state_is_written_with_its_cause`</sub>
- A panel sheet at 1:5 carries a board larger than the paper without an outside-paper warning. <sub>`a_scaled_panel_sheet_is_not_reported_outside_the_paper`</sub>
- The outside-paper check of a panel sheet at 1:5 starts at five times the paper size, and the message gives that size. <sub>`a_scaled_panel_sheet_reports_only_what_leaves_the_scaled_paper`</sub>
- A sheet that is not connected to the unreadable supply is calculated as usual, and the result says which circuit was not. <sub>`a_sheet_without_the_unreadable_supply_is_still_calculated`</sub>
- On one sheet, a circuit apart from the unreadable supply is calculated too. <sub>`a_separate_circuit_on_the_same_sheet_is_still_calculated`</sub>
- A 0 V wire shared with the circuit of the unreadable supply is judged with the currents of both circuits. <sub>`a_shared_return_wire_counts_the_uncalculated_current`</sub>
- A supply valued AC100V/DC24V or AC100-240V/DC24V 5A is calculated at 24 V, and one with only a part number is not calculated. <sub>`a_supply_with_an_ac_input_and_a_dc_output_is_calculated`</sub>
- A fuse without any rating is listed as not judged instead of being passed over. <sub>`a_fuse_without_a_rating_is_not_judged`</sub>
- A converter without an output voltage does not stop the calculation of the rest, and its missing input current is told. <sub>`a_converter_without_an_output_voltage_is_told_with_its_input_current`</sub>
- The circuit behind a power supply is judged at its output voltage when its input comes from an AC supply or a supply whose value cannot be read. <sub>`a_circuit_behind_a_power_supply_on_an_uncalculated_supply_is_judged`</sub>
- When every supply is AC, the sheet calculation alone names the supply and each load, the project calculates by formula, and neither passes, with and without the solver. <sub>`only_ac_supplies_is_never_a_pass`</sub>
- A load on an AC battery beside a DC circuit is told as not judged because of the AC supply, not because of its contacts. <sub>`a_load_on_an_ac_battery_is_named_with_the_reason`</sub>
- An AC battery is told as not judged, and the DC circuit beside it is judged as usual, not as partly calculated. <sub>`an_ac_battery_is_not_reported_as_unreadable`</sub>
- An AC coil with a DC voltage across it is told as not judged instead of being judged by its pickup voltage. <sub>`an_ac_coil_on_direct_current_is_not_judged`</sub>
- A load on an AC supply is calculated by formula and is never told as a load that no contact state energizes. <sub>`a_load_on_an_ac_supply_is_not_called_unenergized`</sub>
- Every drawing and electrical check code is counted once, so the number shown in the result matches the checks. <sub>`every_check_code_is_counted_once`</sub>
- The report tells how many kinds of checks were made, with more drawing checks for the whole project than for one sheet. <sub>`the_report_counts_the_checks`</sub>
- A project with panel sheets only counts the panel checks, and one panel sheet alone counts none. <sub>`a_panel_only_project_counts_the_panel_checks`</sub>

### voltage_drop_tests

- A load over the limit is listed with its supply and load voltage, and verification warns about the same load with the same drop. <sub>`a_load_over_the_limit_matches_the_verification`</sub>
- A load within the limit is listed too, and verification does not warn about it. <sub>`a_load_within_the_limit_is_listed_without_a_warning`</sub>
- The requested load has its sections from the supply to the load and back, and they add up to the drop. <sub>`the_requested_load_lists_the_sections_in_order`</sub>
- A wire without a length on the way leaves the load unjudged, unless the known lengths already exceed the limit. <sub>`a_wire_without_a_length_leaves_the_load_unjudged_unless_already_over`</sub>
- A load whose current is unknown is listed as not judged. <sub>`a_load_without_a_current_is_not_judged`</sub>
- A load that no supply reaches is not listed. <sub>`a_load_without_a_supply_is_not_listed`</sub>
- The attributes of a study case change the current used for the drop. <sub>`a_case_override_changes_the_drop`</sub>
- Single phase alternating current adds both ways by the formula, with the same value verification uses. <sub>`an_alternating_load_adds_both_ways_and_matches_the_verification`</sub>

### wire_legend

- A run-cable breakout wire is counted under its core's colour and the cable's gauge, so it adds no blank row. <sub>`a_breakout_wire_adds_no_blank_row`</sub>
- The netlist of a sheet is the same before and after a legend block is placed on it: the block carries no electrical meaning. <sub>`a_legend_block_does_not_appear_in_the_netlist`</sub>
- Placing a legend block raises no verification diagnostic of its own, and leaves the sheet's other diagnostics untouched. <sub>`a_legend_block_raises_no_verification_diagnostic`</sub>
- The BOM is the same before and after a legend block is placed: it is not a component and it adds no wire length. <sub>`a_legend_block_does_not_change_the_bom`</sub>
- The wire list is the same before and after a legend block is placed: the block is not a conductor. <sub>`a_legend_block_does_not_change_the_wire_list`</sub>
- A sheet with no wires at all still gets a header-only legend block (no data rows). <sub>`an_empty_sheet_has_only_the_header_row`</sub>
- Wires that share the same colour, gauge and resolved part number collapse into one row whose length is the sum of theirs. <sub>`wires_of_the_same_colour_gauge_and_part_number_are_summed_into_one_row`</sub>
- The same colour written in English and in Japanese is one stock item, so it makes a single row whose length is the sum of both. <sub>`a_colour_written_in_english_and_in_japanese_makes_one_row`</sub>
- The colour printed in the legend is the same name the wire's own annotation prints on the sheet. <sub>`the_legend_prints_the_same_colour_name_as_the_wire_annotation`</sub>
- Rows are sorted by colour, then by gauge within the same colour. <sub>`rows_are_sorted_by_colour_then_gauge`</sub>
- Lengths that cannot be added up exactly in binary floating point still print as a short decimal, never as a long string of digits. <sub>`a_summed_length_is_rounded_instead_of_showing_floating_point_noise`</sub>
- A wire whose colour and gauge are not in the wire-part table shows a blank part number, instead of an invented one. <sub>`an_unresolved_part_number_shows_as_blank`</sub>

### Wire numbering

- Marking a wire number as fixed, changing it without mentioning the mark, and unmarking it each do only what they say, and undo restores each step. <sub>`the_fixed_mark_is_set_kept_cleared_and_undone`</sub>
- Clearing a wire number also removes its fixed mark, and undo brings both back. <sub>`clearing_a_wire_number_removes_the_fixed_mark`</sub>
- Marking a wire that has no wire number as fixed is refused and nothing on the drawing changes. <sub>`fixing_a_wire_without_a_number_is_refused`</sub>
- A wire number marked as fixed survives a full renumber and is not given to any other net. <sub>`a_marked_number_survives_renumbering_and_is_not_reused`</sub>
- A number passed as fixed to the renumber command is kept for that one run and not given to any other net. <sub>`a_number_passed_to_the_command_is_kept_and_not_reused`</sub>
- Two nets that both carry the fixed mark with the same number both keep it. <sub>`two_marked_nets_with_the_same_number_both_keep_it`</sub>
- An unmarked net that shares its number with a marked one gets a new number when renumbering, even when it comes first on the drawing. <sub>`renumber_changes_an_unmarked_duplicate_of_a_marked_number`</sub>
- Top-up numbering never changes a written number, so an unmarked net keeps the number it shares with a marked one. <sub>`append_keeps_an_unmarked_duplicate_of_a_marked_number`</sub>
- Renumbering the whole project gives a new number to an unmarked net that shares its number with a marked net on another sheet, whichever sheet comes first. Top-up numbering leaves both as they are. <sub>`an_unmarked_duplicate_of_a_number_marked_on_another_sheet_changes_only_when_renumbering`</sub>
- Wires on two sheets joined by the same net label keep the number they share, even when it is fixed on one of the sheets. <sub>`a_number_shared_through_a_net_label_stays_on_both_sheets`</sub>
- An unnumbered wire newly joined to a fixed net takes the fixed number and the mark in both numbering modes, and undo removes both. <sub>`an_unnumbered_wire_joined_to_a_marked_net_takes_the_number_and_the_mark`</sub>
- A wire that has another number when it is joined to a fixed net takes the fixed number and the mark only when renumbering. Top-up numbering leaves its number alone. <sub>`a_numbered_wire_joined_to_a_marked_net_changes_only_when_renumbering`</sub>
- When a jumper joins wires numbered 5 and 6 and the 6 is fixed, top-up numbering gives an unnumbered wire on that side the number 6 and the mark, and undo removes both. <sub>`append_marks_a_wire_that_takes_a_marked_number_in_a_net_with_two_numbers`</sub>
- When a jumper joins two fixed numbers, renumbering keeps both and gives neither of them to another net. <sub>`renumber_keeps_two_marked_numbers_of_a_jumpered_net`</sub>
- The preview shows exactly what renumbering one sheet would write, including numbers reserved by other sheets and by fixed marks. <sub>`preview_matches_the_command_for_one_sheet`</sub>
- The renumber command accepts the fixed list as plain JSON and works without it. <sub>`the_renumber_command_reads_the_fixed_list_from_json`</sub>
- Append mode numbers only the nets that have no number yet, leaving already numbered nets untouched. <sub>`append_numbers_only_unnumbered_nets`</sub>
- New numbers never collide with numbers that are already used on the drawing. <sub>`append_skips_numbers_already_in_use`</sub>
- Renumber mode throws away every numeric wire number and assigns fresh consecutive numbers from the start value. <sub>`renumber_reassigns_every_numeric_wire_number`</sub>
- A full renumber also replaces a typed number that is not plain digits (for example "24V_1"). <sub>`renumber_replaces_a_typed_number_that_is_not_digits`</sub>
- A net named by an ordinary signal label is numbered like any other net, and a net named by a supply label is not. <sub>`a_signal_label_does_not_stop_numbering_and_a_supply_label_does`</sub>
- All wires of one net receive the very same wire number, even when they were drawn as separate segments. <sub>`every_wire_of_a_net_gets_the_same_number`</sub>
- Undo after an automatic renumbering restores every previous wire number, including wires that had none. <sub>`undo_restores_previous_wire_numbers`</sub>
- Numbering runs top to bottom, and left to right within the same height, so the same drawing always yields the same numbers. <sub>`numbering_order_is_top_to_bottom_then_left_to_right`</sub>
- Numbering can start from any number, for example 100 for a second panel. <sub>`numbering_starts_at_the_given_start_number`</sub>
- Without a sheet id every sheet of the project is numbered in sheet order with numbers unique across the whole project. <sub>`numbering_without_a_sheet_covers_the_whole_project`</sub>
- A single wire number can be edited directly, and undo puts the previous value back. <sub>`set_wire_numbers_edits_one_wire_and_is_undoable`</sub>
- The renumber command is plain JSON ({"type":"renumber_wires","mode":"append","start":1}), so AI agents and the CLI can send it. <sub>`renumber_command_is_plain_json`</sub>
- Renumbering wires on a sheet with a connector-to-connector single-line cable numbers the drawn wires 1, 2 with no gap left by the cable's wire-less core nets. <sub>`core_only_nets_take_no_wire_number`</sub>
- A wire between two USB ports carries four contact nets but gets one wire number, and the next wire gets the next number. <sub>`a_usb_wire_between_two_ports_gets_one_wire_number`</sub>
- Terminals joined by a jumper are one net, so automatic numbering gives the wires on both of them the same number. <sub>`jumpered_terminals_get_one_wire_number`</sub>
- When two separate nets carry the same number (for example after a net was cut in two), append mode leaves both as they are. <sub>`append_keeps_a_duplicate_number_on_two_nets`</sub>
- In renumber mode, a number listed as fixed that is found on two separate nets stays on both. <sub>`renumber_keeps_a_duplicate_fixed_number_on_both_nets`</sub>
- The same hand-written name on two separate nets is left as it is. <sub>`a_hand_written_name_on_two_nets_is_left_alone`</sub>
- The renumber preview lists a hand-typed number as changing when it is not on the fixed list. <sub>`preview_lists_a_number_that_is_not_fixed`</sub>
- A fixed number stays on its wire and is not given to any other net. <sub>`a_fixed_number_is_kept_and_not_reused`</sub>
- Previewing a renumber does not change the drawing. <sub>`preview_changes_nothing`</sub>
- Applying the previewed changes writes exactly the numbers the preview showed. <sub>`applying_the_preview_writes_the_previewed_numbers`</sub>
- With no fixed numbers the preview gives the same result as actually renumbering. <sub>`preview_without_fixed_numbers_matches_renumbering`</sub>
- Numbering the whole project leaves the wires on a layout-comparison copy sheet untouched. <sub>`numbering_the_project_skips_layout_comparison_copies`</sub>
- In append mode, a net numbered 5 keeps its number even when another net on the sheet is labelled 5; the labelled net gets the next free number. <sub>`append_keeps_a_number_that_is_the_label_of_another_net`</sub>
- In append mode, wires numbered 5 and 6 keep their own numbers even when a jumper joins them into one net. <sub>`append_keeps_both_numbers_of_a_jumpered_net`</sub>
- In a net with two numbers, an unnumbered wire gets the number of the wires it is directly connected to, not across the jumper. <sub>`append_gives_a_wire_the_number_of_its_own_side_of_a_jumper`</sub>
- An unnumbered wire whose own side of the jumper has no number stays unnumbered when the net has two numbers. <sub>`append_leaves_a_wire_empty_when_its_side_has_no_number`</sub>
- In append mode, wires numbered 5 and 6 that meet at a junction keep their numbers, and an unnumbered wire touching both stays empty. <sub>`append_leaves_an_ambiguous_wire_at_a_junction_empty`</sub>
- In append mode, a number printed on a wire of a labelled net is not given to another net. <sub>`append_does_not_reuse_a_number_printed_on_a_labelled_net`</sub>
- Renumber mode gives all wires of a jumpered net one new number, even when they carried 5 and 6. <sub>`renumber_gives_a_jumpered_net_one_new_number`</sub>
- Undo after an append numbering of a net with two numbers puts every wire back as it was. <sub>`undo_restores_a_net_with_two_numbers`</sub>
- The append preview lists only the wire that gets a number, never a wire that already has one. <sub>`append_preview_never_lists_a_numbered_wire`</sub>
- The list of conflicts names each sheet and the numbers that meet in one net. <sub>`conflicting_numbers_are_listed_per_sheet`</sub>
- A drawing whose nets each carry one number has no conflicts to report. <sub>`a_clean_drawing_has_no_conflicts`</sub>
- Asking for the conflicts of a sheet that does not exist gives an empty list. <sub>`conflicts_of_an_unknown_sheet_are_empty`</sub>
- Previewing one sheet skips the numbers used on the other sheets. <sub>`preview_of_one_sheet_skips_numbers_used_on_other_sheets`</sub>
- Applying the preview of one sheet gives the same drawing as actually numbering that sheet. <sub>`preview_of_one_sheet_matches_numbering_that_sheet`</sub>
- Previewing a sheet does not avoid the numbers on its own layout-comparison copy, which is the same circuit. <sub>`preview_of_one_sheet_ignores_its_own_layout_copy`</sub>
- Previewing a sheet that does not exist gives an empty list. <sub>`preview_of_an_unknown_sheet_is_empty`</sub>

### wire_note

- A wire that has a gauge, a colour and a cut length is annotated "0.75sq 白 0.4m" on the drawing. <sub>`note_shows_gauge_colour_and_length`</sub>
- A missing attribute is simply left out of the note, so a wire without a length reads "0.75sq 白". <sub>`note_omits_missing_attributes`</sub>
- A plain black wire with no gauge and no length gets no note, because black is the default colour and "黒" on every line only clutters the sheet; a black wire with a gauge or length still names its colour. <sub>`a_plain_black_wire_gets_no_note`</sub>
- Reports print the twelve standard colours by their Japanese names and every other stored text unchanged. <sub>`reports_print_the_standard_colours_in_japanese`</sub>
- A wire with no gauge, no colour and no length gets no note at all instead of an empty one. <sub>`wire_without_attributes_has_no_note`</sub>
- Colour names are matched ignoring capitals and surrounding space: a known colour prints its display name, and one the drawing does not know prints as typed but lower-cased. <sub>`colour_names_are_matched_ignoring_capitals_and_space`</sub>
- The note of a horizontal wire sits below the wire, on the opposite side from its wire number. <sub>`horizontal_wire_note_sits_below_the_wire`</sub>
- The note of a vertical wire sits to the right of the wire, on the opposite side from its wire number. <sub>`vertical_wire_note_sits_right_of_the_wire`</sub>
- Every wire gets its own note, unlike the wire number which is drawn once per net. <sub>`each_wire_gets_its_own_note`</sub>
- A sheet that has no annotation text height set keeps the 2.0mm notes it has always had. <sub>`a_sheet_without_a_setting_keeps_the_default_note_height`</sub>
- Setting the sheet's annotation text height to 1.4mm draws the wire notes at exactly that height. <sub>`the_sheet_setting_is_the_wire_note_height`</sub>
- Smaller annotation text also moves the note closer to its wire, so a row of wires 5mm apart stays readable. <sub>`smaller_annotation_text_moves_the_note_closer_to_the_wire`</sub>
- On a bent wire the note is placed on the longest straight run, where there is room to read it. <sub>`note_is_placed_on_the_longest_straight_run`</sub>

### Wire part numbers (colour + gauge table)

- A wire's part number is looked up in the project's wire-part table by its colour and gauge. <sub>`a_wire_takes_its_part_number_from_the_colour_and_gauge_table`</sub>
- A colour and gauge combination that is not in the table leaves the part number empty; no number is invented. <sub>`an_unregistered_combination_stays_empty`</sub>
- A part number written on the wire itself wins over the table, so a hand-picked part is never overwritten. <sub>`a_part_number_written_on_the_wire_wins_over_the_table`</sub>
- The lookup ignores surrounding spaces and upper/lower case in the colour name. <sub>`the_lookup_ignores_spaces_and_letter_case_in_the_colour`</sub>
- The English colour name on a wire and the Japanese colour name in the table mean the same wire, so a table written in Japanese serves a drawing drawn with English colour tokens. <sub>`the_english_and_japanese_names_of_a_colour_mean_the_same_wire`</sub>
- A wire with no colour or no gauge is not looked up at all. <sub>`a_wire_without_a_colour_or_a_gauge_is_not_looked_up`</sub>
- When the table has two rows for the same colour and gauge, the row written first wins. <sub>`the_first_row_wins_when_the_table_has_duplicates`</sub>
- The wire-part table round trips through CSV: colour, gauge, part number and note come back unchanged. <sub>`the_wire_part_table_round_trips_through_csv`</sub>
- A CSV without a header row is read as data, and the note column may be left out. <sub>`a_csv_without_a_header_row_and_without_the_note_column_is_read`</sub>
- A malformed CSV (wrong number of columns, a non-numeric gauge, or an empty part number) is refused and no row is taken. <sub>`a_malformed_csv_is_refused`</sub>
- Importing a CSV replaces the whole table through the command engine, and one undo brings the previous table back. <sub>`importing_a_csv_replaces_the_table_and_undo_restores_it`</sub>
- A CSV that cannot be read leaves the table exactly as it was. <sub>`a_csv_that_cannot_be_read_leaves_the_table_unchanged`</sub>
- A wire part CSV saved by Excel with a byte-order mark at the start is read the same as one without it. <sub>`a_csv_starting_with_a_byte_order_mark_is_read_like_any_other`</sub>
- A list of rows that is not yet part of a project is written with the same CSV columns as the project's table. <sub>`rows_that_are_not_in_a_project_are_written_as_the_same_csv`</sub>

### xref

- A zone address combines the row letter (top to bottom) with the column number (left to right), e.g. "B3". <sub>`zone_address_combines_row_letter_and_column_number`</sub>
- Points outside the drawing frame are rounded to the nearest zone instead of producing an invalid address. <sub>`zone_address_clamps_points_outside_the_frame`</sub>
- Net labels with the same name on different sheets are merged into a single project-wide net. <sub>`same_named_labels_merge_into_one_project_net`</sub>
- Nets with different label names stay separate across sheets. <sub>`differently_named_labels_stay_separate_nets`</sub>
- Ground marks (symbols carrying a net name) on two different sheets join into one project-wide net of that name. <sub>`ground_marks_on_two_sheets_merge_into_one_project_net`</sub>
- A ground mark on one sheet joins a plain net label of the same name on another sheet. <sub>`a_ground_mark_joins_a_same_named_label_on_another_sheet`</sub>
- Power rail marks with the same value on two sheets join into one project net named by the value, and a rail also joins a same-named label on another sheet; a different value stays apart. <sub>`power_rails_join_across_sheets_by_value`</sub>
- The cross-reference of a label is the address "/sheet.zone" of the same-named label on another sheet. <sub>`cross_reference_address_uses_slash_sheet_dot_zone`</sub>
- A label on the destination sheet points back to the source sheet, so both sides show the counterpart. <sub>`cross_reference_is_shown_on_both_sides`</sub>
- When the same net continues onto several sheets, every counterpart address is listed. <sub>`multiple_counterparts_are_all_listed`</sub>
- The label's own sheet is never listed as a counterpart, even when the same name appears twice on it. <sub>`own_sheet_is_excluded_from_counterparts`</sub>
- A label with no counterpart on another sheet shows no cross-reference at all. <sub>`label_without_counterpart_shows_nothing`</sub>
- The per-sheet cross-reference table maps each label entity to the text drawn beside it. <sub>`sheet_cross_reference_table_maps_labels_to_text`</sub>
- The cross-reference text sits to the right of the label text, on the same baseline. <sub>`cross_reference_text_sits_right_of_the_label`</sub>
- A smaller annotation text height moves the cross-reference closer to the label, keeping the gap in proportion. <sub>`cross_reference_follows_the_annotation_text_height`</sub>
- The cross-reference table has one row per project-wide net, listing the sheets it spans and the drawing addresses of its labels. <sub>`cross_reference_table_lists_one_row_per_net_with_its_sites`</sub>
- The columns of the cross-reference table are net / wire number / connected pins / sheets / sites. <sub>`cross_reference_table_columns_are_net_wire_pins_sheets_sites`</sub>
- A designator drawn on two different sheets gets a mutual cross-reference: each instance shows the other sheet's address. <sub>`a_designator_on_two_sheets_cross_references_each_other`</sub>
- A designator drawn on a single sheet only has no cross-reference at all. <sub>`a_designator_on_a_single_sheet_has_no_cross_reference`</sub>
- A relay coil and the contact it drives are skipped by the device cross-reference, because the coil⇔contact cross-reference already writes where each of them is. <sub>`a_relay_coil_and_its_contact_are_skipped_by_the_device_cross_reference`</sub>
- A coil with no contacts anywhere gets nothing from the coil⇔contact cross-reference, so a designator carried only by such coils still gets the ordinary device cross-reference. <sub>`a_contactless_coil_on_two_sheets_still_gets_a_device_cross_reference`</sub>
- The per-sheet device cross-reference table maps each symbol entity to the text drawn beside it. <sub>`sheet_device_cross_reference_table_maps_symbols_to_text`</sub>
- A designator on three sheets lists every other sheet's address, in sheet order, on one line. <sub>`a_designator_on_three_sheets_lists_every_other_sheet`</sub>
- The device cross-reference text sits to the right of the symbol outline, on the same row as the designator label. <sub>`device_cross_reference_text_sits_right_of_the_outline`</sub>
- A designator label wider than its symbol pushes the device cross-reference further right, so the two never overlap. <sub>`device_cross_reference_clears_a_designator_label_wider_than_the_symbol`</sub>
- A port net labelled USB_MIC on two sheets merges contact by contact across the sheets, never across contacts, and a dotted label USB_MIC.D+ on a third wire joins only D+. <sub>`port_nets_merge_contact_by_contact_across_sheets`</sub>
- Two plain wires labelled J7.2 on two sheets join into one project net, also when a third sheet has a port labelled J7 that has no contact 2. <sub>`a_dotted_label_joins_across_sheets_when_the_prefix_port_has_no_such_contact`</sub>
- In the sheet-name style a tagged label's text is the names of the other sheets with the same label: one name, two joined by a middle dot, three or more as the first two plus the "other" mark. <sub>`sheet_name_destinations_list_up_to_two_then_other`</sub>
- A tagged label whose name is on no other sheet has no destination at all, so the flag shows the name only. <sub>`a_tag_with_no_other_sheet_has_no_destination`</sub>
- A sheet carrying the label twice is named once, and a blank sheet name falls back to its number. <sub>`a_sheet_is_named_once_and_a_blank_name_uses_its_number`</sub>
- The label's own tag_dest replaces the automatic destination in both styles, even when no other sheet has the name; a blank one means automatic. <sub>`tag_dest_replaces_the_automatic_destination`</sub>
- Untagged labels keep the zone address in both styles, and a tag_dest on an untagged label is ignored. <sub>`untagged_labels_keep_the_zone_address`</sub>
- The zone style never lists sheet names and gives measuring code no automatic destinations; the sheet-name style gives them by label name. <sub>`automatic_destinations_for_measuring_follow_the_style`</sub>
- A sheet set to no cross-references shows no address beside any of its labels, even when other sheets carry the same label name. <sub>`a_sheet_without_cross_references_shows_no_label_address`</sub>
- On a sheet without cross-references a tagged label still shows the destination written in its own tag_dest, but never an automatic one. <sub>`no_cross_references_keeps_only_a_labels_own_destination`</sub>
- Hiding cross-references on one sheet leaves the other sheets as they were: they still list that sheet's labels as destinations. <sub>`hiding_cross_references_on_one_sheet_leaves_the_others_alone`</sub>
- A sheet without cross-references gives no address to a designator that also sits on another sheet, while the other sheet still shows its address. <sub>`a_sheet_without_cross_references_shows_no_device_address`</sub>
- Views of one reference on two sheets print no location text for each other, because they are one part drawn in pieces, not a repeated designator. <sub>`views_show_no_location_text`</sub>
- The project netlist lists the pins of all views under the one shared reference, and nets joined by a label across sheets stay one net. <sub>`the_project_netlist_joins_the_pins_of_all_views_under_one_reference`</sub>
- The netlist of the whole project does not include a layout-comparison copy sheet. <sub>`the_project_netlist_skips_layout_comparison_copies`</sub>
- A label on a copy sheet is not listed as a second place of the same label. <sub>`label_places_skip_layout_comparison_copies`</sub>
- A copy sheet shows the same cross-references as its original, and never points back to the original. <sub>`a_copy_sheet_shows_the_cross_references_of_its_original`</sub>
- The cross-reference table writes a renumbered terminal with its new number. <sub>`the_cross_reference_table_uses_renumbered_terminal_numbers`</sub>
- Pins and wire numbers in the cross-reference table are listed in number order (R2 before R10, 2 before 10). <sub>`the_cross_reference_table_lists_pins_and_numbers_in_number_order`</sub>
- Places of one label are listed by zone column number, so column 2 comes before column 10. <sub>`label_places_are_ordered_by_zone_number`</sub>
- Places of one label inside the same zone are listed from top to bottom, then from left to right, whatever internal ids they have. <sub>`label_places_in_one_zone_are_ordered_by_position`</sub>
- Places of one device are ordered in the same way: by zone column number, then by position. <sub>`device_places_are_ordered_by_zone_number_and_position`</sub>
- In the project netlist, the label places of one net are also listed by zone column number, even when the net carries several label names. <sub>`net_places_are_ordered_by_zone_number_across_label_names`</sub>
- On a panel sheet at 1:5 the zone of a point is taken on the paper, not in real millimetres. <sub>`zones_follow_the_scale_of_a_panel_sheet`</sub>

### arrange

- Overlapping spans merge into one band and separate spans stay apart, in order. <sub>`overlapping_spans_merge_into_bands`</sub>
- No spans give no bands. <sub>`an_empty_sheet_gives_no_bands`</sub>
- A gap narrower than the channel widens to at least the channel, in 2.5 mm steps. <sub>`narrow_gaps_widen_to_the_channel`</sub>
- A gap wider than the maximum shrinks, but never below the maximum. <sub>`wide_gaps_shrink_to_the_maximum`</sub>
- The warp moves points inside a band with the band and stretches the gaps between bands, keeping order. <sub>`the_warp_is_monotone_and_follows_bands`</sub>
- Nearly equal keys line up on the lower median; distant keys stay put. <sub>`nearly_aligned_keys_snap_to_the_median`</sub>
- A power mark wired only to one part becomes that part's satellite and moves with it. <sub>`a_mark_wired_to_one_part_is_its_satellite`</sub>
- A label wired to pins of two different parts is its own unit. <sub>`a_label_between_two_symbols_is_its_own_unit`</sub>
- A note within 3 mm of a part moves with it; a note far away belongs to no unit. <sub>`nearby_notes_join_their_part`</sub>
- Out-of-range options are refused with a message naming the field. <sub>`bad_options_are_refused`</sub>
- Two parts squeezed 3 mm apart are pushed to at least the channel width and stay wired the same way. <sub>`squeezed_parts_get_a_channel_and_keep_their_wiring`</sub>
- Arranging parts keeps the fixed wire number mark of a net, whichever of its old wires carried the mark. <sub>`an_arranged_net_keeps_its_fixed_mark`</sub>
- When a net is joined by labels instead of wires, its short wires keep the fixed mark of the number they carry, and never fix another number. <sub>`label_stubs_keep_the_fixed_mark_of_their_number`</sub>
- Parts keep their left-to-right and top-to-bottom order. <sub>`order_is_kept_in_both_directions`</sub>
- Parts in one column whose origins differ by 2.5 mm end on the same x. <sub>`nearly_aligned_parts_line_up`</sub>
- Parts whose pins coincide move as one unit. <sub>`parts_joined_pin_to_pin_move_as_one_unit`</sub>
- A power mark, a tag label and a nearby note move together with their part. <sub>`satellites_move_with_their_part`</sub>
- An enclosure rectangle around two parts stretches with the gap between them. <sub>`an_enclosure_stretches_with_its_contents`</sub>
- When the arranged drawing would not fit in the frame, nothing is planned and the reason gives the size. <sub>`a_drawing_that_would_not_fit_is_refused`</sub>
- A cluster that cannot be routed is connected by labels with a fresh name, and pins still share the same nets. <sub>`an_unroutable_cluster_is_joined_by_labels`</sub>
- Fallback names skip names already used in the project, so unrelated nets never join. <sub>`fallback_names_never_join_unrelated_nets`</sub>
- A sheet with a cable is refused and nothing is planned. <sub>`a_sheet_with_a_cable_is_refused`</sub>
- A wire stub with a free end on one part moves with that part unchanged in shape. <sub>`a_free_stub_moves_with_its_part`</sub>
- A sheet with only wires and notes changes nothing. <sub>`a_sheet_without_symbols_changes_nothing`</sub>
- Parts off the 2.5 mm grid move in 2.5 mm steps, keep their offset and stay connected. <sub>`off_grid_symbols_keep_their_offset_and_stay_connected`</sub>
- Arranging an already arranged sheet moves nothing more. <sub>`arranging_twice_does_not_move_more`</sub>
- A net label sitting on a pin that also has a wire stays on that pin when the part moves, so the net keeps its name. <sub>`a_label_on_a_wired_pin_moves_with_the_part`</sub>
- A ground mark placed directly on a pin, with no wire, moves with the part and keeps naming the net. <sub>`a_ground_mark_on_a_pin_moves_with_the_part`</sub>
- A net label on a pin with no wire at all moves with the part. <sub>`a_label_on_a_bare_pin_moves_with_the_part`</sub>
- An unroutable cluster holding two labels with different names is refused, naming the net, and nothing is planned. <sub>`an_unroutable_cluster_with_two_label_names_is_refused`</sub>
- A routable cluster holding two labels with different names is refused as well, before any routing. <sub>`a_routable_cluster_with_two_label_names_is_refused`</sub>
- Two parts that each have their own ground mark keep their marks as satellites, although both marks name the same net. <sub>`ground_marks_of_two_parts_are_each_a_satellite`</sub>
- Tag labels with the same name on two parts are each a satellite of their own part. <sub>`same_named_tags_on_two_parts_are_each_a_satellite`</sub>
- A cluster whose ends do not move keeps its old wire untouched, even when the router could not draw it again. <sub>`an_unmoved_cluster_keeps_its_wire`</sub>
- The self-check refuses a result in which a net lost the name its label gave it, although the pins still share the net. <sub>`the_self_check_refuses_a_lost_net_name`</sub>
- The self-check ignores only the fresh ARR names the plan made; any other new name on a net is refused. <sub>`the_self_check_ignores_only_fresh_names`</sub>
- The self-check refuses a result in which a label that sat on a pin no longer does. <sub>`the_self_check_refuses_a_label_moved_off_its_pin`</sub>
- A label stub that touches a wire of another net is refused; the same stub standing free passes. <sub>`a_label_stub_touching_another_wire_is_refused`</sub>
- The title block area follows the template's corner: top-left puts it in the top-left corner of the frame, with its own width and height. <sub>`the_title_block_area_follows_the_template_corner`</sub>
- Revision rows drawn above the title block are part of the area to avoid. <sub>`the_title_block_area_includes_the_revision_rows`</sub>
- On generated sheets with off-grid pins, marks and labels, every arrange either keeps which pins share a net and the names of every net, or refuses. <sub>`generated_sheets_keep_connections_and_names_or_refuse`</sub>
- Two unrelated unroutable clusters get two different fresh names, so the labels never join them into one net. <sub>`two_unroutable_clusters_get_different_names`</sub>
- A cluster that is joined by labels takes the name of its own label, and the old label is replaced. <sub>`the_fallback_uses_the_cluster_label_name`</sub>
- A cluster that is joined by labels and holds a ground mark takes the mark's net name, and the mark stays on the drawing. <sub>`the_fallback_uses_a_net_name_symbol`</sub>
- An alignment move that would make two units overlap where they did not before is skipped. <sub>`an_alignment_that_would_overlap_is_skipped`</sub>
- When the layout with the normal maximum gap does not fit, the gaps are reduced towards the channel width and the arrange succeeds. <sub>`a_tight_frame_reduces_the_gaps_and_fits`</sub>
- A layout that would run into the title block is refused when the drawing kept out of it before. <sub>`a_layout_into_the_title_block_is_refused`</sub>
- A wire that a note points at, or that is linked to FreeCAD, makes the arrange refuse and name the net. <sub>`pointed_wires_are_refused`</sub>
- Wires of one cluster whose lengths come from different sources make the arrange refuse. <sub>`mixed_length_sources_are_refused`</sub>
- Alignment groups never span more than the alignment distance, so a chain of nearby keys is split instead of moving far. <sub>`alignment_groups_do_not_chain`</sub>
- An alignment whose 2.5 mm rounding would swap the order of two parts is not done. <sub>`alignment_never_swaps_order`</sub>
- New labels made for a cluster copy the rotation and attributes of the label they replace. <sub>`new_labels_copy_the_old_label_style`</sub>
- A label that a note points at is not deleted when its cluster is joined by labels, and the net keeps its name. <sub>`a_label_pointed_at_by_a_note_is_kept`</sub>
- Stretching a wire maps every point through the column warp, so the bends move with their column. <sub>`stretching_a_wire_maps_every_point_through_the_warp`</sub>
- When a terminal moves sideways, the end goes to the terminal and the next point follows so the wire keeps its right angles. <sub>`stretching_moves_the_neighbour_point_to_keep_right_angles`</sub>
- A straight two-point wire whose end would turn diagonal gets a jog in the middle. <sub>`a_two_point_wire_that_would_turn_diagonal_gets_a_jog`</sub>
- A stretched wire that would cross another wire is refused, so the cluster falls back to labels. <sub>`stretching_is_refused_when_it_would_cross_another_wire`</sub>
- A stretched wire that would run over a pin or label of someone else is refused. <sub>`stretching_is_refused_when_it_would_touch_a_pin_or_label`</sub>
- A stretched wire may not cross the outline of another part, but may pass its own terminal parts. <sub>`stretching_does_not_cross_other_symbols_except_its_own`</sub>
- A cluster the router cannot draw keeps its old wire shape (stretched) and is listed in `kept_shape`, not joined by labels. <sub>`an_unroutable_cluster_keeps_its_wire_shape`</sub>
- A circle of radius 1 mm or less is a connection dot; bigger circles and other shapes are not. <sub>`only_small_circles_are_dot_shapes`</sub>
- A point counts as being on a wire anywhere along it, including its ends, and not beside it. <sub>`on_any_wire_follows_the_wire`</sub>
- A small circle that sat on a wire is removed when the redrawn wire no longer passes through it. <sub>`a_dot_left_off_the_redrawn_wire_is_removed`</sub>
- A small circle that still lies on the wire after the plan stays. <sub>`a_dot_still_on_the_wire_stays`</sub>
- A small circle that was never on a wire is left alone. <sub>`a_dot_that_was_not_on_a_wire_is_left_alone`</sub>
- A cluster with no label of its own, on a net that carries a label on another cluster, is joined by that label's name and never by a fresh ARR name. <sub>`the_fallback_uses_the_net_wide_label`</sub>
- A ground mark that is wired into a cluster joined by labels is never deleted, and it takes part under its own name. <sub>`a_ground_mark_in_a_label_joined_cluster_is_never_deleted`</sub>
- A ground mark wired only to one part stays on the sheet together with its wire, and both move with the part. <sub>`a_ground_mark_wired_to_a_part_stays_with_its_wire`</sub>
- A wire that joins a mark pin straight to a pin of the same unit is kept, and neither end gets a stub. <sub>`a_wire_between_a_mark_and_a_pin_of_its_unit_is_kept`</sub>
- The kept wire is copied with the movement of the unit that owns its ends. <sub>`a_kept_wire_is_copied_with_its_unit_movement`</sub>
- Two boxes that already overlap (or sit within 0.5 mm) must not move relative to each other. <sub>`units_that_already_overlap_keep_their_relative_position`</sub>
- Bounds within 0.5 mm count as overlapping: moving to 0.4 mm apart is refused, 0.6 mm apart is allowed. <sub>`closing_within_half_a_millimetre_counts_as_overlap`</sub>
- With nothing in the way, the short wire goes straight out of the pin 2.5 mm and ends in a label with the chosen name. <sub>`a_free_pin_gets_a_straight_stub_of_2_5_mm`</sub>
- When a wire stands in the way of every straight stub, the stub bends away and stays clear of it. <sub>`a_blocked_pin_gets_a_bent_or_led_stub_that_stays_clear`</sub>
- When every candidate comes within the comfortable distance of something, the first one that still does not touch it is used. <sub>`a_crowded_pin_takes_the_first_stub_that_does_not_touch`</sub>
- A plain label on a west-facing pin keeps its text off its own part: the stub grows until the text sits beside it. <sub>`a_plain_label_on_a_west_pin_keeps_its_text_off_its_own_part`</sub>
- Fallback labels on two pins 2.5 mm apart do not print their texts on top of each other. <sub>`labels_on_neighbouring_pins_do_not_overlap_their_texts`</sub>
- A tagged template on a west-going stub gets the tag whose body points away from the pin. <sub>`a_tagged_label_on_a_west_stub_gets_its_body_away_from_the_pin`</sub>
- When no stub leaves room for the text, the stub is the one chosen without the text check, and it still starts at the pin. <sub>`a_boxed_in_pin_keeps_the_stub_chosen_without_the_text_check`</sub>
- A stub lengthened to give its label text room never runs through another part's outline to get there. <sub>`a_stub_lengthened_for_its_text_does_not_run_through_another_part`</sub>
- A stub lengthened to give its label text room stays inside the drawing frame, so arranging is not refused for leaving it. <sub>`a_stub_lengthened_for_its_text_stays_inside_the_frame`</sub>
- A stub placed first is avoided by the next one, because its wire and end are added to the lists the next stub avoids. <sub>`a_placed_stub_is_avoided_by_the_next`</sub>
- A single-unit cluster (every terminal in one part) is detected as such. <sub>`single_unit_detects_clusters_inside_one_unit`</sub>
- A wire between a part and its own ground mark moves with the part in its old shape and is not redrawn. <sub>`a_wire_inside_one_unit_moves_rigidly_with_it`</sub>
- The self-check names the pins whose sharing changed, as reference.pin, for what was before and what is after. <sub>`the_self_check_names_the_pins_whose_net_changed`</sub>
- A pin of a part without a reference is named by the first characters of its id. <sub>`a_pin_without_a_reference_is_named_by_its_id`</sub>
- The stub check names what the stub touched: another wire, a label, a junction or a pin of a part. <sub>`the_stub_check_names_a_touched_label_and_pin`</sub>
- The stub check names a junction on the stub as "ジャンクション". <sub>`the_stub_check_names_a_touched_junction`</sub>
- When a label leaves the pin it sat on and lands on another pin, the message names the separated and the new contact. <sub>`the_self_check_names_separated_and_new_pin_contacts`</sub>
- Nets that can be routed are still routed when another cluster fails: the failed one gets its label stubs and the rest is routed around them. <sub>`routing_goes_on_around_the_stubs_of_failed_clusters`</sub>
- A stretch that would leave a branch wire hanging off the moved segment (a T-joint coming loose) is refused, so the cluster falls back to labels. <sub>`stretching_is_refused_when_a_t_joint_would_come_loose`</sub>
- A stretch that would leave a pin in the middle of a segment off the wire is refused. <sub>`stretching_is_refused_when_a_mid_segment_terminal_would_come_off`</sub>
- A stretch that would leave a junction dot off the moved segment is refused. <sub>`stretching_is_refused_when_a_junction_would_come_off`</sub>
- A branch that starts at a bend, and the junction there, follow the bend when it moves, so the cluster stays connected. <sub>`a_branch_at_a_bend_follows_the_bend`</sub>
- An unroutable cluster whose stretched wire would leave a moved mid-wire pin behind is joined by labels, and the arrange is not refused. <sub>`a_stretch_that_would_drop_a_mid_wire_pin_falls_back_to_labels`</sub>
- A route drawn in the same round as a new label stub, and crossed by it, is drawn again in the next round around the stub; routes the stub does not touch are kept as they are. <sub>`a_route_crossed_by_a_new_stub_is_routed_again_next_round`</sub>
- The self-check refuses a plan that deletes a part, even one without pins. <sub>`the_self_check_refuses_a_deleted_part`</sub>
- Port-contact names such as "BUS.VBUS" are never borrowed as a fallback label name, because no label with that text is on the sheet. <sub>`contact_net_names_are_not_borrowed_for_labels`</sub>
- A kept link whose wire has no points is skipped instead of panicking. <sub>`a_kept_link_without_points_is_skipped`</sub>
- When every stub candidate would touch something, the plain 2.5 mm stub is used and the stub check then refuses it, naming the stub. <sub>`a_stub_with_no_free_candidate_is_refused_by_the_stub_check`</sub>

### draft

- Reading the source drawing for a draft also takes a pin of another sheet that only has a net label on it. <sub>`the_source_nets_include_a_pin_that_only_has_a_label`</sub>
- Rebuilds the draft fixture file; ignored by default and run by hand only. <sub>`write_the_draft_fixture`</sub>
- A blank planned name is refused. <sub>`a_blank_planned_name_is_refused`</sub>
- The same planned name twice (ignoring surrounding spaces) is refused and the message names it. <sub>`a_duplicate_planned_name_is_refused`</sub>
- The invented source drawing loads and verification finds no error in it. <sub>`the_draft_fixture_loads_and_verifies_clean`</sub>
- A unit carries only the pins whose net joins two or more pins (or is a power or ground net). <sub>`a_view_carries_only_the_pins_in_use`</sub>
- A pin on a net of one pin is left out and the reason is recorded. <sub>`a_pin_on_a_one_pin_net_is_skipped_with_a_reason`</sub>
- A pin that is on no net at all is left out too, with its own reason. <sub>`a_pin_on_no_net_is_skipped_with_a_reason`</sub>
- The pins option limits a unit to the listed pins. <sub>`the_pins_option_limits_a_view`</sub>
- A unit that has no pin to draw is dropped from the sheet, and its pins are listed as skipped. <sub>`a_unit_without_a_drawable_pin_is_dropped`</sub>
- Units get the column and the row they were listed in. <sub>`units_keep_their_column_and_row`</sub>
- A block unit is a block, and a library symbol (the resistor) stays a symbol. <sub>`a_library_symbol_stays_a_symbol`</sub>
- A net whose pins are all on the sheet is internal. <sub>`a_net_with_all_pins_on_the_sheet_is_internal`</sub>
- A net with pins on other sheets leaves the sheet. <sub>`a_net_with_pins_elsewhere_is_leaving`</sub>
- Nets listed in power_nets and ground_nets get those classes. <sub>`listed_power_and_ground_nets_get_their_class`</sub>
- Without ground_nets, every net that carries a net mark is ground, except the ones listed as power; the mark the source uses is remembered. <sub>`ground_nets_default_to_nets_with_a_mark`</sub>
- A pin that is alone on a net with a mark counts as in use, because the mark is drawn for it. <sub>`a_ground_pin_alone_on_its_net_is_in_use`</sub>
- A block whose numbered pins repeat each other's names or another pin's number (PX and PX_2 both named PX, GND and GND_2 both named GND, 1 and 2 both named COM) is valid in the source, and the draft makes a view of it that keeps every number and every name. <sub>`numbered_pins_that_share_names_are_drafted_with_their_names`</sub>
- A pin whose number equals its name is still written without a number when no other pin of the unit is named like it, so the view looks as before. <sub>`a_pin_named_like_its_number_alone_keeps_the_short_form`</sub>
- Two pins of one unit with the same key cannot be drawn as one view; the refusal names the unit and the pin. <sub>`a_real_key_collision_is_refused_naming_the_unit_and_the_pin`</sub>
- The destinations option is kept on the net it names. <sub>`a_destination_is_kept_on_its_net`</sub>
- A labelled net keeps the name of its label. <sub>`a_labelled_net_keeps_its_label_name`</sub>
- An unlabelled net is named after its first pin over the whole source net, so every sheet that shows it computes the same name. <sub>`unlabelled_net_name_is_the_same_on_every_sheet`</sub>
- Pin numbers are ordered by size, not letter by letter: U2.9 comes before U2.10, and U2 before U10. <sub>`natural_order_puts_nine_before_ten`</sub>
- A request reads from JSON with its defaults, and refuses a field it does not know. <sub>`a_request_reads_with_defaults_and_refuses_unknown_fields`</sub>
- A reference the source does not have is refused, and the message names it. <sub>`an_unknown_reference_is_refused`</sub>
- A reference listed twice is refused. <sub>`a_reference_listed_twice_is_refused`</sub>
- A blank reference in columns is refused with the column number. <sub>`a_blank_reference_is_refused`</sub>
- A library-symbol unit that the source draws with several symbols (like a relay coil and its contacts) is refused, because it cannot be placed as one symbol. <sub>`a_library_unit_drawn_by_several_symbols_is_refused`</sub>
- A pin key the unit does not have is refused. <sub>`an_unknown_pin_key_is_refused`</sub>
- A pins entry for a reference that is not in columns is refused. <sub>`a_pins_entry_for_a_reference_not_in_columns_is_refused`</sub>
- A net the source does not have is refused in power_nets, in ground_nets and in destinations, naming the option and the net. <sub>`an_unknown_net_is_refused_in_each_option`</sub>
- A net listed as both power and ground is refused. <sub>`a_net_in_both_power_and_ground_is_refused`</sub>
- A sheet name that the open project already uses is refused. <sub>`a_sheet_name_in_use_is_refused`</sub>
- A blank sheet name is refused. <sub>`a_blank_name_is_refused`</sub>
- No column, or more than eight columns, is refused. <sub>`zero_or_nine_columns_are_refused`</sub>
- A pin pitch other than 2.5 or 5.0 is refused. <sub>`a_pitch_other_than_two_values_is_refused`</sub>
- A pin that a view in the open project already shows is refused, naming the pin. <sub>`a_pin_already_shown_by_a_view_is_refused`</sub>
- A view of the same unit that shows other pins does not stop the draft. <sub>`a_view_of_other_pins_does_not_stop_the_draft`</sub>
- A library symbol that the open project already has is refused. <sub>`a_library_symbol_already_on_a_function_sheet_is_refused`</sub>
- When no unit has a pin to carry, the draft is refused. <sub>`no_carried_pin_is_refused`</sub>
- A carried pin that is a port with contacts is refused. <sub>`a_port_with_contacts_is_refused`</sub>
- A carried pin whose net runs through a cable core is refused. <sub>`a_net_through_a_cable_core_is_refused`</sub>
- A box shows only the pins the model carries, is marked as a view, and has pin text at least 2.2 mm high. <sub>`a_box_carries_only_its_pins_and_is_a_view`</sub>
- A library symbol is not turned into a box: it is placed again with its own reference, value and rotation. <sub>`a_library_symbol_is_placed_as_it_is`</sub>
- A pin whose peers on the sheet are all in columns to the left goes on the left side of its box. <sub>`a_pin_with_peers_on_the_left_goes_left`</sub>
- A pin whose peers are all in columns to the right goes on the right side of its box. <sub>`a_pin_with_peers_on_the_right_goes_right`</sub>
- With the same number of peers on both sides, the pin goes to the left. <sub>`a_tie_goes_left`</sub>
- A pin with no peer on the sheet goes to the right side only for a unit in the last column; otherwise to the left. <sub>`a_pin_with_no_peer_goes_right_only_in_the_last_column`</sub>
- Power pins are the first rows of the left side and ground pins the last rows, each group set off by one spacer row. <sub>`power_pins_come_first_and_ground_pins_last_on_the_left_side`</sub>
- A unit that has only power and ground pins on the sheet is still drawn, with the marks and nothing else. <sub>`a_unit_with_only_power_pins_is_drawn_with_marks`</sub>
- Pins are ordered so that the wires between two boxes do not cross, even when the source order is reversed. <sub>`straight_connections_do_not_cross`</sub>
- The same request always gives the same layout. <sub>`the_same_request_gives_the_same_layout`</sub>
- The power pin of each unit gets a rail mark named after the net: from the end of its stub (as long as the widest number of that side asks) a lead goes one pitch up and then away from the box, and the mark stands at its end. <sub>`each_power_pin_gets_its_own_rail_mark_named_after_the_net`</sub>
- A ground mark uses the mark symbol the model names for that net, with the net name as its value when the symbol takes it from the value. <sub>`ground_uses_the_marks_symbol_of_the_source`</sub>
- When the source has no ground mark, the library rail mark is used, pointing down, with the net name as its value. <sub>`ground_falls_back_to_the_library_mark`</sub>
- A leaving net gets one tag, on the first pin in column order; when the net is also wired on the sheet, the tag hangs 5 mm beyond that pin's stub end, and the stub ends and the tag are all ends of the wiring. <sub>`a_leaving_net_gets_one_tag_at_the_first_pin_in_column_order`</sub>
- A leaving net with one carried pin has a tag but no terminal. <sub>`a_leaving_net_with_one_pin_has_no_terminal`</sub>
- A tag on a right-side pin points outward (tag_flow = out); a tag on a left-side pin has its body on the outer side too, and no flow. <sub>`a_tag_on_a_right_side_pin_points_outward`</sub>
- The destinations option becomes the destination text of the tag. <sub>`a_destination_option_becomes_the_tags_destination`</sub>
- Tags on adjacent pins do not touch, at 5 mm and at 2.5 mm pitch. <sub>`tags_on_adjacent_pins_do_not_touch`</sub>
- A tag keeps room for the names other sheets add inside it later: its keep-out holds the flag with ten characters and with the longest sheet name of the open project. <sub>`a_tag_reserves_room_for_ten_characters_and_the_longest_sheet_name`</sub>
- The widest destination text of a set of names: one name is that name, two are joined, three or more keep the two widest and the other marker. <sub>`the_widest_destination_text_follows_the_flag_rules`</sub>
- Whatever order the sheets end up in, the text a flag prints (the first two names in sheet order, plus the other marker for three or more) is never wider than the reserved text, which joins the two widest names. <sub>`the_reserved_text_covers_every_order_the_export_can_print`</sub>
- Name-only planned sheets are possible destinations of every tag, and the own name never counts; no minimum of ten characters is kept. <sub>`name_only_entries_reserve_for_every_tag_and_the_own_name_is_left_out`</sub>
- An object entry is a destination only for the nets it carries a pin of: net A goes to one other sheet, net B to two, net C to none. <sub>`an_object_entry_is_a_destination_only_for_the_nets_it_carries`</sub>
- Object and name-only entries mix: a name-only entry joins every tag, an object entry only its own nets. <sub>`object_and_name_only_entries_mix`</sub>
- An entry that has the same name as a sheet of the open project counts through that sheet's labels, not through the plan. <sub>`an_entry_that_already_exists_counts_by_its_labels`</sub>
- On A4, a request whose planned sheets are only names is refused because every tag reserves room for all of them, while the same sheets given with their units fit: only the nets they carry reserve room. <sub>`per_tag_room_lets_a_sheet_fit_that_the_worst_case_refuses`</sub>
- The names of planned sheets with units that the source does not have, or pins that a unit does not have, are refused with the entry named. <sub>`planned_objects_with_unknown_units_or_pins_are_refused`</sub>
- A planned_sheets entry that is neither a name nor a {name, units, pins?} object (a number, an object without units, an object with an unknown field) is refused with a message that names planned_sheets and the entry's position; a list that is not a list is refused naming planned_sheets. <sub>`a_malformed_planned_entry_is_refused_naming_its_position`</sub>
- A planned sheet may be written as a string or as an object, in one list, and an object with an unknown field is refused. <sub>`planned_sheets_read_both_forms_from_json`</sub>
- With planned names the layout is wider than with none: the first column starts further right so that the widest flag fits. <sub>`planned_names_push_the_first_column_right`</sub>
- Odd but valid planned lists are accepted and give the same room every time: fifty entries, an object with no units (a destination of no tag), an object that names the sheet being drafted (left out), and an object whose name already exists with other units (counted by that sheet's labels). <sub>`odd_planned_lists_are_accepted_and_deterministic`</sub>
- A request without planned_sheets reads as an empty list and lays out exactly as one that names an empty list. <sub>`a_request_without_planned_sheets_lays_out_as_before`</sub>
- Every box origin, pin, stub end and tag lies on the 2.5 mm grid, at both pitches. <sub>`every_pin_and_origin_is_on_the_grid`</sub>
- Columns are packed from the left side of the drawing area, in the given order, with at least the minimum channel between them, and stay inside the drawing area. <sub>`columns_are_packed_from_the_left_of_the_drawing_area`</sub>
- Nothing on the new sheet enters the title block. <sub>`nothing_enters_the_title_block`</sub>
- A column taller than the drawing area is refused, and the message names the column and the excess in mm. <sub>`a_column_taller_than_the_area_is_refused_with_the_excess`</sub>
- Columns that leave no routing channel between them are refused, naming the column that does not fit and the excess in mm. <sub>`columns_that_leave_no_channel_are_refused`</sub>
- Writes the laid-out fixture sheet as SVG to the path in MADAKE_DRAFT_SVG so that it can be looked at (run with --ignored). <sub>`write_the_laid_out_sheet_as_svg`</sub>
- The internal nets of the drafted sheet are joined by wires, and the device pins of the sheet fall into exactly the groups the source has. <sub>`an_internal_net_is_wired_and_the_sheet_netlist_matches_the_source`</sub>
- A net of three pins is drawn as a tree with a junction dot where the branches meet. <sub>`a_three_pin_net_gets_a_junction`</sub>
- The drafted sheet has no wire that ends in the air and no pin that is in use but unconnected. <sub>`no_wire_is_dangling_and_no_pin_in_use_is_unconnected`</sub>
- Wires cross each other only at right angles, never run along one another, and never cross a unit's body. <sub>`wires_cross_only_at_right_angles_and_stay_off_boxes`</sub>
- When the router cannot place a net, its pins get short stubs with same-named labels, no half-drawn wire is left, and the connections stay the same. <sub>`a_net_the_router_cannot_place_is_joined_by_labels`</sub>
- The counts in the plan are the counts on the sheet. <sub>`the_plan_counts_match_the_sheet`</sub>
- Planning the same request twice gives the same sheet once the random entity ids are replaced by their order of appearance. <sub>`planning_twice_gives_the_same_sheet`</sub>
- A net that leaves the sheet keeps its tag, and the wire to the tag ends exactly on the tag's stub, so the pins and the tag are one net. <sub>`a_leaving_net_with_two_pins_is_wired_to_its_tag`</sub>
- Three planned sheets given with their units: the tag of net SIG_A reserves room for two other sheets, SIG_B for one and M1.1 for none; once all three are drafted every flag, drawn with the destination the export prints, lies inside its reserve and no tag leaves the frame. <sub>`per_net_reserves_hold_the_real_flags_of_three_drafted_sheets`</sub>
- For every order in which three planned sheets are drafted (with U2 kept on one sheet, or divided over two sheets by `pins`, and with one sheet planned by its name only), every flag the export prints fits inside the room its sheet reserved, and the check finds no tag outside the frame. <sub>`every_drafting_order_keeps_each_flag_inside_its_reserve`</sub>
- Where a leaving net is also wired, no wire runs through or along a tag flag: only the tag's own wire touches its flag, at the tag's point. At a pitch of 5 mm every other wire keeps the router clearance; at 2.5 mm, where adjacent flags are only 0.25 mm apart, no other wire touches a flag. <sub>`no_wire_runs_through_or_along_a_tag_flag`</sub>
- A tag sits at a free end: exactly one wire reaches its point, and its flag touches no other flag, no unit outline and no mark. <sub>`a_tag_hangs_at_a_free_end_clear_of_other_tags_boxes_and_marks`</sub>
- Wherever three or more wire arms meet there is a junction dot, also where the wire to the peers leaves a tag's branch at a pin's stub. <sub>`every_point_where_three_wires_meet_has_a_junction`</sub>
- When the router cannot place a leaving net, the tagged pin is joined to its tag by a straight wire and the other pins get same-named labels, so pins and tag stay one net and nothing dangles. <sub>`a_tag_stays_joined_when_the_router_gives_up`</sub>
- Room is kept for the sheet names that other sheets add inside a tag later: after a second sheet with a long name is drafted, no wire of either sheet comes near the widened flags. <sub>`wires_keep_clear_of_the_sheet_names_that_tags_show_later`</sub>
- No wire comes closer than the router clearance to the graphics or the printed name of a power or ground mark, except the mark's own stub. <sub>`wires_keep_clear_of_marks_and_their_names`</sub>
- On the finished sheet, unit origins, pins, the ends of stubs, tags and marks are on the 2.5 mm grid; only the bends of routed wires may lie on the 1.25 mm router grid. <sub>`everything_but_routed_bends_is_on_the_grid`</sub>
- No wire, tag or mark leaves the frame's inner area or enters the title block (with its revision rows), on A3 and on A4 with the default frame, and with a frame of wide margins and a large title block. <sub>`nothing_leaves_the_frame_or_enters_the_title_block`</sub>
- The router stays out of the title block rectangle that the layout hands it: a title block put over the middle of a wire that ran freely makes the wire go round it. <sub>`the_router_keeps_out_of_the_title_block_the_layout_reports`</sub>
- Without a title_block in the request, the drawing title of the new sheet is the sheet name and every other title block field is empty. <sub>`the_drawing_title_is_the_sheet_name_by_default`</sub>
- Fields given in title_block replace the defaults, the title included; fields not given keep the default. <sub>`title_block_fields_in_the_request_override_the_defaults`</sub>
- A title_block field that does not exist is refused, and the message names it. <sub>`an_unknown_title_block_field_is_refused`</sub>
- A free title block field whose name is not 1 to 32 characters of a-z, 0-9 and _ is refused, as set_title_block refuses it, and the message names title_block.fields. <sub>`a_bad_free_field_name_in_title_block_is_refused`</sub>
- With planned_sheets, the drawing number is "k/n": this sheet's place among the n planned entries (names compared without surrounding spaces, strings and objects alike); a single planned entry gives "1/1". <sub>`the_drawing_number_is_the_position_among_the_planned_sheets`</sub>
- When this sheet's name is not among the planned entries, the drawing number stays empty. <sub>`the_drawing_number_is_left_alone_when_the_sheet_is_not_planned`</sub>
- A drawing number given in title_block wins over the planned position, and so does an empty one. <sub>`a_drawing_number_in_the_request_is_not_replaced_by_the_planned_position`</sub>
- The picture of a drafted sheet prints the sheet name inside the title block area of the frame. <sub>`the_drawn_sheet_prints_its_name_inside_the_title_block`</sub>
- A sheet name too long for the item name cell is printed smaller so that it still ends inside the title block; a short name keeps the normal text size. <sub>`a_long_sheet_name_is_shrunk_to_fit_the_title_block`</sub>
- A drafted sheet draws exactly like the golden file (entity ids replaced by their order of appearance). Set MADAKE_UPDATE_DRAFT_GOLDEN=1 to rewrite the file. <sub>`a_drafted_sheet_renders_like_the_golden_file`</sub>

### draft_channel_tests

- A single net takes the leftmost position, the first track. <sub>`a_single_net_takes_the_first_track`</sub>
- Two nets whose trunk spans, each widened by 5 mm, do not overlap share one track. <sub>`nets_with_distant_spans_share_one_track`</sub>
- Spans that are exactly 10 mm apart (the widened spans only touch) may share a track; spans closer than that may not. <sub>`spans_closer_than_ten_millimetres_do_not_share_a_track`</sub>
- Of all positions the one with the fewest crossings wins: the second net goes left of the first, where nothing crosses, not right of it, where two wires would. <sub>`the_position_with_the_fewest_crossings_wins`</sub>
- Nested spans need no crossing: the net with the widest span takes the outer track, and every drop reaches its trunk without crossing another. <sub>`nested_spans_are_assigned_without_a_crossing`</sub>
- Two terminals at the same height on the two sides are one straight wire and need no track. <sub>`two_terminals_at_one_height_need_no_track`</sub>
- The result does not depend on the order the nets are given in, and planning the same nets twice gives the same result. <sub>`the_assignment_does_not_depend_on_the_input_order`</sub>
- A net that would have to touch an earlier net whatever its position is left out, so the grid router takes it. <sub>`a_net_that_would_short_at_every_position_is_left_unplaced`</sub>
- A drop that would run through the end of another net's stub is a short, so the net is not valid; without that stub it is. <sub>`a_drop_through_a_foreign_stub_end_is_refused`</sub>
- A drop that runs through a fixed junction dot, or crosses a tag's branch, is refused; crossing the middle of a foreign wire at a right angle is not. <sub>`a_junction_or_a_tag_branch_on_the_way_is_refused_but_a_plain_crossing_is_not`</sub>
- A net whose wire would touch another accepted net's wire at a vertex or along a line is refused, while a right-angle crossing is fine. <sub>`a_wire_touching_an_accepted_net_is_refused`</sub>
- The geometry of a net with three drops is one trunk, one wire per drop, and a junction at every trunk point where three or more ends meet. <sub>`a_trunk_with_three_drops_has_a_junction_at_the_middle_drop_only`</sub>
- Two stacked units with three nets between them get three vertical trunks on three different tracks and no jog: every wire of the sheet is a straight line of two points. <sub>`three_nets_between_stacked_units_get_three_trunks_and_no_jog`</sub>
- The tracks are 2.5 mm apart, on the 2.5 mm grid, and at least 5 mm from the column extents on both sides. <sub>`tracks_are_on_the_grid_and_keep_their_distance_from_the_columns`</sub>
- Every vertex of a channel wire is on the 2.5 mm grid. <sub>`every_vertex_of_a_channel_wire_is_on_the_grid`</sub>
- A net of five pins on five units in two adjacent columns is drawn as one trunk with five drops and a junction at each drop where three ends meet; nothing else is drawn in the channel. <sub>`a_net_over_five_units_in_two_columns_is_one_trunk_with_five_drops`</sub>
- Five pins of one net on three units (two units with two pins each, which form bars) are drawn with one trunk and three drops. <sub>`bars_count_as_one_terminal_each`</sub>
- Two terminals at the same height on the two sides are one straight horizontal wire from stub end to stub end, with no trunk and no junction. <sub>`terminals_at_one_height_are_one_straight_wire`</sub>
- A net that reaches two columns over, whose row is taken by another net's drop in the channel, finds no free position there: the grid router draws it and the connections stay right. <sub>`a_net_reaching_two_columns_over_whose_row_is_taken_goes_to_the_grid_router`</sub>
- A leaving net with two groups gets its tag on the trunk even in a 20 mm channel with the default room for other sheets' names (the flag may lie over an empty part of the next column); a leaving net with only one group on the sheet has no wire and keeps its tag at the stub end. <sub>`a_tag_in_a_narrow_channel_moves_to_the_trunk_and_a_single_group_keeps_its_stub_tag`</sub>
- The channel is 10 mm plus 2.5 mm per track and at least 20 mm wide, so the tracks always fit. <sub>`the_channel_width_follows_the_track_count`</sub>
- Planning the same request twice gives the same wires once the random ids are left out. <sub>`planning_twice_gives_the_same_channel_wires`</sub>
- A net whose channel wire is blocked (here by a keep-out area over its trunk) is handed to the grid router, which still joins it, and the connections stay the same. <sub>`a_blocked_channel_net_is_taken_by_the_grid_router`</sub>
- On the core, bars and stacked fixtures, at both pitches, the drafted sheet carries the connections of the source, and no wire touches a tag flag, a mark, a text box or a box. <sub>`drafted_fixtures_keep_the_connections_and_wires_off_everything`</sub>
- On 200 random sources (fixed seeds), every drafted sheet carries the connections of the source, no wire touches a tag flag, and every channel track lies inside its channel, at least 5 mm from the columns, on the grid; the same request planned twice gives the same wires. <sub>`random_sources_keep_the_connections_and_every_track_inside_its_channel`</sub>
- A channel net whose drop would come too close to a tag added later for a net the grid router cannot place is handed to the grid router: it no longer runs on its track, it is still wired, no wire touches a flag, and the connections stay the same. <sub>`a_channel_net_near_a_later_fallback_tag_is_handed_to_the_grid_router`</sub>
- Forty nested nets in one channel get forty tracks, none left out, in well under a second, and a net of thirty terminals is one trunk with a junction at each of its 28 inner drops. <sub>`forty_nets_and_thirty_terminals_are_assigned_quickly`</sub>
- Opening many new tracks between the same two tracks keeps them apart: the tracks never collapse onto one position, so a net never shorts with or is refused because of a track it does not touch. <sub>`many_tracks_opened_in_one_gap_stay_apart`</sub>
- Odd requests do not panic: one column, one unit, a unit with only a jumper, and a sheet whose every net leaves it have no channel and still plan. <sub>`odd_requests_plan_without_a_channel`</sub>

### draft_check

- When the caller names every sheet it will draft, the left tag of the first column keeps room for the names the later sheets add, and no flag leaves the frame. <sub>`planned_sheets_keep_every_tag_inside_the_frame`</sub>
- Without the names of the later sheets, the flag of the same left tag grows past the left edge of the frame and the check reports it, while the connections still match. <sub>`without_planned_sheets_the_check_reports_the_flag_that_leaves_the_frame`</sub>
- A layout problem does not change `ok`, which keeps meaning that the connections are equal. <sub>`layout_ok_false_does_not_change_ok`</sub>
- The existing two-sheet scenario has no tag outside the frame, so `layout_ok` is true. <sub>`the_two_sheet_scenario_has_no_tag_outside_the_frame`</sub>
- A tag whose flag pokes past the left, right, top or bottom edge of the inner frame, or lies in the title block, is listed with the overhang in mm; a tag inside the drawing area is not; the list follows sheet order, then net names in natural order (N2 before N10). <sub>`tags_outside_are_found_on_every_side_and_in_the_title_block`</sub>
- The tags outside the frame are listed by sheet order, then by net name in natural order. <sub>`tags_outside_are_sorted_by_sheet_then_net`</sub>
- Two drafted sheets that together cover the source pass the check, with every counted net matched. <sub>`a_full_set_of_drafted_sheets_passes`</sub>
- A pin that is on no sheet is reported as missing, with the name of its source net. <sub>`a_pin_on_no_sheet_is_missing`</sub>
- A pin on a sheet that the source does not have is reported as extra. <sub>`a_pin_the_source_does_not_have_is_extra`</sub>
- A tag renamed on one sheet cuts the net in two: the check lists the source net and the two groups. <sub>`a_tag_renamed_on_one_sheet_splits_the_net`</sub>
- Two source nets that are one net in the open project (here a tag takes the name of another net) are reported as merged. <sub>`two_source_nets_joined_by_a_wire_are_merged`</sub>
- References named in ignore_references are left out on both sides, so a unit that is not drawn is not missing. <sub>`ignored_references_are_left_out`</sub>
- A net with pins on three sheets has a tag on every sheet and counts as one net. <sub>`a_net_over_three_sheets_is_one_net`</sub>
- A power net whose name is also an ordinary tag on another sheet: marks and tags of one name are one net. <sub>`power_marks_and_tags_of_one_name_are_one_net`</sub>
- Checking changes neither the source nor the open project. <sub>`the_check_changes_nothing`</sub>
- Lists are in natural order: U2 comes before U10, and pin 9 before pin 10. <sub>`lists_are_in_natural_order`</sub>
- A pin that is drawn but connected to nothing is reported under split, not as missing. <sub>`an_unconnected_view_pin_is_split_not_missing`</sub>

### draft_look_tests

- Rebuilds tests/fixtures/draft-source-bars.mdkproj (run by hand with --ignored). <sub>`write_the_bars_fixture`</sub>
- Three ground pins of one unit sit in adjacent rows, in key order, and share one ground mark: the vertical bar goes on one pitch below the last pin, turns away from the box, and the mark hangs at the end. <sub>`three_ground_pins_of_one_unit_get_one_mark_at_the_lower_end_of_a_bar`</sub>
- Two power pins of one unit share one power mark, led out from the upper end of the bar: one pitch up, then away from the box. <sub>`two_power_pins_of_one_unit_get_one_mark_at_the_upper_end_of_a_bar`</sub>
- The bar has a junction wherever three ends meet: the stub end of a middle pin and the end where the mark lead leaves; the other end of the bar has none. <sub>`a_bar_has_a_junction_where_three_ends_meet`</sub>
- A signal net carried by two pins of one unit puts its pins in adjacent rows on one side, in key order. <sub>`pins_of_a_signal_group_are_in_adjacent_rows_in_key_order`</sub>
- A jump inside one unit (both pins on the same net and nothing else) is only a bar: no wire is routed and no label is needed, and the two pins stay on one net. <sub>`a_jumper_inside_one_unit_is_only_a_bar`</sub>
- A leaving net carried by two pins of one unit has one tag, hanging at the end of the bar, and no routed wire. <sub>`a_leaving_net_carried_by_two_pins_of_one_unit_has_one_tag_on_the_bar`</sub>
- A net whose pins sit in a group on each of two units is routed as one wire between the two bars. <sub>`a_net_between_two_groups_is_one_routed_wire`</sub>
- The terminal of a group is the bar end nearest to its peers. <sub>`the_terminal_of_a_group_is_the_bar_end_nearest_to_its_peers`</sub>
- The result counts marks, not pins: three ground pins on one bar are one ground mark. <sub>`marked_counts_marks_not_pins`</sub>
- A mark never overlaps a pin number, a stub or a text of the rows around it. <sub>`marks_do_not_overlap_the_rows_around_them`</sub>
- The stub of every pin on a side is as long as the widest printed number of that side asks (at least 5 mm, number width + 2.5 mm, on the 2.5 mm grid): 12.5 mm beside a six character number, 7.5 mm beside two digits, 5 mm beside one digit. <sub>`the_stub_length_follows_the_widest_number_of_a_side`</sub>
- With one-digit numbers the stub stays 5 mm. <sub>`short_numbers_keep_the_five_millimetre_stub`</sub>
- No mark, tag, bar or wire overlaps a printed pin number. <sub>`nothing_overlaps_a_printed_pin_number`</sub>
- When the router gives up on a net, each terminal gets a tag (no destination, flag away from the box) at the end of its stub, never a plain label. <sub>`a_failed_net_gets_tags_at_the_stub_ends`</sub>
- A tag reserves room for the names of the other sheets that already carry its net, joined as the tags will show them (two names and the other marker). <sub>`a_tag_reserves_room_for_the_sheets_that_already_carry_the_net`</sub>
- Every tag flag, with room for its destination text, lies inside the drawing area on A3 and on A4. <sub>`every_tag_flag_stays_inside_the_drawing_area`</sub>
- A request whose tags (with the names of the other sheets that already carry the net) would cross the right edge of the drawing area is refused with the column number and the excess in mm, on A4 and on A3. <sub>`tags_that_would_cross_the_edge_are_refused_with_column_and_excess`</sub>
- A destination text that is too long for the sheet is refused the same way. <sub>`a_destination_too_long_for_the_sheet_is_refused`</sub>
- Column k+1 starts one channel after the right extent of column k, with channel = max(20 mm, 10 mm + 2.5 mm per track), and the first column starts at the left edge of the drawing area. <sub>`columns_are_packed_with_the_channel_rule`</sub>
- With few nets the channel is 20 mm, and a single column sits at the left edge, not in the middle. <sub>`a_single_column_sits_at_the_left_edge`</sub>
- The marks of a unit do not touch the unit's own caption or the caption of the next unit below, and the gap stays at least four pitches. <sub>`marks_keep_clear_of_the_captions_and_the_gap_stays_four_pitches`</sub>
- A pin whose peers on the sheet are all in its own column goes on the right side, except in the last column, where it goes on the left. <sub>`a_pin_with_peers_only_in_its_own_column_goes_right_except_in_the_last_column`</sub>
- In a mixed case the peers in the own column do not vote: one peer to the left and two in the own column put the pin on the left, also in the last column. <sub>`same_column_peers_do_not_vote_in_a_mixed_case`</sub>
- The channel to the right of a stacked column holds the tracks of the nets that join its units, so its width follows the tracks needed (nets far apart share a track), not the number of nets. <sub>`the_channel_counts_the_nets_inside_a_column`</sub>
- Drafting the stacked fixture, the core fixture and the bars fixture keeps the connections: the device pin groups of the sheet are those of the source, at both pitches, also when the router gives up. <sub>`the_pin_groups_of_drafted_sheets_equal_the_source`</sub>
- No wire crosses or touches a tag flag, drawn with the destination the export prints, on the stacked fixture (units stacked in one column wired to each other, tags with two sheet names) and on the core fixture, at both pitches and when the router gives up on nets (fallback tags are obstacles too). <sub>`no_wire_crosses_or_touches_a_tag_flag`</sub>
- A fallback tag hangs at the upper end of its group's bar, so the bar leaves the flag at the tag's point only. <sub>`a_fallback_tag_hangs_at_the_upper_end_of_its_bar`</sub>
- The router terminal of every group is the bar end nearest to its peers: the upper end when all peers lie above or level, the lower end when all lie below, the middle (on the grid) when they lie above and below. <sub>`every_group_terminal_is_the_bar_end_nearest_to_its_peers`</sub>
- The printed text of each mark is clear of every wire (bars, stubs, mark leads, routed wires) and of every pin number, and no two marks touch, for power and ground groups, at pitch 5.0 and 2.5, also with two power and two ground groups on one side. <sub>`mark_texts_are_clear_of_wires_and_pin_numbers`</sub>
- On a drafted sheet no printed pin number touches the outline of its box or any pin name, also with a six-character number and at pitch 2.5 (the boxes end their numbers at the box edge). <sub>`no_pin_number_touches_the_box_outline_or_a_pin_name`</sub>
- Two pins of one net on one unit whose peers lie in columns on both sides go on the same side, in adjacent rows, joined by one bar: no pin of the net is on the other side of the box. <sub>`pins_of_one_net_on_one_unit_share_one_side_and_one_bar`</sub>
- With peers in other columns, only those decide: all to the left goes left, all to the right goes right. <sub>`the_side_follows_the_peers_in_other_columns`</sub>
- With peers on both sides the side with more peers wins, and a tie goes left. <sub>`the_side_with_more_peers_wins_and_a_tie_goes_left`</sub>
- A pin whose peers are all in the unit's own column goes right, and left in the last column. <sub>`peers_only_in_the_own_column_put_the_pin_right_or_left_in_the_last_column`</sub>
- Peers in another column decide even when more peers stand in the own column: two stacked units whose net also reaches a unit to the left are both on the left side. <sub>`own_column_peers_do_not_vote_when_another_column_has_a_peer`</sub>
- A jumper inside one unit (a net whose pins are all on that unit) keeps today's side: left, or right in the last column. <sub>`a_jumper_inside_one_unit_goes_left_or_right_in_the_last_column`</sub>
- Writes the bars fixture as a drafted sheet to the path in MADAKE_DRAFT_SVG (run with --ignored). <sub>`write_the_bars_sheet_as_svg`</sub>
- Writes the stacked fixture drafted twice (the stack before SY, and the stack in the last column) as SVG files into the directory in MADAKE_DRAFT_SVG_DIR (run with --ignored). <sub>`write_the_stacked_sheets_as_svg`</sub>
- Drafts the requests of a JSON file one after another and writes the sheets as SVG for a look (run with --ignored; set MADAKE_DRAFT_REQUESTS and MADAKE_DRAFT_OUT). <sub>`draft_requests_from_a_file_for_looking`</sub>

### draft_span_tests

- Writes every picture of the span work as SVG into the directory in MADAKE_DRAFT_SVG_DIR (run with --ignored). <sub>`write_the_span_sheets_as_svg`</sub>
- A bus with terminals in three columns is drawn as one trunk in the channel between columns 1 and 2, with one straight horizontal drop per terminal, and no wire runs over a box. <sub>`a_bus_over_three_columns_is_one_trunk_with_straight_drops`</sub>
- When a box of column 2 stands in the row of a drop, the bus is not drawn on a trunk: the grid router takes it, nothing runs over a box, and the connections stay the same. <sub>`a_box_in_the_row_of_a_drop_sends_the_bus_to_the_grid_router`</sub>
- A net is a candidate for a channel when every terminal is on the right side of a unit in that column or before, or on the left side of a unit after it; its drops run through the channels in between. <sub>`a_net_is_a_candidate_for_every_channel_that_all_its_terminals_face`</sub>
- Of several candidate channels the one with the shortest drops is taken, not the lowest: two stacked units in the last column use the channel next to them; in the first column, the channel next to that. <sub>`the_channel_with_the_shortest_drops_wins`</sub>
- With equal drop lengths the lower channel wins, and a channel that was ruled out is skipped for the next one. <sub>`equal_lengths_take_the_lower_channel_and_an_excluded_channel_is_skipped`</sub>
- A drop that crosses another channel crosses that channel's trunk at a right angle, in the middle of it, and never ends on a trunk position; the width of that channel still follows its own tracks. <sub>`a_drop_through_another_channel_crosses_its_trunk_at_a_right_angle`</sub>
- In the track assignment of a channel, a drop that passes through it is a fixed line: it counts as a crossing, and a trunk may not end at its height. <sub>`a_through_drop_is_a_fixed_line_in_the_track_assignment`</sub>
- The same request planned twice gives the same wires, and so does the settled layout. <sub>`the_bus_sheet_is_the_same_every_time`</sub>
- A leaving net that joins two units in adjacent columns is drawn on a trunk with its tag at the trunk's end: no tag branch at the pin, the flag clear of everything, and the sheet's netlist joins both pins and the tag name. <sub>`a_tagged_net_between_two_units_has_its_tag_at_the_end_of_the_trunk`</sub>
- The tag positions are tried in a fixed order: lengths 5, 10, 15 ... 40 mm, and at each length top right, top left, bottom right, bottom left. Blocking the position the tag took moves it to a later one, only ever forward, lengths beyond 10 mm are used, and with every position blocked it stays on its branch. <sub>`the_tag_positions_are_tried_in_a_fixed_order_over_lengths_up_to_forty_millimetres`</sub>
- For the lowest net of the pair the free positions are below it, so the first one taken is a bottom position, and the order is again only forward. <sub>`the_tag_of_a_bottom_net_takes_a_bottom_position_first`</sub>
- Later nets keep clear of a tag that was moved to a trunk: with three tagged nets and two plain ones between the same two units, no wire of another net comes within 0.5 mm of any flag, and the connections stay the same. <sub>`later_nets_avoid_a_flag_that_moved_to_a_trunk`</sub>
- With complete planned_sheets on a three-sheet plan drafted in every order, every flag of the open project is inside the frame, and the check lists no tag outside and finds the same connections as the source. <sub>`three_planned_sheets_drafted_in_every_order_keep_every_flag_inside`</sub>
- The routing log names what blocked a net: for the bus whose drop runs into a box of column 2, the candidate channel is rejected with the row and the box, and the net is drawn by the grid router. <sub>`the_routing_log_names_the_box_that_blocked_a_drop`</sub>
- The routing log lists the tag positions that were tried: with the room kept exactly, the first position is taken and the log says so. <sub>`the_routing_log_lists_the_tag_positions_that_were_tried`</sub>
- A tagged net in a normal 20 mm channel with the default room for other sheets' names gets its tag at a trunk end where the next column is empty: the flag lies over the band of the next column, clear of every box, text, wire and mark, and the connections stay the same. <sub>`a_tag_in_a_narrow_channel_goes_where_the_next_column_is_empty`</sub>
- A position the frame's top edge blocks is skipped and the log names the frame; the tag goes to a bottom position. <sub>`a_position_cut_by_the_frame_is_skipped_and_named`</sub>
- A position the title block blocks is skipped and the log names the title block. <sub>`a_position_in_the_title_block_is_skipped_and_named`</sub>
- When the flag would lie on a flag that was already moved, the position is skipped and the log names that net. <sub>`a_position_on_another_moved_flag_is_named_by_its_net`</sub>
- With every position blocked by a keep-out area, all 32 positions are tried, each is rejected with the name of what is in the way (never a bare "column extent"), and the tag stays on its branch as before. <sub>`a_tag_with_no_free_position_lists_all_32_with_their_obstacles_and_stays_on_the_branch`</sub>
- With the default room, later nets (those the grid router draws too) keep 0.5 mm clear of a flag that moved to a trunk, on the busy fixture. <sub>`with_the_default_room_later_nets_keep_clear_of_a_moved_flag`</sub>
- With complete planned_sheets on a three-sheet plan drafted in every order, every flag is inside the frame and inside its reserve, the check lists no tag outside, and the netlist equals the source. <sub>`planned_three_sheets_keep_every_flag_inside_the_frame_and_its_reserve`</sub>
- A spacer at the start of a column moves its first unit down by exactly that many millimetres, the other columns stay where they are, and everything stays on the 2.5 mm grid. <sub>`a_spacer_at_the_start_of_a_column_moves_the_first_unit_down_by_that_many_millimetres`</sub>
- A spacer between two units adds to the normal gap below the first one only: the second unit moves down, the first stays. <sub>`a_spacer_between_two_units_moves_only_the_second_down`</sub>
- Spacers in a row add up: 10 and 15 move a unit as far as 25 does. <sub>`consecutive_spacers_add_up`</sub>
- A spacer at the end of a column, a value off the 2.5 mm grid or outside 2.5 to 200, are refused with the column number and the entry number, and nothing is drafted. <sub>`bad_spacers_are_refused_with_the_column_and_the_entry`</sub>
- An entry that is neither a reference nor a {"gap_mm": number} is refused when the request is read, naming columns[c][i] and the column and entry numbers. <sub>`a_malformed_column_entry_is_refused_naming_its_place`</sub>
- The height refusal counts the spacers: a column that fits is refused once spacers push it past the drawing area. <sub>`the_height_refusal_counts_the_spacers`</sub>
- Requests without spacers read as before: the columns hold plain references and the plan is the one the plain request gives. <sub>`a_request_without_spacers_plans_as_before`</sub>
- The bus whose drop a box of column 2 blocked becomes one trunk with straight drops once a spacer moves that box out of the row, and the routing log shows the change. <sub>`a_spacer_moves_the_blocking_box_out_of_the_row_and_the_bus_gets_its_trunk`</sub>
- A sheet of 8 columns, 40 units and 120 nets (with tags that move to trunks and drops over three columns) plans within a generous time, keeps the connections of the source, keeps every flag clear, and plans the same twice. <sub>`a_sheet_of_eight_columns_forty_units_and_120_nets_plans_quickly_and_soundly`</sub>
- When the layout made again after a rejected channel would not fit the width (the net widens another channel), the plan keeps the layout before it, where that net is drawn by the grid router, instead of refusing a sheet that fits. <sub>`a_layout_made_again_that_does_not_fit_keeps_the_one_before_it`</sub>
- The retry loop ends: on invented random sheets, the layout is made at most once more than the number of (net, channel) candidates, and every sheet keeps its connections, keeps its flags clear and plans the same twice. <sub>`the_retry_loop_ends_within_its_bound_and_random_sheets_stay_sound`</sub>
- A spacer before a unit that is dropped (it has no pin to draw) moves on to the next unit of the column; one before a dropped unit at the end of the column pushes nothing. <sub>`a_spacer_before_a_dropped_unit_moves_on_to_the_next_unit`</sub>
- A spacer object in the units of a planned_sheets entry is refused naming the entry: planned sheets keep plain lists of references. <sub>`a_spacer_in_planned_sheets_units_is_refused`</sub>
- The free-area test of a rectangle widens it to the grid lines outside it, so the router's clearance is kept all round: a box 0.3 mm beyond the right edge of a flag makes the flag not free, even when the nearest grid line to that edge lies inside the flag. <sub>`a_rectangle_is_not_free_when_a_box_is_within_the_clearance_of_its_edge`</sub>
- A trunk extended for a tag passes through its topmost terminal row, so that row gets a junction (three wire ends meet: the drop and the trunk on both sides); the far end of the extension, the tag point, has none. <sub>`an_extended_trunk_gets_a_junction_where_it_passes_its_end_row`</sub>

### route

- Two pins that face each other on one line are joined by one straight wire. <sub>`facing_pins_on_one_line_get_a_straight_wire`</sub>
- Two pins that are not in line are joined by an L shape with exactly one bend. <sub>`pins_not_in_line_get_an_l_shaped_wire`</sub>
- A symbol standing between two pins makes the wire go around it, never through its outline. <sub>`the_wire_goes_around_a_symbol_in_the_way`</sub>
- A text note in the way makes the wire go around the text box. <sub>`the_wire_goes_around_a_text_box_in_the_way`</sub>
- When a pin is walled in so that no wire can reach it, no route is returned. <sub>`a_pin_that_is_walled_in_has_no_route`</sub>
- A pin that is not on the routing grid gets a short lead that starts exactly at the pin and ends on the grid. <sub>`an_off_grid_pin_gets_a_lead_that_starts_exactly_at_the_pin`</sub>
- A two-pin net with a long detour is replaced by one new wire that is orthogonal and starts and ends exactly on the pins. <sub>`a_two_pin_net_is_replaced_by_one_orthogonal_wire`</sub>
- A net with three terminals becomes a tree with exactly one T, and the T gets a junction dot. <sub>`a_three_terminal_net_gets_one_t_and_a_junction`</sub>
- Four terminals around one point never meet in a four-way point: the tree makes two Ts, each with a junction. <sub>`four_terminals_around_one_point_never_make_a_four_way_point`</sub>
- A new route never passes over a pin of another part, because the netlist would join that pin to the wire. <sub>`a_route_never_passes_over_another_nets_pin`</sub>
- A new route never runs over a lone net label, because the netlist would join the label to the wire. <sub>`a_route_never_passes_over_a_lone_net_label`</sub>
- Two nets that are drawn close together never end up sharing a wire end, because the netlist would merge them. <sub>`two_nets_never_share_a_wire_endpoint`</sub>
- When the only way is across another net, the wire crosses it at a right angle without touching it. <sub>`a_perpendicular_crossing_is_used_when_it_cannot_be_avoided`</sub>
- A net whose wires have different colours is left as it is, and the reply says why. <sub>`a_net_with_mixed_wire_colours_is_left_unchanged_with_a_reason`</sub>
- Re-routing a net keeps its fixed wire number mark, whichever of its old wires carried the mark. <sub>`a_rerouted_net_keeps_its_fixed_mark`</sub>
- A net whose wire is used by a cable run is left as it is, so the cable keeps its wire. <sub>`a_net_used_by_a_cable_run_is_left_unchanged`</sub>
- A net that cannot be routed keeps its old wires and is reported. <sub>`an_unroutable_net_keeps_its_old_wires`</sub>
- Running the planner twice on the same sheet gives the same wires, in the same order. <sub>`the_result_is_deterministic`</sub>
- When nets are named, only those nets are rerouted. <sub>`only_the_named_nets_are_rerouted`</sub>
- When nets are named, every other net with wires is reported as not selected. <sub>`nets_that_are_not_named_are_reported_as_not_selected`</sub>
- A requested net name that does not exist on the sheet is reported as no such net. <sub>`an_unknown_net_name_is_reported`</sub>
- New wires carry the colour, cross-section, part number, wire number, dash, weight and length of the old wires. <sub>`new_wires_keep_the_attributes_of_the_old_wires`</sub>
- When a net is rebuilt as several wires, only the longest new wire keeps the old length, so totals do not count it twice. <sub>`only_the_longest_new_wire_keeps_the_old_length`</sub>
- A net with a wire end that touches nothing is left as it is, because the new route could not know what that end is for. <sub>`a_net_with_a_free_wire_end_is_left_unchanged`</sub>
- Several plain nets keep exactly the same pin groups after the reroute. <sub>`plain_nets_keep_the_same_pin_groups`</sub>
- Nets joined only by net labels keep their pins, and each label stays on its wire. <sub>`nets_joined_by_net_labels_keep_their_pins_and_labels`</sub>
- Nets joined through ground marks (net-name symbols) keep their pins, and the marks stay connected to their wires. <sub>`nets_joined_by_ground_marks_keep_their_pins`</sub>
- For many generated sheets (a grid of parts joined by random diagonal wires), the reroute keeps every net's pin group. <sub>`generated_sheets_keep_the_same_pin_groups`</sub>
- A part turned by 90 degrees sends its wire out in the turned pin direction, so the wire first runs down from a pin that points down. <sub>`a_rotated_part_sends_its_wire_out_in_the_turned_direction`</sub>
- A pin that is not on the routing grid keeps a wire that starts exactly on the pin. <sub>`a_wire_at_an_off_grid_pin_starts_exactly_on_the_pin`</sub>
- A net that is left unchanged stays where it is and the other nets route around it without touching it. <sub>`a_net_left_unchanged_is_avoided_by_the_other_nets`</sub>
- When a pin's lead would end on a junction of a net that is not rerouted, that net stays separate: the pin's net is left as it is. <sub>`a_lead_never_ends_on_a_fixed_junction_of_another_net`</sub>
- When a pin's lead would run over a wire end of a net that is not rerouted, the pin's net is left as it is. <sub>`a_lead_never_touches_a_fixed_wire_of_another_net`</sub>
- When a pin's lead touches the old wire of a net that later turns out to be unroutable (and so keeps its old wires), the pin's net is left as it is too. <sub>`a_lead_never_touches_the_old_wire_of_a_net_that_keeps_its_wires`</sub>
- When the leads of two nets would end on the same grid point, only the first net is rerouted and the second keeps its old wires, so the nets stay apart. <sub>`two_leads_never_end_on_the_same_grid_point`</sub>
- A net label's lead does not run through the label's own text, whether the label is plain or drawn as a tag pointing left or right. <sub>`a_label_lead_does_not_run_through_its_own_text`</sub>
- With no clearance around outlines, a pin that is 0.008 mm off a grid line counts as on the line, so no new wire passes close enough to join it. <sub>`a_pin_a_hair_off_a_grid_line_is_still_avoided`</sub>
- A wire that a cable's core is assigned to (a cable drawn as a definition line) is kept, so the cable does not lose its wire. <sub>`a_wire_assigned_to_a_cable_core_is_kept`</sub>
- A wire that a note's leader points at is kept, so the leader keeps its target. <sub>`a_wire_that_a_note_leader_points_at_is_kept`</sub>
- A wire named in the extra protected ids (for example one linked to a FreeCAD object) is kept. <sub>`a_wire_in_the_protected_ids_is_kept`</sub>
- A grid spacing of zero is refused with an error instead of crashing. <sub>`a_zero_grid_is_refused`</sub>
- A negative cost is refused with an error that names the setting. <sub>`a_negative_cost_is_refused`</sub>
- A three-terminal net whose old wires carry lengths from the same source puts the sum of those lengths on the longest new wire. <sub>`the_sum_of_the_old_lengths_goes_on_the_longest_new_wire`</sub>
- A net whose old wires carry lengths from different sources (typed in and measured in FreeCAD) is left as it is, with the reason. <sub>`a_net_with_lengths_from_different_sources_is_left_unchanged`</sub>
- A large A0 sheet where many nets are walled in and cannot be routed still finishes quickly, and every such net keeps its wires. <sub>`a_large_sheet_with_many_unroutable_nets_finishes_quickly`</sub>
- For many generated sheets with off-grid pins, net labels and nets that are not selected, the reroute keeps every net's pin group and every label stays on a wire. <sub>`generated_sheets_with_off_grid_pins_labels_and_fixed_nets_keep_the_same_pin_groups`</sub>
- Collecting the wires of a sheet sorts two simple clusters into routable units and keeps none. <sub>`collecting_finds_simple_clusters_as_units`</sub>
- A cluster with a free end is kept, and the kept record lists its wire and the reason. <sub>`collecting_records_a_free_end_cluster`</sub>

### DXF interop (AutoCAD Electrical / EPLAN)

- The DXF export writes the terminal numbers of the contact's pole in the TERM attributes. <sub>`the_dxf_terminals_are_the_numbers_of_the_contact_pole`</sub>
- The DXF export writes TAG1 on the coil of a relay and TAG2 on its contacts, and reading the file back keeps both references. <sub>`contacts_are_written_with_tag2`</sub>
- The exported DXF is an AutoCAD 2000 (AC1015) file in millimetres with HEADER, TABLES, BLOCKS, ENTITIES and OBJECTS sections and unique entity handles. <sub>`export_writes_a_well_formed_ac1015_file`</sub>
- Wires are written as one LINE per segment on the WIRES layer with the Y axis flipped to DXF's upward convention. <sub>`wires_become_lines_on_the_wires_layer_with_y_flipped`</sub>
- Each distinct block shape is its own DXF block (MDK_block for the template, MDK_block_<hash> otherwise); equal shapes share one, the picture is in it, and a block whose pin table cannot be read is reported, not drawn as the template. <sub>`each_block_shape_is_its_own_dxf_block`</sub>
- Block shapes exported to DXF import back as plain blocks with their pin table restored in block_pins (no upper-case BLOCK_PINS left). <sub>`our_block_shapes_import_back_as_blocks_with_their_pin_table`</sub>
- A 2.5 mm block with numbers inside exported to DXF imports back with its pitch and number position, and its pins are where they were. <sub>`a_fine_block_survives_a_dxf_round_trip`</sub>
- Every drawing-aid symbol (transistors, photocoupler, op-amp, TVS diode, power rail, connector contact) exported to DXF imports back as the same symbol with its reference and value, with nothing skipped. <sub>`drawing_aid_symbols_survive_a_dxf_round_trip`</sub>
- The DXF export of a block without the pitch and number attributes does not mention them. <sub>`a_plain_block_dxf_export_does_not_mention_pitch_or_numbers`</sub>
- A block whose pin table cannot be read on import becomes the template box with a warning naming it. <sub>`an_unreadable_block_pin_table_imports_as_the_template_with_a_warning`</sub>
- Each symbol becomes an INSERT of a block named MDK_<symbol_id> (defined once) with a negative X scale for mirroring and TAG1/CAT/DESC1/RATING1/TERMnn attributes. <sub>`symbols_become_block_inserts_with_attributes`</sub>
- Wire numbers go to the WIRENO layer, net labels to LABELS, notes to MISC, and a harness becomes a closed dashed polyline on HARNESS with its name. <sub>`texts_and_harness_go_to_their_layers`</sub>
- Non-ASCII text is written as \U+XXXX escapes and decoded back; MTEXT paragraph breaks and formatting codes are handled on read. <sub>`unicode_is_escaped_and_decoded`</sub>
- A note with a backslash or braces is written to DXF as plain TEXT without escape characters (as other CAD programs show it) and imports back unchanged. <sub>`plain_text_with_backslash_and_braces_is_written_as_is_and_read_back`</sub>
- Exporting a sheet to DXF and importing it back keeps the paper, symbols (id, position, rotation, mirror, reference, value, attributes), wires, junctions, wire numbers, labels, notes and harness names. <sub>`export_then_import_round_trips_the_sheet`</sub>
- Importing an AutoCAD Electrical style DXF reads lines on wire layers (WIRES, _MULTI_WIRE_*) as wires, assigns WIRENO texts to the nearest wire, keeps other lines and unknown blocks as skipped items, and decodes text. <sub>`imports_acade_style_wires_and_reports_unknown_blocks`</sub>
- When the import options name the wire layers explicitly, only those layers become wires. <sub>`explicit_wire_layers_limit_what_becomes_a_wire`</sub>
- When the named wire layers hold no line at all, no wire is imported and the warning lists the layers the file really has (the explicit narrowing never widens into "every line is a wire"). <sub>`explicit_wire_layers_that_match_nothing_import_no_wire`</sub>
- A small circle becomes a junction only on a wire layer: under the "every line is a wire" fallback the pin circles of a foreign drawing stay skipped instead of silently merging nets. <sub>`small_circles_become_junctions_only_on_wire_layers`</sub>
- A DXF without any wire layer reads every line as a wire and says so in a warning; a WIRENO text with no wire nearby becomes a note. <sub>`without_wire_layers_all_lines_become_wires`</sub>
- The paper size and origin come from the header drawing limits ($LIMMIN/$LIMMAX, else $EXTMIN/$EXTMAX) when the file has them, so an A3 drawing whose content only covers a corner still imports as A3 at the same coordinates. <sub>`header_limits_decide_the_paper_and_origin`</sub>
- A justified TEXT (group 72 or 73 non-zero) is placed at its alignment point in groups 11/21, not at the ignored group 10/20. <sub>`justified_text_is_placed_at_its_alignment_point`</sub>
- A DXF in inches is converted to millimetres, and the paper size is chosen as the smallest ISO A size that fits the drawing extents. <sub>`inch_files_are_scaled_and_paper_fits_extents`</sub>
- A block insert rotated by an angle that is not a multiple of 90 degrees is placed at 0 degrees with a warning. <sub>`non_right_angle_rotation_is_rounded_with_a_warning`</sub>
- A file without an ENTITIES section is rejected as not a DXF, and a group code that is not a number is a syntax error with its line number. <sub>`rejects_non_dxf_and_reports_syntax_errors`</sub>
- Symbol block graphics are written in local coordinates with Y flipped; arcs keep their sweep because the clockwise paper-space direction becomes counter-clockwise in DXF. <sub>`block_graphics_are_y_flipped_and_arcs_keep_direction`</sub>
- The frame goes to the FRAME layer: the border, the zone ticks with their letters and numbers, and the title block cells with their binds resolved (drawing number, title, revision). <sub>`the_frame_and_title_block_go_to_the_frame_layer`</sub>
- The DXF frame border follows margins given per side. <sub>`the_dxf_border_follows_margins_per_side`</sub>
- A DXF written from a panel layout sheet at 1:5 keeps real sizes, so importing it gives a schematic sheet without a scale whose drawing is larger than A0, with a warning. <sub>`a_dxf_of_a_scaled_panel_sheet_comes_back_at_real_size_without_a_scale`</sub>
- Shapes, the wire part legend and the panel layout entities are exported too, each on its own layer (SHAPES / ANNOTATION / PANEL), and the export report counts what was written per kind. <sub>`shapes_legends_and_panel_layout_are_exported_on_their_own_layers`</sub>
- The DESC1 attribute of a rotated block whose side pin numbers poke out below its outline sits below the lowest of those number texts, not just below the outline. <sub>`the_description_of_a_rotated_block_sits_below_its_pin_numbers`</sub>
- A symbol whose definition cannot be resolved is reported in the export report instead of disappearing without a word. <sub>`an_unresolvable_symbol_is_reported_as_skipped`</sub>
- A rotated or mirrored symbol's pins land on exactly the paper positions the model gives them, so the exported pin still meets the wire drawn to it, and reading the file back gives the same rotation and mirror. <sub>`rotated_symbol_pins_meet_their_wires_in_the_exported_dxf`</sub>
- The TAG1/CAT attributes of a block with top pins are right-justified (group 72 = 2) with their anchor left of the box; a block without top pins keeps them centred (72 = 1). <sub>`top_pin_block_tag_attributes_are_right_justified_left_of_the_box`</sub>
- Blocks with unnumbered pins, spacer and caption rows and a text size export to DXF and import back with the same pin table, text size and drawing. <sub>`unnumbered_pins_and_pin_rows_survive_a_dxf_round_trip`</sub>
- A view block exported to DXF imports back as a view, and a plain block does not become one. <sub>`a_view_block_survives_a_dxf_round_trip`</sub>
- Importing a wire number text gives the number to every wire of that net, not only to the nearest one. <sub>`an_imported_wire_number_reaches_the_whole_net`</sub>
- Importing a net that carries two different numbers keeps both and leaves its unnumbered wire without a number of its own. <sub>`an_import_does_not_choose_between_two_numbers_of_a_net`</sub>
- When a jumper joins wires numbered 5 and 6, the DXF carries both numbers on the wire number layer. <sub>`dxf_prints_both_wire_numbers_of_a_jumpered_net`</sub>
- When two wires that are not connected both carry number 5, the DXF carries 5 for each of them. <sub>`dxf_prints_the_same_wire_number_on_each_unconnected_net`</sub>
- A sheet set to hide its wire numbers is exported to DXF without them, and its wires are still drawn. <sub>`dxf_leaves_out_hidden_wire_numbers`</sub>
- A Shift_JIS DXF that declares code page ANSI_932 is imported with its Japanese text intact. <sub>`a_shift_jis_dxf_keeps_its_japanese_text`</sub>
- A DXF that is not UTF-8 and names no code page is read as Shift_JIS. <sub>`a_dxf_without_a_code_page_falls_back_to_shift_jis`</sub>
- A code page other than Japanese written in the DXF header is honoured, so Western accented letters survive. <sub>`a_western_code_page_is_honoured`</sub>
- A UTF-8 DXF that starts with a byte order mark is imported, and the mark does not appear in the text. <sub>`a_utf8_dxf_with_a_bom_is_read`</sub>
- A plain UTF-8 DXF is read as it is, even when its header names an older code page. <sub>`a_utf8_dxf_is_unchanged_whatever_the_header_says`</sub>
- A panel sheet at 1:5 keeps real sizes in the model space, and the frame and the drawing limits are five times larger. <sub>`dxf_at_one_to_five_enlarges_the_border`</sub>

### KiCad import / export

- Units of one KiCad part (same reference, different unit numbers) become one device, without a duplicate reference error. <sub>`units_of_one_part_become_one_device`</sub>
- KiCad import converts paper size, title block, wires, junctions, labels (power symbols become net labels) and text. <sub>`imports_paper_title_block_and_geometry`</sub>
- Known lib_ids map to our symbols (Device:R -> resistor, Conn_01x03 -> connector_3p) keeping designator/value/rotation/mirror; unknown symbols are skipped and itemized in the report. <sub>`maps_symbols_and_reports_skipped`</sub>
- A file that is not a kicad_sch document is rejected with a clear error. <sub>`rejects_non_schematic`</sub>
- The S-expression parser reads atoms, quoted strings, numbers and nested lists with typed accessors. <sub>`parses_atoms_strings_numbers_and_nesting`</sub>
- Escaped quotes/newlines and multibyte (Japanese) text inside strings parse correctly. <sub>`parses_escaped_strings_and_multibyte`</sub>
- children(name) iterates every child list with the given head symbol. <sub>`children_iterates_all_matches`</sub>
- Unbalanced parentheses and unterminated strings are reported as syntax errors with a position. <sub>`syntax_errors_are_reported`</sub>
- The KiCad export numbers the contact's pins with its terminals, and reading the file back gives the same symbols. <sub>`the_kicad_pins_are_the_numbers_of_the_contact_pole`</sub>
- Only the endings added for terminal numbers are removed when a file is read; the user's own symbol names stay whole. <sub>`a_user_symbol_name_is_not_cut`</sub>
- The KiCad export writes a label with the symbol's net name at the pin of every ground mark, so the marks stay connected in KiCad. <sub>`the_kicad_export_writes_a_label_at_each_ground_mark_pin`</sub>
- The KiCad export writes a label named after the value at the pin of every power rail, so rails with the same value stay connected in KiCad and a blank value writes no label. <sub>`power_rails_are_written_as_labels_named_by_their_values`</sub>
- A connector contact is written with both of its same-numbered pins and imports back as the same symbol with its designator and pole, and the pole is still its pin key afterwards. <sub>`a_connector_contact_round_trips_through_kicad`</sub>
- The KiCad export report counts the electrical kinds it wrote and names the kinds it does not write at all (shapes, the wire part legend and the panel layout entities), so nothing is dropped without a word. <sub>`the_kicad_export_report_names_the_kinds_it_cannot_write`</sub>
- Exporting a sheet to .kicad_sch and importing it back keeps paper, title block, symbols (id, reference, value, rotation, mirror), wires, junctions, labels and text. <sub>`export_then_import_round_trips_the_sheet`</sub>
- On a panel layout sheet at 1:5 a note lands at its place on the paper with its paper text height, so it stays on the KiCad page. <sub>`a_note_on_a_scaled_panel_sheet_lands_at_its_place_on_the_page`</sub>
- Everything else a scaled panel sheet can carry into KiCad (wires, junctions, labels, wire numbers, harness outlines, symbols) moves to its place on the paper too, and labels stay on their wires. <sub>`every_exported_element_of_a_scaled_panel_sheet_is_placed_on_the_paper`</sub>
- A wire drawn as a polyline is exported as one two-point KiCad wire per segment. <sub>`polyline_wires_are_split_into_segments`</sub>
- Every symbol used on the sheet is embedded once in lib_symbols with its graphics and pins, so KiCad opens the file without MadakeCAD libraries. <sub>`used_symbols_are_embedded_in_lib_symbols`</sub>
- Each distinct block shape is its own KiCad lib_symbol (MadakeCAD:block for the template, block_<hash> otherwise) with numbered pins and filled graphics as KiCad fill; equal shapes share one, and a block whose pin table cannot be read is reported as unresolved, not exported as the template box. <sub>`each_block_shape_is_its_own_kicad_lib_symbol`</sub>
- Our per-shape block lib_symbols import back as blocks that keep their pin table (block_pins) instead of being skipped. <sub>`our_block_lib_symbols_import_back_as_blocks_with_their_pin_table`</sub>
- A 2.5 mm block with numbers inside exported to KiCad imports back with its pitch and number position, and its pins are where they were. <sub>`a_fine_block_survives_a_kicad_round_trip`</sub>
- A block with feed-through pins (one number on opposite sides) exports to KiCad with both pins and imports back as the same block. <sub>`a_feedthrough_block_survives_a_kicad_round_trip`</sub>
- The KiCad export of a block without the pitch and number attributes does not mention them. <sub>`a_plain_block_kicad_export_does_not_mention_pitch_or_numbers`</sub>
- A wire number becomes a KiCad label on the numbered net, so the net keeps its name in KiCad and on re-import. <sub>`wire_numbers_become_labels`</sub>
- Tag attributes on a label (direction, destination text, flow) are not exported, like the tag itself, but the label keeps its name in KiCad. <sub>`tag_attributes_are_dropped_but_the_label_name_stays`</sub>
- A harness boundary is exported as a dashed closed polyline plus a text with its name. <sub>`harness_becomes_dashed_polyline_with_name`</sub>
- Quotes, backslashes and newlines in text are escaped so the exported file parses and reads back unchanged. <sub>`strings_are_escaped_and_read_back`</sub>
- Importing a schematic exported by MadakeCAD resolves "MadakeCAD:<id>" library ids directly, including parametric terminal blocks and connectors. <sub>`madakecad_lib_ids_resolve_directly_on_import`</sub>
- A dashed wire with its own weight exports to KiCad as a dashed stroke of that width and imports back dashed with the same weight; a plain wire stays solid with no weight of its own. <sub>`a_dashed_wire_survives_a_kicad_round_trip`</sub>
- A block whose pins have no numbers exports to KiCad keyed by pin name, and a block with spacer and caption rows and a text size imports back drawn the same, with the same pin table. <sub>`unnumbered_pins_and_pin_rows_survive_a_kicad_round_trip`</sub>
- A view block exported to KiCad imports back as a view, and a plain block does not become one. <sub>`a_view_block_survives_a_kicad_round_trip`</sub>
- When a jumper joins wires numbered 5 and 6, the KiCad file has a label for each of the two numbers. <sub>`kicad_labels_both_wire_numbers_of_a_jumpered_net`</sub>
- When two wires that are not connected both carry number 5, the KiCad file has a label 5 on each of them. <sub>`kicad_labels_the_same_wire_number_on_each_unconnected_net`</sub>
- Number 5 on a net that has its own net label is left out, but another net also numbered 5 still gets its label. <sub>`kicad_keeps_a_number_that_is_also_written_on_a_labelled_net`</sub>
- Wire numbers are exported to KiCad even from a sheet set to hide them, because KiCad uses them as net names. <sub>`kicad_keeps_wire_numbers_of_a_sheet_that_hides_them`</sub>
- Every kind of element the KiCad import cannot bring in is listed with how many there were. <sub>`import_counts_every_kind_it_leaves_out`</sub>
- The elements left out by the KiCad import are also announced in one warning with their Japanese names. <sub>`import_warns_about_the_elements_it_leaves_out`</sub>
- A file where everything can be imported has an empty list of left-out elements and no warning about them. <sub>`import_with_nothing_left_out_reports_an_empty_list`</sub>
- KiCad's Reference/Value, the device XRef and the tidy text boxes all follow the corner placement of a block with top pins: right-justified, left of the box. <sub>`kicad_xref_and_tidy_follow_the_top_left_corner_captions`</sub>

### Manufacturing outputs as reports

- The harness table, mark tube data and wire cut list are reports named harness, mark-tubes and wire-cut. <sub>`the_manufacturing_outputs_are_report_kinds`</sub>
- The drawing page of each manufacturing output shows its title and, at the top right, the notes about what is missing or left out. <sub>`every_sheet_page_shows_the_notes`</sub>
- The CSV carries the notes after the rows, and the reported count is the number of data rows. <sub>`the_count_leaves_out_the_notes`</sub>
- The manufacturing outputs are bound into a PDF book when selected, and are not part of the default set. <sub>`the_manufacturing_outputs_are_bound_only_when_selected`</sub>
- A long manufacturing output goes over several pages, and every page repeats the headings and the notes, clear of the title. <sub>`a_long_output_repeats_headings_and_notes_on_every_page`</sub>

### panel_wiring

- The panel wiring lists, for each part on a panel sheet, every wire on its pins in the schematic: pin, wire number, the other end, colour and gauge. <sub>`the_panel_wiring_lists_each_pin_wire_with_its_destination`</sub>
- The colour column and the sheet of the panel wiring print the Japanese colour name. <sub>`the_panel_wiring_prints_japanese_colour_names`</sub>
- A run-cable breakout wire on a pin is listed with its core's colour and the cable's gauge, not blank. <sub>`a_breakout_wire_is_listed_with_the_core_colour_and_cable_gauge`</sub>
- The panel wiring sheet draws each part with its terminal rows, and is an empty heading page when no panel has parts. <sub>`the_panel_wiring_sheet_draws_parts_or_an_empty_page`</sub>
- A block part is listed with its own pin names and what each pin is wired to. <sub>`a_block_is_listed_under_its_own_pin_names`</sub>
- A renumbered terminal block is listed with its new terminal numbers. <sub>`a_renumbered_terminal_block_is_listed_with_its_new_numbers`</sub>
- A part wired only by a cable core gets a row with the core's destination, colour and gauge. <sub>`a_part_fed_only_by_a_cable_core_gets_a_row`</sub>
- Layout-comparison copies of the schematic and panel sheets do not add the same wiring again. <sub>`layout_copies_do_not_double_the_panel_wiring`</sub>
- A part on a cable core's breakout wire is listed with the part at the other end of the cable as its destination. <sub>`a_part_on_a_breakout_wire_lists_the_other_end_of_the_cable`</sub>
- A wire touching both sides of one terminal is listed once, and the terminal itself is not its destination. <sub>`a_wire_across_a_terminal_is_listed_once_without_the_terminal_itself`</sub>
- A pin placed directly on another part's pin is listed with that pin as its destination, and the wire number, colour and gauge stay empty. <sub>`a_stacked_pin_is_listed_without_a_wire`</sub>
- When the wires between two terminals have different colours and sizes, the row prints all of them in both columns. <sub>`mixed_colours_and_sizes_are_all_printed`</sub>

### PDF output

- PDF text is mapped to a Japanese-capable system font per OS: Hiragino Sans/Menlo on macOS, Yu Gothic UI/Consolas on Windows, Noto Sans CJK JP/DejaVu Sans Mono elsewhere. <sub>`preferred_families_follow_the_operating_system`</sub>
- PDF export produces a valid PDF document (%PDF- header) of non-trivial size, including Japanese text. <sub>`sheet_to_pdf_produces_pdf_bytes`</sub>
- The PDF page is exactly the size of the paper (A3 landscape = 420x297mm), so printing at 100% is 1:1. <sub>`pdf_page_is_the_size_of_the_paper`</sub>
- A PDF book is ordered cover page, then every circuit sheet, then the selected report pages. <sub>`pdf_book_is_cover_then_sheets_then_reports`</sub>
- A PDF book can also carry the graphical terminal diagram, which lands among the report pages in the order it was listed. <sub>`pdf_book_can_include_the_terminal_diagram`</sub>
- With no reports selected a PDF book holds just the cover and the circuit sheets. <sub>`pdf_book_without_reports_is_cover_and_sheets_only`</sub>
- The cover page can be turned off, leaving the circuit sheets first. <sub>`pdf_book_can_omit_the_cover`</sub>
- Exporting the book writes one PDF document holding every page, with report pages on A4 even when the circuit is A3. <sub>`pdf_book_merges_every_page_into_one_document`</sub>
- A book of a project with no sheet at all still produces a valid one-page PDF (the cover). <sub>`pdf_book_of_an_empty_project_is_just_the_cover`</sub>
- A panel-layout sheet is part of the book: exporting the project puts it in the PDF right after the schematic sheets. <sub>`the_pdf_book_includes_the_panel_sheet`</sub>
- The panel placement table can be bound into the PDF book like any other report. <sub>`the_pdf_book_can_include_the_panel_placement_table`</sub>
- A PNG embedded in the sheet SVG as a data URI is written into the PDF as an image object. <sub>`an_embedded_png_reaches_the_pdf`</sub>
- An SVG image embedded as a data URI is converted too: the PDF is produced and is larger than the same page without the image. <sub>`an_embedded_svg_image_reaches_the_pdf`</sub>
- With a stroke font every page of the PDF book (the cover, every sheet and every kind of report) is lettered with strokes and keeps no text element. <sub>`every_page_of_the_pdf_book_uses_the_stroke_font`</sub>
- After exporting the book of a project with a stroke font, the book of a project without one is exactly what it would be on its own. <sub>`the_stroke_font_of_one_book_does_not_leak_into_the_next`</sub>
- A layout-comparison copy of a sheet adds no page to the PDF book and changes nothing on the other pages, including the list and the totals. <sub>`the_pdf_book_ignores_layout_comparison_copies`</sub>
- A sheet drawn with a template whose logo was loaded from a real PNG file is exported to a PDF that contains the image. <sub>`a_loaded_logo_reaches_the_pdf`</sub>
- A logo file that has an image extension but is not a readable image does not stop the export: the sheet still becomes a PDF. <sub>`a_broken_logo_image_does_not_stop_the_pdf_export`</sub>

### protection_sheets

- The load table and the protection table are written as CSV and as framed pages, even with nothing to list. <sub>`the_protection_reports_have_csv_and_pages`</sub>
- The two reports are named load-table and protection-table in requests, and are not part of the default PDF book. <sub>`the_protection_reports_are_requested_by_name`</sub>
- On the framed page a long reason continues on the rows below, so all of it can be read, and no heading is cut. <sub>`long_reasons_continue_on_the_rows_below`</sub>

### raster

- A sheet becomes a PNG whose size is the paper size times the requested pixels per millimetre. <sub>`a_sheet_becomes_a_png_of_the_paper_size`</sub>
- A region in millimetres crops the image, so the agent can zoom into one part of the sheet. <sub>`a_region_crops_the_image`</sub>
- An image larger than the limit is scaled down to fit, and the scale actually used is reported. <sub>`a_large_image_is_scaled_down_to_the_limit`</sub>
- A region outside the paper or with no area is refused. <sub>`an_empty_region_is_refused`</sub>

### Reports as drawing sheets

- The chart, its drawing page and the connection diagram of one strip show a terminal on another sheet that is joined only by a label. <sub>`one_strip_reports_follow_labels_to_other_sheets`</sub>
- A report page is an A4 landscape sheet with the JIS frame, the report title and a title block carrying project name, date and page number. <sub>`report_page_has_frame_title_and_title_block`</sub>
- Every column header and every cell of the data rows is drawn on the page. <sub>`report_page_draws_headers_and_all_cells`</sub>
- A table with no rows still produces exactly one page showing the column headers. <sub>`report_page_with_no_rows_still_shows_headers`</sub>
- Rows that do not fit on one page continue on further pages, each repeating the column headers and numbering pages n/N. <sub>`report_pages_split_and_repeat_headers`</sub>
- A cell longer than its column is cut off and ends with an ellipsis, so text never overruns the column. <sub>`report_page_truncates_cells_wider_than_the_column`</sub>
- Column widths follow the given ratios; without ratios the columns are equal in width. <sub>`report_page_column_widths_follow_ratios`</sub>
- Special XML characters in the data are escaped so the page stays valid SVG. <sub>`report_page_escapes_xml_special_characters`</sub>
- The terminal chart sheet carries the reference designator in its title and one table row per terminal, matching the chart data. <sub>`terminal_chart_sheet_matches_chart_rows`</sub>
- The framed terminal chart sheet draws its rows in the chart's own row order, so changing `row_order` really moves the rows down the drawing sheet instead of only relabelling them. <sub>`the_terminal_chart_sheet_draws_the_rows_in_the_chart_row_order`</sub>
- Asking for a terminal chart sheet of something that is not a terminal block yields no page at all. <sub>`terminal_chart_sheet_is_none_for_other_entities`</sub>
- The From-To wire list sheet uses the same columns and rows as the CSV report. <sub>`wire_list_sheet_matches_report_rows`</sub>
- The BOM sheet lists every part group with its reference designators and quantity. <sub>`bom_sheet_lists_parts_with_quantity`</sub>
- Exporting the BOM with a parts catalog fills the catalog columns in both the CSV and the PDF, and the CSV row count includes the total row. <sub>`exporting_the_bom_with_a_catalog_fills_the_catalog_columns`</sub>
- The cross-reference sheet lists each net with the pins it connects and the sheet it appears on. <sub>`xref_table_sheet_lists_nets_and_pins`</sub>
- The cover page shows the project name, every sheet with its drawing number, and the newest revision of the whole project. <sub>`cover_page_shows_project_sheets_and_latest_revision`</sub>
- A project without any revision says so on the cover instead of leaving the line blank. <sub>`cover_page_states_when_there_is_no_revision`</sub>
- Exporting a report as CSV returns the same table the drawing sheet shows, and reports how many body rows it wrote. <sub>`a_csv_export_returns_the_table_and_its_row_count`</sub>
- Asking for the terminal chart of the whole project puts the reference designator of each terminal block in the first column. <sub>`a_project_wide_terminal_chart_names_the_terminal_block_in_each_row`</sub>
- Exporting a report as PDF binds the framed drawing pages into one PDF file and reports the page count. <sub>`a_pdf_export_binds_the_framed_pages_into_one_file`</sub>
- The terminal connection diagram is a drawing, so it cannot be exported as CSV and says so. <sub>`the_terminal_connection_diagram_has_no_csv_form`</sub>
- Pointing a terminal report at something that is not a terminal block fails instead of writing an empty file. <sub>`a_terminal_report_of_an_unknown_block_fails`</sub>
- Every other report ignores the terminal selection and always covers the whole project. <sub>`other_reports_always_cover_the_whole_project`</sub>
- The cross-reference CSV carries the same column headings as its drawing sheet. <sub>`the_cross_reference_csv_has_the_same_columns_as_its_sheet`</sub>
- The PLC I/O report is available as CSV and as a framed drawing sheet, with one row per assigned I/O point. <sub>`the_plc_io_report_has_one_row_per_assigned_point`</sub>
- Report kinds are serialized with the same kebab-case names the CLI and Link API use. <sub>`report_kind_json_names_match_cli_spelling`</sub>
- The panel placement table can be written as CSV, one row per footprint with its item number, position and rail. <sub>`the_panel_placement_table_is_available_as_csv`</sub>
- The panel placement table also comes as a framed A4 drawing sheet, so it can be bound with the drawings. <sub>`the_panel_placement_table_is_available_as_a_drawing_sheet`</sub>
- A project with no panel sheet still produces the placement table, with the column headings and no rows. <sub>`the_panel_placement_table_of_a_project_without_panels_is_empty`</sub>
- With a stroke font every report page, of every kind, is lettered with strokes and keeps no text element. <sub>`every_report_page_uses_the_stroke_font`</sub>
- After writing the reports of a project with a stroke font, the reports of a project without one are exactly what they would be on their own. <sub>`the_stroke_font_of_one_project_does_not_leak_into_the_next_reports`</sub>
- A report saved as CSV starts with the byte order mark, while the CSV text handed to programs does not. <sub>`only_the_saved_csv_has_a_byte_order_mark`</sub>
- The cover page lists no layout-comparison copy, and a revision written only on a copy is not shown as the newest one. <sub>`the_cover_page_ignores_layout_comparison_copies`</sub>
- The sheet numbers on the cover follow the order in the project, so they match the sheet numbers in drawing addresses even when a copy sits between sheets. <sub>`the_cover_page_keeps_the_project_sheet_numbers`</sub>
- The assignment table of the chosen PLC module is exported as a CSV file that imports back with the same values. <sub>`an_exported_assignment_table_imports_back`</sub>
- With only one PLC module in the project, the assignment table is exported without choosing a module. <sub>`the_only_plc_module_needs_no_choice`</sub>
- With two or more PLC modules, exporting the assignment table without choosing one is refused. <sub>`several_plc_modules_need_a_choice`</sub>
- The cable list shows each cable with its part, cores, gauge, length, the devices at both ends of its wires, used and spare cores, shield and sheet. <sub>`the_cable_list_shows_ends_used_and_spare_cores`</sub>

### Terminal connection diagrams

- The terminal strip is drawn as one numbered box per terminal, stacked from top to bottom in terminal order. <sub>`the_strip_stacks_one_numbered_box_per_terminal`</sub>
- The terminal diagram follows the same row order as the chart (the editor): when `row_order` groups the jumpered poles first, the strip's boxes stack in that order too, not plain terminal-number order. <sub>`the_strip_follows_the_chart_row_order_not_plain_terminal_order`</sub>
- The outside of the panel is drawn to the left of the strip and the inside to the right, each under its own caption. <sub>`the_outside_is_on_the_left_and_the_inside_on_the_right`</sub>
- A terminal with nothing wired to it stays in the strip as a lightly filled box marked as a spare. <sub>`a_spare_terminal_stays_in_the_strip_lightly_filled`</sub>
- A terminal fed only by a cable core is drawn as a wired terminal, not as a spare. <sub>`a_cable_fed_terminal_is_not_drawn_as_a_spare`</sub>
- Wires of the same harness are gathered into one bracket at the outer end of their lead lines, labelled with the harness name. <sub>`wires_of_one_harness_are_gathered_into_a_bracket`</sub>
- A wire that belongs to no harness gets no bracket at all. <sub>`a_wire_without_a_harness_gets_no_bracket`</sub>
- A saddle jumper between neighbouring terminals is drawn as a vertical link on the inside edge of the terminal boxes. <sub>`a_jumper_is_drawn_on_the_inside_edge_of_the_boxes`</sub>
- Each lead line carries the wire it stands for: colour, gauge in sq and part number, written small under the line. <sub>`each_lead_line_carries_the_wire_specification`</sub>
- A terminal whose inside and outside are swapped is drawn with its two wires on the opposite sides; the other terminals stay where they were. <sub>`a_swapped_terminal_draws_its_wires_on_the_opposite_sides`</sub>
- A multi-level terminal block's diagram labels each box with its full level-letter terminal number (1a, 1b, 2a, 2b, ...), so the two levels are never drawn as if they were the same terminal. <sub>`a_multilevel_terminal_block_labels_boxes_with_the_level_letter`</sub>
- A multi-level terminal block's diagram shows the levels as columns: the terminal strip is split into one column per level, level a on the left, and each terminal's box sits in its own level's column. <sub>`a_multilevel_terminal_diagram_draws_each_level_as_a_column`</sub>
- Each level column of a multi-level terminal diagram is headed by its level letter, so a reader can tell which column is which level without reading the box numbers. <sub>`a_multilevel_terminal_diagram_heads_each_level_column_with_its_letter`</sub>
- A jumper linking two poles of the same level ("1a-2a") skips over the other level's row in between ("1b"), so it is routed through a lane beyond every row's lead line — never through the zone where that in-between row's own lead line runs. <sub>`a_same_level_jumper_that_skips_a_row_never_crosses_the_skipped_rows_lead_line`</sub>
- A jumper between the two levels of one pole ("1a-1b") always links physically adjacent rows (levels cluster together), so it still uses the same close lane a single-level block would, right next to the boxes. <sub>`a_cross_level_jumper_between_adjacent_rows_uses_the_same_near_lane_as_single_level`</sub>
- Two same-level jumpers on different levels ("1a-2a" and "1b-2b") each skip over the other level's row, so each gets its own lane: the lanes are distinct, and neither one falls in the zone where any row's lead line runs. <sub>`each_level_gets_its_own_distinct_jumper_lane`</sub>
- Every per-level jumper lane sits outside the 20 mm harness zone (where the brackets and harness names are drawn) and still inside the printable page, on a 2-level and on a 3-level block alike, so a lane never runs over a harness name and never falls off the paper. <sub>`every_jumper_lane_clears_the_harness_zone_and_stays_inside_the_page`</sub>
- The inside connection labels are shortened by exactly the width of the lane band, so the text can never reach the lanes; on a single-level block the band is zero and the label width is unchanged. <sub>`the_inside_label_width_reserves_the_lane_band`</sub>
- Even with same-level jumpers that skip rows, the staggered strip (one box per row, columns by level) keeps its outside-left/inside-right layout: box columns and lead-line directions are unaffected by which lane a jumper's line happens to use. <sub>`the_staggered_layout_keeps_outside_left_and_inside_right_with_skipping_jumpers`</sub>
- A single-level terminal diagram gets no level heading, because it has only one column of terminals. <sub>`a_single_level_terminal_diagram_has_no_level_heading`</sub>
- Terminals that do not fit on one page continue on the next, and each page title states the range of terminals it holds. <sub>`terminals_that_do_not_fit_continue_on_the_next_page`</sub>
- The page title's terminal range names the smallest and largest terminal on that page, so it still reads as a range when a row order such as jumper order puts the rows out of terminal-number sequence. <sub>`the_page_title_range_names_the_smallest_and_largest_terminal_on_the_page`</sub>
- Every terminal block gets exactly one page; anything that is not a terminal block gets none. <sub>`one_page_per_terminal_block_and_none_for_anything_else`</sub>
- A terminal diagram page is an A4 landscape sheet with the JIS frame and a title block naming the terminal block. <sub>`the_page_has_the_frame_and_a_title_block`</sub>
- The terminal diagram is offered as a report named terminal-diagram, spelled the same way in the CLI, Link API and MCP. <sub>`the_terminal_diagram_is_a_report_named_terminal_diagram`</sub>
- A project without any terminal block still yields one page, so the report is never empty. <sub>`a_project_without_terminal_blocks_still_yields_one_page`</sub>


## Automation APIs (MCP / REST)


### Agent REST endpoints

- POST /agent/send runs an assistant turn and the conversation list reflects the new messages. <sub>`send_runs_a_turn_and_conversations_reflects_it`</sub>
- Sending to a non-existent conversation id returns 400 instead of creating garbage. <sub>`send_to_unknown_conversation_is_400`</sub>
- Cancel and undo-turn endpoints take a stable turn id and reject turns with nothing to roll back. <sub>`cancel_and_undo_turn_respond`</sub>
- After the user took a turn back with the normal undo, undoing it from the chat leaves a newer turn alone. <sub>`undoing_an_old_turn_does_not_touch_a_newer_turn`</sub>
- Undoing a longer old turn does not mark a newer turn as undone when that turn's edits stay in the drawing. <sub>`undoing_an_old_turn_keeps_a_newer_turn_undoable`</sub>
- After the application is restarted and the drawing is opened again, its older chat turns no longer offer undo, so they cannot take back edits made since. <sub>`turns_of_an_earlier_session_cannot_be_undone_after_reopening`</sub>
- When the agent imports another drawing during a turn, undoing the turn takes back every edit it made after the import. <sub>`a_turn_that_imported_a_drawing_is_undone_completely`</sub>
- When older edits are taken back with the normal undo while a turn runs, undoing the turn still takes back all of its own edits. <sub>`a_turn_during_which_older_edits_were_undone_is_undone_completely`</sub>
- A turn that only redid older edits has nothing of its own to undo; the turn that made those edits can be undone instead. <sub>`a_turn_that_only_redid_older_edits_has_nothing_to_undo`</sub>
- A turn taken back with the normal undo no longer counts as applied, the turn before it still does, and a redo makes the turn undoable again. <sub>`the_normal_undo_and_redo_change_which_turns_are_applied`</sub>
- When the user takes back the undo of a turn, the turn counts as applied again and can be undone again; a redo takes that away. <sub>`undoing_the_undo_of_a_turn_makes_it_undoable_again`</sub>
- When two conversations overlapped, an edit taken back through one turn is not taken back again through the other, so a later manual edit stays. <sub>`an_edit_shared_by_two_turns_is_taken_back_only_once`</sub>
- GET /agent/live-turns lists only the turns whose edits are in the drawing, with their number, and follows undo and redo. <sub>`live_turns_follow_the_drawing`</sub>
- Once an edit of a turn is older than the 200 edits that can be undone, the turn stays marked as applied and its undo is refused without changing the drawing. <sub>`a_turn_older_than_the_undo_limit_is_refused`</sub>
- Undoing a turn rolls back exactly the agent's edits through the command engine, keeping a manual edit the user made during the turn. <sub>`undo_turn_rolls_back_agent_edits_and_keeps_the_manual_edit`</sub>
- If a manual edit removed what the turn touched, the rollback is refused with a conflict error and the drawing is left untouched. <sub>`undo_turn_refuses_a_conflicting_rollback`</sub>
- GET /agent/events streams conversation events over SSE, in the same shape as the Tauri agent:event. <sub>`events_endpoint_streams_agent_events`</sub>
- Saving and loading a project carries the chat history alongside (.chat.json). <sub>`save_and_load_carry_the_chat_history`</sub>
- Loading a project cancels any running turn first, so the agent never edits the wrong document. <sub>`load_cancels_a_running_turn`</sub>
- Requests from external web origins are rejected; local origins and non-browser clients (no Origin header) pass. <sub>`external_origins_are_rejected_but_local_and_originless_pass`</sub>
- The origin guard treats only loopback hosts (localhost/127.0.0.1) as local. <sub>`local_origin_predicate_matches_only_loopback_hosts`</sub>
- The drawing context given to the agent summarizes the active sheet (name, nets, entity count). <sub>`drawing_context_summarizes_the_active_sheet`</sub>
- The agent is told to work on the sheet shown on screen; without one, or when it no longer exists, the first sheet is used. <sub>`drawing_context_uses_the_sheet_on_screen`</sub>
- The drawing context states the scale of a panel layout sheet and none for a schematic sheet. <sub>`drawing_context_states_the_scale_of_a_panel_sheet`</sub>
- A clean drawing reports zero errors and zero warnings in the drawing context. <sub>`drawing_context_reports_a_clean_drawing_as_no_diagnostics`</sub>
- The drawing context summarizes verification: severity counts plus the first few findings. <sub>`drawing_context_summarizes_the_verification_result`</sub>
- AI settings endpoints persist changes and apply them to the agent manager. <sub>`settings_endpoints_persist_and_apply`</sub>
- DELETE /agent/conversations/{id} deletes one conversation of a saved project from the list and from its history file, without saving the project. <sub>`delete_one_conversation_updates_the_history_file`</sub>
- After deleting all conversations of an opened project, saving and reopening it does not bring them back. <sub>`deleted_conversations_stay_deleted_after_save_and_reopen`</sub>
- After a drawing is restored for its original file, deleting a conversation also removes it from the history beside that file. <sub>`deleting_after_a_restore_reaches_the_history_file_of_the_original`</sub>
- Restoring a drawing that was never saved starts without conversations, and a history file of the previous project is left alone. <sub>`restoring_an_unsaved_drawing_starts_without_conversations`</sub>
- Saving over a copy made before a delete, with no conversation left, does not keep the deleted conversation in that copy. <sub>`saving_with_no_conversation_drops_deleted_ones_from_an_existing_history`</sub>
- A web page of another origin cannot delete conversations. <sub>`delete_from_a_foreign_origin_is_403`</sub>

### arrange_api

- The arrange tool is advertised and its description says that one undo restores the drawing. <sub>`the_arrange_tool_is_advertised`</sub>
- Arranging two squeezed parts over MCP moves them apart, reroutes the wire and one undo restores every entity. <sub>`arranging_over_mcp_moves_reroutes_and_undoes_in_one_step`</sub>
- The Link API arrange endpoint gives the same reply shape and refuses bad options with 400 and no change. <sub>`the_link_api_arranges_and_refuses_bad_options`</sub>
- The reply lists the nets that kept their wire shape under `kept_shape`; it is an empty list when every cluster could be routed. <sub>`the_reply_has_an_empty_kept_shape_when_everything_is_routed`</sub>
- The tool description tells that unroutable clusters keep their shape and come back as `kept_shape`. <sub>`the_arrange_tool_description_mentions_kept_shape`</sub>
- A sheet with a cable is refused over MCP and over the Link API, and the drawing and its revision stay as they were. <sub>`a_refused_arrange_changes_nothing`</sub>
- Arranging a sheet that is already arranged applies no edit at all: no new undo step and no change of revision. <sub>`arranging_an_arranged_sheet_applies_no_edit`</sub>
- When the drawing changes once between planning and applying, the arrange plans again and applies on the new drawing as one edit. <sub>`arrange_plans_again_after_one_concurrent_edit`</sub>
- When the drawing keeps changing, the arrange gives up after three tries with a message and applies nothing of its own. <sub>`arrange_gives_up_when_the_drawing_keeps_changing`</sub>
- When another drawing is opened while the arrange is being planned, it reports that and changes nothing, even if the sheet has the same id. <sub>`arrange_never_touches_a_drawing_opened_meanwhile`</sub>
- When the AI answer is cancelled while its arrange is still being planned, nothing is changed afterwards; a request from outside the answer is not affected. <sub>`an_arrange_of_a_cancelled_answer_changes_nothing`</sub>

### connections_api

- GET /api/v1/connections lists the connections, and a length written by its key is read back. <sub>`a_length_written_by_key_is_read_back`</sub>
- GET /api/v1/connections narrows the list by device, cable and net. <sub>`the_list_is_narrowed_by_device_cable_and_net`</sub>
- An agent reads the connections, records a length and an end treatment by key, and one undo takes both back. <sub>`the_agent_tools_read_and_record_connection_data`</sub>
- An agent that names two terminals without a connection gets an error, and the drawing does not change. <sub>`the_agent_tool_refuses_terminals_without_a_connection`</sub>
- POST /api/v1/net-order lists the terminals of the net, previews an order without editing, and shows the order once it is set. <sub>`the_order_route_reads_and_previews_an_order`</sub>
- An agent reads the order of a net, sets a new one, and gets the reason when an order leaves out a terminal. <sub>`the_agent_tools_read_and_set_an_order`</sub>

### derived_api

- The wire numbers of a sheet asked over the Link API include a number borrowed from another sheet, and follow an edit made on that other sheet. <sub>`borrowed_wire_numbers_follow_edits_on_the_other_sheet`</sub>

### derived_cost

- Measurement only: the time of each read and of an edit on a drawing of 48 sheets and 43,000 wires. <sub>`measure_reads_and_edits_of_a_large_drawing`</sub>
- Measurement only: an edit followed by the wire number refresh of one sheet on a numbered drawing of 48 sheets whose supplies continue over every sheet. <sub>`measure_wire_numbers_across_sheets`</sub>
- Measurement only: the DC calculation of a drawing of 48 sheets with one supply and a chain of 12 relays spread over the sheets. <sub>`measure_the_project_wide_simulation`</sub>

### draft_api

- Both draft tools are advertised, and the draft description says that it is one edit with one undo, and both say that the source file is only read. <sub>`the_draft_tools_are_advertised`</sub>
- A draft adds exactly one sheet in one edit, and one undo removes it again. <sub>`a_draft_adds_one_sheet_and_one_undo_removes_it`</sub>
- After one undo the project is byte for byte what it was before the draft, also when the draft filled in a title block. <sub>`undo_after_a_draft_restores_the_project_bytes`</sub>
- Drafting the same request twice is refused the second time (the sheet name is in use) and changes nothing. <sub>`drafting_the_same_request_twice_is_refused`</sub>
- A source file that does not exist is refused with its path in the message, and nothing changes. <sub>`a_missing_source_file_is_refused_and_nothing_changes`</sub>
- Drafting and checking only read the source file: its bytes and its modification time stay the same. <sub>`the_source_file_is_not_modified`</sub>
- A request the planner refuses (a unit the source does not have) is an error and changes nothing. <sub>`a_refused_plan_changes_nothing`</sub>
- When the drawing changes once between planning and applying, the draft plans again and still adds one sheet in one edit. <sub>`a_draft_plans_again_after_one_concurrent_edit`</sub>
- When another drawing is opened while the draft is being planned, no sheet is added to it and the message says so. <sub>`a_draft_is_never_added_to_a_drawing_opened_meanwhile`</sub>
- When the drawing keeps changing, the draft gives up after three tries with a message and adds no sheet. <sub>`a_draft_gives_up_when_the_drawing_keeps_changing`</sub>
- Over MCP the draft tool adds the sheet and the check tool reports a half-drawn set as not ok, then ok once both sheets exist. <sub>`the_mcp_tools_draft_and_check`</sub>
- The Link API draft endpoint returns the plan summary with the new sheet id, and refuses bad bodies with 400 and no change. <sub>`the_link_api_drafts_and_refuses_bad_bodies`</sub>
- Two draft requests that together cover the source, then the check, all through the Link API: the check says ok. <sub>`two_drafts_and_a_check_through_the_link_api`</sub>
- Writes both drafted sheets as SVG for a look with a renderer (run by hand: `cargo test -p madake-mcp --test it draft_api:: -- --ignored`). <sub>`export_the_drafted_sheets_as_svg`</sub>
- planned_sheets is read by the MCP parameter type, including its hand-written reader, and a wrong type is refused. <sub>`planned_sheets_round_trips_through_the_mcp_params`</sub>
- The draft tool description tells the caller to pass the names of all sheets so that tags keep room for them. <sub>`the_draft_tool_description_mentions_planned_sheets`</sub>
- Through the Link API, planned_sheets reaches the planner: a blank entry is refused (400, and the planner's message names the field), and nothing changes. <sub>`the_link_api_reads_planned_sheets`</sub>
- Through the Link API, drafting three sheets with planned_sheets leaves no tag outside the frame, and without it the check lists the tag and says layout_ok is false while ok stays true. <sub>`the_check_reports_tags_outside_the_frame_through_the_link_api`</sub>
- The object form of a planned sheet (name, units, pins) and the string form both go through the MCP parameter type, and the planner reads the units of an object. <sub>`planned_objects_round_trip_through_the_mcp_params`</sub>
- A malformed planned_sheets entry is refused through the Link API (400) and through the MCP tool with a message that names planned_sheets and the entry's position, and nothing changes. <sub>`a_malformed_planned_entry_is_refused_naming_its_position`</sub>
- Through the Link API an object entry reaches the planner: a unit the source does not have is refused naming the entry, a good entry drafts the sheet. <sub>`the_link_api_reads_planned_objects`</sub>
- Through the MCP tool, a draft without title_block gets the sheet name as its drawing title, and one with planned_sheets and title_block fields gets the planned number and the given fields. <sub>`the_mcp_tool_fills_the_title_block`</sub>
- The MCP parameter type reads title_block and refuses an unknown title_block field, naming the field and title_block. <sub>`the_mcp_params_read_title_block_and_refuse_unknown_fields`</sub>
- Through the Link API, title_block overrides the default title, and an unknown title_block field is refused with 400, naming the field and title_block, and changes nothing. <sub>`the_link_api_reads_title_block`</sub>
- Through the MCP tool, an unknown title_block field is refused with a message that names the field and title_block, and nothing changes. <sub>`the_mcp_tool_refuses_an_unknown_title_block_field`</sub>
- The MCP parameter type reads spacer objects in a column, and a malformed entry is refused naming its column and entry. <sub>`spacers_round_trip_through_the_mcp_params`</sub>
- The draft tool description tells the caller that a column may hold {"gap_mm": n} spacers. <sub>`the_draft_tool_description_mentions_spacers`</sub>
- Through the MCP tool and the Link API, a spacer moves the unit down by exactly that many millimetres, neither reply carries the internal routing log, and a spacer at the end of a column is refused (400) with the column and entry, changing nothing. <sub>`spacers_reach_the_planner_through_the_mcp_tool_and_the_link_api`</sub>

### drawing_tools

- place_symbol returns the new part's pins with paper positions, so the agent can wire it without computing coordinates. <sub>`place_symbol_returns_the_pins_of_the_new_part`</sub>
- get_pins finds parts by reference or entity id and returns their pins and outline. <sub>`get_pins_finds_parts_by_reference_or_entity_id`</sub>
- The pin tools tell the agent to wire by pin name instead of computing pin coordinates. <sub>`the_pin_tools_tell_the_agent_not_to_compute_coordinates`</sub>
- connect_pins wires two pins by name with right-angle segments, and verification then finds no unconnected pin. <sub>`connect_pins_wires_two_pins_by_name`</sub>
- connect_pins passes the given via points in order. <sub>`connect_pins_passes_via_points`</sub>
- connect_pins refuses an unknown part, an unknown pin, an ambiguous reference and a pin wired to itself, and creates nothing. <sub>`connect_pins_refuses_bad_specifiers_and_creates_nothing`</sub>
- place_mate puts a plug/socket pair in one step, both carrying the designator without any reference warning, returns both outer connection points, and one undo removes the pair. <sub>`place_mate_puts_a_pair_that_one_undo_removes`</sub>
- connect_pins refuses a route that would run over a third pin and creates nothing, so no pin is joined to a net by accident. <sub>`connect_pins_refuses_a_route_over_another_pin`</sub>
- connect_pins takes a list of connections and draws them all in one call that one undo removes, so the agent can wire a whole sheet without one call per wire. <sub>`connect_pins_draws_a_list_of_connections_in_one_edit`</sub>
- If any connection in the list is wrong, connect_pins names its index and creates none of them. <sub>`connect_pins_list_is_all_or_nothing`</sub>
- place_mate takes a list of pairs and places them all in one call that one undo removes. <sub>`place_mate_places_a_list_of_pairs_in_one_edit`</sub>
- In a place_mate list, mates repeating the same reference without poles are numbered 1, 2, 3 in list order, an explicit pole wins, a lone reference gets none, and both halves carry the pole attribute. <sub>`place_mate_list_numbers_the_poles`</sub>
- place_mate numbering skips poles given explicitly for the same reference and treats a blank pole as none: [X, X pole "1", X] gets poles 2, 1, 3. <sub>`place_mate_numbering_skips_explicit_poles`</sub>
- connect_cable draws the LTE harness in one call: four board wires to a breakout, one line to the USB plug, cores mapped by pin order; the netlist has four nets, ERC finds no unconnected pin, and one undo removes it all. <sub>`connect_cable_draws_a_breakout_harness_in_one_edit`</sub>
- connect_cable with labels on the board side draws a labelled wire per core in one edit, answers the label names as the core ends, joins each core to its label net, refuses labels with single or a wrong count, and its description mentions labels. <sub>`connect_cable_labels_end_the_breakout_wires_at_net_labels`</sub>
- If any cable in the list is wrong, connect_cable names its index and draws none of them; a correct list is drawn in one edit. <sub>`connect_cable_list_is_all_or_nothing`</sub>
- connect_cable's description tells the agent that cores follow pin order and to use it instead of a fake breakout block. <sub>`connect_cable_is_described_for_the_agent`</sub>
- Regression test for Tasks 1-8 (already passes): place_symbol and get_pins show a port pin's contacts, and connect_pins between two ports gives get_netlist one net per contact. <sub>`two_ports_wired_by_connect_pins_give_one_net_per_contact`</sub>
- Regression test for Tasks 1-8 (already passes): connect_cable lands a harness on one port pin ("39.U3"); cores map to the same-named contacts and each core is its own net. <sub>`connect_cable_lands_on_a_port_pin`</sub>
- The tool descriptions tell the agent to draw a USB-like connector as one block pin with contacts and how to land a cable on it. <sub>`the_tools_describe_port_contacts`</sub>
- The schema agents get for execute_commands shows pin contacts but never the file-only kind "port_block" (the schemars skip on EntityRepr::PortBlock holds). <sub>`the_agent_schema_hides_port_block`</sub>
- Regression test for Tasks 1-8 (already passes): place_symbol with a connector on a block pin returns that pin 5 mm from the box edge, and the sheet image of such a block renders. <sub>`a_connector_pin_is_placed_five_millimetres_from_the_box`</sub>
- Regression test for Tasks 1-8 (already passes): place_symbol refuses an unknown connector kind and a connector name on a USB socket, with the reason. <sub>`place_symbol_refuses_a_bad_connector`</sub>
- place_symbol tells the agent which connector kinds exist, how to group terminal blocks and JST sockets with connector_ref, and to read pin positions with get_pins, both in its description and in the attrs schema. <sub>`place_symbol_describes_connectors`</sub>
- A block whose only pins have no numbers is keyed by pin name everywhere: place_symbol and get_pins return the name as the key and skip spacer and caption rows, connect_pins wires by name, verification finds no unconnected pin, and the netlist lists the pins by name. <sub>`a_block_of_unnumbered_pins_is_keyed_by_name_in_every_pin_tool`</sub>
- The place_symbol description tells the agent about unnumbered pins, spacer and caption rows and block_pin_text. <sub>`place_symbol_describes_unnumbered_pins_spacers_captions_and_the_text_size`</sub>
- place_symbol returns the reference that the application gave to a part placed without one. <sub>`place_symbol_returns_the_given_reference`</sub>
- connect_cable with a part number that has a core table in the parts database gives the cable that table's colours in the same edit. <sub>`connect_cable_takes_the_core_table_of_the_part`</sub>

### Frame templates (REST)

- GET /frame-templates lists the bundled frame templates with their names in both languages and the folder where the user can drop their own. <sub>`the_link_api_lists_the_bundled_frame_templates`</sub>
- The listed frame template carries the whole frame definition (paper, margin, zones, title-block cells and revision columns), so a client can preview it without reading any file. <sub>`a_listed_frame_template_carries_its_whole_definition`</sub>
- POST /commands with set_frame_template switches the whole project's frame, and one undo puts the previous frame back. <sub>`setting_the_frame_template_over_the_link_api_is_one_undo_step`</sub>
- The exported SVG follows the project's frame template: after switching to A4 portrait the title block is drawn 110 mm wide instead of 120 mm. <sub>`the_exported_svg_follows_the_projects_frame_template`</sub>
- A new project starts with the frame template picked as the global default in the app settings. <sub>`a_new_project_starts_with_the_default_frame_template_from_the_settings`</sub>
- Without a global default in the settings a new project leaves the frame unset, so it is drawn with the bundled JIS A3 frame. <sub>`a_new_project_without_a_default_setting_keeps_the_frame_unset`</sub>
- A blank default frame template in the settings is treated as "no default" instead of an unknown id. <sub>`a_blank_default_frame_template_setting_is_ignored`</sub>
- POST /frame-templates/save refuses with 400 a frame that reuses a bundled frame's id or whose id cannot be a file name, and writes nothing (the editor then asks for another name). <sub>`the_link_api_refuses_to_save_over_a_bundled_frame`</sub>

### frame_templates_logo_api

- The frame template list sent to the canvas carries the logo image of a user template as a data URI. <sub>`the_template_list_carries_the_logo_image_of_a_user_template`</sub>

### instance_guard

- A request carrying another app run's instance id is refused before it reaches the drawing, so an agent CLI left over from a crashed or restarted app cannot edit the new session. <sub>`a_request_from_an_earlier_app_run_is_refused`</sub>
- The agent's own requests (this run's id) and external clients without the header are served as before. <sub>`this_run_and_external_clients_are_served`</sub>
- Every app run gets its own instance id. <sub>`each_app_run_gets_its_own_instance_id`</sub>
- A web page from another site cannot reach the drawing through /mcp: the request is refused. <sub>`mcp_refuses_a_web_page_from_another_origin`</sub>
- A page served from this computer can use /mcp, the same as the Link API. <sub>`mcp_serves_a_page_from_this_computer`</sub>
- The assistant's own command-line tool connects over /mcp too, and is told only whether a file exists, because its replies go to an AI service. Outside clients get the path. <sub>`the_assistants_command_line_tool_does_not_get_the_path`</sub>
- A page that points its own domain name at this computer (DNS rebinding) is refused by the Link API and /mcp, although the browser sends no Origin. <sub>`a_request_for_another_host_name_is_refused`</sub>
- Requests addressed to this computer are served whatever the port, and so is a simple client that sends no Host. <sub>`a_request_for_this_computer_is_served`</sub>

### it

- Every test file in this folder is run: it is either a module of the merged binary or listed as its own test in Cargo.toml. <sub>`every_test_file_is_registered`</sub>

### REST Link API

- The REST parts endpoints support searching (sample data included), upserting, category filtering, deleting, and listing wire parts; a part with an unreadable rating is refused. <sub>`parts_endpoints_search_upsert_delete`</sub>
- GET /api/v1/verify returns the drawing's diagnostics as JSON (e.g. empty reference and unconnected pins). <sub>`verify_returns_diagnostics`</sub>
- GET /api/v1/verify/report returns the diagnostics together with the calculation state, its assumptions and the revision of the drawing it was calculated from. <sub>`verify_report_returns_the_state_and_assumptions`</sub>
- POST /api/v1/import/kicad replaces the open project with the converted schematic and returns a patch plus an import report. <sub>`import_kicad_replaces_project_and_reports`</sub>
- POST /api/v1/simulate/op solves the DC operating point and returns net voltages, component currents and rating findings; attribute overrides and shorts in the body change only that run, and a saved study case can be named by case_id (an unknown id is refused) (requires ngspice; skipped otherwise). <sub>`simulate_op_returns_result`</sub>
- POST /api/v1/export/pdf writes a valid PDF file to the requested path. <sub>`export_pdf_writes_pdf_file`</sub>
- POST /api/v1/export/dxf and /export/kicad write the sheet as DXF and .kicad_sch, and POST /api/v1/import/dxf reads the DXF back into a project with an import report. <sub>`export_dxf_kicad_and_import_dxf_round_trip`</sub>
- POST /api/v1/variants/start copies the sheet once per variant (one undo step) and returns each copy's id map; /variants/finish with a chosen sheet writes it back under the original ids and removes the copies, with null it only removes them; a count outside 1..=4 is rejected. <sub>`variants_start_and_finish_round_trip`</sub>
- POST /api/v1/variants/finish refuses a run whose copies no longer exist, a chosen sheet that is not one of the copies, and adopting after the original sheet was edited by hand during the comparison; discarding still works, and a count of 0 is rejected at start. <sub>`variants_finish_refuses_a_run_that_no_longer_matches_the_drawing`</sub>
- POST /api/v1/export/pdf-book writes one PDF holding the cover, every sheet and the requested reports. <sub>`export_pdf_book_writes_cover_sheets_and_reports`</sub>
- The terminal endpoints list the terminal blocks of the drawing and return one block's chart and check result. <sub>`terminal_endpoints_list_chart_and_check`</sub>
- POST /api/v1/export/report writes one report as CSV or as framed PDF pages, and refuses CSV for the graphical terminal diagram. <sub>`export_report_writes_csv_and_pdf_per_report`</sub>
- POST /api/v1/export/report fills the BOM's maker, name, price, amount and purchase columns from the parts database, and leaves them empty for a part number the database does not know. <sub>`export_report_bom_looks_part_numbers_up_in_the_parts_database`</sub>
- Without include_reports the PDF book holds every report, and an empty list leaves them all out. <sub>`export_pdf_book_attaches_every_report_unless_told_otherwise`</sub>
- POST /api/v1/simulate/op takes the devices to operate from the body and lists them in the result (requires ngspice; skipped otherwise). <sub>`simulate_op_takes_operated_devices`</sub>
- POST /api/v1/simulate/voltage-drops returns the limit and one row per load with its supply voltage and drop (requires ngspice; skipped otherwise). <sub>`voltage_drops_returns_the_limit_and_the_loads`</sub>
- POST /api/v1/import/dxf reads a Shift_JIS DXF file and keeps its Japanese text. <sub>`import_dxf_reads_a_shift_jis_file`</sub>
- Over REST one part can be read by its part number and only its 3D model path changed; an unregistered part number is refused. <sub>`one_part_is_read_and_its_3d_model_is_set`</sub>
- POST /api/v1/simulate/op without sheet_id returns every sheet's parts; with sheet_id it returns that sheet's parts, calculated with the source on another sheet (requires ngspice; skipped otherwise). <sub>`simulate_op_filters_the_project_result_by_sheet`</sub>
- POST /api/v1/export/report writes the harness table, the mark tube data and the wire cut list, and counts the data rows without the notes. <sub>`export_report_writes_the_manufacturing_outputs`</sub>

### Circuit macros (REST)

- POST /macros/save turns the selected entities into a macro file in the user's macros folder, and GET /macros lists it with its base point. <sub>`saving_a_selection_over_the_link_api_stores_a_macro_in_the_user_folder`</sub>
- POST /macros/apply drops the macro at the requested point as a single edit that one undo takes back, renumbering its reference designators so they do not clash. <sub>`applying_a_macro_over_the_link_api_is_one_undo_step`</sub>
- A macro saved with placeholders and value sets can be inserted over the Link API with one of them chosen, and the values land on the drawing in the same single edit. <sub>`applying_a_macro_with_a_value_set_over_the_link_api_fills_in_the_values`</sub>
- POST /macros/build turns the selection into a macro without writing any file, which is what the save dialog previews and what Cmd+C keeps in memory. <sub>`building_a_macro_does_not_write_a_file`</sub>
- POST /macros/apply-inline drops a macro handed over by value (the Cmd+C clipboard) as a single edit, renumbering its reference designators just like a stored macro. <sub>`applying_an_inline_macro_behaves_like_a_stored_one`</sub>
- An unknown macro id, an unknown variant key and an empty selection are all refused with 400 and leave the drawing untouched. <sub>`the_link_api_refuses_unknown_macros_variants_and_empty_selections`</sub>

### Edit origin (user / agent / mcp)

- Each entry point records who made the edit: the UI is a user edit, the agent's turn is an agent edit, and outside clients are mcp edits. <sub>`every_edit_path_records_who_made_the_change`</sub>
- The agent-turn marker nests and always clears, so edits after the turn are user edits again. <sub>`the_agent_turn_marker_nests_and_always_clears`</sub>
- The bridge the agent manager uses reverts only agent edits and reports how many were rolled back. <sub>`the_agent_bridge_reverts_only_agent_edits`</sub>

### PLC I/O (MCP tool / REST)

- PUT /plc/assignments replaces the whole I/O assignment table, and GET reads it back per module. <sub>`the_assignment_table_can_be_written_and_read_over_the_link_api`</sub>
- POST /plc/assignments/import loads a CSV of address, signal name and comment for one module, and one undo takes the whole import back. <sub>`a_csv_of_signal_names_can_be_imported_and_undone`</sub>
- A CSV whose rows do not have the three columns is refused with 400 and leaves the assignment table untouched. <sub>`a_malformed_csv_import_is_refused_with_a_bad_request`</sub>
- POST /plc/generate builds the I/O ladder page as a single edit: the new sheet carries the module symbol and one rung per point, and GET /plc/modules then lists the placed module. <sub>`generating_an_io_page_over_the_link_api_is_one_undo_step`</sub>
- Generation settings that cannot produce a drawing (a split unit of zero points) are refused with 400 and change nothing. <sub>`an_impossible_generation_setting_is_refused_with_a_bad_request`</sub>
- The PLC I/O report is exported through the ordinary report endpoint as "plc-io", listing one row per assigned point. <sub>`the_plc_io_report_is_exported_like_any_other_report`</sub>
- The PLC tools tell the agent what the assignment table is for and that generating a page is one undo step. <sub>`the_plc_tools_explain_the_assignment_table_and_the_generated_page`</sub>

### project_tools

- A project saved with save_project opens again with open_project, replacing the drawing that was open. <sub>`a_saved_project_opens_again_and_replaces_the_open_drawing`</sub>
- Opening a drawing of an older format returns the notices of the conversion once; the saved drawing opens without them. <sub>`opening_an_old_drawing_returns_the_conversion_notices`</sub>
- Opening a missing file or a file that is not a MadakeCAD project fails with the reason and leaves the open drawing as it was. <sub>`opening_a_missing_or_foreign_file_fails_and_keeps_the_drawing`</sub>
- The in-app agent's own tool window (no agent manager attached) cannot open a project, because that would replace the drawing under its own running turn. <sub>`the_in_app_tool_window_cannot_open_a_project`</sub>
- While an agent turn is running, open_project refuses instead of cancelling that turn, so an agent connected over MCP cannot cut off its own reply. <sub>`opening_is_refused_while_an_agent_turn_is_running`</sub>
- Saving from the in-app tool window writes the drawing only; the chat history is saved only where the agent manager is attached. <sub>`saving_without_the_agent_manager_writes_the_drawing_only`</sub>
- The MCP server offers open_project and save_project, and their descriptions say which file types they take and that opening replaces the drawing. <sub>`the_server_offers_open_and_save_with_clear_descriptions`</sub>
- When several saves of one drawing overlap while it is being edited, the file ends up holding the newest drawing, and the backup file can be opened too. <sub>`overlapping_saves_leave_the_newest_drawing_in_the_file`</sub>

### provider_api

- The settings screen learns which provider is selected and whether a key is saved, but never the key itself. <sub>`the_settings_screen_never_receives_the_api_key`</sub>
- Removing the saved key flips the "saved" flag back, so the settings screen shows it is gone. <sub>`removing_the_saved_key_flips_the_saved_flag_back`</sub>
- An empty key box is refused with an error instead of storing a useless entry. <sub>`an_empty_key_box_is_refused`</sub>
- The connection test answers with a readable reason instead of failing the request itself. <sub>`the_connection_test_answers_with_a_readable_reason`</sub>
- Choosing the Anthropic API through the settings endpoint is reflected in the provider status. <sub>`choosing_the_anthropic_api_is_reflected_in_the_provider_status`</sub>
- If the OS keychain does not answer, the settings screen still opens and says why. <sub>`a_keychain_that_never_answers_does_not_freeze_the_settings_screen`</sub>

### reroute_api

- The reroute tool says in Japanese that connections stay, that it is one undo step, and what it returns. <sub>`the_reroute_tool_is_advertised_with_its_promises`</sub>
- The reroute tool applies its change as one edit, and one undo brings back exactly the original entities with their ids. <sub>`the_tool_applies_one_batch_and_one_undo_restores_the_original`</sub>
- Asking for a net that does not exist changes nothing, adds no undo step, and the reply says so. <sub>`naming_an_unknown_net_changes_nothing`</sub>
- A sheet with no wires gives an empty reply and no edit, not an empty batch. <sub>`a_sheet_without_wires_gives_an_empty_reply_and_no_edit`</sub>
- POST /api/v1/route/reroute gives the same reply shape as the tool, applies one batch, and one undo restores the original entities. <sub>`the_endpoint_applies_one_batch_and_one_undo_restores_the_original`</sub>
- The endpoint answers 400 for a sheet id that does not exist. <sub>`the_endpoint_rejects_an_unknown_sheet`</sub>
- The reroute tool refuses a grid spacing of zero with an error and changes nothing. <sub>`the_tool_refuses_a_zero_grid_and_changes_nothing`</sub>
- POST /api/v1/route/reroute answers 400 with a message naming the setting when a cost is negative. <sub>`the_endpoint_refuses_a_negative_cost`</sub>
- A wire that is linked to a FreeCAD object is kept by the reroute, so the link keeps its wire. <sub>`a_wire_linked_to_freecad_is_kept`</sub>

### rules_settings_api

- Over REST the terminal capacity of a registered part is saved, impossible values are refused, and the reference values of the electrical settings are read. <sub>`terminal_capacity_and_electrical_reference_over_rest`</sub>

### search_api

- GET /search finds every kind of target across the project and returns each hit with the sheet and zone to jump to. <sub>`searching_over_the_link_api_returns_located_hits`</sub>
- The kinds parameter narrows the search to the chosen filter chips, and an unknown filter name is rejected instead of guessed. <sub>`the_kinds_parameter_narrows_the_search`</sub>
- An empty query returns no hits at all, so the search bar never dumps the whole drawing. <sub>`an_empty_query_returns_nothing`</sub>
- GET /devices returns the reference-designator tree the device navigator draws, with each function's terminals and location. <sub>`the_device_tree_comes_back_over_the_link_api`</sub>
- A drawing with nothing on it has an empty device tree rather than an error. <sub>`an_empty_drawing_has_an_empty_device_tree`</sub>

### session_state

- The drawing open at startup has no save location and nothing unsaved. <sub>`the_drawing_at_startup_has_no_path_and_nothing_unsaved`</sub>
- An edit makes the drawing unsaved, and undoing back to the saved content clears it again. <sub>`undoing_back_to_the_saved_content_clears_unsaved`</sub>
- Adding something and undoing it also returns to "nothing unsaved". <sub>`undoing_an_addition_clears_unsaved`</sub>
- Opening through the window or the Link API (madake open) gives the drawing that file's path. <sub>`opening_sets_the_path_of_the_opened_file`</sub>
- Opening with the MCP tool gives the drawing that file's path. <sub>`opening_with_the_mcp_tool_sets_the_path`</sub>
- Importing a KiCad or DXF file from the window leaves the drawing without a path and unsaved. <sub>`importing_from_the_window_leaves_no_path`</sub>
- Importing through the Link API (madake open of a KiCad or DXF file) leaves no path. <sub>`importing_through_the_link_api_leaves_no_path`</sub>
- An agent or MCP client that replaces the drawing with an import leaves no path, so the previous file cannot be overwritten. <sub>`importing_with_the_mcp_tools_leaves_no_path`</sub>
- A new project has no path and nothing unsaved. <sub>`a_new_project_has_no_path`</sub>
- Saving from the window, the Link API or MCP sets the written file as the path and clears unsaved. <sub>`every_way_of_saving_sets_the_path`</sub>
- A save that fails keeps the previous path and the unsaved flag. <sub>`a_failed_save_keeps_the_state`</sub>
- A save that names a drawing which has since been replaced writes nothing. <sub>`saving_a_replaced_drawing_to_its_old_path_is_refused`</sub>
- Replacing the engine's drawing without telling the session never keeps the previous path. <sub>`a_replacement_that_skips_the_session_has_no_path`</sub>
- Each open document gets its own id, and edits and saves keep it. <sub>`each_document_has_its_own_recovery_id`</sub>
- A restored autosave keeps its original path, counts as unsaved and does not write that file. <sub>`restoring_keeps_the_original_path_and_leaves_the_file_alone`</sub>
- A relative path is kept as an absolute one, so a later save goes to the same file. <sub>`a_relative_path_is_remembered_as_absolute`</sub>
- The Link API status route and the MCP status tool report the path and the unsaved flag. <sub>`status_reports_path_and_unsaved`</sub>
- An autosave is filed under the path of the drawing being saved, never one the window remembers from before. <sub>`an_autosave_snapshot_carries_the_path_of_the_open_drawing`</sub>
- The state is announced after a save, a replacement and a pause in editing. <sub>`state_changes_are_announced`</sub>
- Saving over a KiCad or DXF file name is refused, so importing a file and saving to the same name cannot destroy it. <sub>`saving_to_a_kicad_or_dxf_name_is_refused`</sub>
- A file that cannot be opened leaves the path, the unsaved flag and the drawing's id as they were. <sub>`a_failed_open_keeps_the_state`</sub>
- A drawing that was replaced without telling the session can still be saved under a name the user chooses. <sub>`a_replacement_that_skips_the_session_can_be_saved`</sub>
- A save request to the Link API can name the drawing it means; if another drawing has replaced it, nothing is written. <sub>`a_link_api_save_can_name_the_drawing`</sub>
- Saves and replacements are announced at once even while edits keep arriving. <sub>`a_save_is_announced_while_edits_keep_arriving`</sub>
- When an MCP client imports a file, the chat of the previous drawing is closed and its history file is no longer touched. <sub>`an_import_over_mcp_leaves_the_previous_chat_history_alone`</sub>
- While the assistant is answering, an outside MCP client cannot import over its drawing; the turn keeps running. <sub>`an_outside_import_is_refused_while_a_turn_is_running`</sub>
- When the assistant itself imports a file, its own answer goes on with the new drawing, and the previous drawing's history file is left as it was. <sub>`an_import_by_the_assistant_keeps_its_own_turn_only`</sub>
- The in-app assistant's import tool also closes the previous drawing's chat, so deleting a conversation later does not rewrite the previous history file. <sub>`the_in_app_import_tool_closes_the_previous_chat`</sub>

### sheet_image

- The sheet image is a PNG of the whole sheet at 4 px/mm by default, and a region in millimetres zooms into part of it. <sub>`the_sheet_image_is_a_png_of_the_sheet_or_a_region`</sub>
- Backends that cannot show tool images (API and Copilot routes through the tool bridge) get a short note instead of a huge base64 string. <sub>`the_bridge_replaces_the_image_with_a_short_note`</sub>
- The tool tells the agent to look at the drawing after editing it. <sub>`the_image_tool_tells_the_agent_to_look_after_editing`</sub>

### split_devices_api

- Every report names two parts with the same reference by their location, even when the drawing shows the reference alone. <sub>`every_report_tells_two_parts_with_the_same_reference_apart`</sub>
- The netlist, lists, search and checks that the app, command line and other programs read name each part by its location as well. <sub>`every_answer_for_other_programs_tells_the_parts_apart`</sub>
- Exported drawings (SVG, DXF and KiCad) carry the location too, so the parts stay apart on paper and in other programs. <sub>`exported_drawings_tell_the_parts_apart`</sub>
- The drawing itself keeps the reference alone, and a drawing without function and location is exported exactly as it is stored. <sub>`the_stored_drawing_and_drawings_without_locations_stay_as_they_are`</sub>
- Importing an exported pair of panels back keeps the two relays apart. <sub>`a_round_trip_keeps_the_parts_apart`</sub>
- A tool that places or wires parts answers with the full name and takes it back, and refuses the reference that fits two parts. <sub>`tools_take_the_names_they_print`</sub>

### stroke_fonts_api

- The Link API serves the bundled stroke font's glyphs by id, and answers 404 for a font that is not bundled. <sub>`stroke_fonts_are_served_by_id`</sub>
- Through POST /commands, set_text_font selects a bundled stroke font for the project and answers with the text_font_changed patch. <sub>`set_text_font_runs_through_the_commands_endpoint`</sub>
- Through POST /commands, set_text_font with a font that is not bundled is refused and the project keeps the system font. <sub>`set_text_font_with_an_unknown_id_is_refused_through_the_commands_endpoint`</sub>

### User symbol library (REST)

- GET /symbols lists the bundled library and the user's own symbols together, with the user symbols last and always in the "user" category. <sub>`the_link_api_lists_bundled_and_user_symbols_together`</sub>
- GET /symbols/user lists only the user's symbols and says where the folder is, so a client can offer "open the symbols folder". <sub>`the_link_api_lists_the_user_symbols_with_their_folder`</sub>
- A user symbol saved over the Link API is immediately placeable on a sheet and its pins take part in the checks, exactly like a bundled symbol. <sub>`a_saved_user_symbol_can_be_placed_like_a_bundled_one`</sub>
- Editing a user symbol changes the parts already placed in the drawing: the drawing keeps no snapshot of the definition, it only stores the symbol id. <sub>`editing_a_user_symbol_changes_the_parts_already_placed`</sub>
- Saving an invalid symbol answers with every reason at once and writes no file, so the library never holds a half-fixed definition. <sub>`saving_an_invalid_user_symbol_returns_every_reason_and_writes_nothing`</sub>
- A symbol whose id is already taken by a bundled symbol is refused, so dropping a file can never silently change the drawings that use that symbol. <sub>`a_user_symbol_may_not_take_a_bundled_symbol_id`</sub>
- The symbol library lives outside the undo history: undoing after a save takes back the last drawing edit, not the saved symbol. <sub>`the_symbol_library_is_outside_the_undo_history`</sub>
- Deleting a user symbol that parts in the drawing still use is refused (and says how many), unless the caller insists with force. <sub>`deleting_a_user_symbol_in_use_is_refused_unless_forced`</sub>
- An unused user symbol is deleted right away. <sub>`deleting_an_unused_user_symbol_succeeds`</sub>
- Duplicating a symbol returns a draft with a free id and a "copy" name; nothing is written until the draft is saved. <sub>`duplicating_a_symbol_returns_a_draft_that_is_not_saved_yet`</sub>
- Duplicating a symbol that does not exist answers with an error instead of an empty symbol. <sub>`duplicating_an_unknown_symbol_is_an_error`</sub>
- A broken file in the symbols folder never stops the listing: the good symbols still load and the broken file is reported with its path and reason. <sub>`a_broken_file_in_the_symbols_folder_is_reported_by_the_api`</sub>
- Editing a user symbol's file outside the app changes the next netlist, even though the drawing itself has not changed. <sub>`editing_a_symbol_file_is_not_hidden_by_remembered_results`</sub>
- A symbol file changed in the middle of a calculation and then put back does not leave half-old tables behind for the next report. <sub>`a_symbol_file_changed_during_a_calculation_leaves_nothing_behind`</sub>

### Start templates (REST)

- GET /templates lists the bundled start templates with their names in both languages. <sub>`the_link_api_lists_the_bundled_templates`</sub>
- POST /templates/apply drops the template on the sheet as a single edit that one undo takes back. <sub>`applying_a_template_over_the_link_api_is_one_undo_step`</sub>
- Applying without a sheet id targets the first sheet, and an unknown template id is refused with 400. <sub>`the_link_api_defaults_to_the_first_sheet_and_refuses_unknown_templates`</sub>

### Tidy metrics (MCP tool / REST)

- The tidy metrics tool tells the agent it is the target to aim at while tidying, and names the three things it counts. <sub>`the_tidy_metrics_tool_is_advertised_as_the_tidy_loop_target`</sub>
- GET /api/v1/tidy-metrics returns the sheet's crossing, label overlap, symbol overlap and off-grid counts as JSON. <sub>`tidy_metrics_endpoint_returns_the_four_counts`</sub>
- The tidy metrics also list each counted problem (kind, entities, text, place), so the agent can find what to fix; the list is capped and says how many were left out. <sub>`tidy_metrics_list_each_problem_with_its_place`</sub>
- A wire number shown from another sheet is measured like any printed text: a text on top of it counts as an overlap, in the metrics and before and after a reroute. <sub>`a_number_shown_from_another_sheet_counts_as_an_overlapping_text`</sub>

### tool_bridge

- The API route sees exactly the same tools as the Claude Code CLI route, so neither is missing a feature. <sub>`the_api_route_sees_the_same_tools_as_the_cli_route`</sub>
- Every bridged tool carries a description and an object-shaped input schema. <sub>`every_bridged_tool_has_a_description_and_an_object_schema`</sub>
- An edit made through the bridge lands in the document and can be undone like any other edit. <sub>`an_edit_through_the_bridge_lands_in_the_document_and_can_be_undone`</sub>
- A multi-pin device with named pins is placed in a single call by passing its pin table in attrs. <sub>`a_block_with_named_pins_is_placed_in_one_call`</sub>
- A block whose pin table is broken comes back as an error instead of a blank box on the sheet. <sub>`a_block_with_a_broken_pin_table_is_refused`</sub>
- Reading tools work through the bridge too, so the agent can look at the drawing before editing. <sub>`reading_tools_work_through_the_bridge`</sub>
- A tool name that does not exist comes back as an error result instead of killing the turn. <sub>`an_unknown_tool_name_comes_back_as_an_error_result`</sub>
- Bad arguments come back as an error result carrying the reason, so the model can correct itself. <sub>`bad_arguments_come_back_with_a_reason`</sub>
- The input schema published for execute_commands lists the run_cable entity kind, so an agent can see how a cable with a run is written. <sub>`execute_commands_schema_lists_the_run_cable_kind`</sub>

### tools

- The parts search tool advertises selection, comparison and alternative-part use, so the agent reaches for it when asked "what can replace this?". <sub>`the_parts_search_tool_advertises_selection_and_comparison`</sub>
- The template tools explain that a template is a starting skeleton, that it lands ERC-clean, and that applying it is a single undo step. <sub>`the_template_tools_explain_what_a_template_is`</sub>
- Every published tool carries a description, so no tool is offered to the agent unexplained. <sub>`every_published_tool_has_a_description`</sub>
- The edit tool tells an agent how to write a jumper on a multi-level terminal block (with the level letter), so it does not send a plain numeric pair that would be refused. <sub>`the_edit_tool_explains_the_multilevel_jumper_form`</sub>
- The placement tool states the contact rule (2 to 32 per pin, trimmed, unique within the pin), and the cable tool says order mapping onto a port needs equal counts and that a partial name match and style multi are refused. <sub>`the_port_tools_state_the_contact_rules`</sub>
- The descriptions of export_report and export_pdf_book name every report kind, and export_report explains every remark mark of the wire list. <sub>`report_tool_descriptions_cover_every_kind_and_remark`</sub>
- The description of generate_plc_sheet says which layout the tool makes and where the other layouts are chosen. <sub>`the_plc_sheet_tool_says_where_the_other_layouts_are_chosen`</sub>

### transform_api

- A part moved through the Link API keeps its wire attached, and one undo puts both back. <sub>`a_part_moved_through_the_link_api_keeps_its_wire`</sub>
- The AI tool moves and turns parts with their wires, and can be told to leave the wires. <sub>`the_transform_tool_drags_wires_by_default`</sub>
- A circuit macro can be inserted mirrored through the Link API; without the option it is not mirrored. <sub>`a_macro_can_be_inserted_mirrored_through_the_link_api`</sub>

### wire_number_api

- The Link API answers the state of one wire's number, the counts of a target and format examples, and refuses wire ids that are not ids. <sub>`the_link_api_answers_the_questions_of_the_screens`</sub>
- The Link API and the MCP tool refuse to change an issued number until the command says so, and the drawing stays as it was. <sub>`the_link_api_and_the_mcp_tool_protect_an_issued_number`</sub>

### Wire part numbers / command errors (REST)

- A command the engine refuses comes back as HTTP 400 saying what went wrong and which command in the list failed, instead of a silent 200. <sub>`a_refused_command_returns_400_with_the_reason_and_the_command_index`</sub>
- A parametric symbol asked for beyond its pole limit is refused the same way, with a message that names the usable range. <sub>`a_pole_count_beyond_the_limit_is_refused_over_the_api`</sub>
- A valid command list still returns 200 with one patch per command. <sub>`a_valid_command_list_still_succeeds`</sub>
- Asking for a batch (`?batch=true`) runs the whole command list as a single edit, so one patch comes back and one undo takes all of it away again. <sub>`a_batch_command_list_is_one_undo_step`</sub>
- A batch whose last command is refused applies nothing at all: the drawing is untouched and the reply says zero commands were applied. <sub>`a_refused_batch_applies_nothing`</sub>
- Posting a wire-part CSV fills the project's colour+gauge table, and the wire list then prints the part number of a wire that has none of its own. <sub>`importing_a_wire_part_csv_fills_the_part_number_column_of_the_wire_list`</sub>
- A CSV that cannot be read is refused with 400 and the table is left exactly as it was. <sub>`a_malformed_wire_part_csv_is_refused_and_changes_nothing`</sub>
- Reading a wire-part CSV without applying it returns its rows and leaves the project's table and history untouched. <sub>`parsing_a_wire_part_csv_returns_the_rows_without_changing_the_project`</sub>
- A CSV that cannot be read is refused with 400 and the reason names the line. <sub>`parsing_a_malformed_wire_part_csv_reports_the_line`</sub>
- Writing a wire-part CSV writes the rows that were sent (not the saved table) as a file Excel can open, and does not edit the project. <sub>`exporting_wire_parts_writes_the_rows_that_were_sent`</sub>


## AI assistant (madake-agent)


### anthropic_api

- Streamed assistant text arrives as text deltas and the turn ends with the assembled reply and its token usage. <sub>`streamed_text_becomes_deltas_and_a_completed_turn`</sub>
- The request carries the configured model, a streaming flag, the system prompt and the user's message. <sub>`the_request_carries_the_model_system_prompt_and_user_message`</sub>
- The bridged MCP tools are offered to the API on every request, so the agent can edit the drawing. <sub>`the_bridged_mcp_tools_are_offered_to_the_api`</sub>
- Thinking the API streams arrives as thinking events in order (empty pieces and signatures are skipped), separate from the reply text. <sub>`streamed_thinking_becomes_thinking_events`</sub>
- A tool the model asks for is executed locally and its result is sent back so the model can continue. The finish event carries the tool's result. <sub>`a_requested_tool_is_executed_and_its_result_is_sent_back`</sub>
- A tool that fails is reported back to the model as an error result instead of aborting the turn. <sub>`a_failing_tool_is_reported_to_the_model_as_an_error_result`</sub>
- The tool loop stops after a bounded number of rounds so a looping model cannot run forever. <sub>`the_tool_loop_stops_after_a_bounded_number_of_rounds`</sub>
- A rejected API key produces a message that says the key is the problem, not a raw HTTP code. <sub>`a_rejected_api_key_is_explained_as_a_key_problem`</sub>
- An overloaded API produces a "busy, try again" message rather than a bare error code. <sub>`an_overloaded_api_is_explained_as_a_busy_service`</sub>
- An error event that arrives mid-stream is surfaced to the user too. <sub>`an_error_event_inside_the_stream_is_surfaced`</sub>
- Earlier turns of the conversation are replayed so the model remembers what was said before. <sub>`earlier_turns_of_the_conversation_are_replayed`</sub>
- The connection test reports success for a working key and a readable reason for a bad one. <sub>`the_connection_test_reports_success_or_a_readable_reason`</sub>
- An image and a PDF attached to the message reach the API as an image block and a document block before the text. <sub>`attachments_reach_the_api_as_image_and_document_blocks`</sub>

### Claude CLI backend

- The Claude CLI is launched headless with the required flags (-p, stream-json output, partial messages, strict MCP config). <sub>`args_contain_required_flags`</sub>
- The bundled documentation folder is opened to the agent as a readable directory, so it can quote the manual. <sub>`args_open_the_bundled_documentation_for_reading`</sub>
- Resume session id, model choice and an appended system prompt are passed through when provided. <sub>`args_include_resume_model_and_system_prompt_when_given`</sub>
- The agent's MCP config points at MadakeCAD's own local MCP server, so it uses the same tools as any client. <sub>`mcp_config_points_at_local_mcp_server`</sub>
- The agent's MCP config carries this app run's instance id as a header, so a CLI left over from an earlier run is refused by the server; without an id no header is sent. <sub>`mcp_config_carries_the_instance_header`</sub>
- A turn streams events (thinking and text deltas, tool use, completion) parsed from the CLI's stream-json output. <sub>`send_streams_events_from_fake_cli`</sub>
- A CLI exiting non-zero is reported as an error event instead of hanging. <sub>`send_reports_nonzero_exit_as_error_event`</sub>
- When the CLI dies with the reason printed as plain text on stdout (e.g. a usage limit), that reason reaches the chat error. <sub>`a_plain_stdout_reason_reaches_the_error_message`</sub>
- The prompt is passed via stdin, never via argv (avoids OS argument-length and quoting issues). <sub>`prompt_is_passed_through_stdin_not_argv`</sub>
- If the event receiver goes away, the turn finishes promptly instead of blocking forever. <sub>`send_returns_promptly_when_receiver_is_dropped`</sub>
- Output consisting only of unknown lines still terminates the turn promptly. <sub>`send_returns_promptly_when_only_non_event_lines_flow`</sub>
- An I/O error while reading CLI output becomes an error event. <sub>`io_error_while_reading_is_reported_as_error_event`</sub>
- Claude CLI detection reads the version from the configured executable. <sub>`detect_reads_version_from_configured_executable`</sub>
- Detection fails cleanly when the executable does not exist. <sub>`detect_fails_for_missing_executable`</sub>
- Detection falls back through the candidate path list until one works. <sub>`detect_falls_back_to_later_candidates`</sub>
- When no candidate works, detection reports an error listing what was tried. <sub>`detect_from_reports_error_when_no_candidate_works`</sub>
- Default candidates include the well-known Claude CLI install locations. <sub>`default_candidates_include_known_install_paths`</sub>
- With attachments the CLI is started with stream-json input and receives one user message whose image and PDF blocks come before the text. <sub>`attachments_reach_the_cli_as_stream_json_content_blocks`</sub>
- Without attachments the arguments stay as before (no stream-json input), so plain turns are unchanged. <sub>`plain_turns_keep_the_text_input`</sub>
- On Windows the CLI is looked for by name and where the native installer puts its .exe; the .cmd files npm creates are not offered, because sending an instruction through them always fails. <sub>`windows_candidates_are_the_name_and_the_installer_exe`</sub>
- Without the Windows folders in the environment, only the bare name is tried. <sub>`windows_candidates_without_any_variable_are_just_the_name`</sub>
- On macOS and Linux the candidates are the name, the folders under HOME and the two common install folders. <sub>`unix_candidates_are_unchanged`</sub>

### Conversations & history

- Each turn records the engine revision range it spanned, for display and debugging. <sub>`turn_records_engine_revision_range`</sub>
- The turn's undo count is the undo-stack depth delta, not the revision delta (undo/redo also advance revisions). <sub>`undo_count_uses_undo_stack_depth_not_revision_delta`</sub>
- A turn whose edits were all undone during the turn counts as having no edits. <sub>`turn_whose_edits_were_all_undone_has_no_edits`</sub>
- Recording a rollback clears the turn's applied range, so it is no longer offered for undo. <sub>`record_reverted_clears_the_applied_range`</sub>
- A text-only turn (no document edits) has an undo count of zero. <sub>`turn_without_edits_has_zero_undo_count`</sub>
- A turn collects the streamed text, the tool calls, and the CLI session id. <sub>`turn_collects_text_tool_calls_and_session`</sub>
- A second turn appends to the conversation and resumes the same CLI session. <sub>`second_turn_appends_messages_and_reuses_session`</sub>
- An error event is recorded on the current turn's message. <sub>`error_event_is_recorded_on_current_turn`</sub>
- Chat history saves as pretty JSON and loads back identically. <sub>`chat_file_roundtrip_is_pretty_json`</sub>
- A chat file from a newer format version is rejected rather than silently mangled. <sub>`load_chat_rejects_newer_format_version`</sub>
- Chat saving writes atomically (temp file + rename) and leaves no temp file behind. <sub>`save_chat_writes_atomically_and_leaves_no_temp_file`</sub>
- Loading chat history when no file exists yields an empty history. <sub>`load_chat_of_missing_file_is_empty`</sub>
- Conversations get an updated_at timestamp on creation that advances with each turn. <sub>`updated_at_is_set_on_creation_and_advances_with_the_turn`</sub>
- Legacy chat files without updated_at load with a sensible default. <sub>`load_chat_defaults_updated_at_for_legacy_files`</sub>
- The user prompt and the agent reply of one turn share a single stable turn id. <sub>`the_two_messages_of_a_turn_share_one_turn_id`</sub>
- Each turn gets its own turn id, so a turn can be addressed after later turns are appended. <sub>`each_turn_gets_its_own_turn_id`</sub>
- A legacy chat file (older format version, no turn ids) loads with turn ids assigned per turn boundary. <sub>`load_chat_migrates_legacy_files_by_assigning_turn_ids`</sub>
- Saving chat history stamps the current format version so migrated files are not re-migrated. <sub>`save_chat_stamps_the_current_format_version`</sub>
- The chat file lives next to the project file as <name>.chat.json. <sub>`chat_path_sits_next_to_project_file`</sub>
- A reply is recorded as blocks in the order it happened: consecutive pieces of the same kind join one block, and a change of kind starts a new block, while the plain text and tool list are still filled as before. <sub>`replies_are_recorded_as_blocks_in_the_order_they_happened`</sub>
- A tool result longer than 8 KB keeps only its head, cut before a character that would cross the limit, and the full size is kept so the screen can say how much was left out. <sub>`a_long_tool_result_is_cut_on_a_character_boundary`</sub>
- A tool finish without an id (some Copilot lines) still puts its result on the open call of the same tool, as before. <sub>`a_finish_without_an_id_puts_the_result_on_the_open_call_of_that_tool`</sub>
- A chat file saved before blocks and tool results existed still loads, its messages have no blocks, and saving it again does not write empty blocks or results. <sub>`an_old_chat_file_without_blocks_still_loads`</sub>
- A chat file containing a block kind this build does not know still loads: the unknown block is kept as an unknown placeholder and the rest of the history is intact. <sub>`a_chat_file_with_an_unknown_block_kind_still_loads`</sub>
- The history file does not store how many edits are left; a turn whose edits were all taken back is written without a range, so an older version does not offer to undo it. <sub>`the_history_file_leaves_out_the_number_of_edits_left`</sub>

### copilot_cli

- The Copilot CLI is launched non-interactively with the flags needed to work unattended (JSON lines, auto-approved tools, no questions). <sub>`args_contain_required_flags`</sub>
- The first turn of a conversation pins a new session id, so later turns can continue the same session. <sub>`the_first_turn_pins_a_new_session_id`</sub>
- A follow-up turn resumes the same Copilot session instead of starting a new one, so the agent remembers the conversation. <sub>`a_follow_up_turn_resumes_the_same_session`</sub>
- The configured Copilot model is passed to the CLI ("auto" lets Copilot pick). <sub>`the_configured_model_is_passed_to_the_cli`</sub>
- Copilot is pointed at MadakeCAD's own MCP server, so it edits drawings through the same commands as every other client. <sub>`the_mcp_config_points_at_the_local_madakecad_server`</sub>
- Copilot's MCP config carries this app run's instance id as a header, so a Copilot left over from an earlier run is refused. <sub>`the_mcp_config_carries_the_instance_header`</sub>
- Because the Copilot CLI has no system-prompt flag, MadakeCAD's drawing rules are prepended to the prompt under a clear heading. <sub>`the_system_prompt_is_prepended_to_the_user_prompt`</sub>
- A turn streams the events parsed from Copilot's JSON lines (session, text, tool use, completion). <sub>`a_turn_streams_events_from_the_fake_cli`</sub>
- The session id MadakeCAD pinned is the one the CLI reports back, so it is announced only once. <sub>`the_pinned_session_id_is_announced_once`</sub>
- The composed prompt actually reaches the CLI as the -p argument. <sub>`the_composed_prompt_reaches_the_cli`</sub>
- The MCP settings file handed to Copilot really exists while the turn runs, and it names MadakeCAD's server. <sub>`the_mcp_config_file_exists_while_the_turn_runs`</sub>
- When Copilot is not signed in to GitHub, the chat says so and explains how to sign in. <sub>`a_signed_out_cli_is_reported_with_login_guidance`</sub>
- The unauthenticated wording of the real CLI is recognised wherever it is printed. <sub>`the_real_unauthenticated_message_is_recognised`</sub>
- When Copilot dies with the reason printed as plain text (e.g. credits exhausted), that reason reaches the chat error. <sub>`a_plain_stdout_reason_reaches_the_error_message`</sub>
- If the event receiver goes away (the user cancelled), the turn stops promptly instead of blocking forever. <sub>`a_cancelled_turn_stops_promptly`</sub>
- Copilot CLI detection reads the version from the configured executable. <sub>`detect_reads_the_version_from_the_configured_executable`</sub>
- Detection fails cleanly when the Copilot executable is not installed. <sub>`detect_fails_when_copilot_is_not_installed`</sub>
- Detection looks for copilot on PATH and in the usual npm install locations. <sub>`default_candidates_include_the_known_install_paths`</sub>
- The connection test reports success when the CLI answers, and the sign-in guidance when it is signed out. <sub>`the_connection_test_distinguishes_success_from_being_signed_out`</sub>
- Copilot gets attachments as files saved in a folder it is allowed to read (--add-dir), listed by path after the text; the folder is removed after the turn. <sub>`copilot_reads_attachments_from_a_temporary_allowed_folder`</sub>
- For the Copilot CLI only images and PDFs are saved to the turn's folder; a spreadsheet is not saved because it goes into the message as text, and with nothing to save no folder is made. <sub>`only_images_and_pdfs_are_saved_for_the_copilot_cli`</sub>

### copilot_events

- The assistant's answer arrives as message deltas and is shown in the chat as it is typed. <sub>`assistant_message_deltas_are_shown_as_they_arrive`</sub>
- The model's private reasoning is not shown in the chat, even though it streams like the answer. <sub>`reasoning_deltas_are_not_shown_in_the_chat`</sub>
- A completed assistant message carries the tool calls the model asked for, with their arguments. <sub>`a_completed_message_carries_the_requested_tool_calls`</sub>
- Starting a tool reports its name and arguments, so the chat can show what the agent is doing. <sub>`a_tool_execution_start_reports_the_tool_and_its_arguments`</sub>
- Finishing a tool closes the matching call, reports whether it succeeded and carries the result text the CLI printed. <sub>`a_tool_execution_complete_closes_the_call_with_its_outcome`</sub>
- The final line ends the turn and reports how many Copilot premium requests it used. <sub>`the_final_line_completes_the_turn_with_the_premium_requests_used`</sub>
- A non-zero exit code in the final line is reported to the chat as an error, not as a normal answer. <sub>`a_failed_final_line_becomes_an_error`</sub>
- The session id the CLI actually used is reported, so the next turn resumes the same conversation. <sub>`the_session_line_reports_the_id_to_resume`</sub>
- Setup and bookkeeping lines (MCP status, skills, tokens spent so far, turn boundaries) do not appear in the chat. <sub>`setup_and_bookkeeping_lines_are_ignored`</sub>
- Lines the parser does not understand are ignored instead of breaking the turn. <sub>`unknown_and_broken_lines_are_ignored`</sub>
- The tool name from the call is filled into the matching result, so the chat shows what finished. <sub>`the_tool_name_is_carried_from_the_call_to_its_result`</sub>
- The same tool call is announced by both the message and the execution line, but the chat shows it once. <sub>`a_tool_call_announced_twice_is_shown_only_once`</sub>
- The turn's answer is the assistant's last message, because the final line does not repeat it. <sub>`the_turn_result_comes_from_the_last_assistant_message`</sub>
- Text that only arrived in the completed message (never as a delta) is still shown in the chat. <sub>`text_missing_from_the_deltas_is_still_delivered`</sub>
- The whole answer is delivered once when the CLI sends no deltas at all. <sub>`the_whole_answer_is_delivered_when_no_deltas_arrive`</sub>
- The session id MadakeCAD pinned is not announced twice when the CLI confirms it in the final line. <sub>`a_confirmed_session_id_is_not_announced_twice`</sub>
- If the CLI answers under a different session id, that id is announced so the next turn resumes the right conversation. <sub>`a_different_session_id_from_the_cli_wins`</sub>
- Assistant text is delivered whichever field name the CLI uses for it. <sub>`assistant_text_is_delivered_under_any_of_the_known_field_names`</sub>
- Tool calls are recognised under the alternative field names too (tool/input, function/parameters). <sub>`tool_calls_are_recognised_under_alternative_field_names`</sub>
- A tool result is recognised as failed under any of the known ways of saying so. <sub>`a_failed_tool_result_is_recognised_under_any_wording`</sub>
- Token usage is also read from OpenAI-style field names (prompt/completion tokens). <sub>`token_usage_is_also_read_from_openai_style_names`</sub>
- An error line from the CLI is shown in the chat as an error. <sub>`an_error_line_becomes_an_error_event`</sub>
- A result line flagged as an error becomes an error instead of a normal completion. <sub>`a_failed_result_line_becomes_an_error`</sub>

### gemini

- Streamed model text arrives as text deltas and the turn ends with the assembled reply and its token usage. <sub>`streamed_text_becomes_deltas_and_a_completed_turn`</sub>
- The repeated running totals Gemini puts on every chunk are not added up twice. <sub>`repeated_running_token_totals_are_not_counted_twice`</sub>
- The request goes to the streaming endpoint of the configured model and carries the system instruction and the user's message. <sub>`the_request_goes_to_the_streaming_endpoint_with_the_system_instruction_and_message`</sub>
- The bridged MCP tools are offered as Gemini function declarations so the agent can edit the drawing. <sub>`the_bridged_mcp_tools_are_offered_as_function_declarations`</sub>
- Schema keywords Gemini does not accept are dropped from the tool definitions, and a property left without a type still gets one. <sub>`schema_keywords_gemini_rejects_are_dropped_from_tool_definitions`</sub>
- Gemini is not asked for its thoughts, so a reply never produces thinking events. <sub>`gemini_replies_produce_no_thinking_events`</sub>
- A tool the model asks for is executed locally and its result is sent back as a functionResponse so the model can continue. The finish event carries the tool's result. <sub>`a_requested_tool_is_executed_and_its_result_is_sent_back`</sub>
- A model that omits the call id still gets its result back, matched by the function name. <sub>`a_call_without_an_id_is_answered_by_function_name`</sub>
- A tool that fails is reported back to the model as an error field instead of aborting the turn. <sub>`a_failing_tool_is_reported_to_the_model_as_an_error_result`</sub>
- The tool loop stops after a bounded number of rounds so a looping model cannot run forever. <sub>`the_tool_loop_stops_after_a_bounded_number_of_rounds`</sub>
- The API key travels only in the x-goog-api-key header, never in the URL, the body, or anything shown to the user. <sub>`the_api_key_travels_only_in_the_header`</sub>
- A rejected API key produces a message that says the key is the problem, not a raw HTTP code. <sub>`a_rejected_api_key_is_explained_as_a_key_problem`</sub>
- Hitting the Gemini usage limit is explained as a usage limit with a "try again later" hint. <sub>`a_rate_limited_service_is_explained_as_a_usage_limit`</sub>
- An unknown model name is explained as a model-name problem, naming the model that was tried. <sub>`an_unknown_model_name_is_explained_as_a_model_problem`</sub>
- A server that cannot be reached names the URL that was tried instead of failing silently. <sub>`an_unreachable_server_names_the_url_that_was_tried`</sub>
- Earlier turns of the conversation are replayed so the model remembers what was said before. <sub>`earlier_turns_of_the_conversation_are_replayed`</sub>
- The connection test reports success for a working setup and a readable, machine-tagged reason for a broken one. <sub>`the_connection_test_reports_success_or_a_readable_reason`</sub>
- The connection test uses the plain (non-streaming) endpoint of the configured model. <sub>`the_connection_test_uses_the_non_streaming_endpoint`</sub>
- The endpoint and the default model match Google's published Gemini API. <sub>`the_defaults_match_the_published_gemini_api`</sub>
- A model name pasted with the "models/" prefix still reaches the right endpoint exactly once. <sub>`a_model_name_with_the_models_prefix_still_works`</sub>
- With no model name saved the turn stops before any request, telling the user which box to fill in. <sub>`an_empty_model_name_stops_before_any_request`</sub>
- An image and a PDF attached to the message reach Gemini as inline data parts before the text part. <sub>`attachments_reach_gemini_as_inline_data_parts`</sub>

### it

- Every test file in this folder is run: it is either a module of the merged binary or listed as its own test in Cargo.toml. <sub>`every_test_file_is_registered`</sub>

### Standards knowledge injection

- The bundled standards note covers symbols, reference designators, wire colors, numbering and layout. <sub>`bundled_standards_cover_the_drawing_conventions`</sub>
- The system prompt carries the bundled standards and the verification-loop rule. <sub>`system_prompt_carries_the_standards_and_the_verification_loop`</sub>
- The system prompt tells the agent to start a blank drawing from a template instead of drawing everything by hand. <sub>`system_prompt_points_at_the_start_templates`</sub>
- The system prompt says the shell is unavailable and that entity ids are written by hand. <sub>`system_prompt_tells_the_agent_no_shell_is_available`</sub>
- The drawing context comes first in the system prompt, with the knowledge behind it. <sub>`system_prompt_puts_the_drawing_context_first`</sub>
- A knowledge file set in the settings is appended after the bundled note. <sub>`user_knowledge_file_is_appended_to_the_prompt`</sub>
- Without a knowledge file the prompt holds the bundled note only. <sub>`without_a_knowledge_file_only_the_bundled_note_is_used`</sub>
- The prompt lists the bundled manual (01-13) so how-to questions are answered from the documentation with a source. <sub>`system_prompt_lists_the_bundled_documentation`</sub>
- Questions about missing features are answered from the roadmap and the feature inventory. <sub>`system_prompt_points_unsupported_features_at_the_roadmap`</sub>
- Without bundled documentation the guide is dropped instead of pointing at files that are not there. <sub>`the_documentation_guide_is_dropped_when_the_docs_are_missing`</sub>
- A review request runs the deterministic verification first, then the five habit-based checkpoints. <sub>`system_prompt_carries_the_review_checklist`</sub>
- Review findings are listed as severity / target / finding / suggestion, and fixes wait for the user's approval. <sub>`review_findings_use_the_severity_table_and_wait_for_approval`</sub>
- A test-plan request produces a step / action / expected-result table and does not write notes into the drawing on its own. <sub>`system_prompt_carries_the_test_plan_table`</sub>
- Parts selection searches the parts database and answers with a comparison table. <sub>`system_prompt_carries_the_parts_comparison_table`</sub>
- An unreadable knowledge file is skipped without losing the bundled note. <sub>`an_unreadable_knowledge_file_is_skipped`</sub>
- The system prompt tells the agent to measure tidiness with get_tidy_metrics and to stop once it stops improving. <sub>`system_prompt_carries_the_tidy_loop`</sub>
- The system prompt tells the agent to wire diagrams by pin name with the pin tools, batched in one call, instead of computing pin coordinates. <sub>`system_prompt_tells_the_agent_to_wire_by_pin_name`</sub>
- The system prompt tells the agent to look at the sheet image after drawing, instead of judging the layout by numbers alone. <sub>`system_prompt_tells_the_agent_to_look_at_the_sheet`</sub>
- The system prompt tells the agent to draw a multi-conductor connector (USB) as one block pin with contacts. <sub>`system_prompt_explains_port_contacts`</sub>
- The system prompt states the contact rule (2 to 32 per pin, trimmed, unique) and that connect_cable on a port maps by order only with equal counts and refuses a partial name match and style multi. <sub>`system_prompt_states_the_contact_rules`</sub>
- The system prompt tells the agent to give real connector pins their connector kind, to group terminal blocks and JST sockets with one connector_ref, to keep conductors in contacts and to re-read pin positions afterwards. <sub>`system_prompt_explains_connector_pictures`</sub>

### knowledge_docs

- The agent is pointed at the documentation folder the app resolved, so it can read the manual wherever it is installed. <sub>`the_documentation_folder_of_the_installed_app_is_handed_to_the_agent`</sub>

### Standards knowledge (resource file)

- The bundled standards note is read from the resource file when one is available. <sub>`the_standards_note_is_read_from_the_resource_file_when_present`</sub>

### Agent manager (turns)

- Sending without a conversation id creates a conversation and broadcasts its events. <sub>`send_creates_conversation_and_broadcasts_events`</sub>
- A turn that edits the document records the applied revisions and emits a turn-applied event with the undo depth. <sub>`turn_records_applied_revisions_and_emits_turn_applied`</sub>
- A turn that left the drawing with a shorter history than before, for example by importing another drawing, still announces its edits and can be undone. <sub>`a_turn_that_shortened_the_history_still_announces_its_edits`</sub>
- A turn that only redid an older edit does not announce that it edited the drawing. <sub>`a_turn_that_only_redid_an_edit_announces_nothing`</sub>
- Edits made while a turn is running count as agent edits, and edits outside a turn stay user edits. <sub>`edits_during_a_turn_are_recorded_as_agent_edits`</sub>
- Rolling back a turn reverts only the agent's edits and keeps the user's manual edits, even those made during the turn. <sub>`undo_turn_reverts_only_the_agent_edits_of_the_turn`</sub>
- An older turn can still be rolled back later; edits made after it are kept. <sub>`undo_turn_can_revert_an_older_turn_and_keeps_later_edits`</sub>
- A rollback that conflicts with a manual edit is refused, the turn stays applied, and it can be retried later. <sub>`undo_turn_reports_a_conflict_and_keeps_the_turn_rollbackable`</sub>
- A turn id keeps pointing at the same turn even after later turns are appended. <sub>`a_turn_id_keeps_addressing_the_same_turn_after_more_turns`</sub>
- A turn that was already rolled back cannot be rolled back twice. <sub>`undo_turn_rejects_an_already_undone_turn`</sub>
- A running turn cannot be reverted. <sub>`undo_turn_rejects_a_running_turn`</sub>
- Document errors and unknown turn targets are reported as distinct errors. <sub>`undo_turn_reports_doc_errors_and_unknown_targets`</sub>
- Every broadcast event carries the sequence number of the turn that produced it, increasing with each send. <sub>`turn_events_carry_a_monotonic_turn_seq`</sub>
- Cancelling reports the cancelled turn's sequence number, and the next turn gets a higher one, so late events can be told apart. <sub>`cancel_reports_the_cancelled_turn_seq`</sub>
- Sending to a conversation that is already running a turn is rejected. <sub>`second_send_while_running_is_rejected`</sub>
- Cancelling tells the drawing first and only then reads how far the edits go, so an edit still being calculated is never left outside the cancelled turn. <sub>`cancel_tells_the_document_before_recording_the_edits`</sub>
- Cancel kills the CLI process and marks the message as cancelled. <sub>`cancel_stops_the_turn_and_marks_the_message`</sub>
- Sending to an unknown conversation id fails cleanly. <sub>`send_to_unknown_conversation_fails`</sub>
- The drawing context and selected model are forwarded to the CLI invocation. <sub>`context_and_model_are_forwarded_to_the_cli`</sub>
- Every turn injects the bundled standards knowledge and the verification-loop rule. <sub>`every_turn_injects_the_standards_knowledge`</sub>
- The knowledge file from the settings reaches the CLI too. <sub>`the_knowledge_file_setting_reaches_the_cli`</sub>
- Turning off auto-read-drawing suppresses the drawing context but keeps the standards knowledge. <sub>`auto_read_drawing_off_suppresses_the_drawing_context`</sub>
- The claude-path setting overrides which executable the backend runs. <sub>`claude_path_setting_becomes_the_backend_executable`</sub>
- Replacing the conversation history (project load) cancels any running turn first. <sub>`set_conversations_replaces_history_and_cancels_running_turn`</sub>
- Turns in two different conversations run at the same time instead of queuing behind each other. <sub>`turns_in_two_conversations_run_at_the_same_time`</sub>
- Edits made by two conversations at once all land in the document, in revision order and without loss. <sub>`parallel_turns_keep_every_edit_in_revision_order`</sub>
- Each conversation gets its own turn sequence numbers, so cancelling one never discards the other's events. <sub>`each_conversation_keeps_its_own_turn_seq`</sub>
- Undoing a turn that swallowed a parallel turn's edits marks that turn as reverted too, instead of leaving it looking applied. <sub>`undo_turn_marks_the_parallel_turn_whose_edits_it_swept`</sub>
- A message with attachments keeps only their name, kind and size in the conversation (not their content), and the turn receives the files. <sub>`a_message_keeps_the_attachment_names_but_not_their_content`</sub>
- A message whose attachments break the limits is refused before anything is added to the conversation. <sub>`invalid_attachments_are_refused_before_the_turn_starts`</sub>
- Deleting a conversation removes it from the app and from the history file, and leaves the other ones. <sub>`delete_removes_one_conversation_from_memory_and_the_history_file`</sub>
- A delete does not write conversations that were never saved into the history file. <sub>`delete_does_not_write_unsaved_conversations`</sub>
- Deleting never creates a history file. <sub>`delete_never_creates_a_history_file`</sub>
- Opening or creating another project makes a delete stop touching the old history file. <sub>`replacing_the_conversations_forgets_the_history_file`</sub>
- A history file of a newer format is not overwritten: the delete fails and everything stays. <sub>`delete_fails_and_keeps_everything_when_the_history_file_is_newer`</sub>
- When the history file cannot be written, the delete fails and no conversation is removed. <sub>`delete_fails_and_keeps_everything_when_the_history_file_cannot_be_written`</sub>
- Deleting a conversation that does not exist is an error. <sub>`delete_of_an_unknown_conversation_is_an_error`</sub>
- A conversation that is answering cannot be deleted, and deleting all of them keeps it. <sub>`a_running_conversation_is_never_deleted`</sub>

### manager_api_provider

- With the Anthropic API selected, a chat turn runs even though no Claude Code CLI is installed. <sub>`a_turn_runs_on_the_api_without_any_claude_cli`</sub>
- Choosing the API without saving a key refuses the send with a message pointing at the settings screen. <sub>`sending_without_a_saved_key_points_at_the_settings_screen`</sub>
- The provider badge reports "ready" once a key is saved and "not ready" once it is removed. <sub>`the_provider_is_ready_only_while_a_key_is_saved`</sub>
- The connection test refuses before a key is saved, naming the missing key as the reason. <sub>`the_connection_test_refuses_before_a_key_is_saved`</sub>
- Nothing about the key is ever broadcast to the UI event stream. <sub>`the_api_key_never_appears_in_the_event_stream`</sub>

### manager_copilot_provider

- With GitHub Copilot selected, a chat turn runs through the Copilot CLI without any Anthropic key. <sub>`a_turn_runs_through_the_copilot_cli`</sub>
- The session id chosen for the first turn is remembered, so the next turn continues the same Copilot session. <sub>`the_session_is_remembered_for_the_next_turn`</sub>
- The provider badge reports "ready" only while the Copilot CLI can actually be found. <sub>`the_provider_is_ready_only_while_copilot_is_found`</sub>
- If the configured Copilot executable does not exist, the chat shows why instead of failing silently. <sub>`a_missing_copilot_executable_is_explained_in_the_chat`</sub>
- The connection test goes to Copilot (not to the Anthropic API) while Copilot is the chosen provider. <sub>`the_connection_test_follows_the_chosen_provider`</sub>

### manager_gemini_provider

- With Google Gemini selected, a chat turn runs even though no Claude CLI is installed. <sub>`a_turn_runs_on_google_gemini`</sub>
- Choosing Gemini without saving a key refuses the send with a message pointing at the settings screen. <sub>`sending_without_a_key_points_at_the_settings_screen`</sub>
- The Gemini key lives in its own keychain entry, so an Anthropic or OpenAI key does not make Gemini ready. <sub>`the_gemini_key_is_stored_separately_from_the_other_providers`</sub>
- Clearing the model box falls back to the recommended default model, so the provider stays usable. <sub>`a_blank_model_box_falls_back_to_the_default_model`</sub>
- While Gemini is chosen, the connection test goes to Gemini instead of to the Anthropic API. <sub>`the_connection_test_follows_the_chosen_provider`</sub>
- Nothing about the Gemini key is ever broadcast to the UI event stream or written into the chat history. <sub>`the_api_key_never_appears_in_the_event_stream`</sub>

### Provider: OpenAI-compatible / Ollama

- With an OpenAI-compatible endpoint selected, a chat turn runs even though no Claude CLI is installed. <sub>`a_turn_runs_on_an_openai_compatible_endpoint`</sub>
- A local Ollama URL needs no API key at all, so a turn runs with nothing saved in the keychain. <sub>`a_local_ollama_url_needs_no_api_key`</sub>
- Choosing a remote OpenAI-compatible endpoint without saving a key refuses the send with a message pointing at the settings screen. <sub>`sending_to_a_remote_endpoint_without_a_key_points_at_the_settings_screen`</sub>
- Leaving the model box empty refuses the send and says which box to fill in. <sub>`sending_without_a_model_name_says_which_box_to_fill_in`</sub>
- The provider badge reports "ready" once a key is saved (or the URL is local) and a model name is filled in. <sub>`the_provider_is_ready_with_a_key_or_a_local_url_and_a_model`</sub>
- While an OpenAI-compatible endpoint is chosen, the connection test goes there instead of to the Anthropic API. <sub>`the_connection_test_follows_the_chosen_provider`</sub>
- Nothing about the OpenAI key is ever broadcast to the UI event stream or written into the chat history. <sub>`the_api_key_never_appears_in_the_event_stream`</sub>

### OpenAI-compatible backend

- Streamed assistant text arrives as text deltas and the turn ends with the assembled reply and its token usage. <sub>`streamed_text_becomes_deltas_and_a_completed_turn`</sub>
- The request goes to /chat/completions under the configured base URL and carries the model, the streaming flag, the system prompt and the user's message. <sub>`the_request_goes_to_chat_completions_with_the_model_system_prompt_and_message`</sub>
- The bridged MCP tools are offered in the OpenAI function format so the agent can edit the drawing. <sub>`the_bridged_mcp_tools_are_offered_as_openai_functions`</sub>
- Reasoning that a model streams as reasoning_content or reasoning (Ollama, DeepSeek and others) arrives as thinking events, separate from the reply text; empty pieces are skipped. <sub>`streamed_reasoning_becomes_thinking_events`</sub>
- A delta that carries the same reasoning in both reasoning_content and reasoning (some proxies mirror them) yields one thinking event, not two. <sub>`mirrored_reasoning_fields_are_not_doubled`</sub>
- A tool the model asks for is executed locally and its result is sent back as a tool message so the model can continue. The finish event carries the tool's result. <sub>`a_requested_tool_is_executed_and_its_result_is_sent_back`</sub>
- A tool that fails is reported back to the model as a clearly marked error instead of aborting the turn. <sub>`a_failing_tool_is_reported_to_the_model_as_an_error_result`</sub>
- The tool loop stops after a bounded number of rounds so a looping model cannot run forever. <sub>`the_tool_loop_stops_after_a_bounded_number_of_rounds`</sub>
- A saved key is sent as a bearer token, and never appears in any message shown to the user. <sub>`a_saved_key_is_sent_as_a_bearer_token`</sub>
- A local server such as Ollama is called without any Authorization header when no key is saved. <sub>`a_local_server_is_called_without_an_authorization_header`</sub>
- A rejected API key produces a message that says the key is the problem, not a raw HTTP code. <sub>`a_rejected_api_key_is_explained_as_a_key_problem`</sub>
- Hitting the provider's rate limit is explained as a usage limit with a "try again later" hint. <sub>`a_rate_limited_service_is_explained_as_a_usage_limit`</sub>
- An unknown model name is explained as a model-name problem, naming the model that was tried. <sub>`an_unknown_model_name_is_explained_as_a_model_problem`</sub>
- A server that cannot be reached names the URL that was tried and points at starting Ollama for a local URL. <sub>`an_unreachable_server_names_the_url_and_suggests_starting_ollama`</sub>
- Earlier turns of the conversation are replayed so the model remembers what was said before. <sub>`earlier_turns_of_the_conversation_are_replayed`</sub>
- The connection test reports success for a working setup and a readable, machine-tagged reason for a broken one. <sub>`the_connection_test_reports_success_or_a_readable_reason`</sub>
- The Ollama preset points at the local Ollama server's OpenAI-compatible endpoint, while the default is OpenAI itself. <sub>`the_ollama_preset_points_at_the_local_ollama_server`</sub>
- A base URL pasted with a trailing slash still reaches /chat/completions exactly once. <sub>`a_base_url_with_a_trailing_slash_still_works`</sub>
- An attached image reaches an OpenAI-compatible server as a data URL part before the text. <sub>`an_attached_image_reaches_the_server_as_a_data_url`</sub>
- An attached PDF is refused with a reason before anything is sent, because OpenAI-compatible models cannot read PDFs. <sub>`an_attached_pdf_is_refused_before_sending`</sub>

### stream-json parser

- The CLI's system/init line yields a session-started event carrying the session id. <sub>`init_line_yields_session_started`</sub>
- Text deltas become text events and thinking deltas become thinking events, each joined in order; signature deltas are ignored. <sub>`text_and_thinking_deltas_become_their_own_events`</sub>
- A tool result carries what the tool returned, whether the CLI sends it as a string or as an array of text blocks. <sub>`a_tool_result_carries_what_the_tool_returned`</sub>
- A completed assistant tool_use block (with full input) starts a tool-use event. <sub>`assistant_tool_use_block_yields_tool_use_started`</sub>
- A user tool_result line finishes the matching tool use, carrying the error flag. <sub>`tool_result_yields_tool_use_finished`</sub>
- The result line completes the turn with token usage attached. <sub>`result_line_yields_turn_completed_with_usage`</sub>
- Unknown message types and noise lines produce no events (forward compatible). <sub>`unknown_and_noise_lines_are_none`</sub>
- An error result becomes an error event with the message. <sub>`error_result_yields_error_event`</sub>
- A real recorded stream parses into the expected full event sequence. <sub>`full_event_sequence_of_tooluse_fixture`</sub>
- The parser fills in the tool name when a tool use finishes. <sub>`stream_parser_fills_tool_name_on_finish`</sub>
- Duplicate tool-use-started events for the same id are dropped. <sub>`stream_parser_drops_duplicate_tool_use_started`</sub>

### secrets

- A saved API key can be read back, and deleting it makes it gone. <sub>`a_saved_api_key_can_be_read_back_and_deleted`</sub>
- Deleting a key that was never stored is not an error, so the UI can always offer "remove". <sub>`deleting_a_key_that_was_never_stored_is_not_an_error`</sub>
- Blank input is refused instead of storing an empty key that would fail later with a confusing error. <sub>`a_blank_api_key_is_refused`</sub>
- Surrounding whitespace is trimmed, so a key pasted with a stray newline still works. <sub>`a_pasted_key_is_trimmed_before_it_is_stored`</sub>
- The stored key never appears in the settings file, which stays free of any secret. <sub>`the_settings_file_never_contains_the_api_key`</sub>
- A settings file that somehow carries an api key field loses it on the next save. <sub>`an_api_key_smuggled_into_the_settings_file_is_dropped_on_save`</sub>
- The keychain entry is addressed by the app name and a fixed account, so the same key is found next launch. <sub>`the_keychain_entry_is_addressed_by_the_app_name`</sub>
- Against the real OS keychain, a key round-trips and is removed again (opt-in; skipped by default). <sub>`the_real_os_keychain_round_trips_a_key`</sub>
- The keychain is read once per app run, so the OS does not ask for permission again and again. <sub>`the_keychain_is_read_only_once_per_app_run`</sub>
- When the OS keychain cannot be read, the reason is reported instead of a silent "no key". <sub>`a_keychain_that_cannot_be_read_reports_the_reason`</sub>
- The OpenAI-compatible key lives under its own keychain entry, so saving one provider's key never disturbs the other's. <sub>`the_openai_key_is_stored_beside_the_anthropic_one_without_disturbing_it`</sub>
- A pasted OpenAI key is trimmed, and a blank one is refused instead of being stored. <sub>`a_pasted_openai_key_is_trimmed_and_a_blank_one_is_refused`</sub>
- The OpenAI key never appears in the settings file, which keeps only the URL and the model name. <sub>`the_settings_file_never_contains_the_openai_key`</sub>

### AI settings

- Default AI settings enable auto-apply and auto-read-drawing. <sub>`default_settings_are_auto_apply_and_auto_read`</sub>
- A missing settings file yields the defaults. <sub>`missing_file_yields_defaults`</sub>
- Saved settings load back identically. <sub>`saved_settings_round_trip`</sub>
- Unknown/missing fields in the settings file fall back to defaults (forward compatible). <sub>`missing_fields_fall_back_to_defaults`</sub>
- Saving creates the settings directory if needed. <sub>`save_creates_the_settings_directory`</sub>
- Blank executable paths are normalized away instead of being stored. <sub>`normalized_drops_blank_paths`</sub>
- The settings path honors its environment-variable override. <sub>`settings_path_honors_the_env_override`</sub>
- Until the user picks a language, no language is stored, so the screen follows the system language. <sub>`default_language_is_unset_so_the_system_language_is_used`</sub>
- A settings file saved before the language field existed loads with no language chosen. <sub>`old_settings_file_without_language_loads_with_no_language_chosen`</sub>
- Normalization lowercases the language tag and turns blank input into "no language chosen". <sub>`language_is_normalized_to_lowercase_and_blank_becomes_unset`</sub>
- The language choice survives a save/load round trip. <sub>`language_round_trips_through_save_and_load`</sub>
- By default no extra knowledge file is configured (only the bundled standards note is used). <sub>`default_knowledge_path_is_unset`</sub>
- A settings file saved before the knowledge-file field existed loads with it unset. <sub>`old_settings_file_without_knowledge_path_loads_unset`</sub>
- A blank knowledge-file path is normalized away, and padding is trimmed. <sub>`normalized_drops_a_blank_knowledge_path`</sub>
- Out of the box the agent runs through the Claude Code CLI, with Claude Sonnet 5 ready for the API route. <sub>`the_default_provider_is_the_claude_code_cli`</sub>
- Choosing the Anthropic API survives a save/load round trip together with the model name. <sub>`the_anthropic_api_choice_round_trips_through_save_and_load`</sub>
- The provider is stored under readable names, so the settings file stays hand-editable. <sub>`the_provider_is_stored_under_a_readable_name`</sub>
- A settings file written before providers existed keeps working and stays on the CLI. <sub>`an_old_settings_file_without_a_provider_stays_on_the_cli`</sub>
- A provider name this build does not know falls back to the CLI instead of breaking the whole file. <sub>`an_unknown_provider_name_falls_back_to_the_cli`</sub>
- A blank model box falls back to the default model, and padding is trimmed. <sub>`a_blank_api_model_falls_back_to_the_default`</sub>
- Out of the box GitHub Copilot is set to let Copilot pick the model, with the executable found on PATH. <sub>`the_copilot_defaults_let_copilot_pick_the_model`</sub>
- Choosing GitHub Copilot survives a save/load round trip together with its path and model. <sub>`the_copilot_choice_round_trips_through_save_and_load`</sub>
- A settings file written before GitHub Copilot existed keeps working, with the Copilot fields at their defaults. <sub>`an_old_settings_file_without_copilot_fields_keeps_working`</sub>
- A blank Copilot model box returns to "auto", and a blank path returns to auto-detection. <sub>`blank_copilot_boxes_return_to_the_defaults`</sub>
- No GitHub credential is ever written to the settings file: Copilot uses its own sign-in. <sub>`no_github_credential_is_written_to_the_settings_file`</sub>
- Out of the box the OpenAI-compatible route points at OpenAI itself and leaves the model name empty on purpose. <sub>`the_openai_defaults_point_at_openai_and_ask_for_a_model`</sub>
- Choosing the OpenAI-compatible route survives a save/load round trip together with the URL and the model. <sub>`the_openai_choice_round_trips_through_save_and_load`</sub>
- A settings file written before the OpenAI-compatible route existed keeps working, with its fields at their defaults. <sub>`an_old_settings_file_without_openai_fields_keeps_working`</sub>
- A blank URL box returns to OpenAI, a trailing slash is trimmed, and the model name keeps whatever was typed (minus spaces). <sub>`blank_openai_boxes_return_to_the_defaults`</sub>
- No OpenAI key is ever written to the settings file: only the URL and the model name live there. <sub>`no_openai_key_is_written_to_the_settings_file`</sub>
- Out of the box the Gemini route is preloaded with the recommended fast model. <sub>`the_gemini_default_model_is_the_recommended_fast_one`</sub>
- Choosing Gemini survives a save/load round trip together with the model name. <sub>`the_gemini_choice_round_trips_through_save_and_load`</sub>
- A settings file written before the Gemini route existed keeps working, with its fields at their defaults. <sub>`an_old_settings_file_without_gemini_fields_keeps_working`</sub>
- A blank Gemini model box returns to the default model, and stray spaces are trimmed away. <sub>`a_blank_gemini_model_box_returns_to_the_default`</sub>
- No Gemini key is ever written to the settings file: only the model name lives there. <sub>`no_gemini_key_is_written_to_the_settings_file`</sub>
- Out of the box no default frame template is chosen, so a new drawing starts with the bundled JIS A3 frame. <sub>`default_frame_template_is_unset`</sub>
- A settings file written before the default frame template existed still loads, with no default frame chosen. <sub>`old_settings_file_without_default_frame_template_loads_as_unset`</sub>
- The default frame template id is trimmed, and an empty entry means "no default" rather than an empty id. <sub>`default_frame_template_is_trimmed_and_blank_means_unset`</sub>
- The chosen default frame template is still there after saving and reloading the settings. <sub>`default_frame_template_round_trips_through_save_and_load`</sub>
- Out of the box the app checks for a newer version at startup; a settings file written before the option existed also checks. <sub>`update_checks_are_on_by_default_and_for_old_settings_files`</sub>
- Out of the box the drawing is autosaved every 5 minutes; a settings file written before the options existed does the same. <sub>`autosave_is_on_every_five_minutes_by_default_and_for_old_settings_files`</sub>
- An autosave interval outside 1 to 60 minutes is brought back into that range. <sub>`autosave_interval_is_kept_between_1_and_60_minutes`</sub>

### tool_bridge

- Each MCP tool becomes one API tool keeping its name, description and input schema. <sub>`every_mcp_tool_becomes_one_api_tool`</sub>
- The JSON Schema `$schema` marker is dropped because the API only wants the shape itself. <sub>`the_schema_marker_is_dropped_from_the_input_schema`</sub>
- A tool without a usable schema still gets an empty object schema, so the API accepts it. <sub>`a_tool_without_a_schema_gets_an_empty_object_schema`</sub>
- A schema that forgot `"type": "object"` is repaired instead of being sent as-is. <sub>`a_schema_missing_its_object_type_is_repaired`</sub>
- Every bridged tool name fits the API's allowed name pattern, so no tool is rejected. <sub>`bridged_tool_names_fit_the_api_name_rules`</sub>
- A tool with an empty description keeps an explanatory placeholder rather than nothing. <sub>`a_tool_without_a_description_still_carries_some_text`</sub>

### attachments

- An Excel workbook becomes text: every sheet in order under its own heading, one row per line with tab-separated columns, empty rows left out, whole numbers without ".0", and date cells written as dates. <sub>`an_excel_workbook_becomes_tab_separated_text_per_sheet`</sub>
- A workbook too long to send whole is cut at a row boundary and says how many rows were left out. <sub>`a_long_workbook_is_cut_and_says_how_many_rows_were_left_out`</sub>
- A file that is not a readable workbook is refused with its file name, and nothing is sent. <sub>`a_broken_workbook_is_refused_with_its_name`</sub>
- A CSV file is sent as its text with a leading byte order mark removed; a CSV that is not UTF-8 (for example Shift_JIS) is refused with a hint to save it as UTF-8. <sub>`a_csv_is_sent_as_text_and_must_be_utf8`</sub>
- Every provider gets a spreadsheet as plain text placed before the message: a text block for Anthropic and the Claude Code CLI, a text part for Gemini and OpenAI-compatible models (so models that cannot read PDFs can still read Excel), and inline in the message for the Copilot CLI. <sub>`every_provider_gets_a_spreadsheet_as_text_before_the_message`</sub>
- Images (PNG/JPEG/GIF/WebP), PDFs, Excel workbooks (.xlsx) and CSV files can be attached; anything else, more than five files or a file over 20MB is refused as a whole. <sub>`only_images_pdfs_and_spreadsheets_within_the_limits_are_accepted`</sub>
- The kind of a picked file comes from its extension, case-insensitively; unknown extensions are not attachable. <sub>`the_kind_of_a_picked_file_comes_from_its_extension`</sub>
- For the Anthropic API an image becomes an image block and a PDF a document block, both before the text. <sub>`anthropic_gets_image_and_document_blocks_before_the_text`</sub>
- Gemini receives attachments as inline data parts followed by the text part. <sub>`gemini_gets_inline_data_parts`</sub>
- An OpenAI-compatible model gets images as data URLs, and a PDF is refused before anything is sent. <sub>`openai_gets_data_url_images_and_refuses_pdfs`</sub>
- The Claude Code CLI gets one stream-json user message line carrying the same content blocks. <sub>`claude_cli_gets_one_stream_json_line`</sub>
- Saving for a CLI keeps the file names, makes path separators harmless and numbers duplicates, and the paths are listed after the text. <sub>`saving_for_a_cli_keeps_safe_unique_names`</sub>
- A picked file is read with its kind from the extension, and pasted base64 content is decoded; broken base64 is refused. <sub>`files_and_pasted_content_become_attachments`</sub>
- Previewing a picked file reports its name, kind and size, and the reason when it cannot be attached (wrong kind or missing file). <sub>`previewing_a_file_reports_its_kind_size_and_problems`</sub>
- An attachment given by the screen is read from its file path or decoded from base64, and one unreadable item refuses the whole message. <sub>`inputs_from_the_screen_resolve_from_a_path_or_base64`</sub>


## madake CLI


### Argument parsing & dispatch

- `madake --version` shows the version of this build (the app's release version in an installer). <sub>`version_flag_shows_the_build_version`</sub>
- madake save, open and export send a relative path as the full path from the folder the command runs in. <sub>`file_commands_send_relative_paths_as_absolute_paths`</sub>
- The default port is 9310 and --json is off unless requested. <sub>`default_port_is_9310_and_json_is_off`</sub>
- --port and --json are global options and may appear after the subcommand. <sub>`port_and_json_are_global_options_after_subcommand`</sub>
- The export kind accepts the 'wire-list' spelling used in documentation. <sub>`export_kind_accepts_wire_list_spelling`</sub>
- madake export pdf-book sends the reports listed with --reports, in that order, and asks for a cover by default. <sub>`export_pdf_book_sends_the_requested_reports_in_order`</sub>
- --no-cover drops the cover page from the PDF book. <sub>`export_pdf_book_can_drop_the_cover`</sub>
- Without --reports, madake export pdf-book attaches the nine default reports, in the same order as the dialog in the app. <sub>`export_pdf_book_attaches_the_default_reports`</sub>
- `madake export load-table` and `protection-table` write the two protection reports. <sub>`export_writes_the_load_and_protection_tables`</sub>
- --reports none together with a report name is refused before anything is written. <sub>`export_pdf_book_refuses_none_mixed_with_reports`</sub>
- madake terminals lists the terminal blocks of the whole project, or of one sheet with --sheet. <sub>`terminals_lists_blocks_and_forwards_sheet`</sub>
- madake export terminal-chart writes the whole project's chart, choosing CSV from the .csv extension. <sub>`export_terminal_chart_defaults_to_csv_for_the_whole_project`</sub>
- A .pdf output path selects the PDF (framed drawing sheet) form of a report without asking for --format. <sub>`export_report_picks_pdf_from_the_extension`</sub>
- `madake export cable-list` writes the cable list report (CSV by default). <sub>`export_cable_list_writes_the_cable_list_report`</sub>
- `madake export harness`, `mark-tubes` and `wire-cut` write the three manufacturing outputs. <sub>`export_writes_the_manufacturing_outputs`</sub>
- --reports of madake export pdf-book accepts the protection reports and the manufacturing outputs. <sub>`export_pdf_book_binds_the_other_reports_on_request`</sub>
- `madake export panel-wiring` writes the panel wiring diagram report. <sub>`export_panel_wiring_writes_the_panel_wiring_report`</sub>
- --format wins over the file extension. <sub>`export_report_format_option_overrides_the_extension`</sub>
- --terminal takes a reference designator (TB1) and looks its entity id up in the terminal list. <sub>`export_terminal_diagram_resolves_a_reference_designator`</sub>
- A --terminal value spelled as an entity id is sent as-is, with no lookup. <sub>`export_terminal_chart_accepts_an_entity_id_directly`</sub>
- An unknown terminal reference stops with the list of terminal blocks that do exist. <sub>`export_reports_unknown_terminal_with_candidates`</sub>
- --terminal is refused for reports that cover the whole project. <sub>`export_rejects_terminal_option_on_other_reports`</sub>
- Reports always cover the whole project, so --sheet alone is refused and points at --terminal. <sub>`export_rejects_sheet_only_narrowing_for_reports`</sub>
- --format is refused for schematic exports (svg/pdf/pdf-book), which are not reports. <sub>`export_rejects_format_option_on_schematic_exports`</sub>
- madake status calls the health endpoint and the project snapshot. <sub>`status_queries_health_and_project`</sub>
- --json prints raw pretty-printed JSON for piping into jq and similar tools. <sub>`json_flag_emits_raw_json`</sub>
- madake net-order --order turns the shown numbers into terminals and sends one order command. <sub>`net_order_sends_the_terminals_in_the_new_order`</sub>
- madake net-order --order with a number that is not in the list fails without editing the drawing. <sub>`net_order_refuses_a_number_outside_the_list`</sub>
- madake connections forwards only the filters given and prints each connection with its length and end treatments. <sub>`connections_forwards_the_filters_and_prints_a_table`</sub>
- madake netlist forwards the --sheet option to the API. <sub>`netlist_forwards_sheet_option`</sub>
- madake sim --case accepts a study case's name or id and sends its id; an unknown case is refused with the names that exist. <sub>`sim_resolves_a_case_name_to_its_id`</sub>
- madake sim sends the open switches, every --set REF.ATTR=VALUE as an attribute override and every --short as a net to short, in one request. <sub>`sim_forwards_overrides_and_shorts`</sub>
- madake sim --operate sends the listed devices as the ones to operate. <sub>`sim_forwards_operated_devices`</sub>
- A --set without the REF.ATTR=VALUE shape is refused with an example of the right form, before anything is sent. <sub>`sim_refuses_a_malformed_set`</sub>
- madake export forwards kind, output path and optional sheet to the API. <sub>`export_forwards_kind_path_and_sheet`</sub>
- madake export dxf / kicad write one sheet through the DXF and KiCad endpoints (sheet selectable) and print the export breakdown: how many of each kind was written and what could not be written. <sub>`export_dxf_and_kicad_forward_to_their_endpoints`</sub>
- madake open with a .dxf file imports it through /import/dxf, passing --wire-layer, and prints the import summary; the extension is matched case-insensitively for KiCad too; --wire-layer is rejected for other files. <sub>`open_dxf_imports_with_wire_layers`</sub>
- madake exec reads a JSON file containing a Command array and posts it to /commands. <sub>`exec_posts_command_array_from_file`</sub>
- madake exec rejects JSON that is not an array, with a clear message. <sub>`exec_rejects_non_array_json`</sub>
- A missing input file is reported as a file error, not a panic. <sub>`exec_reports_missing_file`</sub>
- madake renumber numbers every sheet from 1 in top-up mode unless told otherwise. <sub>`renumber_defaults_to_whole_project_append_from_one`</sub>
- madake renumber passes the target sheet, the numbering mode and the start number through. <sub>`renumber_forwards_sheet_mode_and_start`</sub>
- madake renumber sends the wire numbers given with --fixed, separated by spaces or commas, so they stay unchanged. <sub>`renumber_forwards_the_fixed_numbers`</sub>
- madake renumber says so when every net already had a wire number. <sub>`renumber_reports_when_nothing_changed`</sub>
- madake reroute sends no sheet and no net names unless told, so the app reroutes the first sheet's nets. <sub>`reroute_defaults_to_no_sheet_and_no_nets`</sub>
- madake reroute passes the sheet and every repeated --net through, in order. <sub>`reroute_forwards_the_sheet_and_repeated_nets`</sub>
- madake reroute --json prints the reply as it came, and the human output lists the nets left unchanged with their reasons. <sub>`reroute_prints_json_or_a_human_summary`</sub>
- madake arrange sends the sheet and the channel width only when given. <sub>`arrange_sends_only_what_was_given`</sub>
- madake draft reads the request file, turns a relative source_path into an absolute one next to the file, and prints a summary or the raw reply. <sub>`draft_sends_the_request_with_an_absolute_source_path`</sub>
- madake draft sends the spacers of the request file's columns on to the app unchanged. <sub>`draft_sends_the_column_spacers_on`</sub>
- madake draft sends the title_block of the request file on to the app unchanged. <sub>`draft_sends_the_title_block_on`</sub>
- madake draft refuses a request file that is missing, is not JSON, or has no source_path, without calling the app. <sub>`draft_refuses_a_bad_request_file`</sub>
- madake draft-check sends an absolute path and the repeated --ignore references, and succeeds when the sheets match. <sub>`draft_check_sends_the_path_and_the_ignored_references`</sub>
- madake draft-check fails (non-zero exit) when the sheets do not match, and the error carries the report with the problem pins. <sub>`draft_check_fails_when_the_sheets_do_not_match`</sub>
- madake draft-check also fails when the connections match but a tag flag leaves the frame, and the report lists the sheet, the net and the excess. <sub>`draft_check_fails_when_a_tag_leaves_the_frame`</sub>
- madake draft sends planned_sheets from the request file unchanged. <sub>`draft_sends_planned_sheets`</sub>
- madake draft sends the object form of planned_sheets (name, units, pins) from the request file unchanged, next to plain names. <sub>`draft_sends_planned_sheet_objects`</sub>
- madake undo tells the user when there is nothing to undo. <sub>`undo_reports_empty_history`</sub>
- madake redo reports the new document revision on success. <sub>`redo_reports_revision`</sub>
- madake save/open report the file path they acted on. <sub>`save_and_open_report_path`</sub>
- madake renumber --mode except-manual, new and all send the matching numbering mode. <sub>`renumber_accepts_the_new_mode_names`</sub>
- madake potentials lists each net with its potential and supply, followed by the potential conflicts. <sub>`potentials_are_listed_with_conflicts`</sub>
- madake potential-set sends one set_potential command, and --clear sends a null potential. <sub>`potential_set_sends_the_command`</sub>
- madake wire-numbering with a preset sends the saved rule with that preset, and without options it only shows the rule. <sub>`wire_numbering_sends_the_rule`</sub>
- madake wire-numbers counts the connections that hold a number of their own. <sub>`wire_numbers_count_connections`</sub>
- madake wire-numbers lists the numbers in numeric order with their state and wire count, and --duplicates keeps only repeated texts. <sub>`wire_numbers_are_listed_with_states`</sub>
- madake wire-number-state changes the chosen numbers, or all of them with --all, and refuses a number that does not exist. <sub>`wire_number_state_sends_the_chosen_ids`</sub>
- madake renumber lists the existing numbers it changed and the other sheets it wrote on, and says nothing about either when it only added numbers. <sub>`renumber_lists_the_changed_numbers`</sub>
- madake renumber does not claim zero wires when it numbered connections instead of whole nets. <sub>`renumber_does_not_report_zero_wires_for_connections`</sub>
- madake wire-number-state reports how many numbers changed state, not how many were chosen. <sub>`wire_number_state_counts_only_the_changed_numbers`</sub>

### Link API client

- The arrange body sends options only with a channel width, and widens the maximum gap to the channel when the channel is above the default 20 mm. <sub>`arrange_body_widens_the_maximum_gap_for_wide_channels`</sub>
- The CLI talks to http://127.0.0.1:<port>/api/v1 (loopback only). <sub>`base_url_uses_loopback_and_api_v1`</sub>
- endpoint() joins the base URL with a relative path. <sub>`endpoint_appends_path`</sub>
- The netlist URL has no query string when no sheet is specified. <sub>`netlist_url_omits_query_without_sheet`</sub>
- Sheet selection uses the sheet_id query parameter, matching the server. <sub>`netlist_url_uses_sheet_id_query_name`</sub>
- Schematic exports (svg/pdf/pdf-book) each have their own REST route, while every report goes to the shared /export/report route. <sub>`export_kind_paths_match_link_api_routes`</sub>
- The five report kinds map to the report names the Link API knows; schematic exports are not reports. <sub>`export_kinds_map_to_the_five_reports`</sub>
- Only the two terminal reports can be narrowed to a single terminal block. <sub>`only_terminal_reports_take_a_terminal_option`</sub>
- Without --format the output format follows the file extension: .pdf writes a PDF, anything else writes CSV. <sub>`report_format_defaults_to_the_file_extension`</sub>
- The report format names sent to the Link API are "csv" and "pdf". <sub>`report_format_json_names`</sub>
- The terminals URL uses the same sheet_id query name as the other endpoints. <sub>`terminals_url_uses_sheet_id_query_name`</sub>
- A --terminal value is treated as an entity id only when it is spelled like a UUID; anything else is a reference designator. <sub>`uuid_shaped_values_are_recognized`</sub>
- The report names sent for a PDF book are spelled the same as in the Link API and MCP JSON. <sub>`report_kind_json_names_match_the_link_api`</sub>
- When the app is not running, the CLI explains it explicitly (with the port) instead of a cryptic error. <sub>`not_running_error_is_explicit`</sub>

### Human-readable output

- The arrange summary lists labelled clusters and the size before and after. <sub>`arrange_summary_lists_labels_and_size`</sub>
- The arrange summary lists the nets that kept their wire shape in one line, and omits the line when there are none. <sub>`arrange_summary_lists_nets_kept_in_shape`</sub>
- Display width counts full-width (Japanese) characters as two columns for correct table alignment. <sub>`disp_width_counts_fullwidth_as_two`</sub>
- Padding is based on display width, so Japanese and ASCII cells align. <sub>`pad_uses_display_width`</sub>
- Tables align columns to the widest cell. <sub>`table_aligns_columns`</sub>
- madake status shows the open drawing's file and whether it has unsaved changes. <sub>`status_shows_the_file_and_unsaved_changes`</sub>
- madake status output summarizes the endpoint and the document (sheets, entities). <sub>`status_summarizes_connection_and_document`</sub>
- madake project lists each sheet with its entity count. <sub>`project_lists_sheets_with_entity_counts`</sub>
- madake netlist renders a table of nets with their pin references (K1:2 style). <sub>`netlist_renders_table_with_pin_references`</sub>
- madake netlist prints the terminal number of a relay contact instead of the symbol pin. <sub>`netlist_prints_the_terminal_number`</sub>
- An empty netlist prints a friendly message instead of an empty table. <sub>`netlist_handles_empty`</sub>
- madake exec reports how many commands ran and the resulting revision. <sub>`exec_result_reports_revision_and_op_count`</sub>
- Undo/redo formatting handles the 'nothing to do' (null patch) case. <sub>`history_result_handles_null_patch`</sub>
- Undo/redo formatting reports the revision and change count. <sub>`history_result_reports_revision`</sub>
- Save/export messages include the written file path. <sub>`saved_and_exported_report_written_path`</sub>
- A report export message names the report, the format and how much was written (CSV rows / PDF pages). <sub>`exported_report_reports_format_and_count`</sub>
- madake terminals lists every terminal block with its pole count, jumpers, sheet and entity id. <sub>`terminals_lists_blocks_with_poles_and_jumpers`</sub>
- madake terminals counts a multi-level terminal block by its poles and names its level count, so a 4-pole 2-level block is not mistaken for an 8-pole one. <sub>`terminals_shows_a_multilevel_block_as_poles_and_levels`</sub>
- An empty terminal list prints a friendly message instead of an empty table. <sub>`terminals_handles_empty`</sub>
- Open messages include the loaded path and resulting revision. <sub>`opened_reports_path_and_revision`</sub>
- madake open prints the notices of the conversion of an older file below the result. <sub>`opened_lists_the_conversion_notices`</sub>
- madake netlist writes a port pin with its contact (39:U3/VBUS). <sub>`netlist_shows_port_contacts`</sub>
- The simulation summary lists rating findings after the voltages and currents, marking errors, warnings and notes differently. <sub>`sim_summary_lists_findings`</sub>
- The simulation summary shows no value for a net and a part that were not calculated, and 0.00 V for a net at 0 V. <sub>`sim_summary_shows_no_value_for_uncalculated_nets`</sub>
- The simulation summary names the operated devices, saying which of them act because their coil is energized. <sub>`sim_summary_lists_operated_devices`</sub>
- When every operated device was operated by hand, the summary does not mention coil-driven ones. <sub>`sim_summary_omits_the_coil_note_without_coil_driven_devices`</sub>
- The simulation summary ends with the assumptions of the calculation, one per line under a heading. <sub>`sim_summary_lists_assumptions`</sub>
- A calculated drawing with no findings says there are no problems and that the calculation ran. <sub>`verify_says_no_problems_when_calculated`</sub>
- Informational notes are listed but are not counted as problems. <sub>`verify_does_not_count_notes_as_problems`</sub>
- Errors and warnings are listed with their counts, without the no problems line. <sub>`verify_lists_problems`</sub>
- When the calculation failed or ngspice is missing, no pass is claimed. <sub>`verify_claims_no_pass_without_a_calculation`</sub>
- A drawing with nothing to calculate says why the electrical check was not evaluated. <sub>`verify_says_why_it_was_not_evaluated`</sub>
- Findings that could not be judged are counted on their own line, and the no problems line is not shown. <sub>`verify_counts_unevaluated_items_instead_of_a_pass`</sub>
- The count of items that were not judged is also shown when there are errors. <sub>`verify_counts_unevaluated_items_beside_errors`</sub>
- An unreadable value is shown as an error, not only counted as an item that was not judged. <sub>`verify_shows_an_unreadable_value_as_an_error`</sub>
- A net in conflict is shown as 不一致, not as 不明. <sub>`a_conflicted_net_reads_as_mismatch`</sub>
- An AC result is headed as an AC calculation and lists the current, voltage and drop of each part. <sub>`an_ac_result_lists_the_parts`</sub>
- An AC result without any calculated load is shown as not evaluated. <sub>`an_ac_result_without_a_load_reads_as_not_evaluated`</sub>


## Frontend (editor UI)


### agentOverlay

- place_symbol's x/y produces a region around the approximate symbol size <sub>`toolBox`</sub>
- the drawing lights up the same region whichever provider called the tool <sub>`toolBox`</sub>
- draw_wire's point list produces its bounding box <sub>`toolBox`</sub>
- execute_commands regions merge the add_entity commands inside <sub>`toolBox`</sub>
- tools without coordinates and malformed input produce no region <sub>`toolBox`</sub>
- wires use their vertex bbox; symbols use the anchor plus approximate size <sub>`entityBox`</sub>
- junctions, texts and net labels also get regions <sub>`entityBox`</sub>
- a text on a 1:5 panel sheet gets a region five times as large, as it is drawn <sub>`entityBox`</sub>
- a tool start shows a region with margin included <sub>`AgentOverlay`</sub>
- tools that yield no region are ignored <sub>`AgentOverlay`</sub>
- re-notifying the same tool id does not duplicate the region <sub>`AgentOverlay`</sub>
- regions of unfinished tools persist <sub>`AgentOverlay`</sub>
- regions fade out HOLD_MS after completion <sub>`AgentOverlay`</sub>
- completions without an id are matched by tool name <sub>`AgentOverlay`</sub>
- entity upserts create regions that expire after HOLD_MS <sub>`AgentOverlay`</sub>
- re-upserting the same entity extends its display deadline <sub>`AgentOverlay`</sub>
- finishAll expires even in-progress regions <sub>`AgentOverlay`</sub>
- clear removes every region <sub>`AgentOverlay`</sub>
- the pulse alpha stays within 0.1-0.25 following a sine wave <sub>`pulseAlpha`</sub>
- margin is added without mutating the original box <sub>`expandBox`</sub>
- a region is painted in the color of the conversation that made the edit <sub>`並列エージェント: 会話ごとの色`</sub>
- a region without a conversation color falls back to the default agent color <sub>`並列エージェント: 会話ごとの色`</sub>
- regions of two conversations running at once keep their own colors side by side <sub>`並列エージェント: 会話ごとの色`</sub>
- conversation colors follow the start order and wrap around after the fourth <sub>`並列エージェント: 会話ごとの色`</sub>
- keeps only the ops of the sheet on screen <sub>`patchOverlayTargets`</sub>
- uses the running conversation's color when only one is running, and the default color otherwise <sub>`patchOverlayTargets`</sub>
- keeps the per-conversation color for a variant sheet even with several conversations running <sub>`patchOverlayTargets`</sub>

### annotationText

- uses the default 2.0mm on a sheet with no setting <sub>`annotationText`</sub>
- scales the whole annotation layer to 0.7 at a 1.4mm text height <sub>`annotationText`</sub>
- falls back to the default for a broken value instead of losing the annotation <sub>`annotationText`</sub>
- accepts only heights between 1.0 and 3.5mm <sub>`annotationText`</sub>

### blockEditor

- starts with one pin on each side, numbered 1 and 2, and an automatic outline <sub>`block pin table draft`</sub>
- numbers a new pin after the highest number already in the table <sub>`block pin table draft`</sub>
- falls back to the pin count plus one when no pin number is a plain number <sub>`block pin table draft`</sub>
- removes just the deleted row from the table <sub>`block pin table draft`</sub>
- swaps a pin with its neighbour and keeps the ends in place <sub>`block pin table draft`</sub>
- writes only the sides that have pins, and omits empty pin names <sub>`block attributes built from the draft`</sub>
- drops rows whose number and name are both blank <sub>`block attributes built from the draft`</sub>
- writes the outline size only when the size is set by hand <sub>`block attributes built from the draft`</sub>
- reads a placed block's attributes back into the same table <sub>`block attributes built from the draft`</sub>
- opens a block with unreadable attributes as an empty table <sub>`block attributes built from the draft`</sub>
- derives the automatic outline size from the pins, rounded to 5 mm steps <sub>`block attributes built from the draft`</sub>
- reports the widened size of a manual outline whose group names on both sides share a row <sub>`block attributes built from the draft`</sub>
- previews the very symbol that will be drawn, with one connection point per pin <sub>`block attributes built from the draft`</sub>
- reports nothing for a table that is filled in correctly <sub>`checks on the pin table`</sub>
- reports a pin number that is used twice on one side <sub>`checks on the pin table`</sub>
- accepts one pin number on each of two opposite sides with the same name <sub>`checks on the pin table`</sub>
- reports a pin number on neighbouring sides or three times as a duplicate <sub>`checks on the pin table`</sub>
- reports a feed-through pin whose two sides have different names <sub>`checks on the pin table`</sub>
- reports contacts or a connector picture on a feed-through pin <sub>`checks on the pin table`</sub>
- accepts a row that has a name but no pin number as an unnumbered pin <sub>`checks on the pin table`</sub>
- reports a row that has neither a pin number nor a name <sub>`checks on the pin table`</sub>
- reports an unnumbered pin whose name is already another pin's key <sub>`checks on the pin table`</sub>
- reports an unnumbered pin whose name is also a numbered pin's name <sub>`checks on the pin table`</sub>
- reports a hand-set outline that is too small for its pins <sub>`checks on the pin table`</sub>
- reports a block with more than 200 pins <sub>`checks on the pin table`</sub>
- lists the pins a wire actually reaches <sub>`pins that are already wired`</sub>
- follows the rotation of the placed block when looking for wires <sub>`pins that are already wired`</sub>
- finds no wired pins on a block that nothing is connected to <sub>`pins that are already wired`</sub>
- flags a wired pin that the edit deletes or renumbers <sub>`pins that are already wired`</sub>
- stays quiet when the wired pins survive the edit <sub>`pins that are already wired`</sub>
- lists each wired side of a feed-through pin and warns once when one side row is deleted <sub>`pins that are already wired`</sub>
- warns when the wired side of a feed-through pin is deleted or renumbered, but not the unwired side <sub>`pins that are already wired`</sub>
- splits contacts on ASCII, Japanese and full-width commas and trims them <sub>`pins that are already wired`</sub>
- writes contacts into block_pins and reads them back as comma-separated text <sub>`pins that are already wired`</sub>
- flags a single contact, a repeated contact and too many contacts <sub>`pins that are already wired`</sub>
- writes the connector and group name into block_pins and reads them back unchanged <sub>`connector columns`</sub>
- counts a row with only a connector as filled, so a missing number is reported <sub>`connector columns`</sub>
- flags a group name on a kind that cannot have one and a group name split over two connectors <sub>`connector columns`</sub>
- drops a group name made only of spaces without reporting it <sub>`connector columns`</sub>
- keeps block_pitch and block_numbers through an edit <sub>`block pin pitch and number placement in the editor`</sub>
- does not add the attributes to a block that has none <sub>`block pin pitch and number placement in the editor`</sub>
- reports the needed size of a fine block with the fine rule <sub>`block pin pitch and number placement in the editor`</sub>
- previews a fine draft exactly as the placed block is drawn <sub>`block pin pitch and number placement in the editor`</sub>
- reports a connector picture on a fine block but not on a coarse one <sub>`connector pictures on a fine block and size snapping`</sub>
- reports a connector picture on a block with numbers inside but not with numbers outside <sub>`connector pictures on a fine block and size snapping`</sub>
- snaps a fine block size to 2.5 mm steps, never below 5 mm <sub>`connector pictures on a fine block and size snapping`</sub>
- snaps a coarse block size to 5 mm steps, never below 5 mm <sub>`connector pictures on a fine block and size snapping`</sub>
- keeps block_leads and block_caption through an edit and in the preview <sub>`leadless and caption attributes in the editor draft`</sub>
- keeps spacer rows, caption rows and unnumbered pins exactly when a block is opened and saved <sub>`spacer and caption rows, unnumbered pins and the text size in the editor`</sub>
- moves, edits and removes spacer and caption rows like other rows <sub>`spacer and caption rows, unnumbered pins and the text size in the editor`</sub>
- reports a gap outside 1 to 20, a blank caption and too many rows <sub>`spacer and caption rows, unnumbered pins and the text size in the editor`</sub>
- counts spacer rows in the outline checks and previews the same drawing <sub>`spacer and caption rows, unnumbered pins and the text size in the editor`</sub>
- does not count spacer and caption rows as pins or in the next pin number <sub>`spacer and caption rows, unnumbered pins and the text size in the editor`</sub>
- warns about a wired unnumbered pin only when its name changes <sub>`spacer and caption rows, unnumbered pins and the text size in the editor`</sub>
- keeps a valid block_pin_text even when the pin table cannot be read <sub>`spacer and caption rows, unnumbered pins and the text size in the editor`</sub>
- opens a pin table with one pin per side when the generic block is picked <sub>`starting a new block from the insert dialog`</sub>
- hands the edited table to the placement as block attributes <sub>`starting a new block from the insert dialog`</sub>
- seeds the hand-set size with the automatic one when switching to manual <sub>`starting a new block from the insert dialog`</sub>
- refuses to place while two pins on one side share a number <sub>`starting a new block from the insert dialog`</sub>
- loads the pin table of the selected block <sub>`editing a block that is already on the drawing`</sub>
- applies the table as a single update_entity, keeping the tag, part number and position <sub>`editing a block that is already on the drawing`</sub>
- keeps spacer rows, caption rows, unnumbered pins and the text size when an edit is applied <sub>`editing a block that is already on the drawing`</sub>
- keeps attributes that are not part of the pin table <sub>`editing a block that is already on the drawing`</sub>
- refuses to apply a connector picture on a fine block <sub>`editing a block that is already on the drawing`</sub>
- refuses to apply a connector picture on a block with numbers inside <sub>`editing a block that is already on the drawing`</sub>
- keeps block_pitch and block_numbers on apply and reports the fine pitch <sub>`editing a block that is already on the drawing`</sub>
- drops the hand-set size attribute when the outline goes back to automatic <sub>`editing a block that is already on the drawing`</sub>
- sends no command when the table was not changed <sub>`editing a block that is already on the drawing`</sub>
- throws the draft away when the editor is closed <sub>`editing a block that is already on the drawing`</sub>
- warns that a wired pin loses its connection when its number changes <sub>`warning about wired pins`</sub>
- warns the same way when a wired pin is deleted <sub>`warning about wired pins`</sub>
- stays quiet when the deleted pin had no wire on it <sub>`warning about wired pins`</sub>
- still allows applying the edit, warning and all <sub>`warning about wired pins`</sub>
- clears the group name when the connector becomes none or a kind that cannot be grouped <sub>`connector columns in the pin table`</sub>

### cable

- labels a cable with designator, part, cores times gauge and length, skipping empty items <sub>`多芯ケーブル`</sub>
- draws the shield as an ellipse around the definition line, a little longer than it <sub>`多芯ケーブル`</sub>
- numbers a new cable after the W numbers of the cables and harnesses on the sheet <sub>`多芯ケーブル`</sub>
- skips the W numbers of cables on other sheets <sub>`多芯ケーブル`</sub>
- turns a drag into an add_cable command with no core count, and a mere click into nothing <sub>`多芯ケーブル`</sub>
- is picked by clicking near its definition line <sub>`多芯ケーブル`</sub>
- recognises both cable kinds and lists the points of the run <sub>`多芯ケーブル`</sub>
- names a pin end by designator and pin, and a breakout wire end as null <sub>`多芯ケーブル`</sub>
- finds the part of a core end on another sheet <sub>`多芯ケーブル`</sub>
- names the terminal of a relay contact as the core end <sub>`多芯ケーブル`</sub>
- marks a run with a slash through the middle of its longest segment, like the printed sheet <sub>`多芯ケーブル`</sub>
- draws a bar across the landed pins and a fan to each breakout wire <sub>`多芯ケーブル`</sub>
- is picked by clicking near its run <sub>`多芯ケーブル`</sub>
- draws no bar when every core of a side lands on one port pin <sub>`多芯ケーブル`</sub>
- finds a connector contact's pin by its pole <sub>`pinEndPosition`</sub>
- still finds a contact without a pole by the pin number 1 <sub>`pinEndPosition`</sub>

### caption

- has no layout without the attribute <sub>`caption layout`</sub>
- reads offset, size, alignment and hide, with defaults for what is left out <sub>`caption layout`</sub>
- refuses bad layouts with the attribute name in the message <sub>`caption layout`</sub>

### deviceTag

- prints the reference alone or with the entered aspects <sub>`device tag`</sub>
- reads a signed reference back into its parts <sub>`device tag`</sub>
- uses the Japanese letters when that prefix set is chosen <sub>`device tag`</sub>
- lists the devices that the reference alone cannot tell apart <sub>`device tag`</sub>
- gives split devices their full name in the view that groups by reference <sub>`device tag`</sub>
- operates only the clicked one of two parts with the same reference <sub>`device tag`</sub>
- names the end of a cable core by its location when the reference is shared <sub>`device tag`</sub>
- keeps the panel descriptions of two parts with one reference apart <sub>`device tag`</sub>
- draws the mating line to the partner at the named location <sub>`device tag`</sub>

### deviceTree

- an expanded device is followed by one row per function <sub>`デバイスツリーの整形`</sub>
- a collapsed device shows only its heading and leaves other devices alone <sub>`デバイスツリーの整形`</sub>
- the order of devices and of their functions is kept as the core returned it <sub>`デバイスツリーの整形`</sub>
- an empty project produces no rows <sub>`デバイスツリーの整形`</sub>
- a multi-level terminal block is named by its poles and its levels, not by its terminal count <sub>`見出しの文言`</sub>
- a relay is named by its kind and part number <sub>`見出しの文言`</sub>
- a terminal block is named with its pole count <sub>`見出しの文言`</sub>
- other parts are named after their symbol, in the UI language <sub>`見出しの文言`</sub>
- a function row reads like 'contact 13-14' with a '/2.B3' badge <sub>`見出しの文言`</sub>
- clicking a function row switches to its sheet and selects its entity <sub>`ツリーからの操作`</sub>
- deleting a device removes every entity of that reference designator, without duplicates <sub>`ツリーからの操作`</sub>
- unplaced contacts follow the placed functions, one row each <sub>`未配置機能 (予約接点)`</sub>
- a collapsed device hides its unplaced rows too <sub>`未配置機能 (予約接点)`</sub>
- the filter keeps devices with unplaced functions, or only fully placed ones <sub>`未配置機能 (予約接点)`</sub>
- an unplaced row is named by its contact kind and terminals <sub>`未配置機能 (予約接点)`</sub>

### dynamicSymbol

- connector_2p has the same pin coordinates as the legacy static definition <sub>`dynamicSymbol`</sub>
- terminal_block_3p has 3 terminals with left/right points, centered on the 2.5 mm grid <sub>`dynamicSymbol`</sub>
- a PLC input module has one connection point per I/O point on its left side <sub>`dynamicSymbol`</sub>
- PLC modules come in an input and an output flavour <sub>`dynamicSymbol`</sub>
- malformed dynamic ids return null <sub>`dynamicSymbol`</sub>
- PLC module symbols exist from 1 to 64 points only <sub>`dynamicSymbol`</sub>
- a split PLC module piece numbers its points from the start point and keeps the shape of a module of that size <sub>`dynamicSymbol`</sub>
- a multi-level terminal block (4 poles, 2 levels) numbers its pins with a level letter <sub>`dynamicSymbol`</sub>
- draws one terminal column per level, with the same pole of every level on one row <sub>`dynamicSymbol`</sub>
- keeps every connection point on the 2.5 mm grid and never lets two terminals share one <sub>`dynamicSymbol`</sub>
- a terminal block with a level count outside 1-3 returns null <sub>`dynamicSymbol`</sub>
- rejects the one-level alias spelling of a single-level terminal block <sub>`dynamicSymbol`</sub>
- the plain single-level terminal block id keeps its numeric-only pin numbers <sub>`dynamicSymbol`</sub>
- uses the trimmed value as the pin key of a through symbol <sub>`throughPinKey`</sub>
- keeps the definition's pin number when the contact has no pole <sub>`throughPinKey`</sub>
- leaves every other symbol's pin number alone <sub>`throughPinKey`</sub>
- static definitions win; unknown ids fall back to dynamic generation <sub>`resolveSymbolDef`</sub>
- puts named pins on both sides of the box, 5 mm apart on the 2.5 mm grid <sub>`blockSymbol`</sub>
- draws pin numbers outside the outline and pin names inside it <sub>`blockSymbol`</sub>
- sizes the box automatically from the pin count and the name length, in 5 mm steps <sub>`blockSymbol`</sub>
- rounds an explicit size up to the 5 mm step <sub>`blockSymbol`</sub>
- rejects duplicate or empty pin numbers, a size too small, and a malformed pin table <sub>`blockSymbol`</sub>
- makes an empty minimum-sized box when there is no pin table <sub>`blockSymbol`</sub>
- builds a block's definition from the instance attributes, not from its id <sub>`resolveInstanceDef`</sub>
- returns nothing for a block whose attributes are broken <sub>`resolveInstanceDef`</sub>
- grows to take in a pin group's bracket and caption, so labels are placed clear of them <sub>`symbolBounds`</sub>
- still takes in a pin group's box after the terminals are renumbered <sub>`symbolBounds`</sub>
- reserves no room on a device-block coil for brackets it never draws <sub>`symbolBounds`</sub>
- grows upward instead when the symbol is turned 90 degrees, keeping labels off the caption <sub>`symbolBounds`</sub>
- never lets a bracket and its caption lines overlap each other, at any rotation <sub>`captionLineAnchors`</sub>
- stacks caption lines downwards on the paper, sharing one centre line, at any rotation <sub>`captionLineAnchors`</sub>
- copies block pin contacts into the pin definition and refuses bad contacts like Rust <sub>`captionLineAnchors`</sub>
- reads a connector kind, treats null as absent and refuses an unknown kind as invalid JSON, like Rust <sub>`blockSymbol connectors`</sub>
- refuses a bad connector name with the same messages as Rust and lets unnamed connectors repeat <sub>`blockSymbol connectors`</sub>
- draws every block of the shared golden file exactly like Rust <sub>`connector golden (Rust twin)`</sub>
- widens the box so group names on both sides keep the text gap <sub>`block captions and group names (Rust twin)`</sub>
- keeps the given size when the group names are on one side only or already fit <sub>`block captions and group names (Rust twin)`</sub>
- places captions above and below the whole text boxes, also when rotated or mirrored <sub>`block captions and group names (Rust twin)`</sub>
- leaves the caption bounds of an auto-sized block without top pins and of plain symbols as they were <sub>`block captions and group names (Rust twin)`</sub>
- moves the captions of a minimum-height block up 0.5 mm to clear the side pin numbers <sub>`block captions and group names (Rust twin)`</sub>
- puts the captions of a block with top pins at the top-left corner, right-aligned, clear of everything drawn <sub>`block captions and group names (Rust twin)`</sub>
- keeps the centred caption anchor of a plain symbol <sub>`block captions and group names (Rust twin)`</sub>
- follows the explicit rotation table for a block with one top and one left pin <sub>`block captions and group names (Rust twin)`</sub>
- raises the corner captions above a drawing placed at the corner <sub>`block captions and group names (Rust twin)`</sub>
- draws every block of the fine-pitch golden file exactly like Rust <sub>`fine pitch blocks (Rust twin)`</sub>
- accepts only "5" / "2.5" for block_pitch and "outside" / "inside" for block_numbers <sub>`fine pitch blocks (Rust twin)`</sub>
- words the pitch and numbers errors exactly like Rust <sub>`fine pitch blocks (Rust twin)`</sub>
- refuses a fine block_size that is too small and names the needed size <sub>`fine pitch blocks (Rust twin)`</sub>
- rounds a fine block_size up before checking it against the pins <sub>`fine pitch blocks (Rust twin)`</sub>
- refuses a connector picture on a fine block <sub>`fine pitch blocks (Rust twin)`</sub>
- refuses a connector picture on a block with numbers inside, worded like Rust <sub>`fine pitch blocks (Rust twin)`</sub>
- rounds a block_size up to the pitch step <sub>`fine pitch blocks (Rust twin)`</sub>
- shifts an odd-multiple fine block by 1.25 mm and blockOutline matches the drawn rectangle <sub>`fine pitch blocks (Rust twin)`</sub>
- keeps a plain block centred on the origin with unshifted slots <sub>`fine pitch blocks (Rust twin)`</sub>
- puts the corner captions of a fine block by the shifted outline <sub>`fine pitch blocks (Rust twin)`</sub>
- centres the captions of a fine block on the shifted outline <sub>`fine pitch blocks (Rust twin)`</sub>
- accepts one pin number on each of two opposite sides and draws a pin per side <sub>`feed-through block pins (Rust twin)`</sub>
- still refuses a pin number twice on one side, on neighbouring sides, or three times <sub>`feed-through block pins (Rust twin)`</sub>
- needs the same name on both sides of a feed-through pin <sub>`feed-through block pins (Rust twin)`</sub>
- refuses contacts or a connector picture on either side of a feed-through pin <sub>`feed-through block pins (Rust twin)`</sub>
- accepts feed-through pins on a fine block with numbers inside, all on the 2.5 mm grid <sub>`feed-through block pins (Rust twin)`</sub>
- draws an inside feed-through pair's number once at the centre, so the block fits in 5 mm <sub>`feed-through block pins (Rust twin)`</sub>
- draws an inside top/bottom pair's number once at the vertical centre <sub>`feed-through block pins (Rust twin)`</sub>
- keeps both numbers of a feed-through pair when a crossing side has pins, and no two numbers overlap <sub>`feed-through block pins (Rust twin)`</sub>
- draws a number on each side of a feed-through pair when numbers are outside <sub>`feed-through block pins (Rust twin)`</sub>
- accepts only "above" and "inside" for block_caption <sub>`block caption place (Rust twin)`</sub>
- puts the caption of an inside block at the centre of the outline <sub>`block caption place (Rust twin)`</sub>
- centres a single inside caption line on the middle of the box <sub>`block caption place (Rust twin)`</sub>
- does not change what the block itself draws <sub>`block caption place (Rust twin)`</sub>
- puts the pins of a leadless block on the outline and draws no leads <sub>`leadless blocks (Rust twin)`</sub>
- accepts only "lead" and "none <sub>`leadless blocks (Rust twin)`</sub>
- keys an unnumbered pin by its name and prints nothing outside the box for it <sub>`block pin rows and text size (Rust twin)`</sub>
- refuses duplicate names of unnumbered pins and a pin with neither number nor name <sub>`block pin rows and text size (Rust twin)`</sub>
- refuses an unnumbered pin whose name is also a numbered pin's name <sub>`block pin rows and text size (Rust twin)`</sub>
- leaves the gap rows empty between pins and counts them in the height <sub>`block pin rows and text size (Rust twin)`</sub>
- words the gap, caption and row-limit refusals exactly like Rust <sub>`block pin rows and text size (Rust twin)`</sub>
- draws a caption row bold inside the box on its row without a pin <sub>`block pin rows and text size (Rust twin)`</sub>
- scales the texts with block_pin_text and refuses values outside 1.5 to 5.0 <sub>`block pin rows and text size (Rust twin)`</sub>
- ends an outside number 0.5 mm outside the box edge with block_number_align edge <sub>`block pin rows and text size (Rust twin)`</sub>
- draws exactly as before without block_number_align or with another value <sub>`block pin rows and text size (Rust twin)`</sub>
- draws the default size exactly like a block without the attribute <sub>`block pin rows and text size (Rust twin)`</sub>
- shows the Japanese name in the Japanese interface <sub>`symbolDisplayName`</sub>
- shows the English name in other languages <sub>`symbolDisplayName`</sub>
- falls back to the English name when there is no Japanese name <sub>`symbolDisplayName`</sub>
- gives no name, never the internal id, for an unknown or unnamed symbol <sub>`symbolDisplayName`</sub>
- names a dynamic terminal block instead of showing its id <sub>`symbolDisplayName`</sub>

### frameEditor

- shows paper coordinates and stores them relative to the title block corner <sub>`frame editor geometry`</sub>
- adds one title-block grid line without touching the original template <sub>`frame editor geometry`</sub>
- adds nothing for a zero-length line or a flat rectangle <sub>`frame editor geometry`</sub>
- turns a rectangle into four grid lines whichever way it is dragged <sub>`frame editor geometry`</sub>
- keeps only the dominant axis when Shift constrains a line <sub>`frame editor geometry`</sub>
- adds a fixed-text cell for the text tool and a bound cell for the placeholder tool <sub>`frame editor geometry`</sub>
- adds a sized bound cell with its four border lines for the title-cell tool <sub>`frame editor geometry`</sub>
- makes the rectangle the logo frame and replaces it when drawn again <sub>`frame editor geometry`</sub>
- picks the grid line when on it, the cell when inside it and nothing on empty paper <sub>`frame editor selection and editing`</sub>
- moves an item by the drag and deletes it <sub>`frame editor selection and editing`</sub>
- keeps either the fixed text or the bind on a cell, never both <sub>`frame editor selection and editing`</sub>
- filters placeholders by part of the name and lists all for an empty query <sub>`frame editor placeholders and pre-save checks`</sub>
- reads the {names} out of a bind string in order <sub>`frame editor placeholders and pre-save checks`</sub>
- finds nothing to report on the bundled frame <sub>`frame editor placeholders and pre-save checks`</sub>
- counts unknown placeholders and items outside the frame without blocking the save <sub>`frame editor placeholders and pre-save checks`</sub>
- reports revision widths that do not add up and a zero text height as blocking errors <sub>`frame editor placeholders and pre-save checks`</sub>
- suggests an unused -copy id and accepts only file-name-safe ids <sub>`frame editor placeholders and pre-save checks`</sub>
- keeps the new items through unrelated edits <sub>`frame editor and the extended template items`</sub>
- checks a table with its own columns by count, duplicates and the sum of widths <sub>`frame editor and the extended template items`</sub>
- checks margins per side and counts outside items against them <sub>`frame editor and the extended template items`</sub>
- reports a bad row height, fixed row count and rotation by name <sub>`frame editor and the extended template items`</sub>
- reports bad mark, revision text and trim values by name <sub>`frame editor and the extended template items`</sub>
- does not report a free field bind as unknown <sub>`frame editor and the extended template items`</sub>
- opens a bundled frame as a new draft with a -copy id <sub>`frame editor store`</sub>
- undoes and redoes editor edits step by step without sending any drawing command <sub>`frame editor store`</sub>
- skips no-op edits, drops the redo steps on a new edit and caps the history <sub>`frame editor store`</sub>
- saves a user frame under its own id, reloads the list and clears the unsaved mark <sub>`frame editor store`</sub>
- opens save-as instead of writing a draft that has no file yet <sub>`frame editor store`</sub>
- refuses an unsafe or taken id on save-as and otherwise writes under the new id and the entered name <sub>`frame editor store`</sub>
- does not save while the pre-save check reports an error <sub>`frame editor store`</sub>
- asks before discarding unsaved changes and closes when told to discard <sub>`frame editor store`</sub>

### frameImages

- returns no image where images cannot be created <sub>`frame logo images`</sub>
- starts loading on first use, asks for a redraw when loaded, then returns the image <sub>`frame logo images`</sub>
- keeps returning no image for one that failed to load <sub>`frame logo images`</sub>

### framePreview

- fits the whole frame of a 1:5 panel sheet, the same size as at 1:1 <sub>`frame template preview`</sub>
- shows the scale of the sheet in the title block <sub>`frame template preview`</sub>

### Frame template layout (canvas)

- mirrors the JIS frame the drawings have always used: 10 mm margin, 4x6 zones and a 120x32 mm bottom-right title block <sub>`図枠テンプレート (jis-a3の既定値)`</sub>
- is a byte-for-byte copy of the bundled jis-a3.json, so the canvas and the print output never drift apart <sub>`図枠テンプレート (jis-a3の既定値)`</sub>
- numbers zone columns 1,2,3 and letters zone rows A,B,C, wrapping back to A after Z <sub>`図枠テンプレート (jis-a3の既定値)`</sub>
- resolves a free title block field through {field.name}, and a missing name to empty text <sub>`表題欄のバインド解決`</sub>
- resolves every documented bind to its value <sub>`表題欄のバインド解決`</sub>
- does not count layout-comparison copies in the sheet total <sub>`表題欄のバインド解決`</sub>
- never shows a copy a sheet total below its own number <sub>`表題欄のバインド解決`</sub>
- uses the number of the last original sheet as the total when a copy sits in between <sub>`表題欄のバインド解決`</sub>
- treats {date}, {scale}, {designer} and {approver} as aliases of the title-block fields <sub>`表題欄のバインド解決`</sub>
- turns an unknown bind into an empty string instead of failing <sub>`表題欄のバインド解決`</sub>
- leaves plain text and an unclosed brace exactly as they are <sub>`表題欄のバインド解決`</sub>
- follows the newest revision row for {rev.latest} rather than the stored Rev field <sub>`表題欄のバインド解決`</sub>
- binds a lone sheet as sheet 1 of 1 with an empty project name <sub>`表題欄のバインド解決`</sub>
- prints a fixed-text cell verbatim and resolves only bind cells <sub>`表題欄のバインド解決`</sub>
- lays the default frame on an A3 sheet: a 400x277 frame inset by 10 mm and the title block at (290, 255) <sub>`frameLayout`</sub>
- takes the zone counts from the sheet and only the label style from the template <sub>`frameLayout`</sub>
- moves the title-block rules and cells into paper coordinates with their text resolved <sub>`frameLayout`</sub>
- puts the company name outside the left edge of the title block and drops it when empty <sub>`frameLayout`</sub>
- narrows the title block and the revision columns to 110 mm with the A4 portrait frame <sub>`frameLayout`</sub>
- reports the logo frame rectangle so the space is reserved even without an image <sub>`frameLayout`</sub>
- places the revision table directly above the title block with the same width and row height <sub>`revisionLayout (図枠テンプレート版)`</sub>
- keeps only as many revision rows as the template allows, dropping the oldest <sub>`revisionLayout (図枠テンプレート版)`</sub>
- shows the bind placeholders themselves for the title block cells that would come out blank <sub>`bindOverlays (図枠プレビューの青いプレースホルダ)`</sub>
- never covers a cell that already resolves to a real value <sub>`bindOverlays (図枠プレビューの青いプレースホルダ)`</sub>
- leaves the fixed heading cells alone because they hold no binds <sub>`bindOverlays (図枠プレビューの青いプレースホルダ)`</sub>
- still shows the placeholder for a cell that the drawing omits when empty (the company name) <sub>`bindOverlays (図枠プレビューの青いプレースホルダ)`</sub>
- shows the Japanese name in the Japanese UI and the English one everywhere else <sub>`frameTemplateName (UI言語ごとの図枠名)`</sub>
- falls back to the English name for a user frame that has no Japanese name <sub>`frameTemplateName (UI言語ごとの図枠名)`</sub>
- summarises the paper, the zone grid, the title block size and the revision table <sub>`frameTemplateSummary (一覧・情報行の要約)`</sub>
- lists the binds the title block uses once each, in the order they appear <sub>`bindNames (フィールドバインド表)`</sub>
- comes back empty for a frame whose title block holds only fixed text <sub>`bindNames (フィールドバインド表)`</sub>
- keeps today's values for a template without the new items <sub>`frame template extensions`</sub>
- moves the frame and the title block corner with margins per side <sub>`frame template extensions`</sub>
- reports hidden zone labels <sub>`frame template extensions`</sub>
- lays out eight trim mark lines and four centre mark lines <sub>`frame template extensions`</sub>
- gives each rule its stroke width <sub>`frame template extensions`</sub>
- converts capital heights and shrinks fitted cells only when they overflow <sub>`frame template extensions`</sub>
- splits lines and carries rotation and the box <sub>`frame template extensions`</sub>
- lays out a configured revision table <sub>`frame template extensions`</sub>
- keeps a fixed number of rows <sub>`frame template extensions`</sub>
- fits long, two-line and three-line descriptions inside the cell <sub>`frame template extensions`</sub>
- adds a triangle around each mark when the mark shape is a triangle <sub>`frame template extensions`</sub>
- lays out the classic four columns with capital-height sizes <sub>`frame template extensions`</sub>
- carries the loaded logo image <sub>`frame template extensions`</sub>
- lays out trim marks at the insets given per side <sub>`mark and revision styles`</sub>
- runs centre marks to the trim line with an open arrow head <sub>`mark and revision styles`</sub>
- lays out no centre mark where there is no room, and no heads unless asked <sub>`mark and revision styles`</sub>
- uses the revision table's own text sizes <sub>`mark and revision styles`</sub>
- lays out a styled mark triangle in every row <sub>`mark and revision styles`</sub>
- puts a suffix field in the same cell <sub>`mark and revision styles`</sub>
- aligns a header apart from its rows <sub>`mark and revision styles`</sub>
- fits a long mark to the triangle and draws no box around an empty cell <sub>`mark and revision styles`</sub>
- fits a cell by the stroke width and its spacing <sub>`frame layout with a stroke font`</sub>
- measures frame text with full-width Latin letters when the template asks for them <sub>`frame layout with a stroke font`</sub>

### Harness boundaries

- normalizes a rectangle drag into the same four corners in any direction <sub>`harness geometry`</sub>
- assigns a wire to a harness only when all of its points are inside (the boundary counts as inside) <sub>`harness geometry`</sub>
- prefers the smallest enclosing harness when boundaries are nested <sub>`harness geometry`</sub>
- counts how many wires a harness currently encloses <sub>`harness geometry`</sub>
- returns the bounding box of a harness and null when it has no points <sub>`harness geometry`</sub>
- places the name label just outside the top-left corner of the boundary <sub>`harness geometry`</sub>
- suggests W1 on an empty sheet and continues the W series afterwards <sub>`harness naming`</sub>
- ignores non-harness entities when suggesting the next name <sub>`harness naming`</sub>
- builds one add_entity command with the auto-suggested name <sub>`harnessAddCommand`</sub>
- creates nothing for a degenerate rectangle (a plain click) <sub>`harnessAddCommand`</sub>

### leader

- runs from a note's bottom edge to its target's top edge when the note sits above it <sub>`leaderLine`</sub>
- runs horizontally from a note's near vertical edge when the note sits beside its target <sub>`leaderLine`</sub>
- returns null when the note has no leader target <sub>`leaderFor`</sub>
- recomputes after the note moves, following whichever position it is drawn at <sub>`leaderFor`</sub>
- returns null when the target id does not exist on the sheet <sub>`leaderFor`</sub>
- resolves a symbol instance's bounding box from its definition <sub>`entityBounds`</sub>
- ends on exactly the outline the drawing shows, counting a text mark as its own point <sub>`entityBounds`</sub>
- stops outside a symbol's pin-group caption, not on the symbol body <sub>`entityBounds`</sub>
- resolves shapes, harnesses, wires and junctions, and refuses panel-only entities <sub>`entityBounds`</sub>

### macroPreview

- lists the default variant A first, followed by the macro's own variants <sub>`macroVariantKeys`</sub>
- gives a macro without variants the single key A <sub>`macroVariantKeys`</sub>
- labels a variant with its key and name, in Japanese when the UI is Japanese <sub>`macroVariantLabel`</sub>
- shows just the key for a variant that has no name, such as the default A <sub>`macroVariantLabel`</sub>
- labels a value set in the UI language, falling back to the English name <sub>`macroValueSetLabel`</sub>
- falls back to the id for a value set with no name at all <sub>`macroValueSetLabel`</sub>
- reads the default commands for A (or no key) and the variant's own commands otherwise <sub>`macroCommands / macroEntities`</sub>
- falls back to the default commands when the variant key is unknown <sub>`macroCommands / macroEntities`</sub>
- extracts only the entities the macro adds <sub>`macroCommands / macroEntities`</sub>
- just shifts a point by the insertion position when the rotation is zero <sub>`placePoint`</sub>
- maps a point to (-y, x) for a quarter turn, in the paper coordinate system <sub>`placePoint`</sub>
- moves each symbol to the cursor and adds the placement rotation to its own <sub>`placeMacroEntities`</sub>
- moves wire points through the same transform, so a rotated macro keeps its shape <sub>`placeMacroEntities`</sub>
- moves a wire legend block's placement the same way as any other entity <sub>`placeMacroEntities`</sub>
- works on copies, leaving the macro definition untouched so it can be placed again <sub>`placeMacroEntities`</sub>
- builds a throwaway sheet holding only the chosen variant's entities <sub>`macroSheet`</sub>
- shows the Japanese name when the UI is Japanese and the English name otherwise <sub>`macroName`</sub>
- falls back to the English name when a macro has no Japanese name <sub>`macroName`</sub>

### mate

- only symbol ids starting with connector_ are treated as mating connectors <sub>`mate: connector family gate`</sub>
- reads the mate declared on a connector instance <sub>`mate: declaredMate`</sub>
- returns empty string when there is no declaration <sub>`mate: declaredMate`</sub>
- a close pair on one sheet produces exactly one mate link <sub>`mate: mateLinks`</sub>
- a pair more than 50mm apart produces no mate link <sub>`mate: mateLinks`</sub>
- includes exactly 50mm in the distance limit <sub>`mate: mateLinks`</sub>
- a connector with no declaration produces no mate link <sub>`mate: mateLinks`</sub>
- clamps toward an external point onto the rectangle's boundary <sub>`mate: rectBoundaryPointToward`</sub>
- pushes a point inside the rectangle out onto its nearest edge <sub>`mate: rectBoundaryPointToward`</sub>
- runs between the facing outline edges of the two connectors <sub>`mate: mateLinkSegment (SVG/canvas parity)`</sub>

### netTag

- draws a tag pointing right as a five-cornered flag with its point on the right <sub>`netTag`</sub>
- draws a tag pointing left as the mirrored flag, with its point on the left <sub>`netTag`</sub>
- grows the flag body away from its point so the wire under the label stays visible <sub>`netTag`</sub>
- puts the label position at the root of the point, mirroring left and right flags <sub>`netTag`</sub>
- keeps the text inside the flag and widens the flag for a longer net name <sub>`netTag`</sub>
- gives both directions the same flag size <sub>`netTag`</sub>
- escapes the cross-reference on the body side of the flag <sub>`netTag`</sub>
- shrinks the whole flag when the annotation text height is smaller <sub>`netTag`</sub>
- leaves a label without the tag attribute as plain text <sub>`netTag`</sub>
- ignores an unknown tag value instead of breaking <sub>`netTag`</sub>
- ignores a destination in the zone style <sub>`netTag destination and flow`</sub>
- widens the flag for the destination in the sheet-name style <sub>`netTag destination and flow`</sub>
- treats a blank destination as none and trims tag_dest <sub>`netTag destination and flow`</sub>
- moves the point to the far end of the body when the flow is out <sub>`netTag destination and flow`</sub>
- keeps the old shape for any other flow value <sub>`netTag destination and flow`</sub>

### panel

- gives a footprint the rectangle of its own size <sub>`panel layout geometry`</sub>
- swaps width and height for a footprint turned 90 degrees <sub>`panel layout geometry`</sub>
- falls back to the default rectangle for a part with no size <sub>`panel layout geometry`</sub>
- draws the mounting plate inset inside the panel outline <sub>`panel layout geometry`</sub>
- has no mounting plate when the outline is smaller than the inset <sub>`panel layout geometry`</sub>
- draws a DIN rail as a band centred on its mounting line <sub>`panel layout geometry`</sub>
- covers the same span for a rail drawn backwards <sub>`panel layout geometry`</sub>
- fills a duct with 45 degree hatch lines that stay inside it <sub>`panel layout geometry`</sub>
- has no hatch lines for a flat duct <sub>`panel layout geometry`</sub>
- snaps a part dropped near a rail onto its mounting line <sub>`panel layout geometry`</sub>
- orders the parts for numbering top row first, then left to right <sub>`panel item numbers and legend`</sub>
- keeps parts on the same rail in one row even with different heights <sub>`panel item numbers and legend`</sub>
- draws no balloon before the part is numbered <sub>`panel item numbers and legend`</sub>
- puts the balloon just outside the top-left corner with a short leader <sub>`panel item numbers and legend`</sub>
- lists numbered parts in order and unnumbered ones last <sub>`panel item numbers and legend`</sub>
- grows the legend table one row at a time <sub>`panel item numbers and legend`</sub>
- numbers the rails from the top of the panel down <sub>`panel item numbers and legend`</sub>
- loads the unplaced parts from the engine <sub>`unplaced parts store`</sub>
- does not reload while the drawing has not changed <sub>`unplaced parts store`</sub>
- drops a part from the list once it has been placed <sub>`unplaced parts store`</sub>
- keeps the panel open when the list cannot be read <sub>`unplaced parts store`</sub>
- highlights the row of the part being placed <sub>`unplaced parts store`</sub>

### panelMarks

- sits centred under its footprint, above it when asked, and a standalone one stays put <sub>`盤の銘板`</sub>
- takes the schematic description as its first line when it follows it <sub>`盤の銘板`</sub>
- measures the horizontal distance between two footprint centres <sub>`盤の寸法線`</sub>
- places a dimension along the larger distance, 10mm outside, and nothing for the same point <sub>`盤の寸法線`</sub>
- finds the footprint under a click and picks dimensions and nameplates <sub>`盤の寸法線`</sub>

### panelTools

- turns a rectangle drag into one add_entity command for the enclosure <sub>`panel drawing tools (enclosure / DIN rail / duct)`</sub>
- accepts a drag in any direction for the enclosure <sub>`panel drawing tools (enclosure / DIN rail / duct)`</sub>
- numbers each new enclosure (CP-1, CP-2 …) <sub>`panel drawing tools (enclosure / DIN rail / duct)`</sub>
- sends no command when the enclosure drag is a mere click <sub>`panel drawing tools (enclosure / DIN rail / duct)`</sub>
- draws a DIN rail horizontally from the point where the drag started <sub>`panel drawing tools (enclosure / DIN rail / duct)`</sub>
- turns a rectangle drag into one duct <sub>`panel drawing tools (enclosure / DIN rail / duct)`</sub>
- shows the reference, part number and outline size of an unplaced part <sub>`unplaced parts panel`</sub>
- marks a part that falls back to the default rectangle <sub>`unplaced parts panel`</sub>
- flags a part with no part number as unregistered <sub>`unplaced parts panel`</sub>
- centres the footprint on the cursor <sub>`footprint placement and rail snapping`</sub>
- centres a footprint turned 90 degrees on its swapped outline <sub>`footprint placement and rail snapping`</sub>
- snaps the footprint centre onto a nearby DIN rail <sub>`footprint placement and rail snapping`</sub>
- leaves the footprint where the cursor is when no rail is near <sub>`footprint placement and rail snapping`</sub>
- adds one footprint carrying the reference and part number <sub>`footprint placement and rail snapping`</sub>
- corrects a drag so the moved footprint lands on the rail <sub>`footprint placement and rail snapping`</sub>
- tells which rail a footprint sits on <sub>`footprint placement and rail snapping`</sub>
- turns a property edit into one update_entity command <sub>`panel entity properties`</sub>
- sends no command when nothing changed <sub>`panel entity properties`</sub>
- ignores a width or height that is not a positive number <sub>`panel entity properties`</sub>
- keeps the rotation at 0 or 90 degrees <sub>`panel entity properties`</sub>
- edits the enclosure name and size, and the rail line and length <sub>`panel entity properties`</sub>
- refuses to edit a schematic entity through the panel properties <sub>`panel entity properties`</sub>
- disables the schematic tools on a panel sheet <sub>`tools allowed per sheet kind`</sub>
- disables the panel tools on a schematic sheet <sub>`tools allowed per sheet kind`</sub>
- disables both tool sets when no sheet is open <sub>`tools allowed per sheet kind`</sub>
- turns balloon numbering into one renumber_panel_items command <sub>`balloon numbering and the legend table`</sub>
- sends no command when there is nothing to number <sub>`balloon numbering and the legend table`</sub>
- inserts the legend table with one add_entity command carrying only its position <sub>`balloon numbering and the legend table`</sub>

### pinGroups

- parses a range and a dash-less single pin to one group each <sub>`parsePinGroups`</sub>
- reports a backwards range as invalid <sub>`parsePinGroups`</sub>
- reports a range naming an unknown pin <sub>`parsePinGroups`</sub>
- reports unparseable text without throwing, keeping the rest <sub>`parsePinGroups`</sub>
- rejects both of two overlapping groups but keeps a third that does not overlap <sub>`parsePinGroups`</sub>
- accepts a multi-level range that stays within one level <sub>`parsePinGroups`</sub>
- refuses a pin whose own number contains a hyphen, with its own reason <sub>`parsePinGroups`</sub>
- splits into chunks of at most 4 characters <sub>`wrapCaption`</sub>
- draws a vertical bar further left than left-side pins, with the caption further out still <sub>`pinGroupBracket`</sub>
- puts a block's bracket beyond the pin stubs and its caption beyond the bracket <sub>`pinGroupBracket`</sub>
- puts a connector's bracket to the right of its pin stubs <sub>`pinGroupBracket`</sub>
- brackets the outside of a multi-level terminal block's own column, not the gap between columns <sub>`pinGroupBracket`</sub>
- reports a range that spans two levels instead of quietly drawing nothing <sub>`pinGroupBracket`</sub>
- draws a bracket for a range written with the overridden labels <sub>`pinGroupBracket`</sub>
- keeps a multi-level bracket outside its own column after an override <sub>`pinGroupBracket`</sub>
- refuses a bracket across mixed pin directions <sub>`pinGroupBracket`</sub>

### pinSnap

- returns the exact place of an off-grid pin near the cursor <sub>`snapping the wire tool to off-grid pins`</sub>
- returns nothing when no off-grid pin is near, for a pin on the grid, or without a sheet <sub>`snapping the wire tool to off-grid pins`</sub>
- picks the nearer of two off-grid pins <sub>`snapping the wire tool to off-grid pins`</sub>

### relayXref

- groups the coil and contacts that share a reference into one device <sub>`relayXref`</sub>
- ignores symbols that are neither relay coils nor relay contacts <sub>`relayXref`</sub>
- orders the contacts of a device by sheet and then by zone <sub>`relayXref`</sub>
- orders contacts in one zone from top to bottom and left to right, whatever their ids <sub>`relayXref`</sub>
- builds terminal pairs from the contact position and its function digits <sub>`relayXref`</sub>
- lists every placed contact with its terminal pair and address <sub>`relayXref`</sub>
- adds a dash row for every unused contact of the assigned part <sub>`relayXref`</sub>
- lists only the drawn contacts when no contact configuration is known <sub>`relayXref`</sub>
- keys the per-sheet contact maps by the coil on that sheet <sub>`relayXref`</sub>
- shows the address of the driving coil beside each contact <sub>`relayXref`</sub>
- shows no coil location for a contact whose coil is missing <sub>`relayXref`</sub>
- parses make and break counts and ignores unreadable configurations <sub>`relayXref`</sub>
- counts a changeover contact as a contact of its relay <sub>`relayXref`</sub>
- writes the terminals of a changeover contact as common, break and make <sub>`relayXref`</sub>
- lists the remaining changeover poles of a 2CO relay as unused rows <sub>`relayXref`</sub>
- lets a changeover pole be drawn as a plain make or break contact <sub>`relayXref`</sub>
- centres the contact map table under the coil <sub>`relayXref`</sub>
- anchors both annotations to the symbol outline <sub>`relayXref`</sub>
- moves the coil location off a colliding wire note <sub>`relayXref`</sub>
- falls back below the outline when the space above is also occupied <sub>`relayXref`</sub>
- does not escape the coil location onto the contact's own value label <sub>`relayXref`</sub>
- measures the wire note at the text height that sheet draws it with <sub>`relayXref`</sub>
- selects the display mode from the device_block attribute <sub>`relayXref`</sub>
- only collects coils flagged as a device block <sub>`relayXref`</sub>
- excludes device-block coils from the separate contact map <sub>`relayXref`</sub>
- keeps the device block layout no narrower than the pin span <sub>`relayXref`</sub>
- grows the device block for the part number and keeps the pins reachable <sub>`relayXref`</sub>
- keeps the row dividers clear of the height the leads attach at <sub>`relayXref`</sub>
- stacks the device block's contact rows under the header <sub>`relayXref`</sub>
- draws neither the contact table nor the coil location on that sheet <sub>`相互参照を出さないシートのリレー`</sub>
- still lists the contacts of that sheet on the other sheets <sub>`相互参照を出さないシートのリレー`</sub>
- blanks the addresses in a device block but keeps its terminals <sub>`相互参照を出さないシートのリレー`</sub>
- labels each contact row with the terminals of its function and lists the unused ones <sub>`機器の機能を持つリレーの端子番号`</sub>
- prints each contact's own terminals when one reference is shared by several devices <sub>`機器の機能を持つリレーの端子番号`</sub>
- shows the common and break terminals of a changeover pole used as a break contact <sub>`機器の機能を持つリレーの端子番号`</sub>
- writes a dash for a contact without a function <sub>`機器の機能を持つリレーの端子番号`</sub>

### renderer

- places the revision table directly above the title block with the same width and row height <sub>`revisionLayout`</sub>
- stacks revisions oldest at the bottom and newest on top, with the column header row at the very bottom <sub>`revisionLayout`</sub>
- lays out nothing for a sheet without revisions <sub>`revisionLayout`</sub>
- keeps only the newest six revisions in the drawing and drops older rows <sub>`revisionLayout`</sub>
- splits the title block width into the mark, date, description and approver columns <sub>`revisionLayout`</sub>
- returns at most the newest six revisions, still in oldest-first order <sub>`visibleRevisions / effectiveRev`</sub>
- shows the newest revision mark in the title block Rev cell, falling back to the stored value or a dash <sub>`visibleRevisions / effectiveRev`</sub>
- turns arcs with the symbol so the contactor half circle keeps facing its moving contact <sub>`rotateArcAngles`</sub>
- mirrors arcs left to right while keeping the clockwise drawing direction <sub>`rotateArcAngles`</sub>
- shrinks symbol lettering with the zoom instead of keeping a minimum size, and drops it when unreadable <sub>`drawSymbol text placement`</sub>
- draws a symbol text primitive in bold only when it is marked bold <sub>`drawSymbol text placement`</sub>
- keeps the lettering inside a symbol where the symbol definition puts it, whatever the rotation <sub>`drawSymbol text placement`</sub>
- keeps a one- or two-character terminal number inside its own mark, whatever the rotation <sub>`drawSymbol text placement`</sub>
- puts an unturned terminal block's number just over a third of a character height below its mark centre on the canvas, a smaller offset than the exported drawing's half <sub>`drawSymbol text placement`</sub>
- draws a jumper as a bar only, with no round mark at either end <sub>`drawSymbol text placement`</sub>
- draws the overridden terminal number instead of the symbol's raw pin number <sub>`drawSymbol text placement`</sub>
- attributes a jumper bar between renumbered terminals to the marks whose printed labels it connects <sub>`drawSymbol text placement`</sub>
- keeps the lead lines on the coil's own pins, whatever the rotation <sub>`drawDeviceBlock`</sub>
- draws the same upright outline whatever the rotation <sub>`drawDeviceBlock`</sub>
- keeps the leads on the pin axis however wide the block grows <sub>`drawDeviceBlock`</sub>
- runs a turned coil's leads vertically without crossing the contact rows <sub>`drawDeviceBlock`</sub>
- keeps every line of text inside its own cell and clear of the others, whatever the rotation <sub>`drawDeviceBlock`</sub>
- strokes the outline in the selection colour while the coil is selected <sub>`drawDeviceBlock`</sub>
- prints the function label under the block outline <sub>`drawDeviceBlock`</sub>
- hides the contact image rows with the reference-designator view class <sub>`drawDeviceBlock`</sub>
- hides the mate link together with the symbols view class <sub>`renderSheet mate links`</sub>
- keeps the mate link when only the reference-designator class is hidden <sub>`renderSheet mate links`</sub>
- hides the jumper bar together with the symbols view class, matching the other symbol-attached drawings <sub>`jumper bar view-class gating (Task 3, フェーズ6積み残し)`</sub>
- keeps the jumper bar when only the reference-designator class is hidden <sub>`jumper bar view-class gating (Task 3, フェーズ6積み残し)`</sub>
- draws a note's leader dot exactly the size of a wire junction dot <sub>`renderSheet dots`</sub>
- draws the header row and the rows derived from the sheet's wires <sub>`wire legend block drawing`</sub>
- outlines the legend block in the selection colour while it is selected <sub>`wire legend block drawing`</sub>
- does not draw the designator when hide_reference is true <sub>`hidden designator`</sub>
- draws a bold note with the bold weight, and with a stroke font 1.5 times as thick <sub>`note weight`</sub>
- turns a rotated note clockwise about its anchor, and leaves an unrotated note alone <sub>`note weight`</sub>
- paints over wires red and near wires amber under the ink, and labels only over items <sub>`simulation overlay painting`</sub>
- paints an overloaded run cable along its run like a wire, with the label at its middle <sub>`simulation overlay painting`</sub>
- paints nothing for a cable without a run <sub>`simulation overlay painting`</sub>
- a stale result is painted faintly and without labels <sub>`simulation overlay painting`</sub>
- items no longer on the sheet are skipped <sub>`simulation overlay painting`</sub>
- draws a mark for each fault of the case, also when the result is stale <sub>`simulation overlay painting`</sub>
- keeps the text size on paper while positions shrink <sub>`panel sheet with a scale`</sub>

### search

- the All chip does not narrow the targets <sub>`検索バーのフィルタ`</sub>
- the Net chip searches both net names and wire numbers <sub>`検索バーのフィルタ`</sub>
- the reference, part-number and text chips each narrow to one target <sub>`検索バーのフィルタ`</sub>
- the chips are ordered All, reference, part number, net, text <sub>`検索バーのフィルタ`</sub>
- Enter steps to the next result and wraps around at the end <sub>`Enter巡回`</sub>
- Shift+Enter steps back and wraps around at the start <sub>`Enter巡回`</sub>
- with nothing selected yet, Enter picks the first hit and Shift+Enter the last <sub>`Enter巡回`</sub>
- with no results there is nothing to select <sub>`Enter巡回`</sub>
- clicking a row jumps to that hit's sheet and selects its entity <sub>`結果行`</sub>
- the location column joins the sheet name and the zone <sub>`結果行`</sub>
- a symbol hit is described by the function it plays in its device <sub>`結果行`</sub>
- hits without a device function are described by the search target itself <sub>`結果行`</sub>
- in the tree and the surfer, functions drop the device kind from their label <sub>`結果行`</sub>
- Cmd+F opens the floating search bar <sub>`検索バー`</sub>
- Escape closes the bar and the results panel but keeps the query for next time <sub>`検索バー`</sub>
- running a search fills in the count and opens the results panel <sub>`検索バー`</sub>
- an empty query searches nothing and closes the panel <sub>`検索バー`</sub>
- the All chip searches without narrowing the targets <sub>`フィルタチップ`</sub>
- switching chips searches again with that target <sub>`フィルタチップ`</sub>
- surrounding whitespace is trimmed from the query <sub>`フィルタチップ`</sub>
- Enter walks to the next hit and wraps around at the end <sub>`Enter巡回と行クリック`</sub>
- Shift+Enter walks back to the previous hit <sub>`Enter巡回と行クリック`</sub>
- with no hits there is nothing to walk to <sub>`Enter巡回と行クリック`</sub>
- clicking a result row makes that row the current one <sub>`Enter巡回と行クリック`</sub>
- searching again resets the walk position <sub>`Enter巡回と行クリック`</sub>
- the panel's close button closes only the results panel <sub>`Enter巡回と行クリック`</sub>
- keeps the results of the last query when an earlier answer arrives later <sub>`検索の応答が前後して届く場合`</sub>
- does not open the results panel when the search was closed or cleared meanwhile <sub>`検索の応答が前後して届く場合`</sub>

### shapes

- starts a new shape plain: default colour, hairline stroke, no fill, solid line <sub>`shape geometry`</sub>
- normalises a rectangle to the same corners whichever way it was dragged <sub>`shape geometry`</sub>
- reads a circle as a centre plus a point on its edge <sub>`shape geometry`</sub>
- keeps every point of a polyline and bounds them all <sub>`shape geometry`</sub>
- requires exactly two points for a rectangle, line and circle, and any number for a polyline <sub>`shape geometry`</sub>
- accepts only printable stroke widths <sub>`shape geometry`</sub>
- draws a shape in its token's screen colour, and in the selection colour while selected <sub>`shape colours on screen`</sub>
- shades a filled shape lightly so the circuit underneath stays readable <sub>`shape colours on screen`</sub>
- uses the same dash rhythm as a harness boundary <sub>`shape colours on screen`</sub>
- grabs a rectangle by its outline, not by the area inside it <sub>`shape hit testing`</sub>
- grabs a circle on its edge <sub>`shape hit testing`</sub>
- grabs a line or a polyline anywhere along it <sub>`shape hit testing`</sub>
- turns a finished drawing into one add_entity command <sub>`shape commands`</sub>
- sends nothing for a collapsed shape from a stray click <sub>`shape commands`</sub>
- merges the duplicate point a double-click leaves at the end of a polyline <sub>`shape commands`</sub>
- updates the look with one update_entity command, and sends nothing when nothing changed <sub>`shape commands`</sub>
- refuses to send a stroke width the engine would reject <sub>`shape commands`</sub>
- makes no command for anything that is not a shape <sub>`shape commands`</sub>
- lists only the shapes of a sheet <sub>`shape commands`</sub>
- maps each drawing tool to one kind of shape <sub>`shape commands`</sub>
- keeps a shape out of the harness column of the wire list <sub>`shapes and the reports`</sub>
- puts a triangle at the last point along the last segment <sub>`arrow at the end of a line`</sub>

### sheetScale

- applies only to a panel sheet with a listed value <sub>`scale of a panel layout sheet`</sub>
- shows five times the paper at 1:5 <sub>`scale of a panel layout sheet`</sub>
- prints the sheet's scale in the title block of a panel sheet <sub>`scale of a panel layout sheet`</sub>
- takes the zone on the paper <sub>`scale of a panel layout sheet`</sub>
- keeps the dimension value real and the gap on paper <sub>`scale of a panel layout sheet`</sub>
- places a new dimension line the same distance away on paper <sub>`scale of a panel layout sheet`</sub>
- keeps balloons, hatching and both tables at their paper size <sub>`scale of a panel layout sheet`</sub>
- draws a free text at its paper height without changing it <sub>`scale of a panel layout sheet`</sub>
- fits an A0 sheet at 1:20 on a small canvas <sub>`scale of a panel layout sheet`</sub>
- reports nothing when the outline fits the inner frame times the scale <sub>`outline that does not fit the frame`</sub>
- lists the scales that fit, the largest drawing first <sub>`outline that does not fit the frame`</sub>
- offers nothing when no scale fits <sub>`outline that does not fit the frame`</sub>
- names the outline that does not fit even at the smallest drawing <sub>`outline that does not fit the frame`</sub>
- says nothing without an outline or on a schematic sheet <sub>`outline that does not fit the frame`</sub>

### sheets

- adds a panel sheet when the panel kind is chosen <sub>`sheet kind (schematic / panel)`</sub>
- adds a schematic sheet when the schematic kind is chosen <sub>`sheet kind (schematic / panel)`</sub>
- numbers the new sheet within its own kind <sub>`sheet kind (schematic / panel)`</sub>
- skips a number that another sheet already uses <sub>`sheet kind (schematic / panel)`</sub>
- counts an old name with spaces around it as used <sub>`sheet kind (schematic / panel)`</sub>
- keeps the paper size and orientation of the sheet in front <sub>`sheet kind (schematic / panel)`</sub>
- treats a sheet with no kind as a schematic sheet <sub>`sheet kind (schematic / panel)`</sub>
- labels the sheet kind shown next to the drawing tabs <sub>`sheet kind (schematic / panel)`</sub>

### simCaseView

- the editable attributes follow the part's role, always ending with the pin rating <sub>`simulation case view helpers`</sub>
- places short marks at the wire start or the pin and break marks halfway along the wire, skipping missing targets <sub>`simulation case view helpers`</sub>
- offers role values for bundled symbols that carry no role <sub>`simulation case view helpers`</sub>
- prefers the role of the definition over the id and category <sub>`simulation case view helpers`</sub>
- reads the attribute, then the entered value, then the part value <sub>`the value of the drawing beside a case value`</sub>

### simMenu

- offers a short and a break on a wire <sub>`simulation right-click menu`</sub>
- also offers to remove a fault the case already has on that wire <sub>`simulation right-click menu`</sub>
- offers a short at the pin nearest the pointer on a part <sub>`simulation right-click menu`</sub>
- labels the short with the terminal printed on the drawing <sub>`simulation right-click menu`</sub>
- also offers to remove a short the case already has on that part <sub>`simulation right-click menu`</sub>
- offers nothing on empty canvas or on other kinds of entities <sub>`simulation right-click menu`</sub>
- picks a connector contact by its pole <sub>`simulation right-click menu`</sub>
- offers no pin short for a part without a definition or pins <sub>`simulation right-click menu`</sub>
- offers to operate or open a part that can switch <sub>`simulation right-click menu`</sub>
- offers only to open a fuse or a breaker <sub>`simulation right-click menu`</sub>
- offers to release a fuse the case already operates <sub>`simulation right-click menu`</sub>
- offers neither on parts that do not switch <sub>`simulation right-click menu`</sub>
- offers to release or close a part the case already operates or opens <sub>`simulation right-click menu`</sub>
- offers neither on a part without a reference <sub>`simulation right-click menu`</sub>

### simOverlay

- levels: below 0.8 or no limit is none, 0.8 to 1.0 is near, above 1.0 is over <sub>`simulation overlay`</sub>
- an over label reads current with one decimal over the limit <sub>`simulation overlay`</sub>
- the overlay holds only near and over items, and only over items get a label <sub>`simulation overlay`</sub>
- entities deleted after the run are left out <sub>`simulation overlay`</sub>
- keeps an overloaded run cable like a wire <sub>`simulation overlay`</sub>
- keeps an overloaded source as a component <sub>`simulation overlay`</sub>
- a result without loads gives an empty overlay <sub>`simulation overlay`</sub>
- the probe text shows current, voltages, limit and ratio, without limit and ratio when there is none <sub>`simulation overlay`</sub>
- the probe shows no value where nothing was calculated and keeps a real 0 V <sub>`simulation overlay`</sub>
- a net that was not calculated shows no voltage, and a 0 V net shows 0.00 V <sub>`simulation overlay`</sub>
- shows a current below 0.01 A with three decimals <sub>`simulation overlay`</sub>

### strokeFont

- scales glyphs so that capitals are 0.72 of the size <sub>`stroke font layout`</sub>
- uses full-width forms for Latin letters and falls back to half width <sub>`stroke font layout`</sub>
- widens only the gaps with spacing, and spaces advance without strokes <sub>`stroke font layout`</sub>
- returns null when any character is missing <sub>`stroke font layout`</sub>
- computes the stroke width from the size <sub>`stroke font layout`</sub>
- measures with the stroke font only while it is active <sub>`stroke font layout`</sub>
- overrides the Latin form for a while and restores it <sub>`stroke font layout`</sub>
- lays a string out once at size 1 and returns the same entry again <sub>`canvas layout cache`</sub>
- keeps half- and full-width Latin layouts apart <sub>`canvas layout cache`</sub>
- forgets the cached layouts when the active font changes <sub>`canvas layout cache`</sub>
- bounds the cache and drops the oldest entries first <sub>`canvas layout cache`</sub>
- draws with the system font inside withSystemFont and restores the font afterwards <sub>`system font for previews`</sub>
- fetches the glyphs of a font once and reuses them <sub>`glyph loading`</sub>
- returns null for a failed fetch and tries again next time <sub>`glyph loading`</sub>
- gives the numbers of the case file shared with the Rust layout <sub>`shared layout cases`</sub>
- strokes every text at the pen width when the font has one <sub>`text pen`</sub>
- reads a pen width only inside 0.1 to 1.0 mm <sub>`text pen`</sub>
- multiplies the advance by the font spacing and then by the note spacing <sub>`letter spacing of the font and of a note`</sub>
- reads a spacing only inside 0.3 to 3 <sub>`letter spacing of the font and of a note`</sub>
- scales the glyph x and the width, not the height, and multiplies with the note's stretch <sub>`horizontal stretch of the font and of a note`</sub>
- reads a stretch only inside 0.3 to 3 <sub>`horizontal stretch of the font and of a note`</sub>
- does not stretch text inside the frame's text scope <sub>`frame text and the font stretch`</sub>

### surfer

- Alt-clicking a symbol lists every function of that device with its location <sub>`参照サーフィン (Surfer)`</sub>
- Alt-clicking a net label lists every place that name appears, including its own sheet <sub>`参照サーフィン (Surfer)`</sub>
- Alt-clicking a numbered wire lists every wire carrying that number <sub>`参照サーフィン (Surfer)`</sub>
- locations come back in sheet, zone and id order, the same way every time <sub>`参照サーフィン (Surfer)`</sub>
- an element with no designator, name or number has nothing to surf <sub>`参照サーフィン (Surfer)`</sub>
- a reference designator with no device behind it has nothing to surf <sub>`参照サーフィン (Surfer)`</sub>
- choosing a row switches to that sheet and reveals the entity <sub>`参照サーフィン (Surfer)`</sub>
- the up/down cycle follows the same wrap-around rule as the search bar <sub>`参照サーフィン (Surfer)`</sub>
- Alt-clicking a symbol with a designator opens the list of where that device appears <sub>`Surferポップアップ`</sub>
- the walk starts at the element that was clicked <sub>`Surferポップアップ`</sub>
- an element with nothing to surf does not open the popup <sub>`Surferポップアップ`</sub>
- the arrow keys walk through the locations and wrap around <sub>`Surferポップアップ`</sub>
- clicking a row picks that location and out-of-range rows are ignored <sub>`Surferポップアップ`</sub>
- closing with Escape also resets the walk position <sub>`Surferポップアップ`</sub>

### symbolEditor

- snaps a click position to the nearest 2.5 mm grid intersection <sub>`symbol editor canvas geometry`</sub>
- snaps negative coordinates (left of and above the origin) to the grid too <sub>`symbol editor canvas geometry`</sub>
- picks the connection point on top of a shape rather than the shape itself <sub>`symbol editor canvas geometry`</sub>
- picks the most recently drawn shape where two shapes overlap <sub>`symbol editor canvas geometry`</sub>
- selects nothing when the click is away from every shape and point <sub>`symbol editor canvas geometry`</sub>
- finds an attribute slot by clicking its anchor point <sub>`symbol editor canvas geometry`</sub>
- moves every point of a shape by the same amount when it is dragged <sub>`symbol editor canvas geometry`</sub>
- numbers a new connection point one past the largest number in use <sub>`symbol editor canvas geometry`</sub>
- places a new connection point one grid step outside the shape on the chosen side <sub>`symbol editor canvas geometry`</sub>
- never stacks a second connection point on the same point as an existing one <sub>`symbol editor canvas geometry`</sub>
- reports no problem for a well-formed symbol <sub>`symbol editor validation`</sub>
- lets a free-pin symbol keep connection points off the grid <sub>`symbol editor validation`</sub>
- refuses a fixed net name together with net_from_value <sub>`symbol editor validation`</sub>
- needs a pair of same-numbered pins for a through symbol <sub>`symbol editor validation`</sub>
- reports a connection point that is off the 2.5 mm grid <sub>`symbol editor validation`</sub>
- reports two connection points with the same number at the same position <sub>`symbol editor validation`</sub>
- reports two different connection point numbers stacked on one position <sub>`symbol editor validation`</sub>
- accepts the same connection point number at two separate positions <sub>`symbol editor validation`</sub>
- reports a missing reference designator (TAG) attribute slot <sub>`symbol editor validation`</sub>
- rejects an id that is already used by a bundled symbol <sub>`symbol editor validation`</sub>
- rejects an empty id, an id with unusable characters, and an empty symbol <sub>`symbol editor validation`</sub>
- returns every problem at once instead of stopping at the first <sub>`symbol editor validation`</sub>
- always shows the four pre-save rows (grid, numbers, required and optional attributes) <sub>`symbol editor pre-save checklist`</sub>
- marks the optional-attribute row as a caution while some optional slots are unplaced <sub>`symbol editor pre-save checklist`</sub>
- marks all four rows as passed once every optional attribute is placed <sub>`symbol editor pre-save checklist`</sub>
- turns the affected row into an error and lists the remaining reasons after it <sub>`symbol editor pre-save checklist`</sub>
- keeps the save button disabled while any row is an error <sub>`symbol editor pre-save checklist`</sub>
- starts a blank draft that already carries the required TAG attribute slot <sub>`symbol editor store`</sub>
- opens a duplicate of an existing symbol with its shapes and points copied <sub>`symbol editor store`</sub>
- selects a shape right after it is drawn <sub>`symbol editor store`</sub>
- moves the selected shape by the dragged amount <sub>`symbol editor store`</sub>
- deletes the selected shape or connection point <sub>`symbol editor store`</sub>
- gives a connection point added from a side button the next number, on the grid <sub>`symbol editor store`</sub>
- snaps a connection point dropped on the canvas onto a grid intersection <sub>`symbol editor store`</sub>
- edits the number, name and direction of a connection point from the table <sub>`symbol editor store`</sub>
- places and removes an attribute slot, and cautions about the removed ones <sub>`symbol editor store`</sub>
- edits the symbol information (id, names, prefix and search keys) from the right panel <sub>`symbol editor store`</sub>
- keeps the save path in step with the symbol id <sub>`symbol editor store`</sub>
- refuses to save under an id that a bundled symbol already uses <sub>`symbol editor store`</sub>
- shows off-grid points, duplicate numbers and a missing TAG slot in the checklist <sub>`symbol editor store`</sub>
- writes the draft to the user library and reports where it was saved <sub>`symbol editor store`</sub>
- clears the unsaved-changes mark and reloads the insert list after a successful save <sub>`symbol editor store`</sub>
- keeps the editor open and shows every reason when the save is refused <sub>`symbol editor store`</sub>
- asks for confirmation instead of closing while there are unsaved changes <sub>`symbol editor store`</sub>
- offers every symbol (bundled and user) in the duplicate-from picker <sub>`symbol editor store`</sub>

### symbolLibrary

- matches the English name, the Japanese name or the symbol id <sub>`symbolMatchesQuery`</sub>
- finds symbols by the shop-floor words kept in the search keywords <sub>`symbolMatchesQuery`</sub>
- treats an empty query as matching everything <sub>`symbolMatchesQuery`</sub>
- groups symbols by category keeping the library order <sub>`groupSymbolsByCategory`</sub>
- keeps only matching symbols and drops the categories left empty <sub>`groupSymbolsByCategory`</sub>
- shows the Japanese name in Japanese and the English name in English <sub>`symbolName`</sub>
- falls back to whichever name the symbol actually has <sub>`symbolName`</sub>
- shows the symbol id when both names are empty <sub>`symbolName`</sub>

### terminalJumpers

- keeps jumpers between any two terminals and drops a terminal joined to itself <sub>`parseJumperSpec`</sub>
- keeps every jumper when there are several, in terminal order <sub>`parseJumperSpec`</sub>
- treats empty or unreadable text as no jumpers <sub>`parseJumperSpec`</sub>
- accepts level-aware jumpers on a multi-level block <sub>`parseJumperSpec`</sub>
- drops a jumper written without its level letter on a multi-level block <sub>`parseJumperSpec`</sub>
- reads plain numbers on a multi-level block whose terminal numbers have no level letter <sub>`parseJumperSpec`</sub>
- drops a jumper to a level the block does not have and keeps a diagonal one <sub>`parseJumperSpec`</sub>
- draws no bar between terminals that are not neighbours <sub>`jumper bars`</sub>
- keeps the same millimetre values as the Rust side <sub>`jumper bar dimensions`</sub>
- is drawn in the gap between the two marks, on the column's centre line <sub>`jumperBars`</sub>
- is exactly as long as the gap between the two marks it joins <sub>`jumperBars`</sub>
- lies on the pole's row, between the two level columns' marks <sub>`jumperBars`</sub>
- ends exactly on the edge of the mark of the terminal it belongs to <sub>`jumperBars`</sub>
- never covers a terminal number <sub>`jumperBars`</sub>
- produces one segment per jumper when there are several <sub>`jumperBars`</sub>
- produces no segment for a jumper to a terminal the block does not have <sub>`jumperBars`</sub>
- accepts a list with the right length and no duplicates or empty items <sub>`validTerminalNumbers`</sub>
- rejects a list whose length does not match the pin count <sub>`validTerminalNumbers`</sub>
- rejects a list with a duplicate label <sub>`validTerminalNumbers`</sub>
- rejects a list with an empty item <sub>`validTerminalNumbers`</sub>
- judges the list on its trimmed values <sub>`validTerminalNumbers`</sub>
- rejects a label containing the stored list's own separator <sub>`validTerminalNumbers`</sub>
- converts a raw pin number to the displayed label and back <sub>`terminalLabels / rewriteJumperLabels`</sub>
- never builds a label map for a symbol that is not a terminal block <sub>`terminalLabels / rewriteJumperLabels`</sub>
- rewrites only the terminal numbers it recognises and round-trips <sub>`terminalLabels / rewriteJumperLabels`</sub>
- falls back to the symbol's default numbers when there is no override <sub>`terminalNumbersOfInstance / terminalLabels`</sub>
- uses a valid override and builds a raw-to-display rename map <sub>`terminalNumbersOfInstance / terminalLabels`</sub>
- falls back to the defaults when the override's item count is wrong <sub>`terminalNumbersOfInstance / terminalLabels`</sub>
- numbers every pin from the start value on a single-level block <sub>`terminalRenumberPlan`</sub>
- keeps the level letters on a multi-level block and numbers only the pole <sub>`terminalRenumberPlan`</sub>
- applies the step and the prefix <sub>`terminalRenumberPlan`</sub>
- counts poles and levels from the terminal numbers <sub>`level change helpers (Rust側 poles_and_levels_of / multilevel_id / relabel_for_levels の双子)`</sub>
- normalises one level back to the plain single-level symbol id <sub>`level change helpers (Rust側 poles_and_levels_of / multilevel_id / relabel_for_levels の双子)`</sub>
- returns null for a symbol that is not a terminal block and for an out-of-range level count <sub>`level change helpers (Rust側 poles_and_levels_of / multilevel_id / relabel_for_levels の双子)`</sub>
- expands labels into lettered levels and drops the vanishing ones when decreasing <sub>`level change helpers (Rust側 poles_and_levels_of / multilevel_id / relabel_for_levels の双子)`</sub>
- keeps a label that does not end in a level letter intact as the base <sub>`level change helpers (Rust側 poles_and_levels_of / multilevel_id / relabel_for_levels の双子)`</sub>
- only strips a trailing letter that matches level a's own letter, so two poles overridden with different trailing letters keep distinct bases <sub>`level change helpers (Rust側 poles_and_levels_of / multilevel_id / relabel_for_levels の双子)`</sub>
- pushes the numbers after the chosen terminal and hands the vacated one to the new spare <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- does not renumber anything when appending at the end <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- keeps a prefixed label's prefix and shifts only its numeric part <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- counts the insertion point in the chart's number order so a second insertion still works <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- leaves the following numbers alone and gives the spare the vacant number when not renumbering <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- returns null when not renumbering would collide with an existing number <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- returns null when the insertion point's label has no digits <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- returns null for a non-positive count <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- returns null when the insertion point names an unknown terminal <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- adds one terminal per level on a multi-level block <sub>`insertSpareTerminals (Task 4: 予備端子の挿入, Rust側 insert_spare_terminals の双子)`</sub>
- reads jumpers written with renumbered labels <sub>`parseJumperSpec with an overridden display order`</sub>

### textSize

- scales drawing text with the zoom like the shapes, and drops it once it is too small to read <sub>`drawing text size on screen`</sub>
- skips unreadably small text without setting a 0px font, which WebKit ignores and would draw at the previous size <sub>`drawing text size on screen`</sub>
- strokes the text with the active stroke font, in the text colour, aligned like the text <sub>`drawing text size on screen`</sub>
- leaves the line style of the context as it was after stroking text <sub>`drawing text size on screen`</sub>
- computes the stroke width in mm like the SVG and then scales it to the screen <sub>`drawing text size on screen`</sub>
- thickens strokes only for bold, as the SVG does, not for the screen-only weight 600 <sub>`drawing text size on screen`</sub>
- places stroked text by the text baseline of the context <sub>`drawing text size on screen`</sub>
- falls back to filled text for missing glyphs and without a stroke font <sub>`drawing text size on screen`</sub>
- builds the outline of a string once and reuses it at other sizes and places when Path2D exists <sub>`drawing text size on screen`</sub>

### textStyle

- offers a small fixed set of colour tokens including the default <sub>`note styling`</sub>
- does not accept a raw colour code as a colour token <sub>`note styling`</sub>
- draws a note without a colour in the default screen colour <sub>`note styling`</sub>
- shows the selection highlight instead of the note colour while it is selected <sub>`note styling`</sub>
- maps the three anchors to the three canvas text alignments <sub>`note styling`</sub>
- puts the hit box to the right of the anchor point for a left-aligned note <sub>`note hit box`</sub>
- extends the hit box to the left for centred and right-aligned notes <sub>`note hit box`</sub>
- widens the hit box with the length of the text <sub>`note hit box`</sub>
- draws nothing extra for a symbol with no function label <sub>`function label`</sub>
- treats a blank function label as no label and trims the surrounding spaces <sub>`function label`</sub>
- places the label just below the outline when the definition has no slot <sub>`function label`</sub>
- follows the FUNCTION slot when the symbol definition defines one <sub>`function label`</sub>
- draws only 90, 180 and 270 degree turns of a note <sub>`note rotation`</sub>
- turns the box of a rotated note about its anchor <sub>`box of a turned note`</sub>

### viewClasses

- entity kinds map to view classes (junctions count as wires) <sub>`entityViewClass`</sub>
- VIEW_CLASSES enumerates every class exactly once <sub>`entityViewClass`</sub>
- shows every view class, including wire numbers and harnesses, until it is switched off <sub>`view class visibility`</sub>

### viewport

- world<->screen conversion round-trips and zoom keeps the anchor fixed <sub>`Viewport`</sub>
- panning moves the view in screen pixels <sub>`Viewport`</sub>
- snapping rounds to the 2.5 mm grid by default <sub>`Viewport`</sub>
- zoom is clamped to sane bounds <sub>`Viewport`</sub>
- fitting a rectangle centres it in the canvas and leaves the margin <sub>`Viewport`</sub>
- fitting a small rectangle does not enlarge beyond the maximum scale <sub>`Viewport`</sub>
- fitting a single point centres it at the maximum scale <sub>`Viewport`</sub>
- fitting a vertical line chooses the scale from its height <sub>`Viewport`</sub>
- fitting into a canvas smaller than the margins keeps the minimum scale <sub>`Viewport`</sub>
- a saved view can be restored after the view has moved <sub>`Viewport`</sub>
- doubles the pixel size on a display with a pixel ratio of 2, so the drawing stays sharp <sub>`the pixel size of the drawing canvas`</sub>
- keeps the pixel size equal to the on-screen size on an ordinary display <sub>`the pixel size of the drawing canvas`</sub>
- rounds the pixel size to whole pixels for a fractional pixel ratio <sub>`the pixel size of the drawing canvas`</sub>
- treats a missing or zero pixel ratio as 1 <sub>`the pixel size of the drawing canvas`</sub>

### wheel

- one mouse wheel notch up zooms in by 1.15 <sub>`deciding what a wheel event does`</sub>
- one mouse wheel notch down zooms out by the same ratio <sub>`deciding what a wheel event does`</sub>
- a fast spin of three notches in one event zooms three steps <sub>`deciding what a wheel event does`</sub>
- a single mouse wheel event never zooms more than double or half <sub>`deciding what a wheel event does`</sub>
- a line-mode wheel zooms one step per three lines <sub>`deciding what a wheel event does`</sub>
- a page-mode wheel zooms one step per page <sub>`deciding what a wheel event does`</sub>
- pinching on a trackpad zooms in and out in proportion to the movement <sub>`deciding what a wheel event does`</sub>
- a large pinch is limited to between half and double <sub>`deciding what a wheel event does`</sub>
- wheeling with the command key zooms <sub>`deciding what a wheel event does`</sub>
- a two-finger scroll pans and does not zoom <sub>`deciding what a wheel event does`</sub>
- a diagonal two-finger scroll pans in both directions <sub>`deciding what a wheel event does`</sub>
- a multiple of 120 inside a trackpad gesture stays a pan <sub>`deciding what a wheel event does`</sub>
- after 250 ms of silence a multiple of 120 is a mouse wheel again <sub>`deciding what a wheel event does`</sub>
- a pinch does not turn a following mouse wheel into a pan <sub>`deciding what a wheel event does`</sub>
- without wheelDeltaY a large whole vertical movement is a mouse wheel <sub>`deciding what a wheel event does`</sub>
- without wheelDeltaY small, fractional or sideways movement is a trackpad pan <sub>`deciding what a wheel event does`</sub>
- zooms by one step for one mouse wheel notch with Ctrl held <sub>`deciding what a wheel event does`</sub>
- zooms by one step for a slow mouse wheel notch on macOS that arrives as a small fractional value <sub>`deciding what a wheel event does`</sub>
- keeps panning for a small two-finger scroll whose legacy delta is exactly minus three times the delta <sub>`deciding what a wheel event does`</sub>
- pans sideways for a shift-wheel that arrives as a horizontal movement <sub>`deciding what a wheel event does`</sub>
- zooms one step per three lines for a line-mode wheel with Ctrl held <sub>`deciding what a wheel event does`</sub>
- zooms a ctrl pinch by its movement whatever the legacy delta says <sub>`deciding what a wheel event does`</sub>
- does nothing for an event whose movement is not a number <sub>`deciding what a wheel event does`</sub>
- does not zoom when the gesture starts <sub>`deciding what a WebKit pinch gesture does`</sub>
- zooms in by how far the fingers opened <sub>`deciding what a WebKit pinch gesture does`</sub>
- zooms out by how far the fingers closed <sub>`deciding what a WebKit pinch gesture does`</sub>
- applies only the change since the previous event <sub>`deciding what a WebKit pinch gesture does`</sub>
- limits one event to between half and double <sub>`deciding what a WebKit pinch gesture does`</sub>
- does nothing when the scale did not change <sub>`deciding what a WebKit pinch gesture does`</sub>
- starts each gesture from its own scale <sub>`deciding what a WebKit pinch gesture does`</sub>
- leaves the zoom to ctrl-wheel events when the same pinch arrives both ways <sub>`deciding what a WebKit pinch gesture does`</sub>
- zooms from gesture events again 250 ms after a ctrl-wheel zoom <sub>`deciding what a WebKit pinch gesture does`</sub>
- ignores a scale that is zero, negative or not a number <sub>`deciding what a WebKit pinch gesture does`</sub>

### wireLegend

- counts a breakout wire under its core colour and cable gauge instead of a blank row <sub>`wire legend with run-cable breakout wires`</sub>
- has only the header row for a sheet with no wires <sub>`wire legend block geometry`</sub>
- sums the length of wires sharing the same colour, gauge and part number into one row <sub>`wire legend block geometry`</sub>
- sorts rows by colour then by gauge <sub>`wire legend block geometry`</sub>
- rounds a summed length instead of showing floating point noise <sub>`wire legend block geometry`</sub>
- merges a colour written in English and in Japanese into one row <sub>`wire legend block geometry`</sub>
- prints the same colour name as the wire annotation on the same sheet <sub>`wire legend block geometry`</sub>
- leaves the part number blank when the colour and gauge are not in the wire-part table <sub>`wire legend block geometry`</sub>
- builds an add_entity command that only sets the placement <sub>`wire legend block geometry`</sub>
- lists the wire legend entities placed on a sheet <sub>`wire legend block geometry`</sub>

### wireNotes

- annotates a wire with its gauge, colour and cut length <sub>`wireNoteText`</sub>
- leaves out attributes the wire does not have <sub>`wireNoteText`</sub>
- gives a wire with no attributes no note at all <sub>`wireNoteText`</sub>
- gives a plain black wire no note <sub>`wireNoteText`</sub>
- matches colour names ignoring capitals and surrounding space <sub>`wireNoteText`</sub>
- places the note of a horizontal wire below the wire, opposite its wire number <sub>`wireNoteLabels`</sub>
- places the note of a vertical wire to the right of the wire, opposite its wire number <sub>`wireNoteLabels`</sub>
- annotates every wire, unlike the wire number which is drawn once per net <sub>`wireNoteLabels`</sub>
- puts the note on the longest straight run of a bent wire <sub>`wireNoteLabels`</sub>
- skips wires that carry no attributes <sub>`wireNoteLabels`</sub>
- keeps the default 2.0mm note height on a sheet with no setting <sub>`annotation text height`</sub>
- draws the wire notes at the sheet's annotation text height and moves them closer <sub>`annotation text height`</sub>
- returns no wire note on a sheet that hides them, and the note again without the switch <sub>`hidden wire notes`</sub>

### wireNumbers

- puts the number of a horizontal wire 2.5mm above the midpoint, centred <sub>`wireNumberLabels`</sub>
- puts the number of a vertical wire 2.5mm to the left of the midpoint, right aligned <sub>`wireNumberLabels`</sub>
- draws one net's number only once, at the midpoint of its longest segment <sub>`wireNumberLabels`</sub>
- skips wires without a number and numbers that are only whitespace <sub>`wireNumberLabels`</sub>
- returns every number in a stable order <sub>`wireNumberLabels`</sub>
- places a diagonal wire's number above when it runs wide and to the left when it runs tall <sub>`wireNumberLabels`</sub>
- ignores entities that are not wires <sub>`wireNumberLabels`</sub>
- keeps the default wire number size and offset on a sheet with no setting <sub>`annotation text height`</sub>
- shrinks the wire number in proportion to the sheet's annotation text height <sub>`annotation text height`</sub>
- draws one number for each group of the backend, even when the text is the same <sub>`wireNumberLabels with the groups of the backend`</sub>
- falls back to grouping by text for wires the groups do not describe <sub>`wireNumberLabels with the groups of the backend`</sub>
- asks only when the text alone cannot tell the groups apart <sub>`needsWireNumberGroups`</sub>
- asks for a sheet of blank wires when the number may come from another sheet <sub>`needsWireNumberGroups`</sub>
- draws the number the backend gives to wires without their own <sub>`a number borrowed from another sheet`</sub>
- draws the number beside each wire instead of once <sub>`図面への表示「すべての配線」`</sub>
- draws a connection number at its own segment <sub>`wireNumberLabels with numbers per connection`</sub>
- opens on the whole project, numbering only unnumbered wires <sub>`wire numbering dialog store`</sub>
- omits the sheet id for the whole project and sends it for the current sheet <sub>`wire numbering dialog store`</sub>
- sends the chosen mode <sub>`wire numbering dialog store`</sub>
- limits the run to the wires selected when the dialog was opened <sub>`wire numbering dialog store`</sub>
- asks for the counts of the target and can run only when the mode has something to number <sub>`wire numbering dialog store`</sub>
- runs one command, reports how many nets were numbered and closes <sub>`wire numbering dialog store`</sub>
- keeps the changed numbers and the other sheets of the last run for the result message <sub>`wire numbering dialog store`</sub>
- counts a net whose number stays the same but becomes automatic <sub>`wire numbering dialog store`</sub>
- does not run without a sheet <sub>`wire numbering dialog store`</sub>
- sends nothing when the dialog is cancelled <sub>`wire numbering dialog store`</sub>
- keeps the dialog open and reports the error when numbering fails <sub>`wire numbering dialog store`</sub>
- closes the numbering dialog when the format dialog opens <sub>`線番の書式のダイアログ`</sub>

### wireParts

- looks a wire's part number up by colour and gauge <sub>`wirePartNo`</sub>
- leaves an unregistered combination empty <sub>`wirePartNo`</sub>
- prefers a part number written on the wire <sub>`wirePartNo`</sub>
- ignores spaces and letter case in the colour <sub>`wirePartNo`</sub>
- treats the English and the Japanese name of a colour as the same wire <sub>`wirePartNo`</sub>
- does not look up a wire without a colour or a gauge <sub>`wirePartNo`</sub>
- takes the first of two rows for the same colour and gauge <sub>`wirePartNo`</sub>
- opens with a copy of the project table that can be edited on its own <sub>`wire part table dialog store`</sub>
- replaces the whole table with one command when saved <sub>`wire part table dialog store`</sub>
- sends nothing when the table is saved unchanged <sub>`wire part table dialog store`</sub>
- saves an empty table after every row is removed <sub>`wire part table dialog store`</sub>
- discards the changes on cancel <sub>`wire part table dialog store`</sub>
- warns on the first save when the table was changed elsewhere and replaces it on the second <sub>`wire part table dialog store`</sub>
- warns again when the table changes once more after the warning <sub>`wire part table dialog store`</sub>
- closes without a warning when the outside change equals the rows on screen <sub>`wire part table dialog store`</sub>
- stays open and keeps the reason when saving fails <sub>`wire part table dialog store`</sub>
- reports an error for each invalid field with its row <sub>`wire part table dialog store`</sub>
- neither saves nor exports while a field is invalid <sub>`wire part table dialog store`</sub>
- warns about a later row with the same colour and gauge as an earlier one <sub>`wire part table dialog store`</sub>
- marks the rows whose colour and gauge are wired in the drawing <sub>`wire part table dialog store`</sub>
- replaces the draft with the rows of an imported CSV without applying them <sub>`wire part table dialog store`</sub>
- keeps the table and shows the line of a CSV that cannot be read <sub>`wire part table dialog store`</sub>
- clears the import message on the next edit <sub>`wire part table dialog store`</sub>
- exports the rows on screen including unsaved changes <sub>`wire part table dialog store`</sub>
- matches a stored colour to a listed colour whatever its language or case <sub>`wire part table dialog store`</sub>

### wireStyle

- uses 0.35 mm when the sheet sets no wire weight, and the sheet's weight when it does <sub>`sheet wire style`</sub>
- falls back to 0.35 mm for a weight outside 0.18 to 1.0 mm or not a number <sub>`sheet wire style`</sub>
- hides wire notes only when the sheet says so <sub>`sheet wire style`</sub>
- keeps 0.6 mm at the default weight and grows to 0.9 times a thick wire <sub>`junction dot on thick wires`</sub>
- uses 0.3 mm for outlines unless the sheet sets a weight in range <sub>`outline weight, own wire weight and vivid colours`</sub>
- draws a wire at its own weight when it has one, else at the sheet's <sub>`outline weight, own wire weight and vivid colours`</sub>
- maps colour names to pure colours and leaves unknown names alone <sub>`outline weight, own wire weight and vivid colours`</sub>
- keeps the screen colour for blue, brown and purple and uses pure colours for the rest <sub>`vivid colours on the dark canvas`</sub>
- draws no wire number on a sheet that hides them <sub>`hidden wire numbers`</sub>

### xref

- combines the row letter (top to bottom) with the column number (left to right) <sub>`zoneAt`</sub>
- rounds points outside the drawing frame to the nearest zone <sub>`zoneAt`</sub>
- addresses a counterpart as /sheet.zone <sub>`cross references`</sub>
- shows the counterpart on both sides <sub>`cross references`</sub>
- lists every counterpart when the net continues onto several sheets <sub>`cross references`</sub>
- never lists the label's own sheet as a counterpart <sub>`cross references`</sub>
- shows nothing for a label without a counterpart <sub>`cross references`</sub>
- returns the target sheet and label id so the panel can jump to it <sub>`cross references`</sub>
- maps each label id to the text drawn beside it <sub>`cross references`</sub>
- names the sheet to switch to and the label to select and zoom <sub>`xrefJumpTarget`</sub>
- places the text right of the label text on the same baseline <sub>`xrefTextAt`</sub>
- cross-references a designator on two sheets both ways <sub>`G13 device cross-reference`</sub>
- shows nothing for a designator on a single sheet <sub>`G13 device cross-reference`</sub>
- skips a relay coil and the contact it drives <sub>`G13 device cross-reference`</sub>
- still cross-references a contactless coil that appears on two sheets <sub>`G13 device cross-reference`</sub>
- a tidy variant copy adds no cross-reference address to the original or to itself <sub>`G13 device cross-reference`</sub>
- prints no location text for views of one reference on two sheets <sub>`G13 device cross-reference`</sub>
- treats only a block with block_view 1 as a view <sub>`G13 device cross-reference`</sub>
- maps each symbol entity id to the text drawn beside it <sub>`G13 device cross-reference`</sub>
- lists every other sheet for a designator on three sheets <sub>`G13 device cross-reference`</sub>
- places the text right of the symbol outline, level with the designator label <sub>`G13 device cross-reference`</sub>
- clears a designator label wider than the symbol itself <sub>`G13 device cross-reference`</sub>
- places the text right of the outline, level with a corner-anchored designator <sub>`G13 device cross-reference`</sub>
- lists up to two sheet names then the other mark <sub>`sheetXrefs for tagged labels`</sub>
- names a sheet once and falls back to the sheet number <sub>`sheetXrefs for tagged labels`</sub>
- lets tag_dest replace the automatic destination <sub>`sheetXrefs for tagged labels`</sub>
- keeps the zone address for an untagged label <sub>`sheetXrefs for tagged labels`</sub>
- shows no automatic address or destination on the sheet <sub>`sheets that hide cross-references`</sub>
- keeps a tagged label's own tag_dest <sub>`sheets that hide cross-references`</sub>
- leaves the other sheets alone <sub>`sheets that hide cross-references`</sub>
- gives no device address on that sheet only <sub>`sheets that hide cross-references`</sub>
- orders the places of a label by zone number and then by position <sub>`所在の並び順`</sub>
- orders the places of a device in the same way <sub>`所在の並び順`</sub>

### blocks

- groups consecutive tool calls into one run that text or thinking ends, flagging failures and running steps <sub>`agent reply display`</sub>
- shows a message without blocks the old way: the text, then its tools as one run <sub>`agent reply display`</sub>
- opens only the last row while streaming, keeps finished and loaded replies closed, and honours the user's choice <sub>`agent reply display`</sub>
- rounds thinking time to seconds and hides it below one second or when unknown <sub>`agent reply display`</sub>
- reports how many KB of a truncated result were left out, and nothing when it is complete <sub>`agent reply display`</sub>
- pretty-prints tool input as two-space JSON and shows strings as they are <sub>`agent reply display`</sub>

### markdown

- renders headings, lists, tables, emphasis, inline code, quotes and rules <sub>`reply markdown`</sub>
- gives code blocks a language label and a copy button, and draws an unclosed block up to what has arrived <sub>`reply markdown`</sub>
- shows raw HTML in a reply as text instead of running it <sub>`reply markdown`</sub>
- keeps only http(s) links and turns javascript:, file: and data: links into plain text <sub>`reply markdown`</sub>
- does not load images; an image becomes a link labelled with its alt text <sub>`reply markdown`</sub>
- treats only http(s) URLs as safe to open externally <sub>`reply markdown`</sub>

### TerminalCheckList

- shows each finding with its severity mark, a sentence and the detail <sub>`terminal block check findings`</sub>
- does not print the internal code in the text of a finding <sub>`terminal block check findings`</sub>
- shows a finding with an unknown code using the generic sentence <sub>`terminal block check findings`</sub>
- marks error and warning rows so that they take their severity colour <sub>`terminal block check findings`</sub>
- colours the result line by the most serious finding <sub>`terminal block check findings`</sub>
- shows no list when there are no findings <sub>`terminal block check findings`</sub>
- reads a plain list of findings and a wrapped list <sub>`check result shapes`</sub>
- treats a missing message as empty and an unknown severity as info <sub>`check result shapes`</sub>
- treats an unreadable result as no findings <sub>`check result shapes`</sub>

### cableCores

- lists the cores with where each used one goes <sub>`cable core selection`</sub>
- takes the choices from the core table <sub>`cable core selection`</sub>
- renames the core row of the wire <sub>`cable core selection`</sub>
- does not count the drain core as a used core <sub>`cable core selection`</sub>
- does not list cores used by the other drawings as spare <sub>`cable core selection`</sub>
- names the spare cores by the core table <sub>`cable core selection`</sub>
- sets the core table of a new part in the same edit <sub>`applying a cable edit`</sub>
- only changes the part number of a part without a core table <sub>`applying a cable edit`</sub>

### chatDelete

- has a delete button on each row and a delete-all link below <sub>`chat history popup`</sub>
- has no delete button on a conversation that is answering <sub>`chat history popup`</sub>
- has no delete-all link without conversations <sub>`chat history popup`</sub>
- offers to open or delete the conversation <sub>`chat history context menu`</sub>
- offers only to open a conversation that is answering <sub>`chat history context menu`</sub>
- closes on Esc <sub>`chat history context menu`</sub>
- names the conversation and says it cannot be undone <sub>`chat delete confirmation`</sub>
- shows how many conversations a delete-all removes <sub>`chat delete confirmation`</sub>
- says which conversations a delete-all keeps <sub>`chat delete confirmation`</sub>

### chatUndoButton

- appears only under the newest answer whose edits are in the drawing <sub>`undo button under an answer`</sub>
- does not appear when no answer has edits in the drawing <sub>`undo button under an answer`</sub>
- does not appear while an answer is running <sub>`undo button under an answer`</sub>

### connectionDialog

- shows the net, one row per connection and the fields of the selected connection <sub>`connection dialog`</sub>
- lists the terminals in order with the move buttons <sub>`connection dialog`</sub>
- says why a net of two terminals cannot be reordered <sub>`connection dialog`</sub>
- warns about a stale order and marks the added terminal <sub>`connection dialog`</sub>
- lets a stale order be removed when the net has no connection left <sub>`connection dialog`</sub>
- explains a refused order and does not let it be applied <sub>`connection dialog`</sub>
- tells how many connections change and lose their data <sub>`connection dialog`</sub>
- says none for a net without a name and a wire number <sub>`connection dialog`</sub>
- ties a label to every field <sub>`connection dialog`</sub>
- explains a wrong number and does not let it be applied <sub>`connection dialog`</sub>
- names the wire number and tells what to do when the wire has no connection <sub>`connection dialog`</sub>
- closes without recording when Escape closes the front dialog <sub>`connection dialog`</sub>
- lists the ends and the recorded data before deleting data without a connection <sub>`connection dialog`</sub>

### connectionText

- shows the color name and size of a wire, and the core of a cable <sub>`conductor text of a connection`</sub>

### conversionDialog

- counts the notes, lists what needs checking first and names the kept copy <sub>`conversion dialog`</sub>
- shows only the change count and no copy sentence when no copy is made <sub>`conversion dialog`</sub>
- copies one line per note with its kind <sub>`conversion dialog`</sub>
- is gone once closed <sub>`conversion dialog`</sub>

### deadControls

- shows only add sheet and open in the project manager toolbar <sub>`controls without a function`</sub>
- shows no print button in the title bar <sub>`controls without a function`</sub>
- shows only the grid, snap, ortho and message list toggles in the status bar <sub>`controls without a function`</sub>
- shows no fixed MCP port, model label or dropdown mark in the status bar <sub>`controls without a function`</sub>
- lists only the General and Agent categories in the settings dialog <sub>`controls without a function`</sub>
- has no place-all entry in the device context menu <sub>`controls without a function`</sub>
- offers only attachments and the drawing in the chat context menu <sub>`controls without a function`</sub>
- does not list the zone-based scheme in the wire numbering dialog <sub>`controls without a function`</sub>
- shows the number format as plain text instead of a single radio button <sub>`controls without a function`</sub>
- disables the selected-wires target without a selection and warns about manual numbers <sub>`controls without a function`</sub>
- explains what to choose and disables numbering when nothing is unnumbered <sub>`controls without a function`</sub>
- suggests only a method that can change the numbers on the drawing <sub>`controls without a function`</sub>
- has no selected-rows choice when renumbering terminals <sub>`controls without a function`</sub>

### deviceAspectScreens

- warns in the plain style that another part cannot be told apart <sub>`function and location rows`</sub>
- shows the full name without a warning in the style with function and location <sub>`function and location rows`</sub>
- reports a used name and a forbidden sign before applying <sub>`function and location rows`</sub>
- marks mixed values, fills common ones and waits for an entry <sub>`function and location of several parts`</sub>
- follows the drawing while the selection stays <sub>`fields of several parts after an edit`</sub>
- names the parts that block the plain style and disables saving <sub>`tag style dialog screen`</sub>

### deviceAspects

- reports a duplicate only for the same function, location and reference <sub>`device aspects`</sub>
- names the relay a lone contact joins when two relays share the reference <sub>`device aspects`</sub>
- rejects the signs in function and location <sub>`device aspects`</sub>
- applies only the filled fields to the devices of the selected parts <sub>`device aspects`</sub>

### deviceReference

- shows the scope row only for two or more symbols, not counting comparison sheets <sub>`reference row states`</sub>
- says how many symbols and which sheets a rename of all changes <sub>`reference row states`</sub>
- refuses a used reference and suggests a free number <sub>`reference row states`</sub>
- refuses an empty reference <sub>`reference row states`</sub>
- allows a used reference for only this symbol and says how many stay <sub>`reference row states`</sub>
- refuses a move to a device without a free contact <sub>`reference row states`</sub>
- does not judge free contacts when the target part has no contact configuration <sub>`reference row states`</sub>
- lets a lone contact take the reference of a coil <sub>`reference row states`</sub>
- refuses a used reference for a lone symbol that cannot share the device <sub>`reference row states`</sub>
- refuses a second coil when only this symbol changes <sub>`reference row states`</sub>
- reports a reference that two devices already use <sub>`reference row states`</sub>
- accepts an empty reference on a symbol without a device <sub>`reference row states`</sub>
- suggests the lowest free number of the prefix <sub>`reference row states`</sub>
- lists the places of use by sheet and zone <sub>`reference row states`</sub>
- counts the devices that change and allows the run <sub>`renumbering caption`</sub>
- shows the reason and blocks the run for a collision or an empty cell <sub>`renumbering caption`</sub>
- blocks the run when nothing changes or nothing is listed <sub>`renumbering caption`</sub>

### diagnosticText

- has an English and a Japanese sentence for every known code <sub>`diagnostic titles`</sub>
- shows the generic sentence for an unknown code <sub>`diagnostic titles`</sub>
- never returns the raw code <sub>`diagnostic titles`</sub>
- marks an unknown severity with a neutral mark <sub>`diagnostic titles`</sub>
- has a title in every language for each code the check and the simulation can report <sub>`diagnostic titles`</sub>

### dialogFooter

- puts the action button first and Cancel to its right in every dialog and popover <sub>`dialog footers`</sub>

### File keyboard shortcuts

- Cmd+N is new, Cmd+O is open, Cmd+S is save and Shift+Cmd+S is save-as <sub>`editor shortcuts: ファイル操作`</sub>
- Ctrl works the same as Cmd on Windows and Linux <sub>`editor shortcuts: ファイル操作`</sub>
- plain N, O and S are not file shortcuts <sub>`editor shortcuts: ファイル操作`</sub>
- file shortcuts do nothing while a modal is open <sub>`editor shortcuts: ファイル操作`</sub>
- adding Option/Alt makes it a different shortcut, not a file action <sub>`editor shortcuts: ファイル操作`</sub>
- Shift+Cmd+N and Shift+Cmd+O are not file actions <sub>`editor shortcuts: ファイル操作`</sub>
- the decision is made on the physical key, so non-Latin layouts still work <sub>`editor shortcuts: ファイル操作`</sub>
- Cmd+Z is undo and Shift+Cmd+Z is redo, with Ctrl working the same <sub>`editor shortcuts: 元に戻す・やり直し`</sub>
- plain Z, Option combinations and other keys are not undo or redo <sub>`editor shortcuts: 元に戻す・やり直し`</sub>

### electrical

- marks where each value comes from, but not for several parts <sub>`electrical ratings section`</sub>
- explains a format or unit error with an example <sub>`electrical ratings section`</sub>
- shows the part value with a way back, and the old unreadable text <sub>`electrical ratings section`</sub>
- asks for the current or power of a load, and explains a multiple selection <sub>`electrical ratings section`</sub>
- applies only changed readable fields and clears an emptied entry <sub>`electrical ratings section`</sub>
- names the kept entries to check after a part number change <sub>`electrical ratings section`</sub>
- does not clear differing values when a typed text is deleted again <sub>`electrical ratings section`</sub>
- writes typed ratings from a part and replaces them on a part number change <sub>`electrical ratings section`</sub>

### electricalSettingsDialog

- opens the electrical settings dialog <sub>`link to the electrical settings`</sub>
- reports an error when the reference table cannot be read <sub>`link to the electrical settings`</sub>

### entityKindLabels

- has a label for every entity kind that can be placed on a sheet <sub>`entity kind labels`</sub>
- resolves every label through keys that exist in both languages <sub>`entity kind labels`</sub>
- names the wire legend block in both languages <sub>`entity kind labels`</sub>

### layoutFit

- scrolls the ribbon sideways instead of clipping any group <sub>`layout at narrow widths`</sub>
- shows the add-sheet menu in front of the left panel and the canvas <sub>`layout at narrow widths`</sub>
- keeps the add-sheet menu behind the dialogs <sub>`layout at narrow widths`</sub>
- shrinks the frame preview to its column <sub>`layout at narrow widths`</sub>
- keeps the symbol editor coordinate bar on one line <sub>`layout at narrow widths`</sub>
- keeps at least three rows of simulation findings <sub>`layout at narrow widths`</sub>
- does not shrink the simulation panel next to another bottom panel, so the stack scrolls <sub>`layout at narrow widths`</sub>
- does not shrink the verification panel next to another bottom panel, so its rows stay visible <sub>`layout at narrow widths`</sub>
- scrolls the simulation table inside its own area so that the column heads stay <sub>`layout at narrow widths`</sub>

### FreeCAD link display (properties panel)

- prints a placement as (x, y, z) mm / angle°, the same text as the FreeCAD panel <sub>`mechLink`</sub>
- rounds computed fractions to six significant digits instead of showing 45.500000000000004 <sub>`mechLink`</sub>
- shows only the object name until a placement has been synced <sub>`mechLink`</sub>

### messagesPanel

- shows nothing while closed <sub>`message list panel`</sub>
- says there is no message yet <sub>`message list panel`</sub>
- points at the severity filter when it hides every row <sub>`message list panel`</sub>
- lists time, kind and text, and offers copy only with a selected row <sub>`message list panel`</sub>
- always shows the list button and the unread error count only when there is one <sub>`status bar message entry`</sub>
- puts the whole message in the tooltip of the status text <sub>`status bar message entry`</sub>

### modalKeyGuard

- keeps Delete, Undo and Escape away from the dialogs behind it <sub>`keys while the unsaved changes dialog is open`</sub>
- leaves every key alone while the dialog is closed <sub>`keys while the unsaved changes dialog is open`</sub>
- cancels with Escape <sub>`keys while the unsaved changes dialog is open`</sub>
- moves the focus inside the dialog with Tab and Shift+Tab <sub>`keys while the unsaved changes dialog is open`</sub>
- lets Enter and Space press the focused button <sub>`keys while the unsaved changes dialog is open`</sub>
- wraps the focus around at both ends <sub>`keys while the unsaved changes dialog is open`</sub>
- starts from the first button when the focus is outside the buttons <sub>`keys while the unsaved changes dialog is open`</sub>

### modalRegistry

- reports no open dialog at first <sub>`the registry of open dialogs`</sub>
- counts a registered dialog as open only while it is open <sub>`the registry of open dialogs`</sub>
- counts a dialog that is already open when it registers <sub>`the registry of open dialogs`</sub>
- closes only the dialog opened last <sub>`the registry of open dialogs`</sub>
- orders dialogs by when they opened, not by when they registered <sub>`the registry of open dialogs`</sub>
- keeps counting a dialog that stays open after its close handler runs <sub>`the registry of open dialogs`</sub>
- blocks the new, open and save shortcuts while any registered dialog is open <sub>`the registry of open dialogs`</sub>
- allows undo behind a dialog only when the top dialog asks for it <sub>`the registry of open dialogs`</sub>
- forgets a dialog whose component is removed while it is open <sub>`the registry of open dialogs`</sub>
- each full-screen dialog component calls useModal <sub>`every dialog registers itself`</sub>
- the scan finds the template and frame template dialogs <sub>`every dialog registers itself`</sub>
- the editor's key handling keeps no list of dialogs of its own <sub>`every dialog registers itself`</sub>

### numberingRule

- reads numbers and ranges separated by commas, and nothing as no exclusion <sub>`parseExclude`</sub>
- rejects input that is not in the form of the example <sub>`parseExclude`</sub>
- recognises the two presets and calls everything else custom <sub>`presetOf`</sub>
- replaces the elements and the reset scope and keeps the other fields <sub>`withPreset`</sub>
- round-trips a saved format through the fields <sub>`ruleOf`</sub>
- requires a counter <sub>`ruleOf`</sub>
- rejects an empty text and a digit count outside 1 to 10 <sub>`ruleOf`</sub>
- reports each invalid field <sub>`ruleOf`</sub>
- warns when numbers restart and repeat per sheet without a sheet element <sub>`repeatsAcrossSheets`</sub>
- keeps scope, terminal handling, per-potential reset and the potential name element <sub>`ruleOf with settings that have no control on the screen`</sub>

### panelReveal

- scrolls to a panel that has just opened <sub>`revealing a bottom panel`</sub>
- scrolls to an open panel when its run finishes again <sub>`revealing a bottom panel`</sub>
- does not scroll when a panel closes <sub>`revealing a bottom panel`</sub>
- covers all five bottom panels <sub>`revealing a bottom panel`</sub>

### panelScale

- offers the five scales <sub>`paper dialog of a panel layout sheet`</sub>
- warns with the scales that fit <sub>`paper dialog of a panel layout sheet`</sub>
- has no scale field for a schematic sheet <sub>`paper dialog of a panel layout sheet`</sub>
- shows the scale button and the zoom relative to the paper <sub>`scale in the status bar`</sub>
- only shows the title block scale on a schematic sheet <sub>`scale in the status bar`</sub>
- grabs the legend and a free text over their paper size <sub>`picking on a sheet at 1:5`</sub>
- grabs a dimension line within the same distance on screen <sub>`picking on a sheet at 1:5`</sub>
- fits the area the paper shows <sub>`picking on a sheet at 1:5`</sub>
- warns once and offers the scale that fits <sub>`outline drawn with the outline tool`</sub>
- changes the scale with the paper command <sub>`outline drawn with the outline tool`</sub>
- offers no button when no scale fits <sub>`outline drawn with the outline tool`</sub>
- records the added outline even when the tool changes right after drawing <sub>`outline drawn with the outline tool`</sub>
- says nothing when the outline fits <sub>`outline drawn with the outline tool`</sub>
- fits the paper again <sub>`view after a scale change`</sub>

### partModel

- accepts exactly the extensions the FreeCAD add-on can insert <sub>`3D model path of a part`</sub>
- accepts an absolute path of a supported format whatever the letter case <sub>`3D model path of a part`</sub>
- does not call an empty path an error <sub>`3D model path of a part`</sub>
- rejects an unsupported format <sub>`3D model path of a part`</sub>
- rejects a relative path <sub>`3D model path of a part`</sub>
- takes the last part of the path as the file name <sub>`3D model path of a part`</sub>
- gives the row the model path of a registered part <sub>`3D model of a part`</sub>
- marks a part number that is not in the parts database <sub>`3D model of a part`</sub>
- has no row without a part number <sub>`3D model of a part`</sub>
- has no row when the parts database cannot be read <sub>`3D model of a part`</sub>
- drops the result of an outdated load <sub>`3D model of a part`</sub>
- flags a registered file that does not exist <sub>`3D model of a part`</sub>
- opens with the registered path and cannot save it unchanged <sub>`3D model of a part`</sub>
- cannot save an initially empty field <sub>`3D model of a part`</sub>
- does not open for an unregistered part number <sub>`3D model of a part`</sub>
- cannot save an unsupported format <sub>`3D model of a part`</sub>
- warns about a missing file but still allows saving <sub>`3D model of a part`</sub>
- saves the trimmed path, closes and reloads the row <sub>`3D model of a part`</sub>
- unregisters the model when a cleared field is saved <sub>`3D model of a part`</sub>
- writes nothing on cancel <sub>`3D model of a part`</sub>
- stays open with the error when saving fails <sub>`3D model of a part`</sub>

### partRating

- copies the terminal capacity of a part only when it has one <sub>`ratings written from a part`</sub>
- writes the rated current to current_a and the contact configuration for a symbol that is not a fuse <sub>`ratings written from a part`</sub>
- copies the terminal definition of the part to function_template <sub>`ratings written from a part`</sub>
- writes the rated current to rating_a instead of current_a for a fuse <sub>`ratings written from a part`</sub>
- copies only the values the part has <sub>`ratings written from a part`</sub>
- treats a symbol with the fuse role and the bundled fuse without a role as a fuse <sub>`ratings written from a part`</sub>
- does not treat other roles or a missing definition as a fuse <sub>`ratings written from a part`</sub>
- finds the part when exactly one part number matches, ignoring case and surrounding spaces <sub>`finding the part for a typed value`</sub>
- finds nothing when no part number matches <sub>`finding the part for a typed value`</sub>
- finds nothing when the part number is ambiguous <sub>`finding the part for a typed value`</sub>
- does not search for an empty value <sub>`finding the part for a typed value`</sub>
- finds nothing when the search fails <sub>`finding the part for a typed value`</sub>
- removes the ratings that came from the old part and keeps the other attributes <sub>`attributes after the part number changes`</sub>
- removes the fuse rating that came from the old part <sub>`attributes after the part number changes`</sub>
- leaves attributes that differ from the old part's values <sub>`attributes after the part number changes`</sub>
- changes nothing when neither the old nor the new value is a part <sub>`attributes after the part number changes`</sub>
- drops the old part's ratings even when the old part is no longer in the database <sub>`attributes after the part number changes`</sub>
- overwrites attributes entered another way with the new part's ratings <sub>`attributes after the part number changes`</sub>
- does not keep an old part's value for an item the new part lacks <sub>`attributes after the part number changes`</sub>
- does not modify the attributes it was given <sub>`attributes after the part number changes`</sub>

### propertyCommands

- builds an update_entity command for a renamed harness and keeps its shape <sub>`harnessUpdateCommand`</sub>
- builds a command when only the note changed <sub>`harnessUpdateCommand`</sub>
- trims the entered harness name <sub>`harnessUpdateCommand`</sub>
- sends nothing when neither the name nor the note changed <sub>`harnessUpdateCommand`</sub>
- builds nothing for entities other than harnesses <sub>`harnessUpdateCommand`</sub>
- builds a sheet command for the entered annotation text height <sub>`annotationTextCommand`</sub>
- clears the height back to the default when the field is emptied <sub>`annotationTextCommand`</sub>
- sends nothing for a height outside the allowed range or a non-number <sub>`annotationTextCommand`</sub>
- sends nothing when the height did not change <sub>`annotationTextCommand`</sub>
- keeps the mate attribute of a non-connector symbol, which the panel has no field for <sub>`symbolAttrs`</sub>
- removes the mate attribute of a connector when the field is emptied <sub>`symbolAttrs`</sub>
- leaves attributes the panel does not own untouched <sub>`symbolAttrs`</sub>
- sends nothing when colour, gauge, part number and length are unchanged <sub>`wireUpdateCommand`</sub>
- a hand-edited length becomes an update whose length source is manual <sub>`wireUpdateCommand`</sub>
- overwriting a FreeCAD-measured length by hand is flagged so the panel can warn <sub>`wireUpdateCommand`</sub>
- changing only colour or gauge keeps the FreeCAD length source <sub>`wireUpdateCommand`</sub>
- writes part, cores, gauge, shield and length in one update and keeps the core assignments <sub>`cableUpdateCommand`</sub>
- refuses a core count below one or a gauge or length that is not a number <sub>`cableUpdateCommand`</sub>
- sends nothing when nothing changed <sub>`cableUpdateCommand`</sub>
- keeps the kind, run and core ends of a single-line cable <sub>`cableUpdateCommand`</sub>
- writes text, height, position, following and part in one update without an empty second line <sub>`nameplateUpdateCommand`</sub>
- sends nothing for a non-positive text height or when nothing changed <sub>`nameplateUpdateCommand`</sub>
- offers no Apply button for elements that have nothing to edit <sub>`hasApplicableProperties`</sub>
- offers the Apply button for elements with editable fields <sub>`hasApplicableProperties`</sub>
- shows the symbol's name instead of its internal id <sub>`symbolDisplayName`</sub>
- falls back to the id for a symbol that is not in the library <sub>`symbolDisplayName`</sub>

### recoveryScreens

- shows the file, the content comparison and the three buttons <sub>`recovery dialog`</sub>
- marks a drawing never saved and shows no last-saved time <sub>`recovery dialog`</sub>
- mentions the last exit only at startup, not when opened from the ribbon <sub>`recovery dialog`</sub>
- disables an unreadable row and the restore button <sub>`recovery dialog`</sub>
- lists the three choices with a warning and two buttons <sub>`backup restore dialog`</sub>
- shows the autosave time <sub>`save state in the title bar`</sub>
- goes back to unsaved after a further change <sub>`save state in the title bar`</sub>
- shows that saving failed <sub>`save state in the title bar`</sub>
- has the restore group on the Home tab <sub>`ribbon and settings`</sub>
- offers autosave on/off and the interval in the general settings, with no .bak switch <sub>`ribbon and settings`</sub>

### resultPanels

- shows problems before the items that were not evaluated <sub>`verification panel`</sub>
- keeps a whole drawing item that was not evaluated visible under a sheet filter <sub>`verification panel`</sub>
- folds many parts that were not evaluated into one line with the reason, and keeps the count <sub>`simulation panel`</sub>
- says that currents leave out the loads of unknown current <sub>`simulation panel`</sub>
- shows no current for a selected load of unknown current <sub>`simulation panel`</sub>
- shows no current and no voltage for a selected wire that no supply feeds <sub>`simulation panel`</sub>
- groups the study case buttons under a name and gives the full name as a tooltip <sub>`simulation panel`</sub>
- shows the range, the counts and the sheet column only for the whole project <sub>`simulation panel additions`</sub>
- lists three unstable devices with the actions and the number of the rest <sub>`simulation panel additions`</sub>
- groups the parts not calculated by reason with what to do <sub>`simulation panel additions`</sub>
- never says calculated without a usable supply <sub>`simulation panel additions`</sub>
- shows the limit, the settings link and the judgement of each load <sub>`simulation panel additions`</sub>
- keeps the values after a later edit and rebuilds them for a new result <sub>`values taken from the drawing of the run`</sub>

### resultTables

- shows the sheet number and the zone of the target <sub>`sheet and zone of a finding`</sub>
- uses the top left end of a wire <sub>`sheet and zone of a finding`</sub>
- lists different places once each and shortens a long list <sub>`sheet and zone of a finding`</sub>
- has no place without a target <sub>`sheet and zone of a finding`</sub>
- keeps the findings of the chosen sheet and those with a target on it <sub>`sheet and zone of a finding`</sub>
- keeps a finding about the whole drawing on every sheet <sub>`sheet and zone of a finding`</sub>
- shows the sheet number when the target is gone <sub>`sheet and zone of a finding`</sub>
- prefers the sheet of the finding when several sheets hold the same id <sub>`sheet and zone of a finding`</sub>
- counts the zone on the paper of a scaled panel sheet <sub>`sheet and zone of a finding`</sub>
- lists errors first, then warnings, not evaluated and info <sub>`sheet and zone of a finding`</sub>
- opens the sheet of the finding, or the filtered sheet when it holds a target <sub>`sheet and zone of a finding`</sub>
- does not switch the sheet for the whole drawing or a deleted sheet <sub>`sheet and zone of a finding`</sub>
- opens the confirmation for data without a connection although nothing is on the sheet <sub>`sheet and zone of a finding`</sub>
- opens the sheet and the order editor for an order that is not used <sub>`sheet and zone of a finding`</sub>
- marks a part within the rating it was compared with <sub>`simulation result of each part`</sub>
- marks a part over its rating and keeps the finding <sub>`simulation result of each part`</sub>
- never shows a part that was not judged as within its rating <sub>`simulation result of each part`</sub>
- marks a part with a not judged finding as not judged <sub>`simulation result of each part`</sub>
- marks a part with an unreadable value as an error <sub>`simulation result of each part`</sub>
- adds a row for each wire finding with its current and ampacity <sub>`simulation result of each part`</sub>
- keeps the unstable contact finding on its own row <sub>`simulation result of each part`</sub>
- shows the findings alone when the backend sends no part results <sub>`simulation result of each part`</sub>
- lists problems first, then not evaluated parts, then parts within their rating <sub>`simulation result of each part`</sub>
- does not add a reason that a finding already gives <sub>`simulation result of each part`</sub>
- counts the loads whose current is unknown <sub>`simulation result of each part`</sub>
- shows up to three parts with the same reason one by one <sub>`grouping of parts that were not evaluated`</sub>
- folds four or more into one line with the reason and the number, between the problems and the rest <sub>`grouping of parts that were not evaluated`</sub>
- shows the parts of an opened reason and keeps the other reasons folded <sub>`grouping of parts that were not evaluated`</sub>
- groups findings without a reason by their kind <sub>`grouping of parts that were not evaluated`</sub>
- handles thousands of parts and findings quickly <sub>`grouping of parts that were not evaluated`</sub>

### ribbonCleanup

- offers a button that opens the user macro folder in the library group of the Manage tab <sub>`ribbon`</sub>
- does not show any button without a working function <sub>`ribbon`</sub>
- labels the button that switches to the select tool as Select <sub>`ribbon`</sub>
- has at least one button on every tab <sub>`ribbon`</sub>
- never stacks more small buttons in a column than the ribbon can show <sub>`ribbon`</sub>
- orders the schematic tab groups by the drawing workflow <sub>`ribbon`</sub>
- shows the schematic tab buttons in group order <sub>`ribbon`</sub>
- orders the project tab groups as project, sheet and start <sub>`ribbon`</sub>
- places project information, the reference format, the electrical settings and the sheet actions on the project tab <sub>`ribbon`</sub>
- keeps the export buttons off the schematic tab <sub>`ribbon`</sub>

### ribbonLayout

- keeps one column when the buttons fit in it <sub>`ribbon small-button columns`</sub>
- moves the buttons that no longer fit into a further column <sub>`ribbon small-button columns`</sub>
- makes no column at all for a group with no small buttons <sub>`ribbon small-button columns`</sub>
- adds as many columns as the buttons need <sub>`ribbon small-button columns`</sub>

### rulesSettingsScreens

- says that there are no rules and disables Save <sub>`termination rules dialog`</sub>
- marks the wrong fields and names the row and the reason <sub>`termination rules dialog`</sub>
- warns about an unused row and still allows saving <sub>`termination rules dialog`</sub>
- shows the values with the database badge when both agree <sub>`terminal capacity in the properties`</sub>
- does not call a value the database value when the database holds another one <sub>`terminal capacity in the properties`</sub>
- tells apart an unset capacity, an unknown part number and an empty one <sub>`terminal capacity in the properties`</sub>
- reports a saved part whose drawing update failed <sub>`terminal capacity dialog`</sub>
- says that nothing changed when the database save fails <sub>`terminal capacity dialog`</sub>
- shows the ampacity rows of the core only when the table is opened <sub>`electrical settings dialog`</sub>
- gives one reason for each wrong field and disables Apply <sub>`electrical settings dialog`</sub>
- closes on Esc without applying <sub>`electrical settings dialog`</sub>

### saveState

- is saved when a file is open and unchanged <sub>`title bar save state`</sub>
- is unsaved when there are changes, even without a file <sub>`title bar save state`</sub>
- shows nothing for a new drawing that has no changes <sub>`title bar save state`</sub>
- uses the file name, or the project name with the extension <sub>`title bar save state`</sub>
- shows autosaved when the unsaved changes are already autosaved <sub>`title bar save state`</sub>
- shows the failure first while there are unsaved changes <sub>`title bar save state`</sub>
- does not show the failure when nothing is unsaved <sub>`title bar save state`</sub>

### sheetLabel

- shows just the sheet name without a file extension <sub>`project tree label`</sub>
- numbers the sheets from one in their order <sub>`project tree rows`</sub>
- marks panel layout sheets so that they get their own icon <sub>`project tree rows`</sub>

### sheetMenu

- lists the tree entries and disables move up on the first sheet <sub>`sheet context menu`</sub>
- lists left and right on a tab and disables right on the last one <sub>`sheet context menu`</sub>
- disables moving and deleting the only sheet and says why <sub>`sheet context menu`</sub>
- names the sheet and counts its parts and wires <sub>`sheet delete dialog`</sub>
- shows no counts for an empty sheet <sub>`sheet delete dialog`</sub>

### simPanel

- offers the schematic sheets, or only the calculated variant <sub>`range of the lists`</sub>
- keeps the items of the chosen sheet and those without a target <sub>`range of the lists`</sub>
- drops the rows shown elsewhere and puts the unstable device first <sub>`rating rows`</sub>
- puts the larger reason first and opens only the small ones <sub>`parts not calculated`</sub>
- keeps the judged loads first and folds many unjudged loads of one reason <sub>`voltage drop rows`</sub>

### solveBand

- shows the run time as MM-DD HH:mm in local time <sub>`run time on the status band`</sub>
- is empty without a time <sub>`run time on the status band`</sub>
- shows no band before the first run <sub>`verification status band`</sub>
- shows a red band with the message when the check could not run <sub>`verification status band`</sub>
- shows not run with the previous counts after the drawing changed <sub>`verification status band`</sub>
- shows a red band and keeps the raw reason as a detail when the calculation failed <sub>`verification status band`</sub>
- says that the values are approximate when the solver is missing <sub>`verification status band`</sub>
- shows no problems when there is nothing to calculate and nothing was found <sub>`verification status band`</sub>
- shows not evaluated with the reason when there is nothing to calculate but something was found <sub>`verification status band`</sub>
- shows no problems when solved and passed, and solved otherwise <sub>`verification status band`</sub>
- shows the backend reason alone when only some circuits were approximated <sub>`verification status band`</sub>
- gives the reason and says the values are approximate when no circuit could be built <sub>`verification status band`</sub>
- shows the number of checks and no unevaluated items when passed <sub>`verification status band`</sub>
- shows the number of checks when something was found <sub>`verification status band`</sub>
- counts only the drawing checks when there is nothing to calculate <sub>`verification status band`</sub>
- shows no band before the first run <sub>`simulation status band`</sub>
- shows a red band with the message when the calculation failed <sub>`simulation status band`</sub>
- shows not run after the drawing changed <sub>`simulation status band`</sub>
- shows solved with the sheet and time of the result <sub>`simulation status band`</sub>
- does not call an AC calculation a DC operating point <sub>`simulationBand with AC`</sub>
- does not say calculated when no AC load could be calculated <sub>`simulationBand with AC`</sub>
- says the whole project for a project wide run <sub>`simulationBand with AC`</sub>
- says not calculated when there is no usable supply <sub>`simulationBand with AC`</sub>

### symbolApply

- keeps a move made while the parts database is searched <sub>`applying symbol properties`</sub>
- drops the old part's terminal definition when the part number changes, even if the old part is not registered <sub>`applying symbol properties`</sub>
- sends nothing when the symbol is deleted while the parts database is searched <sub>`applying symbol properties`</sub>
- removes the rating of the part number set by another edit during the search <sub>`applying symbol properties`</sub>
- sends one update when the same edit is applied twice in a row <sub>`applying symbol properties`</sub>
- applies a different edit after the pending one instead of dropping it <sub>`applying symbol properties`</sub>
- still applies the value when the parts search fails <sub>`applying symbol properties`</sub>
- does not search or change the ratings when the value is unchanged <sub>`applying symbol properties`</sub>
- reports a refused update as a message <sub>`applying symbol properties`</sub>
- applies the next edit after a failed one <sub>`applying symbol properties`</sub>
- sets the fuse rating and reports the current for a fuse part number <sub>`messages about ratings from the parts database`</sub>
- reports that the old part's rating was removed <sub>`messages about ratings from the parts database`</sub>
- reports the contact configuration when only that was set <sub>`messages about ratings from the parts database`</sub>
- reports nothing when the ratings stay the same <sub>`messages about ratings from the parts database`</sub>
- names a symbol without a reference generically <sub>`messages about ratings from the parts database`</sub>
- reports a device block switch only after the update succeeds <sub>`messages about ratings from the parts database`</sub>
- sends the symbol change and the ratings as one operation <sub>`applying symbol properties together with electrical ratings`</sub>
- applies the ratings when the symbol itself is unchanged <sub>`applying symbol properties together with electrical ratings`</sub>
- keeps an entered value equal to the old part's rating and says so <sub>`applying symbol properties together with electrical ratings`</sub>
- does not report an item that is entered together with the part number <sub>`applying symbol properties together with electrical ratings`</sub>
- renames the device with one command for all symbols <sub>`applying a device reference`</sub>
- moves only this symbol when the scope is this symbol <sub>`applying a device reference`</sub>
- moves a lone contact onto the coil's device <sub>`applying a device reference`</sub>
- moves one contact to a new reference and location in one step <sub>`applying a device reference`</sub>
- moves one contact when only the location changes <sub>`applying a device reference`</sub>
- joins the relay at the entered location when two relays share the reference <sub>`applying a device reference`</sub>
- sends a rename and the entered ratings as one operation <sub>`applying a device reference`</sub>
- writes the entered ratings to the device the symbol moved to <sub>`applying a device reference`</sub>
- sends the part number and the rename as one operation <sub>`applying a device reference`</sub>

### symbolPickerDynamic

- keeps the level count inside the supported range of 1 to 3 levels <sub>`clampLevels`</sub>
- rounds a fractional level count and falls back to one level for a non-number <sub>`clampLevels`</sub>
- keeps the pole count inside the supported range of 1 to 50 poles <sub>`clampPins`</sub>
- offers the levels stepper for a terminal block only, not for a connector <sub>`supportsLevels`</sub>
- places the plain single-level terminal block id when the level count is left at one <sub>`dynamicSymbolId`</sub>
- places the multi-level terminal block id when the level count is raised <sub>`dynamicSymbolId`</sub>
- never adds a level suffix to a connector, whatever the level count says <sub>`dynamicSymbolId`</sub>
- has the levels stepper label and hint in both the English and the Japanese catalogue <sub>`段数ステッパーの表示文字列`</sub>

### updateStatus

- says up to date in green with the time of the last check <sub>`update status line`</sub>
- names the new version with its release date, or the version alone without a date <sub>`update status line`</sub>
- shows the download in MB, or only what arrived when the total is unknown <sub>`update status line`</sub>
- shows a failure in red with its reason <sub>`update status line`</sub>
- says quietly that a development build or browser mode does not check <sub>`update status line`</sub>
- excerpts the first three non-empty note lines and keeps only the date part of the release date <sub>`update status line`</sub>

### wireCellText

- shows a standard colour key as the colour name of the UI language <sub>`wire cell of the terminal editor`</sub>
- localizes each wire of a cell that lists several <sub>`wire cell of the terminal editor`</sub>
- shows wires that read alike only once <sub>`wire cell of the terminal editor`</sub>
- leaves unknown colours and cells without a colour as written <sub>`wire cell of the terminal editor`</sub>
- is what the terminal table of the dialog shows <sub>`wire cell of the terminal editor`</sub>

### wireNumberPanel

- sends nothing when neither the number nor the state changes <sub>`planNumberApply`</sub>
- sets a typed number as a manual number <sub>`planNumberApply`</sub>
- uses the chosen state when the number and the state both change <sub>`planNumberApply`</sub>
- holds a duplicate number until duplicates are allowed <sub>`planNumberApply`</sub>
- asks before changing an issued number and keeps it issued <sub>`planNumberApply`</sub>
- tells the confirmation the state after the change, or none when the number is cleared <sub>`planNumberApply`</sub>
- asks also when an issued number that is not shown would be removed <sub>`planNumberApply`</sub>
- changes only the state of every number on the net <sub>`planNumberApply`</sub>
- clears the number when the field is emptied <sub>`planNumberApply`</sub>
- reloads the fields after a drawing change but keeps what was typed or chosen <sub>`refreshed`</sub>
- puts the shown number and its state on the whole net <sub>`planUnify`</sub>
- asks before removing the second number when both are issued <sub>`planUnify`</sub>
- renumbers only the chosen net, replacing a manual number <sub>`sharedCommand`</sub>
- is not offered for an issued number <sub>`sharedCommand`</sub>
- returns the shared value of a selection, or null when they differ <sub>`commonValue`</sub>

### wireNumberStates

- names the other sheets whose wires an edit changed, in sheet order <sub>`otherSheetNames`</sub>
- picks each digit number of the chosen state once across the project, without variant sheets <sub>`numbersToChange`</sub>
- includes numbers with letters when the digit filter is off <sub>`numbersToChange`</sub>
- narrows to the sheet or to the chosen wires <sub>`numbersToChange`</sub>
- does not count numbers already in the target state <sub>`numbersToChange`</sub>
- includes the numbers of connections for the project, a sheet and chosen wires <sub>`numbersToChange`</sub>
- lets the number of a connection be fixed from its wire <sub>`wireMenuItems`</sub>
- offers to edit the connections for one selected wire only <sub>`wireMenuItems`</sub>
- offers to issue a number that is not issued, not to release it <sub>`wireMenuItems`</sub>
- offers release for issued numbers and no single edit for several wires <sub>`wireMenuItems`</sub>
- disables the state items for an unnumbered wire <sub>`wireMenuItems`</sub>

### chatCard

- starts minimized so that it does not cover the title block <sub>`floating agent card`</sub>
- stays open after the user opened it <sub>`floating agent card`</sub>

### chatComposer

- tokens are added up across the turns of a conversation <sub>`sumUsage`</sub>
- Copilot's premium requests are counted separately from tokens, as a fraction <sub>`sumUsage`</sub>
- a conversation with no usage yet counts as zero <sub>`sumUsage`</sub>
- sends on Cmd+Enter <sub>`isSendShortcut (チャット入力の送信キー)`</sub>
- sends on Ctrl+Enter <sub>`isSendShortcut (チャット入力の送信キー)`</sub>
- does not send on a plain Enter, which stays a line break <sub>`isSendShortcut (チャット入力の送信キー)`</sub>
- does not send on Shift+Enter <sub>`isSendShortcut (チャット入力の送信キー)`</sub>
- does not send while an IME composition is in progress, even with Cmd or Ctrl <sub>`isSendShortcut (チャット入力の送信キー)`</sub>
- does not send when the Enter is reported as keyCode 229 by the IME <sub>`isSendShortcut (チャット入力の送信キー)`</sub>
- does not send on keys other than Enter <sub>`isSendShortcut (チャット入力の送信キー)`</sub>

### Unsaved guard when closing or reloading

- answering no to the discard confirmation keeps the window open <sub>`close guard: アプリ (Tauri)`</sub>
- answering yes to the discard confirmation lets the window close <sub>`close guard: アプリ (Tauri)`</sub>
- with nothing unsaved the window closes without asking <sub>`close guard: アプリ (Tauri)`</sub>
- detaching the guard stops it from intercepting close requests <sub>`close guard: アプリ (Tauri)`</sub>
- in a plain browser the leave confirmation appears only when something is unsaved <sub>`close guard: ブラウザ検証`</sub>
- detaching the guard removes the browser leave confirmation <sub>`close guard: ブラウザ検証`</sub>

### deviceRemoval

- asks first, naming the designator, the number of elements and that it can be undone <sub>`removing a device from the device navigator`</sub>
- removes the device when the question is confirmed <sub>`removing a device from the device navigator`</sub>
- logs the designator and the number of removed elements after a removal <sub>`removing a device from the device navigator`</sub>
- removes nothing when the question is cancelled <sub>`removing a device from the device navigator`</sub>

### drawingContext

- with no selection the context covers the whole sheet <sub>`drawingContextTag`</sub>
- with no sheet the string stays well-formed <sub>`drawingContextTag`</sub>
- a selection lists reference designators (falling back to entity kinds) <sub>`drawingContextTag`</sub>
- selections beyond 10 items collapse into +N more <sub>`drawingContextTag`</sub>
- selection ids absent from the active sheet are ignored <sub>`drawingContextTag`</sub>
- an empty draft receives the context as-is <sub>`appendContextTag`</sub>
- an existing draft is separated by a newline (without doubling) <sub>`appendContextTag`</sub>

### errorText

- says the file may have been moved or deleted when it is missing <sub>`error sentences`</sub>
- suggests another location when the destination folder is missing <sub>`error sentences`</sub>
- suggests another location when writing is not permitted <sub>`error sentences`</sub>
- treats a read-only file as missing write permission <sub>`error sentences`</sub>
- explains that nothing was saved because another drawing replaced this one <sub>`error sentences`</sub>
- suggests the project extension when saving under a KiCad or DXF name <sub>`error sentences`</sub>
- suggests checking the access rights when reading is not permitted <sub>`error sentences`</sub>
- reports a full disk and does not mistake it for a missing file <sub>`error sentences`</sub>
- suggests closing the other app when the file is in use <sub>`error sentences`</sub>
- suggests updating the app for a file from a newer version <sub>`error sentences`</sub>
- says a file with missing wire numbers cannot be read <sub>`error sentences`</sub>
- says the content cannot be read for a broken or unsupported file <sub>`error sentences`</sub>
- falls back to a general sentence without the internal text <sub>`error sentences`</sub>
- keeps the explanation of an input mistake inside a dialog <sub>`error sentences`</sub>
- hides other internal text inside a dialog as well <sub>`error sentences`</sub>
- shows a general sentence instead of the raw error when the failed operation is unknown <sub>`settings dialog error`</sub>
- asks for the API key when it is empty <sub>`settings dialog error`</sub>
- shows nothing without an error <sub>`settings dialog error`</sub>

### File menu (new / open / save / save as)

- save overwrites the current file without showing a dialog <sub>`file menu: 保存`</sub>
- save asks for a path when the project has none yet <sub>`file menu: 保存`</sub>
- the close confirmation asks the app for the latest state <sub>`file menu: 保存`</sub>
- save-as names the drawing it was started for, even if another one replaces it while the dialog is open <sub>`file menu: 保存`</sub>
- asks again when the app has edits, not yet shown in the window, made after Don't save was chosen <sub>`file menu: 保存`</sub>
- cancelling the save dialog writes nothing <sub>`file menu: 保存`</sub>
- save-as defaults to the currently open file's path <sub>`file menu: 保存`</sub>
- a failed overwrite logs the path it tried and the drawing stays unsaved <sub>`file menu: 保存`</sub>
- a failed save is logged and the save target stays unchanged <sub>`file menu: 保存`</sub>
- new creates an untitled project with no save target <sub>`file menu: 新規と開く`</sub>
- new asks before discarding unsaved changes, and cancel keeps the drawing <sub>`file menu: 新規と開く`</sub>
- a failed new-project is logged and the drawing stays <sub>`file menu: 新規と開く`</sub>
- new and open skip the confirmation when nothing is unsaved <sub>`file menu: 新規と開く`</sub>
- open loads the chosen .mdkproj and makes it the save target <sub>`file menu: 新規と開く`</sub>
- cancelling the open dialog loads nothing <sub>`file menu: 新規と開く`</sub>
- open asks before discarding unsaved changes; cancel shows no file dialog <sub>`file menu: 新規と開く`</sub>
- choosing a .kicad_sch imports it as a KiCad schematic and logs the counts <sub>`file menu: 新規と開く`</sub>
- lists an import as one summary row plus one warning row per kind of problem <sub>`file menu: 新規と開く`</sub>
- choosing a .dxf imports it as a DXF drawing and logs the counts and warnings <sub>`file menu: 新規と開く`</sub>
- the import buttons open the dialog with that format's filter only and confirm unsaved changes first <sub>`file menu: 新規と開く`</sub>
- shows the conversion list after opening an older drawing and keeps it in the message list <sub>`file menu: 新規と開く`</sub>
- only shows a notice when the conversion has nothing to list <sub>`file menu: 新規と開く`</sub>
- a recent file opens without a dialog <sub>`file menu: 新規と開く`</sub>
- a recent file that no longer exists is dropped from the list with the reason logged <sub>`file menu: 新規と開く`</sub>
- a recent file that failed for a temporary reason stays in the list <sub>`file menu: 新規と開く`</sub>
- only a missing-file failure is recognised as the file being gone <sub>`fileActions helpers`</sub>
- a full disk or a disconnected drive is not taken for a missing file <sub>`fileActions helpers`</sub>
- exporting DXF asks for a path defaulting to <sheet>.dxf and writes the active sheet <sub>`file menu: シートの書き出し`</sub>
- exporting KiCad defaults to <sheet>.kicad_sch, and SVG/PDF keep their extension filters <sub>`file menu: シートの書き出し`</sub>
- cancelling the save dialog exports nothing <sub>`file menu: シートの書き出し`</sub>
- without an open sheet the export logs a hint and shows no dialog <sub>`file menu: シートの書き出し`</sub>
- a failed export is logged with its reason <sub>`file menu: シートの書き出し`</sub>
- a DXF or KiCad export logs what it wrote per kind and what it could not write <sub>`file menu: シートの書き出し`</sub>
- lists what an export could not write once, as warning rows <sub>`file menu: シートの書き出し`</sub>
- an export that could not write everything shows what was left out in a warning toast <sub>`file menu: シートの書き出し`</sub>
- an export that wrote everything shows no toast <sub>`file menu: シートの書き出し`</sub>
- a DXF import with no wire layer logs the candidate layers and remembers them <sub>`file menu: DXFの配線レイヤ`</sub>
- re-importing with a chosen wire layer reads the same file with only that layer as wires <sub>`file menu: DXFの配線レイヤ`</sub>
- re-importing does nothing when no DXF import is remembered <sub>`file menu: DXFの配線レイヤ`</sub>
- names the open file in the confirmation <sub>`file menu: 未保存の変更の確認`</sub>
- Save writes the file and then continues <sub>`file menu: 未保存の変更の確認`</sub>
- a failed save aborts the pending operation <sub>`file menu: 未保存の変更の確認`</sub>
- cancelling the save location aborts the pending operation <sub>`file menu: 未保存の変更の確認`</sub>
- Don't save continues without writing the file <sub>`file menu: 未保存の変更の確認`</sub>
- Cancel neither saves nor continues <sub>`file menu: 未保存の変更の確認`</sub>
- asks again when an edit arrives while the file is being saved <sub>`file menu: 未保存の変更の確認`</sub>
- cancelling the second confirmation aborts the pending operation <sub>`file menu: 未保存の変更の確認`</sub>
- does not ask twice when nothing changed while the file was being chosen <sub>`file menu: 未保存の変更の確認`</sub>
- asks again before loading when an edit arrives while the file is being chosen <sub>`file menu: 未保存の変更の確認`</sub>
- a failed save raises an error toast that offers Save As <sub>`file menu: 失敗のトースト`</sub>
- keeps the internal error text out of the toast and in the log <sub>`file menu: 失敗のトースト`</sub>
- a failed open raises an error toast <sub>`file menu: 失敗のトースト`</sub>
- an import shows the imported counts in a toast <sub>`file menu: 失敗のトースト`</sub>
- an import that skipped something shows what was skipped in a warning toast <sub>`file menu: 失敗のトースト`</sub>
- lists the first three skipped kinds and counts the rest <sub>`file menu: 失敗のトースト`</sub>
- a failed BOM export raises an error toast <sub>`file menu: 失敗のトースト`</sub>

### logText

- drops the leading command-line style word <sub>`status messages`</sub>
- keeps a message that only starts with capital letters <sub>`status messages`</sub>

### Native dialogs (confirm / notice / file picker)

- a confirmation goes through the plugin's ask as a warning and yes means true <sub>`native dialogs: Tauriのdialogプラグイン`</sub>
- choosing no in a confirmation returns false <sub>`native dialogs: Tauriのdialogプラグイン`</sub>
- the confirmation title and kind can be overridden by the caller <sub>`native dialogs: Tauriのdialogプラグイン`</sub>
- a notice goes through the plugin's message dialog <sub>`native dialogs: Tauriのdialogプラグイン`</sub>
- a save target is chosen with the plugin's save dialog, given a default name and filters <sub>`native dialogs: Tauriのdialogプラグイン`</sub>
- a file to open is chosen with a single-selection dialog <sub>`native dialogs: Tauriのdialogプラグイン`</sub>
- cancelling the open dialog yields null, and so does a multi-selection result <sub>`native dialogs: Tauriのdialogプラグイン`</sub>
- in a plain browser a confirmation uses window.confirm <sub>`native dialogs: Tauri外 (ブラウザ検証) のフォールバック`</sub>
- in a plain browser a notice uses window.alert <sub>`native dialogs: Tauri外 (ブラウザ検証) のフォールバック`</sub>
- without a native file dialog the save target is typed in, defaulting to the file name <sub>`native dialogs: Tauri外 (ブラウザ検証) のフォールバック`</sub>
- the path to open is typed in too, and cancelling yields null <sub>`native dialogs: Tauri外 (ブラウザ検証) のフォールバック`</sub>
- a host without dialogs answers no and null instead of throwing <sub>`native dialogs: Tauri外 (ブラウザ検証) のフォールバック`</sub>

### panelWidth

- does not get narrower than 200px <sub>`left panel width`</sub>
- does not get wider than 480px <sub>`left panel width`</sub>
- uses 260px for a width that is not a number <sub>`left panel width`</sub>
- starts open at 260px when nothing is saved <sub>`left panel width`</sub>
- restores the saved width and collapsed state <sub>`left panel width`</sub>
- falls back to the default when the saved value is broken <sub>`left panel width`</sub>
- clamps a saved width that is out of range <sub>`left panel width`</sub>
- opens when the user asks for the tab that is already selected <sub>`opening a collapsed left panel`</sub>
- opens when the user opens the agent <sub>`opening a collapsed left panel`</sub>
- stays collapsed, and stays saved as collapsed, when the sheet changes <sub>`opening a collapsed left panel`</sub>

### partModelRow

- reads the part when it is shown and when the part number changes <sub>`when the 3D model row is read again`</sub>
- reads the part again when the window gets the focus <sub>`when the 3D model row is read again`</sub>
- reads the part again after the agent changed the parts database <sub>`when the 3D model row is read again`</sub>
- stops reading once the row is gone <sub>`when the 3D model row is read again`</sub>

### popover

- opens at the bottom left of the button <sub>`position of a popup fixed to the screen`</sub>
- moves left so that it does not leave the right edge of the screen <sub>`position of a popup fixed to the screen`</sub>
- stays inside the left edge when the button is partly scrolled out <sub>`position of a popup fixed to the screen`</sub>
- opens at the pointer when it fits <sub>`position of a menu opened at the pointer`</sub>
- moves inside near the right and bottom edges <sub>`position of a menu opened at the pointer`</sub>
- stays at the top left when the screen is smaller than the menu <sub>`position of a menu opened at the pointer`</sub>
- closes on Esc <sub>`closing a popup`</sub>
- leaves Esc to a menu opened on top and closes on the next one <sub>`closing a popup`</sub>
- closes only the popup when it was opened inside a dialog <sub>`closing a popup`</sub>
- closes a popup fixed to the screen when the window is resized <sub>`closing a popup`</sub>
- keeps a popup that moves with its button open when the window is resized <sub>`closing a popup`</sub>

### settingsFailure

- suggests opening the settings again when they cannot be loaded <sub>`sentence for a failed settings operation`</sub>
- suggests trying again, not another location, when the settings cannot be saved <sub>`sentence for a failed settings operation`</sub>
- names the OS keychain when the API key cannot be saved <sub>`sentence for a failed settings operation`</sub>
- names the OS keychain when the API key cannot be removed <sub>`sentence for a failed settings operation`</sub>
- suggests opening the settings again when the provider status cannot be read <sub>`sentence for a failed settings operation`</sub>
- keeps the load failure when the provider status is read successfully afterwards <sub>`sentence for a failed settings operation`</sub>
- shows no error once the settings are saved after a failure <sub>`sentence for a failed settings operation`</sub>

### severityFilter

- shows every finding when nothing is filtered out <sub>`severity filter`</sub>
- hides only the findings of the chosen severities <sub>`severity filter`</sub>
- reports how many findings the filter hides <sub>`severity filter`</sub>
- hides a finding of unknown severity together with info <sub>`severity filter`</sub>
- shows the findings again when the same severity is toggled twice <sub>`severity filter`</sub>
- clears the filter when a new run produces results <sub>`severity filter`</sub>
- hides only the unjudged findings when not evaluated is filtered out <sub>`severity filter`</sub>

### sheetDrag

- moves the sheet to the marked position when released <sub>`dragging a sheet`</sub>
- moves nothing after Esc <sub>`dragging a sheet`</sub>
- treats a movement under 4 px as a click <sub>`dragging a sheet`</sub>
- cancels when the button was released outside the window <sub>`dragging a sheet`</sub>

### terminalCheck

- logs the result when the check finishes <sub>`terminal block check log`</sub>
- logs the error when the check fails <sub>`terminal block check log`</sub>
- says why there is no result when the drawing changed during the check <sub>`terminal block check log`</sub>
- logs only the last of two checks, and nothing after closing <sub>`terminal block check log`</sub>

### Tidy metrics (crossings / overlaps / grid)

- offers three tidy modes: layout, wiring and labels <sub>`tidyPrompt`</sub>
- the layout prompt asks for the 2.5mm grid, no overlapping symbols and aligned rows <sub>`tidyPrompt`</sub>
- the wiring prompt asks to cut crossings, keep right angles and drop needless bends <sub>`tidyPrompt`</sub>
- the label prompt only moves labels and forbids deleting or rewriting them <sub>`tidyPrompt`</sub>
- no tidy mode is allowed to change the connections of the circuit <sub>`tidyPrompt`</sub>
- every tidy prompt asks to measure with get_tidy_metrics before and after editing <sub>`tidyPrompt`</sub>
- every tidy prompt stops when the numbers stop improving, and after three rounds at most <sub>`tidyPrompt`</sub>
- every tidy prompt requires before/after numbers in the final answer <sub>`tidyPrompt`</sub>
- with no selection the tidy covers the whole sheet <sub>`tidyPrompt`</sub>
- with a selection the tidy lists the selected entity ids and forbids touching anything else <sub>`tidyPrompt`</sub>
- ids that are not on the active sheet fall back to tidying the whole sheet <sub>`tidyPrompt`</sub>
- stays well-formed when there is no sheet at all <sub>`tidyPrompt`</sub>
- runs one tidy as exactly one chat turn <sub>`runTidy`</sub>
- opens the agent tab so the user can watch the tidy run <sub>`runTidy`</sub>
- sends the selected entity ids when a selection is active <sub>`runTidy`</sub>
- does not start a tidy while the open conversation is still answering <sub>`runTidy`</sub>

### i18n

- starts in English on an English system and falls back to English <sub>`i18n`</sub>
- writes shortcuts as Cmd+key in every catalog so they can follow the platform <sub>`i18n`</sub>
- uses no em dash in any catalog <sub>`i18n`</sub>
- uses no symbol in place of a word in any catalog <sub>`i18n`</sub>
- shows no internal identifier in any catalog <sub>`i18n`</sub>
- uses the glossary words in Japanese <sub>`i18n`</sub>
- says 検証 rather than チェック except for the terminal block check <sub>`i18n`</sub>
- writes the update explanations in polite Japanese <sub>`i18n`</sub>
- labels the template buttons as opening a folder <sub>`i18n`</sub>
- shows the pin pitch and size step of the edited block <sub>`i18n`</sub>
- follows the system language while no language has been chosen <sub>`i18n`</sub>
- prefers the chosen language over the system language <sub>`i18n`</sub>
- shows English for an unsupported language setting <sub>`i18n`</sub>
- ships English, Japanese, Chinese, Spanish, French and German catalogs <sub>`i18n`</sub>
- keeps every catalog key-identical to the English one <sub>`i18n`</sub>
- rejects a key defined twice at the same level of a catalog <sub>`i18n`</sub>
- has a text for every message a screen names <sub>`i18n`</sub>
- rejects empty strings in any catalog <sub>`i18n`</sub>
- compiles every message in every catalog <sub>`i18n`</sub>
- keeps the same named placeholders as English in every translation <sub>`i18n`</sub>
- keeps the same number of plural forms as English in every translation <sub>`i18n`</sub>
- names every connector kind in every locale <sub>`i18n`</sub>
- shows each language name as its own endonym <sub>`i18n`</sub>
- resolves language tags leniently and falls back to English for unknown values <sub>`i18n`</sub>

### platform

- shows shortcuts with Cmd on macOS <sub>`shortcut labels`</sub>
- shows the same shortcuts with Ctrl on Windows and Linux <sub>`shortcut labels`</sub>
- converts every shortcut in one message <sub>`shortcut labels`</sub>
- leaves text without shortcuts unchanged <sub>`shortcut labels`</sub>
- treats macOS and iPad as Cmd platforms and Windows and Linux as Ctrl platforms <sub>`host environment`</sub>
- reads the system languages in order of preference <sub>`host environment`</sub>
- is fixed to macOS and English while tests run <sub>`host environment`</sub>
- starts in Japanese on a Japanese system <sub>`system language`</sub>
- matches on the language part of a regional tag <sub>`system language`</sub>
- falls through to the next preferred language that is supported <sub>`system language`</sub>
- starts in English when no system language is supported <sub>`system language`</sub>

### chat

- text deltas append to the in-progress message of a known conversation <sub>`chat store: applyAgentEvent`</sub>
- turn_completed stops streaming and finalizes the token usage <sub>`chat store: applyAgentEvent`</sub>
- when no deltas arrived, the body is filled from turn_completed's result <sub>`chat store: applyAgentEvent`</sub>
- tool calls become chips, resolved to success/failure by id <sub>`chat store: applyAgentEvent`</sub>
- builds the reply as blocks in the order they happened, joining runs of one kind and timing the thinking <sub>`chat store: applyAgentEvent`</sub>
- messages loaded from the conversation list keep their blocks and tool results, dropping block kinds it does not know <sub>`chat store: applyAgentEvent`</sub>
- duplicate tool starts with the same id are ignored <sub>`chat store: applyAgentEvent`</sub>
- signals a change of the parts database when the agent registers or deletes a part <sub>`chat store: applyAgentEvent`</sub>
- tool completions without an id match the running chip of the same name <sub>`chat store: applyAgentEvent`</sub>
- an error event marks the message and stops streaming <sub>`chat store: applyAgentEvent`</sub>
- turn_applied records the revision range and marks the turn applied <sub>`chat store: applyAgentEvent`</sub>
- turn_applied carries the stable turn id used to address the undo <sub>`chat store: applyAgentEvent`</sub>
- an undo depth on turn_applied records the exact edit count <sub>`chat store: applyAgentEvent`</sub>
- folding events advances the conversation's updated_at (newest-first history) <sub>`chat store: applyAgentEvent`</sub>
- a delta after completion starts a new turn <sub>`chat store: applyAgentEvent`</sub>
- multiple conversations fold independently; streaming reflects only the open conversation <sub>`chat store: applyAgentEvent`</sub>
- an unknown conversation id refetches the list instead of creating a ghost <sub>`chat store: applyAgentEvent`</sub>
- while our own turn is running, unknown-conversation events do not trigger a refetch <sub>`chat store: applyAgentEvent`</sub>
- turn_completed/error for a conversation with no running turn is dropped <sub>`chat store: applyAgentEvent`</sub>
- a failed first send shows the reason in the chat right away <sub>`chat store: アクション`</sub>
- passes attachments to the backend and shows their names on the message <sub>`chat store: アクション`</sub>
- reads attachment information back from saved conversations <sub>`chat store: アクション`</sub>
- send passes the sheet on screen to the backend as the sheet the agent works on <sub>`chat store: アクション`</sub>
- send creates a conversation and adopts the server-assigned id <sub>`chat store: アクション`</sub>
- events arriving before send resolves still land in the same conversation <sub>`chat store: アクション`</sub>
- empty prompts and sends during streaming are ignored <sub>`chat store: アクション`</sub>
- an interrupting send cancels the running turn and then sends the new prompt to the same conversation <sub>`chat store: アクション`</sub>
- an interrupting send behaves like a normal send when nothing is running <sub>`chat store: アクション`</sub>
- an interrupting send is refused while the first send is still waiting for its conversation id <sub>`chat store: アクション`</sub>
- an empty interrupting send is ignored and leaves the running turn alone <sub>`chat store: アクション`</sub>
- a failed send marks the message with the error and stops streaming <sub>`chat store: アクション`</sub>
- after a failed first send, retrying sends as new without leaking the local id <sub>`chat store: アクション`</sub>
- cancel stops only the target conversation, leaving others streaming <sub>`chat store: アクション`</sub>
- cancel on a not-yet-assigned (local-) conversation skips the API and cleans up locally <sub>`chat store: アクション`</sub>
- a cancel issued before id assignment is sent to the server once the id arrives <sub>`chat store: アクション`</sub>
- events that arrive late from a cancelled turn are discarded <sub>`chat store: アクション`</sub>
- events of a new turn started after a cancel (higher sequence number) still apply <sub>`chat store: アクション`</sub>
- events without a sequence number (older server) are kept even after a cancel <sub>`chat store: アクション`</sub>
- streaming stops even if the cancel API fails <sub>`chat store: アクション`</sub>
- cancel with no conversation does nothing and never crashes <sub>`chat store: アクション`</sub>
- undoTurn calls the API with the stable turn id and withdraws the applied badge <sub>`chat store: アクション`</sub>
- undoTurn never calls the API for a turn id the conversation does not have <sub>`chat store: アクション`</sub>
- a server-rejected undoTurn propagates the error and keeps the applied badge <sub>`chat store: アクション`</sub>
- undoTurn never calls the API for a not-yet-assigned (local-) conversation <sub>`chat store: アクション`</sub>
- loadConversations normalizes the Rust representation into the display model <sub>`chat store: アクション`</sub>
- normalizeConversation treats unfinished tools as running <sub>`chat store: アクション`</sub>
- normalizeConversation carries updated_at through unchanged <sub>`chat store: アクション`</sub>
- concurrent subscribe calls result in a single subscription <sub>`chat store: アクション`</sub>
- unsubscribing before the subscription resolves still closes it cleanly <sub>`chat store: アクション`</sub>
- after a failed subscription, the next subscribe re-establishes it <sub>`chat store: アクション`</sub>
- newConversation does not disturb a pending local id <sub>`chat store: アクション`</sub>
- setModel / setPanel / newConversation update their state <sub>`chat store: アクション`</sub>
- the MCP tool-name prefix is stripped for display <sub>`summarizeToolUse`</sub>
- the same tool shows the same name whichever provider called it <sub>`summarizeToolUse`</sub>
- place_symbol calls summarize as symbol, reference and position <sub>`summarizeToolUse`</sub>
- draw_wire calls summarize as color, gauge and point count <sub>`summarizeToolUse`</sub>
- update_entity and execute_commands summarize by command content <sub>`summarizeToolUse`</sub>
- read and export tools get appropriate summaries <sub>`summarizeToolUse`</sub>
- tools without a summary show the tool name only <sub>`summarizeToolUse`</sub>
- the conversation title is the first 40 chars of the first user message <sub>`会話履歴ポップアップの表示ヘルパー`</sub>
- without any user message the title is '(empty conversation)' <sub>`会話履歴ポップアップの表示ヘルパー`</sub>
- relative time renders as just now / N min / N h / yesterday / M-D <sub>`会話履歴ポップアップの表示ヘルパー`</sub>
- unknown timestamps (legacy updated_at=0) show no relative time <sub>`会話履歴ポップアップの表示ヘルパー`</sub>
- the meta line joins time, message count and applied rev with a middle dot <sub>`会話履歴ポップアップの表示ヘルパー`</sub>
- conversations sort newest-first (unknown times last, in insertion order) <sub>`会話履歴ポップアップの表示ヘルパー`</sub>
- gives each conversation a stable overlay color in the order the conversations started <sub>`chat store: 並列エージェント`</sub>
- allows sending in the open conversation while another conversation is still answering <sub>`chat store: 並列エージェント`</sub>
- does not send again while the open conversation is still answering <sub>`chat store: 並列エージェント`</sub>
- keeps conversations that are still answering marked as running across a history reload <sub>`chat store: 並列エージェント`</sub>
- drops a conversation from the running list once its turn ends <sub>`chat store: 並列エージェント`</sub>
- removes a conversation from the list after the server deleted it <sub>`chat store: deleting conversations`</sub>
- shows the next newest conversation after deleting the shown one <sub>`chat store: deleting conversations`</sub>
- keeps the shown conversation when another one is deleted <sub>`chat store: deleting conversations`</sub>
- keeps the colours of the remaining conversations <sub>`chat store: deleting conversations`</sub>
- does not delete a conversation that is answering <sub>`chat store: deleting conversations`</sub>
- removes what the server deleted when deleting all, keeping the answering one <sub>`chat store: deleting conversations`</sub>
- deletes a conversation that only exists in the app without asking the server <sub>`chat store: deleting conversations`</sub>
- drops late events of a deleted conversation without recreating it <sub>`chat store: deleting conversations`</sub>
- does not bring a conversation back from a list requested before the delete <sub>`chat store: deleting conversations`</sub>
- keeps the conversation and shows an error toast when the delete fails <sub>`chat store: deleting conversations`</sub>
- keeps the original text of an unknown delete failure for the message list <sub>`chat store: deleting conversations`</sub>
- says that an answering conversation cannot be deleted when it starts answering during the confirmation <sub>`chat store: deleting conversations`</sub>
- deletes nothing when the confirmation is closed <sub>`chat store: deleting conversations`</sub>
- moves the undo button to the previous turn after a normal undo, and back after a redo <sub>`chat store: turns whose edits are in the drawing`</sub>
- reloads the conversation when a turn started elsewhere finishes, instead of marking the previous turn <sub>`chat store: turns whose edits are in the drawing`</sub>
- skips a turn that has no edits of its own even if it changed the undo depth <sub>`chat store: turns whose edits are in the drawing`</sub>
- falls back to the undo depth when the server does not send the count <sub>`chat store: turns whose edits are in the drawing`</sub>
- offers a turn again when its undo is taken back in the drawing <sub>`chat store: turns whose edits are in the drawing`</sub>
- asks one at a time while the drawing keeps changing, ends on the last state, and never reloads the conversations <sub>`chat store: turns whose edits are in the drawing`</sub>
- ignores an answer that was asked for before the turn was undone <sub>`chat store: turns whose edits are in the drawing`</sub>
- keeps the button of a finished turn when an older answer arrives late <sub>`chat store: turns whose edits are in the drawing`</sub>
- reads the counts again when the drawing changed while the conversations were loading <sub>`chat store: turns whose edits are in the drawing`</sub>
- asks nothing without conversations or after the chat was closed <sub>`chat store: turns whose edits are in the drawing`</sub>
- keeps the current state when the counts cannot be read, and tries again on the next change <sub>`chat store: turns whose edits are in the drawing`</sub>
- undoes the turn that shows the button <sub>`chat store: turns whose edits are in the drawing`</sub>
- does not undo another turn when the button moved right after the click <sub>`chat store: turns whose edits are in the drawing`</sub>

### chatAttachments

- accepts images, PDFs, Excel workbooks and CSV files only, judging the kind by extension too <sub>`pending chat attachments`</sub>
- trusts a known extension over the type the browser reports, since Windows labels CSV files as Excel <sub>`pending chat attachments`</sub>
- lets spreadsheets go to OpenAI-compatible models, which cannot read PDFs, because they are sent as text <sub>`pending chat attachments`</sub>
- marks files over 20 MB as too large and shows sizes in MB or KB <sub>`pending chat attachments`</sub>
- keeps pasted or browser files as base64 and turns them into outgoing attachments <sub>`pending chat attachments`</sub>
- names pasted images in order since the clipboard has no file name <sub>`pending chat attachments`</sub>
- keeps picked or dropped files as paths with the preview from Rust <sub>`pending chat attachments`</sub>
- blocks the sixth attachment and unblocks it once one is removed <sub>`pending chat attachments`</sub>
- blocks a PDF for an OpenAI-compatible model but not for other providers <sub>`pending chat attachments`</sub>
- leaves attachments with a problem out of what is sent <sub>`pending chat attachments`</sub>
- takes only images from a paste and reacts only to drags that carry files <sub>`pending chat attachments`</sub>

### connections

- lists the connections of the net of the wire and selects the one of the wire <sub>`connection editing store`</sub>
- sends nothing when nothing changed <sub>`connection editing store`</sub>
- records only the changed connections in one command, without the proposed values <sub>`connection editing store`</sub>
- records the From treatment on the key's b end when the connection is shown swapped <sub>`connection editing store`</sub>
- removes an emptied length and keeps the rest of the record <sub>`connection editing store`</sub>
- asks to remove a length that was only on the wire <sub>`connection editing store`</sub>
- cannot apply a length or stripping length that is not above zero <sub>`connection editing store`</sub>
- sends both kinds of change as one batch <sub>`connection editing store`</sub>
- shows the data without a connection and deletes it with one command <sub>`connection editing store`</sub>
- previews a moved terminal and sends the order on apply <sub>`connection order in the store`</sub>
- keeps the input of a connection across a move and records it after the order <sub>`connection order in the store`</sub>
- sends no order when the terminals are moved back <sub>`connection order in the store`</sub>
- does not move beyond the ends or in a net of two terminals <sub>`connection order in the store`</sub>
- cannot apply a refused order <sub>`connection order in the store`</sub>
- removes a stored order after returning to the drawing order <sub>`connection order in the store`</sub>
- adds up moves made before the answer arrives <sub>`connection order in the store`</sub>
- shows the previous order again when the question fails <sub>`connection order in the store`</sub>
- removes a stale order opened from the check result without any wire <sub>`connection order in the store`</sub>
- opens nothing when the reported order is gone <sub>`connection order in the store`</sub>
- confirms the shown order when the stored order is stale <sub>`connection order in the store`</sub>

### devices

- opening the tab loads the tree and knows how many devices there are <sub>`デバイスツリーの読み込み`</sub>
- the tree is not reloaded while the drawing has not changed <sub>`デバイスツリーの読み込み`</sub>
- the tree is reloaded once the drawing has changed <sub>`デバイスツリーの読み込み`</sub>
- collapsing a device hides its functions and expanding brings them back <sub>`折りたたみと選択`</sub>
- a picked row stays selected <sub>`折りたたみと選択`</sub>
- deletes a device on two sheets in one undo step <sub>`デバイスの削除`</sub>
- does not move the selection to the next row when a contact leaves the device <sub>`デバイスの削除`</sub>
- keeps the selected row when deleting the device fails <sub>`デバイスの削除`</sub>
- a terminal block whose one symbol carries several functions is deleted only once <sub>`デバイスの削除`</sub>
- deleting the selected device clears the selection and reloads the tree <sub>`デバイスの削除`</sub>
- keeps the tree of the newer drawing when an older answer arrives later <sub>`ツリーの応答が前後して届く場合`</sub>

### document

- recomputes the sheet annotations only when the document changes <sub>`document store`</sub>
- entity_upserted / entity_removed patches update the mirrored sheet <sub>`document store`</sub>
- project_replaced swaps the whole mirrored project <sub>`document store`</sub>
- sheet add/remove patches keep sheet order <sub>`document store`</sub>
- a sheet_moved patch reorders the sheets and keeps the active sheet and selection <sub>`document store`</sub>
- sheet-meta patches never touch the entities <sub>`document store`</sub>
- sheet-meta patches drop the settings that are no longer set <sub>`document store`</sub>
- patches with an older revision are discarded (duplicate delivery is safe) <sub>`document store`</sub>
- a mech_links_replaced patch replaces the FreeCAD link list <sub>`document store`</sub>
- connection data and termination rule patches replace the lists of the mirror <sub>`document store`</sub>
- device patches update the device table of the mirror <sub>`document store`</sub>
- frame_template_changed patches update the mirror both ways (switch and undo) <sub>`document store`</sub>
- text_font_changed patches update the mirror both ways (switch and undo) <sub>`document store`</sub>
- loads the frame template catalogue on bootstrap <sub>`document store: 図枠テンプレートの解決`</sub>
- uses the active sheet's own frame template before the project's <sub>`document store: 図枠テンプレートの解決`</sub>
- still opens the drawing when the frame template catalogue cannot be read <sub>`document store: 図枠テンプレートの解決`</sub>
- warns with a toast when the frame template catalogue cannot be read <sub>`document store: 図枠テンプレートの解決`</sub>
- shows no toast when the frame template catalogue loads <sub>`document store: 図枠テンプレートの解決`</sub>
- reports a failed symbol reload with a toast and keeps the current list <sub>`document store: 図枠テンプレートの解決`</sub>
- keeps the original error of a failed list for the message list <sub>`document store: 図枠テンプレートの解決`</sub>
- replaces the symbol list without a toast when the reload succeeds <sub>`document store: 図枠テンプレートの解決`</sub>
- resolves the frame template the project has chosen <sub>`document store: 図枠テンプレートの解決`</sub>
- falls back to the bundled JIS A3 frame when the project names none <sub>`document store: 図枠テンプレートの解決`</sub>
- falls back to JIS A3 for a frame id this installation does not know <sub>`document store: 図枠テンプレートの解決`</sub>
- swaps the frame handed to the canvas as soon as the project's frame changes <sub>`document store: 図枠テンプレートの解決`</sub>
- binds the title block against the project, so each sheet knows its own number out of the total <sub>`document store: 図枠テンプレートの解決`</sub>
- has no frame options at all when the project holds no sheet <sub>`document store: 図枠テンプレートの解決`</sub>
- reloads the whole drawing when a change notice was skipped, so the screen matches the real drawing <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- reloads again when a newer change arrives while the first reload is still on its way <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- does not reload the drawing while change notices arrive in order <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- does not reload after a notice that replaces the whole drawing, even when its number jumps <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- keeps showing the same sheet after a reload when it still exists, and drops vanished items from the selection <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- does not apply an older notice on top of the reloaded drawing <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- enables undo after an edit made by the AI or an outside tool arrives <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- closes the wire part table when the project is replaced from outside <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- disables redo after an outside edit clears the redo history <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- follows an undo made by an outside tool <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- does not ask for the history again when a notice it already applied arrives twice <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- keeps the newest history state when an older answer arrives late <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- keeps the state of the user's own edit when an earlier history answer arrives late <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- keeps the current undo state when the history cannot be read <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- takes whether undo and redo are possible from the drawing's own history after an undo <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- tells the user when older edits can no longer be undone and updates the buttons <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- tells the user when a redo fails without showing the internal reason <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- sends several commands as one edit, so one undo takes all of them back <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- sends nothing when the list of commands is empty <sub>`document store: 版番号の抜けと履歴の状態`</sub>
- applies the changes of the wire number table <sub>`useDocumentStore wire number table`</sub>

### electricalSettings

- opens with the defaults from the core and nothing to apply <sub>`electrical settings dialog store`</sub>
- sends one command and closes on apply <sub>`electrical settings dialog store`</sub>
- rejects values out of range and empty fields <sub>`electrical settings dialog store`</sub>
- accepts the values at the edge of the range <sub>`electrical settings dialog store`</sub>
- restores the defaults in the draft only <sub>`electrical settings dialog store`</sub>
- notices a change made elsewhere and replaces it on apply <sub>`electrical settings dialog store`</sub>
- does not open when the reference values cannot be read <sub>`electrical settings dialog store`</sub>
- stays open with the reason when applying fails <sub>`electrical settings dialog store`</sub>
- cannot be cancelled while the settings are being applied <sub>`electrical settings dialog store`</sub>
- makes earlier verification and simulation results out of date <sub>`electrical settings dialog store`</sub>

### frameTemplates

- opens with the bundled and user frames listed and the project's current frame selected <sub>`frame template dialog store`</sub>
- selects the bundled JIS A3 frame for a project that has never chosen one <sub>`frame template dialog store`</sub>
- marks each row as a bundled or a user frame <sub>`frame template dialog store`</sub>
- switches the preview and the summary line to the frame that was clicked <sub>`frame template dialog store`</sub>
- applies to this project with a single set_frame_template command <sub>`frame template dialog store`</sub>
- sends nothing when the frame that is already in use is applied again <sub>`frame template dialog store`</sub>
- moves the in-use marker to the applied frame so a second click sends nothing <sub>`frame template dialog store`</sub>
- saves the frame as the default for new projects instead of editing the drawing <sub>`frame template dialog store`</sub>
- keeps the project edit and the global default apart when both are used in one visit <sub>`frame template dialog store`</sub>
- OK applies and then closes the dialog <sub>`frame template dialog store`</sub>
- Apply keeps the dialog open so another frame can be tried <sub>`frame template dialog store`</sub>
- Cancel closes without applying anything <sub>`frame template dialog store`</sub>
- stays open and shows the reason when applying fails <sub>`frame template dialog store`</sub>
- reports unreadable frame JSON files instead of dropping the list <sub>`frame template dialog store`</sub>
- opens the user frame folder and reloads the list afterwards <sub>`frame template dialog store`</sub>
- just names the folder when it cannot be opened (browser verification mode) <sub>`frame template dialog store`</sub>

### Circuit macros

- loads the macros, the unreadable files and the user folder path <sub>`macro library listing`</sub>
- builds a category tree led by an all-macros entry, with uncategorized macros in their own group <sub>`macro library listing`</sub>
- badges every tile with its variant count, counting the default A <sub>`macro library listing`</sub>
- shows only the tiles of the selected category <sub>`macro library listing`</sub>
- filters tiles by a case-insensitive substring of the name or the id <sub>`macro library listing`</sub>
- selects a tile and resets the variant back to the default A <sub>`macro library listing`</sub>
- keeps the dialog usable and records the reason when the list cannot be read <sub>`macro library listing`</sub>
- opens the save dialog for a selection and builds a preview of it <sub>`macro save dialog`</sub>
- refuses to open the save dialog when nothing is selected <sub>`macro save dialog`</sub>
- keeps saving disabled until a name has been entered <sub>`macro save dialog`</sub>
- saves the selection with the entered name and category, then reloads the library <sub>`macro save dialog`</sub>
- leaves the dialog open with the reason when saving fails <sub>`macro save dialog`</sub>
- shows the base point derived from the selection, which the user does not edit <sub>`macro save dialog`</sub>
- lists the value field and every attribute of the selected symbols as a placeholder candidate <sub>`placeholders and value sets in the save dialog`</sub>
- groups every field that was given the same key name into one placeholder with several targets <sub>`placeholders and value sets in the save dialog`</sub>
- builds one value set per row from its name and the value of each key <sub>`placeholders and value sets in the save dialog`</sub>
- drops a value set row that has no name yet <sub>`placeholders and value sets in the save dialog`</sub>
- sends the placeholders and the value sets along with the save <sub>`placeholders and value sets in the save dialog`</sub>
- saves exactly as before when no placeholder and no value set was entered <sub>`placeholders and value sets in the save dialog`</sub>
- starts every save dialog with no placeholder keys and no value set rows <sub>`placeholders and value sets in the save dialog`</sub>
- offers no value set for a macro that defines none <sub>`choosing a value set when inserting`</sub>
- lists the value sets of the selected macro and remembers the chosen one <sub>`choosing a value set when inserting`</sub>
- clears the chosen value set when another macro is selected <sub>`choosing a value set when inserting`</sub>
- copies the selection into an in-memory macro without writing any file <sub>`unnamed clipboard macro (Cmd+C / Cmd+V)`</sub>
- does nothing on copy when nothing is selected, keeping the previous clipboard <sub>`unnamed clipboard macro (Cmd+C / Cmd+V)`</sub>
- hands the copied macro back on every paste, so it can be pasted repeatedly <sub>`unnamed clipboard macro (Cmd+C / Cmd+V)`</sub>
- pastes nothing when nothing has been copied yet <sub>`unnamed clipboard macro (Cmd+C / Cmd+V)`</sub>
- picks the first letter that is not registered as the next free variant, or none when all 26 are used <sub>`adding a variant to an existing macro from the save dialog`</sub>
- lists registered keys plus the next free key as chips, marking a selected registered key as an overwrite <sub>`adding a variant to an existing macro from the save dialog`</sub>
- suggests existing macros whose name contains what was typed <sub>`adding a variant to an existing macro from the save dialog`</sub>
- choosing an existing macro takes its name and category and selects its next free variant <sub>`adding a variant to an existing macro from the save dialog`</sub>
- saves into the existing macro by passing its id and the chosen variant key <sub>`adding a variant to an existing macro from the save dialog`</sub>
- asks before overwriting a registered variant and saves only after confirmation <sub>`adding a variant to an existing macro from the save dialog`</sub>
- saving to another variant from the overwrite prompt uses the next free key <sub>`adding a variant to an existing macro from the save dialog`</sub>
- clearing the existing macro goes back to saving a new macro with only variant A <sub>`adding a variant to an existing macro from the save dialog`</sub>

### messages

- records the time, severity and text, with info as the default severity <sub>`message list`</sub>
- lists the newest message first <sub>`message list`</sub>
- keeps the newest 200 messages <sub>`message list`</sub>
- shows tool guidance in the status bar without listing it <sub>`message list`</sub>
- filters rows by severity while the counts keep the totals <sub>`message list`</sub>
- selects one row and forgets it while the filter hides it <sub>`message list`</sub>
- counts the errors logged since the list was last opened <sub>`message list`</sub>
- does not count errors that arrive while the list is open <sub>`message list`</sub>
- clearing empties the list and the status bar text <sub>`message list`</sub>
- copies each row as time, kind and text separated by tabs <sub>`message list`</sub>
- adds one row per toast, with a success toast listed as info <sub>`toasts in the message list`</sub>
- keeps the row after the toast is closed <sub>`toasts in the message list`</sub>
- offers to show the message list on an error toast <sub>`toasts in the message list`</sub>
- adds no list action to a full error toast or to other kinds <sub>`toasts in the message list`</sub>

### nameplates

- starts the first line from the schematic description when opened on a part <sub>`銘板の挿入`</sub>
- inserts a nameplate tied to the part with one add_entity, or a standalone one <sub>`銘板の挿入`</sub>

### Parts database

- search stores the results from the parts API <sub>`parts store`</sub>
- a failed search clears the results and resets loading <sub>`parts store`</sub>

### plcIo

- counts Mitsubishi addresses in octal so X7 is followed by X10 <sub>`PLC address numbering`</sub>
- writes Siemens addresses as a byte and a bit <sub>`PLC address numbering`</sub>
- writes Allen-Bradley addresses as a word and a bit <sub>`PLC address numbering`</sub>
- starts the automatic numbering from the point the start address names <sub>`PLC address numbering`</sub>
- refuses a start address that does not match the address style of the module <sub>`PLC address numbering`</sub>
- loads the PLC modules placed in the drawing and shows the first one <sub>`PLC I/O assignment editor`</sub>
- shows one grid row per I/O point with the address it would get from the numbering <sub>`PLC I/O assignment editor`</sub>
- shows the address, the signal name and the comment of the rows already saved <sub>`PLC I/O assignment editor`</sub>
- takes the target and the wire number of each point from the drawing <sub>`PLC I/O assignment editor`</sub>
- fills every address from the start address without touching signal names <sub>`PLC I/O assignment editor`</sub>
- renumbers from the start address the user typed <sub>`PLC I/O assignment editor`</sub>
- reports an error and changes no address when the start address does not match the style <sub>`PLC I/O assignment editor`</sub>
- numbers from the first address when the start address is left empty <sub>`PLC I/O assignment editor`</sub>
- accepts the last octal digit as a start address and continues with X10 <sub>`PLC I/O assignment editor`</sub>
- saves the whole table with a single set_plc_assignments command <sub>`PLC I/O assignment editor`</sub>
- keeps the rows of the other modules untouched when saving <sub>`PLC I/O assignment editor`</sub>
- keeps the id of the rows that already exist in the table <sub>`PLC I/O assignment editor`</sub>
- sends no command when nothing was edited <sub>`PLC I/O assignment editor`</sub>
- drops the empty rows at the end while keeping a blank row in the middle <sub>`PLC I/O assignment editor`</sub>
- imports a CSV file into the table of the selected module <sub>`PLC I/O assignment editor`</sub>
- reports the error of a malformed CSV and leaves the table alone <sub>`PLC I/O assignment editor`</sub>
- refreshes the wiring columns when the drawing changes from outside the editor <sub>`PLC I/O assignment editor`</sub>
- keeps the unsaved signal names while refreshing after an outside change <sub>`PLC I/O assignment editor`</sub>
- reloads the table itself after an outside change when nothing is being edited <sub>`PLC I/O assignment editor`</sub>
- does not fetch anything while the editor is closed <sub>`PLC I/O assignment editor`</sub>
- shows an empty table when no PLC module is placed <sub>`PLC I/O assignment editor`</sub>
- throws away the draft when the editor is closed <sub>`PLC I/O assignment editor`</sub>
- defaults to a vertical bus ladder with a 10mm rung spacing <sub>`PLC I/O sheet generation settings`</sub>
- saves the settings to the project and generates the I/O sheet from them and the module spec <sub>`PLC I/O sheet generation settings`</sub>
- generates with the horizontal bus style and the share-or-split placement <sub>`PLC I/O sheet generation settings`</sub>
- starts from the settings saved with the project and does not save them again when unchanged <sub>`PLC I/O sheet generation settings`</sub>
- does not save the settings when saving with the project is unchecked <sub>`PLC I/O sheet generation settings`</sub>
- saves the pending edits before generating the sheet <sub>`PLC I/O sheet generation settings`</sub>
- falls back to the default address style when the module is not in the parts library <sub>`PLC I/O sheet generation settings`</sub>
- asks whether to save, naming the table, before closing with unsaved edits <sub>`PLC I/O editor with unsaved changes`</sub>
- saves the table and then closes when the user chooses to save <sub>`PLC I/O editor with unsaved changes`</sub>
- stays open with the edits when saving fails on close <sub>`PLC I/O editor with unsaved changes`</sub>
- closes without saving when the user chooses not to save <sub>`PLC I/O editor with unsaved changes`</sub>
- keeps the table open with its edits when the user cancels closing <sub>`PLC I/O editor with unsaved changes`</sub>
- closes without asking when nothing was edited <sub>`PLC I/O editor with unsaved changes`</sub>
- asks whether to save before switching to another module with unsaved edits <sub>`PLC I/O editor with unsaved changes`</sub>
- saves the current module and then switches when the user chooses to save <sub>`PLC I/O editor with unsaved changes`</sub>
- stays on the current module with the edits when saving fails on switching <sub>`PLC I/O editor with unsaved changes`</sub>
- switches without saving when the user chooses not to save <sub>`PLC I/O editor with unsaved changes`</sub>
- stays on the current module with its edits when the user cancels switching <sub>`PLC I/O editor with unsaved changes`</sub>
- switches modules without asking when nothing was edited <sub>`PLC I/O editor with unsaved changes`</sub>
- asks whether to save before importing a CSV over unsaved input <sub>`PLC I/O CSV import with unsaved changes`</sub>
- saves the input and then imports when the user chooses to save <sub>`PLC I/O CSV import with unsaved changes`</sub>
- does not import and keeps the input when the user cancels <sub>`PLC I/O CSV import with unsaved changes`</sub>
- imports without asking when nothing was edited <sub>`PLC I/O CSV import with unsaved changes`</sub>
- keeps the chosen module's table and edits when another module's answer arrives later <sub>`PLC I/O editor with answers that arrive out of order`</sub>
- keeps nothing when the editor was closed before the table arrived <sub>`PLC I/O editor with answers that arrive out of order`</sub>

### printedLengths

- draws the recorded length of the connection without changing the drawing itself <sub>`図面に書く配線の長さ`</sub>
- does not ask and draws the lengths of the wires when no connection has a recorded length <sub>`図面に書く配線の長さ`</sub>
- draws the edited wire at once and asks for the lengths again after an edit <sub>`図面に書く配線の長さ`</sub>
- draws the lengths of the wires when the request fails or the last record is deleted <sub>`図面に書く配線の長さ`</sub>

### Project file (open / save / recent files)

- right after startup the loaded drawing counts as saved, with nothing unsaved <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- forgets the save location when the drawing is replaced from outside the window, so saving cannot overwrite the previous file <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- keeps the opened file as the save location even when the notice of the same replacement arrives first <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- does not forget the save location when the notice of the window's own open arrives afterwards <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- editing the drawing marks it as having unsaved changes <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- undoing back to the saved content clears unsaved once the app says so <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- stays unsaved when the window has edits newer than the notice <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- ignores a notice that is older than the one already applied <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- takes the path of a file opened from outside, whichever of the notice and the drawing arrives first <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- asks the app for the path before saving, so a replaced drawing is not written to the previous file <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- connecting at startup reads the current state and receives later notices <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- sends the id of the drawing with a save <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- does not give the saved path to a drawing that replaced the saved one during the save <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- opening a file makes its path the save target and clears unsaved changes <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- opening a file empties the undo/redo history <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- save writes to the current file when one is known <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- save does nothing and returns null when no file is known <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- save-as writes to the new path, which becomes the save target <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- an edit that arrives while saving still counts as unsaved afterwards <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- a new project starts with no file and no unsaved changes <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- importing a KiCad schematic leaves no file and counts as unsaved <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- importing a DXF drawing leaves no file and counts as unsaved <sub>`projectFile store: 開いているファイルと未保存の編集`</sub>
- recent files are read from storage at startup <sub>`projectFile store: 最近使ったファイル`</sub>
- opened and saved files go to the front of the list and are persisted <sub>`projectFile store: 最近使ったファイル`</sub>
- reopening a file moves it to the front instead of duplicating it <sub>`projectFile store: 最近使ったファイル`</sub>
- the list is capped, dropping the oldest entries <sub>`projectFile store: 最近使ったファイル`</sub>
- removing a file drops it from the list and from storage <sub>`projectFile store: 最近使ったファイル`</sub>
- duplicates in stored data are removed when the list is read at startup <sub>`projectFile store: 最近使ったファイル`</sub>
- stored data over the cap is trimmed when the list is read at startup <sub>`projectFile store: 最近使ったファイル`</sub>
- a written list can be read back from localStorage <sub>`projectFile store: 最近使ったファイルの保管 (localStorage)`</sub>
- an empty store starts with an empty list <sub>`projectFile store: 最近使ったファイルの保管 (localStorage)`</sub>
- broken JSON in storage yields an empty list instead of failing startup <sub>`projectFile store: 最近使ったファイルの保管 (localStorage)`</sub>
- a stored value that is not an array yields an empty list <sub>`projectFile store: 最近使ったファイルの保管 (localStorage)`</sub>
- elements that are not strings are dropped from the list <sub>`projectFile store: 最近使ったファイルの保管 (localStorage)`</sub>
- a store that refuses writes does not throw; the list only lives for the session <sub>`projectFile store: 最近使ったファイルの保管 (localStorage)`</sub>
- a runtime without localStorage is treated as an empty list <sub>`projectFile store: 最近使ったファイルの保管 (localStorage)`</sub>
- fileNameOf returns the last path segment for both separators <sub>`projectFile helpers`</sub>
- isDxfPath recognises the .dxf extension regardless of case <sub>`projectFile helpers`</sub>
- isKicadPath recognises the .kicad_sch extension regardless of case <sub>`projectFile helpers`</sub>

### projectInfo

- opens with the project's name/number and the active sheet's title block <sub>`project info dialog store`</sub>
- shows the drawing number shared by the most sheets, not the one of the active sheet <sub>`project info dialog store`</sub>
- shows the drawing number of the earlier sheet when two are used equally often <sub>`project info dialog store`</sub>
- leaves the drawing number empty when no two sheets share one <sub>`project info dialog store`</sub>
- sends no command when nothing changed <sub>`project info dialog store`</sub>
- sends only the changed fields, leaving the rest undefined <sub>`project info dialog store`</sub>
- sends every field when every field is changed <sub>`project info dialog store`</sub>
- clears the project number with null when the field is emptied <sub>`project info dialog store`</sub>
- discards the draft and sends nothing on cancel <sub>`project info dialog store`</sub>

### provider

- defaults to the Claude Code CLI with Claude Sonnet 5 ready for the API route <sub>`AI provider settings`</sub>
- choosing a provider saves it <sub>`AI provider settings`</sub>
- loading the provider status tells whether a key is saved <sub>`AI provider settings`</sub>
- the api key itself is never kept in the frontend state <sub>`AI provider settings`</sub>
- a blank key box is refused without calling the backend <sub>`AI provider settings`</sub>
- removing the key clears the saved badge <sub>`AI provider settings`</sub>
- a successful connection test shows the model it reached <sub>`AI provider settings`</sub>
- a failed connection test shows the reason <sub>`AI provider settings`</sub>
- the previous test result is cleared while a new test runs <sub>`AI provider settings`</sub>
- the connection badge follows the CLI for the CLI route and the saved key for the API route <sub>`AI provider settings`</sub>
- a saved key is shown as dots, never as its value <sub>`AI provider settings`</sub>
- offers GitHub Copilot CLI as a provider <sub>`GitHub Copilot CLI provider`</sub>
- defaults Copilot to the auto model and PATH lookup <sub>`GitHub Copilot CLI provider`</sub>
- choosing GitHub Copilot saves it <sub>`GitHub Copilot CLI provider`</sub>
- saves the Copilot model and executable path <sub>`GitHub Copilot CLI provider`</sub>
- the provider status reports whether the Copilot CLI was found <sub>`GitHub Copilot CLI provider`</sub>
- the connection badge follows the Copilot CLI detection for the Copilot route <sub>`GitHub Copilot CLI provider`</sub>
- a signed-out Copilot fails the connection test with sign-in guidance <sub>`GitHub Copilot CLI provider`</sub>
- never keeps a GitHub credential in the frontend state <sub>`GitHub Copilot CLI provider`</sub>
- offers an OpenAI-compatible endpoint as a provider <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- defaults to OpenAI itself with an empty model box <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- the Ollama preset points at the local Ollama server <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- saves the endpoint URL and the model name <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- saves its key separately from the Anthropic one and never keeps the value <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- removing its key asks the backend for that provider's entry <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- the connection badge needs a model plus either a saved key or a local URL <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- the provider status reports the endpoint, the model and whether a key is saved <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- a rejected key fails the connection test with its own error kind <sub>`OpenAI-compatible provider (incl. Ollama)`</sub>
- offers Google Gemini as a provider with a default model <sub>`Google Gemini provider`</sub>
- saves the Gemini model name <sub>`Google Gemini provider`</sub>
- saves its key separately from the other providers and never keeps the value <sub>`Google Gemini provider`</sub>
- removing its key asks the backend for that provider's entry <sub>`Google Gemini provider`</sub>
- the connection badge needs a saved key plus a model name <sub>`Google Gemini provider`</sub>
- the provider status reports the Gemini model and whether a key is saved <sub>`Google Gemini provider`</sub>
- a rejected key fails the connection test with its own error kind <sub>`Google Gemini provider`</sub>

### recovery

- writes an autosave every five minutes only while there are unsaved changes <sub>`recovery store: autosave timer`</sub>
- does not rewrite when nothing changed since the last autosave <sub>`recovery store: autosave timer`</sub>
- writes nothing when autosave is turned off <sub>`recovery store: autosave timer`</sub>
- uses the new interval once it is changed <sub>`recovery store: autosave timer`</sub>
- reports a failed autosave with one toast <sub>`recovery store: autosave timer`</sub>
- tries again a second later when the window was behind the drawing <sub>`recovery store: autosave timer`</sub>
- removes the entry after a successful save <sub>`recovery store: when the entry is removed`</sub>
- keeps the entry and marks the failure when saving fails <sub>`recovery store: when the entry is removed`</sub>
- removes the entry after a new drawing replaced the old one <sub>`recovery store: when the entry is removed`</sub>
- keeps the entry when the drawing is replaced from outside the window <sub>`recovery store: when the entry is removed`</sub>
- keeps an autosave that was being written when the drawing was replaced from outside <sub>`recovery store: when the entry is removed`</sub>
- removes the entry when the notice of the window's own New arrives first <sub>`recovery store: when the entry is removed`</sub>
- waits for an autosave being written and removes it when closing <sub>`recovery store: when the entry is removed`</sub>
- does not remove a leftover of an earlier run when the same file is saved <sub>`recovery store: when the entry is removed`</sub>
- removes the entry when closing is confirmed <sub>`recovery store: when the entry is removed`</sub>
- is no longer autosaved after its own entry is discarded <sub>`recovery store: when the entry is removed`</sub>
- removes an autosave that finishes after the save did <sub>`recovery store: when the entry is removed`</sub>
- opens no dialog when nothing is left over <sub>`recovery store: startup dialog`</sub>
- opens the dialog once when entries exist, with the readable ones checked <sub>`recovery store: startup dialog`</sub>
- cannot check or restore an unreadable row <sub>`recovery store: startup dialog`</sub>
- discards the chosen entries and closes when none are left <sub>`recovery store: startup dialog`</sub>
- opens the restored drawing as unsaved with its original path <sub>`recovery store: restore`</sub>
- keeps the restored entry when the restored drawing is closed without saving <sub>`recovery store: restore`</sub>
- reads the newly chosen entry after an earlier restore was cancelled <sub>`recovery store: restore`</sub>
- always lets the confirmation decide, even when the window shows nothing unsaved <sub>`recovery store: restore`</sub>
- replaces nothing when the unsaved-changes confirmation is cancelled <sub>`recovery store: restore`</sub>
- writes the restored content again even if saving removed the entry <sub>`recovery store: restore`</sub>
- shows why and changes nothing when the content cannot be read <sub>`recovery store: restore`</sub>
- opens with the previous save selected <sub>`recovery store: restore from backup`</sub>
- opens the chosen backup as unsaved without writing the file <sub>`recovery store: restore from backup`</sub>
- removes the restored autosave on the next save even with autosave off <sub>`recovery store: restore from backup`</sub>
- cannot select an unreadable backup <sub>`recovery store: restore from backup`</sub>
- opens the recovery dialog from the ribbon when the drawing has no file <sub>`recovery store: restore from backup`</sub>
- does not list the open drawing's own autosave <sub>`recovery store: restore from backup`</sub>
- does not list the open drawing's autosave that is still being written <sub>`recovery store: restore from backup`</sub>
- offers the kept entry without a restart after a replacement from outside <sub>`recovery store: restore from backup`</sub>
- explains that there is no backup for a drawing never saved <sub>`recovery store: restore from backup`</sub>
- writes an autosave after fifty edits without waiting for the timer <sub>`recovery store: 編集の回数と、画面の外の保存`</sub>
- removes the autosave of a drawing that is saved from outside the window <sub>`recovery store: 編集の回数と、画面の外の保存`</sub>
- keeps the autosave when the notice with nothing unsaved is older than the edits in the window <sub>`recovery store: 編集の回数と、画面の外の保存`</sub>
- autosaves edits that arrived during a save, instead of only deleting the autosave <sub>`recovery store: 編集の回数と、画面の外の保存`</sub>
- writes a new autosave only after a removal in progress has finished <sub>`recovery store: 編集の回数と、画面の外の保存`</sub>
- keeps the autosave when the notice with nothing unsaved is about another drawing <sub>`recovery store: 編集の回数と、画面の外の保存`</sub>

### Reports (BOM / wire list)

- offers the fourteen report kinds of the reports tab <sub>`report generation dialog store`</sub>
- opens a project-wide report as a CSV export <sub>`report generation dialog store`</sub>
- switches the same report to a framed drawing-sheet PDF <sub>`report generation dialog store`</sub>
- lets the terminal chart target one terminal block as well as the whole project <sub>`report generation dialog store`</sub>
- offers PDF only for the graphical terminal connection diagram <sub>`report generation dialog store`</sub>
- opens with the drawing-sheet PDF already chosen when asked for it <sub>`report generation dialog store`</sub>
- falls back to a format the report actually has <sub>`report generation dialog store`</sub>
- swaps the targets and the formats when another report is picked in the dialog <sub>`report generation dialog store`</sub>
- suggests a file name from the report, the target and the format <sub>`report generation dialog store`</sub>
- cannot generate anything while the output path is empty <sub>`report generation dialog store`</sub>
- writes the report once, reports how much it wrote and closes <sub>`report generation dialog store`</sub>
- keeps the dialog open and shows the error when the export fails <sub>`report generation dialog store`</sub>
- includes the cover and every report but the protection reports and the manufacturing outputs by default <sub>`PDF book dialog store`</sub>
- binds the protection reports and the manufacturing outputs once they are chosen <sub>`PDF book dialog store`</sub>
- keeps the chosen reports in the fixed report order <sub>`PDF book dialog store`</sub>
- can drop the cover and every report to export the schematics alone <sub>`PDF book dialog store`</sub>
- cannot export while the output path is empty <sub>`PDF book dialog store`</sub>
- writes one file, reports the page count and closes <sub>`PDF book dialog store`</sub>
- does not list the terminal blocks of a report kind that is no longer chosen <sub>`report dialogs with answers that arrive late`</sub>
- keeps a reopened report dialog open when the earlier export finishes <sub>`report dialogs with answers that arrive late`</sub>
- logs the failure of an export whose dialog was already closed <sub>`report dialogs with answers that arrive late`</sub>
- keeps a reopened PDF book dialog open when the earlier export finishes <sub>`report dialogs with answers that arrive late`</sub>

### revisions

- adds the first row with mark A and today's date <sub>`revisions dialog store`</sub>
- numbers a new row with the alphabet letter after the highest existing mark <sub>`revisions dialog store`</sub>
- carries the mark from Z to AA <sub>`revisions dialog store`</sub>
- ignores blank or non-alphabetic marks when picking the next one <sub>`revisions dialog store`</sub>
- formats today's date as YYYY-MM-DD <sub>`revisions dialog store`</sub>
- lists the newest revision at the top of the table <sub>`revisions dialog store`</sub>
- edits a private draft and never touches the sheet itself <sub>`revisions dialog store`</sub>
- saves the edited list with a single set_revisions command <sub>`revisions dialog store`</sub>
- sends nothing when the dialog is cancelled <sub>`revisions dialog store`</sub>
- reflects row edits and deletions in the saved list <sub>`revisions dialog store`</sub>
- skips the command when nothing was edited <sub>`revisions dialog store`</sub>
- keeps the revision number, approval and count of a row when other fields are edited <sub>`revisions dialog store`</sub>
- drops rows left completely blank and trims the remaining text <sub>`revisions dialog store`</sub>
- keeps the dialog open and reports the error when saving fails <sub>`revisions dialog store`</sub>

### AI settings

- leaves the display language unset by default so the system language is used <sub>`settings store`</sub>
- defaults enable auto-apply and auto-read-drawing <sub>`settings store`</sub>
- starts with no global default frame template <sub>`settings store`</sub>
- saves the global default frame template chosen in the frame picker <sub>`settings store`</sub>
- load pulls the settings from the backend <sub>`settings store`</sub>
- save merges the changes, sends them, and adopts the normalized response <sub>`settings store`</sub>
- saves the knowledge-file path and adopts the backend's normalized value <sub>`settings store`</sub>
- a failed save keeps the error and leaves the shown settings untouched <sub>`settings store`</sub>

### severity

- counts an unreadable value as an error, not as unevaluated <sub>`finding severity`</sub>
- treats an unknown severity as info <sub>`finding severity`</sub>
- recognises the codes that mean a check could not be judged <sub>`finding severity`</sub>
- shows an unjudged finding as not evaluated whatever its severity <sub>`finding severity`</sub>
- counts errors, warnings, info and not evaluated without counting a finding twice <sub>`finding severity`</sub>

### sheetOps

- renames with the spaces around the name removed <sub>`renaming a sheet`</sub>
- keeps the field open for an empty name and a name in use <sub>`renaming a sheet`</sub>
- goes back to the old name when the field is left with an error <sub>`renaming a sheet`</sub>
- does nothing when the name is unchanged <sub>`renaming a sheet`</sub>
- does not undo a rename made by another client when the field is left untouched <sub>`renaming a sheet`</sub>
- does not switch the sheet in view when renaming starts <sub>`renaming a sheet`</sub>
- commits with Enter and cancels with Esc, but not while Japanese text is being composed <sub>`renaming a sheet`</sub>
- closes the rename field, the menu and the delete dialog of a sheet that is gone <sub>`sheets changed by another client`</sub>
- drops the outdated drag position but keeps the rename of a sheet that is still there <sub>`sheets changed by another client`</sub>
- moves by one and stops at both ends <sub>`moving a sheet`</sub>
- turns a drop position into the order after the move <sub>`moving a sheet`</sub>
- opens the copy and reports the new references (a coil and its contact count once, parts that keep theirs do not count) and the unnumbered wires <sub>`duplicating a sheet`</sub>
- says only that the sheet was added for an empty sheet <sub>`duplicating a sheet`</sub>
- counts a coil and its contact as one part in the confirmation <sub>`deleting a sheet`</sub>
- asks before deleting and deletes when confirmed <sub>`deleting a sheet`</sub>
- refuses to delete the last sheet <sub>`deleting a sheet`</sub>

### sheetPaper

- opens with the sheet's current size and orientation <sub>`sheet paper dialog store`</sub>
- sends no command when nothing changed <sub>`sheet paper dialog store`</sub>
- sends one set_sheet_paper command with the new size and orientation <sub>`sheet paper dialog store`</sub>
- discards the draft and sends nothing on cancel <sub>`sheet paper dialog store`</sub>
- saves size, orientation and scale in one command <sub>`scale of a panel layout sheet`</sub>
- sends nothing for the same scale or a schematic sheet <sub>`scale of a panel layout sheet`</sub>

### simConditions

- reads REF.ATTR=VALUE as an attribute override, ignoring spaces <sub>`simulation condition input`</sub>
- reads 短絡 NET and short NET as a short of that net <sub>`simulation condition input`</sub>
- refuses input that is neither form <sub>`simulation condition input`</sub>
- accepts upper-case SHORT, full-width spaces and full-width punctuation, and values with spaces or = <sub>`simulation condition input`</sub>
- refuses a short with extra words after the net name <sub>`simulation condition input`</sub>
- reads 操作 REF and operate REF as operated devices, several separated by commas <sub>`simulation condition input`</sub>
- reads 開路 REF and open REF as opened switches <sub>`simulation condition input`</sub>
- refuses operate or open without a proper reference list <sub>`simulation condition input`</sub>

### simulation

- run fetches the DC result and opens the panel <sub>`simulation store`</sub>
- toggled switches are passed as open_switches on the next run <sub>`simulation store`</sub>
- failures (e.g. ngspice missing) keep the error message and still open the panel <sub>`simulation store`</sub>
- keeps the result of the latest run when an earlier one answers later <sub>`simulation store`</sub>
- tells a load of unknown current from one that carries none <sub>`simulation store`</sub>
- rating findings are counted by severity and empty when the result has none <sub>`simulation store`</sub>
- counts a rating finding of unknown severity under info <sub>`simulation store`</sub>
- a run remembers its sheet, or the first sheet when none is given <sub>`simulation store`</sub>
- the overlay is shown only on the sheet that was simulated <sub>`simulation store`</sub>
- a project wide result is also drawn on another schematic sheet <sub>`simulation store`</sub>
- a variant sheet is calculated alone <sub>`simulation store`</sub>
- switches to the parts not calculated when there is no usable supply <sub>`simulation store`</sub>
- loads the voltage drops and highlights the path of the opened load <sub>`simulation store`</sub>
- editing the drawing after a run marks the result stale <sub>`simulation store`</sub>
- a failed run leaves no overlay from the previous result <sub>`simulation store`</sub>
- turning off the drawing toggle or closing the panel hides the overlay <sub>`simulation store`</sub>
- the selected wire or part's values can be looked up <sub>`simulation store`</sub>
- an edit made while the simulation runs marks its result stale <sub>`simulation store`</sub>
- does not treat a result as stale when the drawing's change arrives after the result <sub>`simulation store`</sub>
- adding a condition while Normal is selected creates and selects Case 1 <sub>`simulation store`</sub>
- new case names take the first free number <sub>`simulation store`</sub>
- runs with the selected case and builds chips from it, marking faults whose wire is gone <sub>`simulation store`</sub>
- deleting the selected case falls back to Normal <sub>`simulation store`</sub>
- a selected case that disappears from the project reads as Normal <sub>`simulation store`</sub>
- short NET is stored as a short on the net's first wire <sub>`simulation store`</sub>
- a short goes into the case it was typed for, even when another case is chosen meanwhile <sub>`simulation store`</sub>
- a refused rename returns false and leaves the case unchanged <sub>`simulation store`</sub>
- runs again after a rename so that the result stays current, but not when it was already old <sub>`simulation store`</sub>
- an unreadable condition is refused and creates no case <sub>`simulation store`</sub>
- changing the case after a run re-runs on the same sheet with the case <sub>`simulation store`</sub>
- changing the case before any run does not start one <sub>`simulation store`</sub>
- conditions can be removed one by one, also with a dotted attribute, or all at once <sub>`simulation store`</sub>
- the same fault is stored once <sub>`simulation store`</sub>
- duplicating a case makes a copy with a free name and selects it <sub>`simulation store`</sub>
- a fault on a wire of another sheet is not marked missing <sub>`simulation store`</sub>
- quick successive edits are saved one after another and none is lost <sub>`simulation store`</sub>
- the new-case name prefix follows the language set by the panel <sub>`simulation store`</sub>
- fault chips on a relay contact carry the terminal printed on the drawing <sub>`simulation store`</sub>
- fault chips carry the wire flag, reference and pin instead of translated text <sub>`simulation store`</sub>
- counts an unjudged finding as not evaluated instead of a warning <sub>`simulation store`</sub>
- remembers when the result was calculated and forgets it on failure <sub>`simulation store`</sub>
- lists chips as overrides, operated devices, opened switches, then faults <sub>`simulation store`</sub>
- marks an operated or opened reference that no sheet has <sub>`simulation store`</sub>
- reads an older case that has no operated list <sub>`simulation store`</sub>
- keeps a device either operated or opened, never both <sub>`simulation store`</sub>
- stores a reference once and accepts one that is not on any sheet <sub>`simulation store`</sub>
- adds operated devices and opened switches from the condition input <sub>`simulation store`</sub>
- removes operate and open chips one by one, and clearing removes operated devices too <sub>`simulation store`</sub>
- creates a new case with no operated devices <sub>`simulation store`</sub>

### tagStyle

- saves the chosen style and prefix set in one command only when changed <sub>`tag style dialog`</sub>
- refuses going back to the reference alone while devices cannot be told apart <sub>`tag style dialog`</sub>
- stays open with the message when the engine refuses <sub>`tag style dialog`</sub>

### Start templates

- opens with the first template selected <sub>`template picker store`</sub>
- switches the selected template when another tile is picked <sub>`template picker store`</sub>
- applies the selected template to the current sheet and closes <sub>`template picker store`</sub>
- mirrors the applied template into the drawing and enables undo <sub>`template picker store`</sub>
- applies nothing when the dialog is cancelled <sub>`template picker store`</sub>
- keeps the dialog open and shows why when applying fails <sub>`template picker store`</sub>
- reports template files it could not read <sub>`template picker store`</sub>
- opens with nothing selected when there are no templates <sub>`template picker store`</sub>
- opens the user template folder in the file manager <sub>`template picker store`</sub>
- falls back to naming the folder when it cannot be opened <sub>`template picker store`</sub>
- shows names and descriptions in the UI language <sub>`template picker store`</sub>
- builds a throwaway sheet from the template's commands <sub>`template preview`</sub>
- centres the template's drawing in the preview canvas <sub>`template preview`</sub>
- survives a template that draws nothing <sub>`template preview`</sub>

### terminalCapacity

- knows whether the part number is registered <sub>`terminal capacity of a part`</sub>
- counts the placed parts across sheets without comparison copies <sub>`terminal capacity of a part`</sub>
- counts a relay with its contacts as one part <sub>`terminal capacity of a part`</sub>
- matches the part number exactly like the parts database <sub>`terminal capacity of a part`</sub>
- leaves a contact without a part number alone when its device has two part numbers <sub>`terminal capacity of a part`</sub>
- counts the partial views of a block as one part and terminals one by one <sub>`terminal capacity of a part`</sub>
- writes the row from the values the placed part has <sub>`terminal capacity of a part`</sub>
- saves to the database and then updates the drawing in one edit <sub>`terminal capacity of a part`</sub>
- removes the values when the fields are emptied <sub>`terminal capacity of a part`</sub>
- leaves the drawing alone when the box is not checked <sub>`terminal capacity of a part`</sub>
- can save unchanged values when the drawing differs <sub>`terminal capacity of a part`</sub>
- does not change the drawing when the database save fails <sub>`terminal capacity of a part`</sub>
- says so when only the drawing update fails <sub>`terminal capacity of a part`</sub>
- rejects impossible values <sub>`terminal capacity of a part`</sub>
- keeps the part and the values of the save that is running <sub>`terminal capacity of a part`</sub>
- updates the row instead of opening when the part is gone <sub>`terminal capacity of a part`</sub>

### terminals

- normalizes a jumper list to ascending, low-first, duplicate-free pairs <sub>`jumper specification`</sub>
- drops malformed entries and keeps jumpers between distant terminals <sub>`jumper specification`</sub>
- adds a jumper for adjacent terminals while keeping the existing ones <sub>`jumper specification`</sub>
- chains jumpers along a run of three or more adjacent terminals <sub>`jumper specification`</sub>
- jumpers distant terminals but not a single one <sub>`jumper specification`</sub>
- removes only the jumpers that touch the selected terminals <sub>`jumper specification`</sub>
- lists the same five row orders as the Rust RowOrder enum <sub>`row order (parity with madake-core terminal_chart::RowOrder)`</sub>
- falls back to number order for an unset or unrecognised attribute <sub>`row order (parity with madake-core terminal_chart::RowOrder)`</sub>
- resolves every known word to its row order <sub>`row order (parity with madake-core terminal_chart::RowOrder)`</sub>
- loads the terminal blocks of the sheet and shows the first one <sub>`terminal strip editor store`</sub>
- shows one grid row per terminal with the wiring taken from the drawing <sub>`terminal strip editor store`</sub>
- carries the level letter of each row for multi-level terminal blocks <sub>`terminal strip editor store`</sub>
- falls back to the chart rows to decide whether the level column is needed <sub>`terminal strip editor store`</sub>
- reports no levels for a single-level terminal block <sub>`terminal strip editor store`</sub>
- marks terminals with no wire at all as spare <sub>`terminal strip editor store`</sub>
- writes a jumper into the symbol attributes with one update_entity command <sub>`terminal strip editor store`</sub>
- names a terminal block by its pole count, not by its terminal count <sub>`terminal strip editor store`</sub>
- counts the pole count from the chart rows while the block list is not loaded yet <sub>`terminal strip editor store`</sub>
- reports no poles while neither the block list nor the chart is loaded <sub>`terminal strip editor store`</sub>
- cannot generate a jumper while no terminal is selected <sub>`terminal strip editor store`</sub>
- can generate a jumper between distant terminals <sub>`terminal strip editor store`</sub>
- clears only the jumpers on the selected terminals <sub>`terminal strip editor store`</sub>
- drops the jumper attribute entirely once no jumper is left <sub>`terminal strip editor store`</sub>
- reloads the chart after editing a jumper so the grid keeps matching the model <sub>`terminal strip editor store`</sub>
- changes the row order with one update_entity command <sub>`terminal strip editor store`</sub>
- drops the row_order attribute entirely when number order is chosen again <sub>`terminal strip editor store`</sub>
- reflects the row order the chart already came back sorted in <sub>`terminal strip editor store`</sub>
- jumps to the drawing by passing the sheet and entity id of the current block to reveal <sub>`terminal strip editor store`</sub>
- closes the editor before revealing the drawing so the jump is not hidden behind the modal <sub>`terminal strip editor store`</sub>
- restores the same block and row selection when the editor is reopened after a jump <sub>`terminal strip editor store`</sub>
- keeps no resume memo when the editor is closed by hand <sub>`terminal strip editor store`</sub>
- reloads the list and chart only once per sort change, not twice <sub>`terminal strip editor store`</sub>
- does nothing when asked to jump to the drawing without a terminal block <sub>`terminal strip editor store`</sub>
- reloads the grid when the drawing changes from outside the editor, e.g. an undo <sub>`terminal strip editor store`</sub>
- does not fetch anything while the editor is closed <sub>`terminal strip editor store`</sub>
- summarizes the terminal block check as counts per severity <sub>`terminal strip editor store`</sub>
- keeps each finding of the terminal block check, most severe first <sub>`terminal strip editor store`</sub>
- shows the findings when the check result arrives wrapped or without a message <sub>`terminal strip editor store`</sub>
- reports a clean terminal block when the check finds nothing <sub>`terminal strip editor store`</sub>
- clears the selection and the previous check result when another block is picked <sub>`terminal strip editor store`</sub>
- shows an empty grid on a sheet without any terminal block <sub>`terminal strip editor store`</sub>
- throws away the chart, the selection and the check result when closed <sub>`terminal strip editor store`</sub>
- previews the renumbering as an old-to-new mapping and keeps level letters <sub>`renumber popover`</sub>
- refuses a step of zero and names the label that would repeat <sub>`renumber popover`</sub>
- sends no command at all for a plan it cannot apply <sub>`renumber popover`</sub>
- rounds a negative start and a fractional step into whole numbers before sending <sub>`renumber popover`</sub>
- reports that there is nothing to renumber on a sheet without a terminal block <sub>`renumber popover`</sub>
- previews the jumper specification as it will read after the renumbering <sub>`renumber popover`</sub>
- shows no jumper line when the block carries no jumpers <sub>`renumber popover`</sub>
- reports the block's current level count <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- falls back to counting distinct level letters in the chart rows <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- sends one set_terminal_levels command with the requested level count <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- sends nothing when the requested level count matches the current one <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- refuses an out-of-range level count without sending a command <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- keeps the backend's refusal reason in error and leaves the drawing untouched <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- previews the new symbol id, the new terminal numbers and the jumpers that follow <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- shows no preview for the level count the block already has <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- lists each vanishing terminal that still has a connection, with its target <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- lists a jumper that still names a vanishing level as a blocker <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- never blocks an increase in the level count <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- refuses a level decrease that has a blocker without sending a command <sub>`multi-level stepper (Task 3: 多段端子の生成・解除)`</sub>
- sends one insert_spare_terminals command with the requested position and count <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- sends null for after when inserting at the end <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- keeps following labels and gives the spare the next free number when 'leave vacant' is chosen at the end <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- reports keepDuplicate and sends nothing when 'leave vacant' would collide with an existing number <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- refuses a non-positive count without sending a command <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- keeps the backend's refusal reason in error and leaves the drawing untouched <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- previews the new symbol id and the new spare's labels <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- flags a non-positive count as an issue <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- flags a count that would exceed the pole cap <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- lists one insertion-point option per pole, using level a's label on a multi-level block <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- clamps the count stepper's input to a positive integer <sub>`spare insertion popover (Task 4: 予備端子の挿入)`</sub>
- formats accessory rows as terminal:kind:part, trimming the part number and dropping commas and colons <sub>`part assignment and accessories (M4 phase 5 Task 5)`</sub>
- formats no rows as an empty string <sub>`part assignment and accessories (M4 phase 5 Task 5)`</sub>
- turns chart accessories into popover rows, mapping the end position to 'end' <sub>`part assignment and accessories (M4 phase 5 Task 5)`</sub>
- assigns a part with one update_entity that writes the part number and the terminal kind <sub>`part assignment and accessories (M4 phase 5 Task 5)`</sub>
- removes a stale terminal kind when the assigned part has none <sub>`part assignment and accessories (M4 phase 5 Task 5)`</sub>
- drops the accessories attribute when every accessory row is removed <sub>`part assignment and accessories (M4 phase 5 Task 5)`</sub>
- writes the accessories attribute in the documented format with one update_entity <sub>`part assignment and accessories (M4 phase 5 Task 5)`</sub>
- toggles the selected terminals in the swap setting, adding new ones and removing swapped ones <sub>`inside/outside swap (M4 phase 5 Task 6)`</sub>
- keeps unknown terminal numbers and drops blank items when toggling the swap setting <sub>`inside/outside swap (M4 phase 5 Task 6)`</sub>
- cannot swap while no terminal is selected <sub>`inside/outside swap (M4 phase 5 Task 6)`</sub>
- swaps the selected terminals with one update_entity that writes the swapped attribute and keeps the selection <sub>`inside/outside swap (M4 phase 5 Task 6)`</sub>
- drops the swapped attribute when every swapped terminal is swapped back <sub>`inside/outside swap (M4 phase 5 Task 6)`</sub>
- carries whether each row is swapped, treating a missing flag as not swapped <sub>`inside/outside swap (M4 phase 5 Task 6)`</sub>
- keeps the chart asked for last when an earlier answer arrives later <sub>`terminal editor with answers that arrive out of order`</sub>
- drops the findings of a check that the drawing has moved past <sub>`terminal editor with answers that arrive out of order`</sub>
- does not show the failure of a check that is no longer wanted <sub>`terminal editor with answers that arrive out of order`</sub>
- keeps the list of terminal blocks asked for last and nothing after closing <sub>`terminal editor with answers that arrive out of order`</sub>
- adds a jumper on the strip by terminal key and keeps the kind of the others <sub>`a strip drawn by several symbols`</sub>
- removes a jumper that an earlier version refused <sub>`a strip drawn by several symbols`</sub>
- removes a refused jumper from a strip drawn by one symbol <sub>`a strip drawn by several symbols`</sub>
- replaces a refused jumper when the same two terminals are joined again <sub>`a strip drawn by several symbols`</sub>
- swaps the sides through the strip command <sub>`a strip drawn by several symbols`</sub>
- writes accessories on the strip with the key of the following terminal <sub>`a strip drawn by several symbols`</sub>
- previews renumbering over every terminal of the strip <sub>`a strip drawn by several symbols`</sub>

### terminationRules

- opens with a copy of the rules and cannot save without a change <sub>`termination rule dialog store`</sub>
- replaces the whole table with one command <sub>`termination rule dialog store`</sub>
- moves a row up and down within the table <sub>`termination rule dialog store`</sub>
- saves an empty table after every row is deleted <sub>`termination rule dialog store`</sub>
- reports wrong sizes and strip lengths and refuses to save <sub>`termination rule dialog store`</sub>
- accepts equal bounds and a lower bound of zero <sub>`termination rule dialog store`</sub>
- warns about a row that an earlier row covers <sub>`termination rule dialog store`</sub>
- does not treat a narrower row as covering a wider one <sub>`termination rule dialog store`</sub>
- notices a change made elsewhere and replaces it on save <sub>`termination rule dialog store`</sub>
- stays open with the reason when saving fails <sub>`termination rule dialog store`</sub>
- cannot be cancelled while the rules are being saved <sub>`termination rule dialog store`</sub>

### toasts

- lists toasts oldest first so that the newest is at the bottom <sub>`toasts`</sub>
- joins a heading that ends with a full stop and its text with one full stop in the log <sub>`toasts`</sub>
- removes success and information toasts after five seconds <sub>`toasts`</sub>
- keeps error and warning toasts until they are closed <sub>`toasts`</sub>
- shows at most the four newest toasts <sub>`toasts`</sub>
- reveals an older toast when a shown one is closed <sub>`toasts`</sub>
- removes a toast when it is dismissed <sub>`toasts`</sub>
- moves a repeated toast to the newest position instead of adding another <sub>`toasts`</sub>
- keeps toasts apart when only the title is the same <sub>`toasts`</sub>
- restarts the five seconds when a success toast is repeated <sub>`toasts`</sub>
- keeps at most two actions per toast <sub>`toasts`</sub>

### ui

- defaults are the project tab with the chat collapsed <sub>`ui store: 左ドックのタブとチャット下書き`</sub>
- openAgentTab switches to the agent tab and expands the chat together <sub>`ui store: 左ドックのタブとチャット下書き`</sub>
- closeAgentTab returns to the project tab and collapses the chat <sub>`ui store: 左ドックのタブとチャット下書き`</sub>
- the chat draft is shared between the dock and the floating card <sub>`ui store: 左ドックのタブとチャット下書き`</sub>
- all view classes are visible by default <sub>`表示クラス (レイヤ)`</sub>
- toggleViewClass hides and re-shows a class <sub>`表示クラス (レイヤ)`</sub>
- starts on the schematic ribbon tab <sub>`シート種別に合わせた画面の切り替え`</sub>
- opens the panel ribbon tab and the unplaced parts dock for a panel sheet <sub>`シート種別に合わせた画面の切り替え`</sub>
- returns to the schematic tab and the project tree on a schematic sheet <sub>`シート種別に合わせた画面の切り替え`</sub>
- leaves a ribbon tab the user chose after the panel tab is once shown <sub>`シート種別に合わせた画面の切り替え`</sub>
- does not steal the left dock from an open agent conversation <sub>`シート種別に合わせた画面の切り替え`</sub>
- the startup hint follows the language once the settings have loaded <sub>`ui store: the status bar message`</sub>
- the startup hint is not part of the message history <sub>`ui store: the status bar message`</sub>
- a logged message replaces the hint <sub>`ui store: the status bar message`</sub>
- clearing the message returns to the hint and keeps the history <sub>`ui store: the status bar message`</sub>
- a message logged after clearing is shown <sub>`ui store: the status bar message`</sub>
- the newest message still shows after the history passes its 200 line limit <sub>`ui store: the status bar message`</sub>

### unsavedConfirm

- opens with the document name and resolves with the chosen answer <sub>`unsaved changes confirmation`</sub>
- answers a second request with cancel while one is pending <sub>`unsaved changes confirmation`</sub>

### updates

- shows the notice with the version, date and notes when the startup check finds an update <sub>`updates store`</sub>
- does not check at startup when turned off, in a development build or in browser mode <sub>`updates store`</sub>
- stays silent when the startup check cannot reach the server <sub>`updates store`</sub>
- reports up to date or the reason of a failure when checked by hand <sub>`updates store`</sub>
- counts the download progress and relaunches once the update is installed <sub>`updates store`</sub>
- asks first when the drawing has unsaved changes and does nothing if cancelled <sub>`updates store`</sub>
- saves the drawing before updating when Save is chosen <sub>`updates store`</sub>
- removes the drawing's autosave right before relaunching when Don't Save is chosen <sub>`updates store`</sub>
- autosaves edits made during the download instead of removing the autosave <sub>`updates store`</sub>
- shows the reason and does not relaunch when the download or install fails <sub>`updates store`</sub>
- hides the notice for the dismissed version for the rest of the session <sub>`updates store`</sub>
- only opens the release page for a Linux .deb or .rpm install <sub>`updates store`</sub>

### Tidy variants (sheet copies / adopt)

- start copies the active sheet once per variant, sends the same tidy prompt in a separate conversation per copy, and opens the panel <sub>`variants store: 整え案の開始`</sub>
- each variant is sent with its own copy as the sheet the agent works on <sub>`variants store: 整え案の開始`</sub>
- a selection is mapped to the copy's entity ids in each prompt <sub>`variants store: 整え案の開始`</sub>
- metrics of the original and every variant are fetched after start, each variant measuring its own sheet <sub>`variants store: 整え案の開始`</sub>
- each variant's prompt names its own sheet id in the measuring and verification steps <sub>`variants store: 整え案の開始`</sub>
- start refuses without a sheet, with a count outside 2..4, and while a comparison is in progress <sub>`variants store: 整え案の開始`</sub>
- a failed copy is logged and nothing starts <sub>`variants store: 整え案の開始`</sub>
- variants count as running while their conversation answers, and adopt waits for all of them <sub>`variants store: 比較・採用・破棄`</sub>
- adopt finishes with the chosen sheet, returns to the original sheet and ends the comparison <sub>`variants store: 比較・採用・破棄`</sub>
- discard cancels the conversations still running and removes every copy <sub>`variants store: 比較・採用・破棄`</sub>
- a failed finish is logged and the comparison stays open <sub>`variants store: 比較・採用・破棄`</sub>
- a run whose copy sheets are gone (an undone start) is cleared with a message instead of lingering <sub>`variants store: 比較・採用・破棄`</sub>
- the conversation of a variant sheet can be looked up from the sheet id <sub>`variants store: 比較・採用・破棄`</sub>
- closing the panel keeps the comparison and it can be reopened; nothing opens without a run <sub>`variants store: 比較・採用・破棄`</sub>
- refreshing metrics leaves a variant without metrics when its sheet cannot be measured <sub>`variants store: 比較・採用・破棄`</sub>

### verification

- run fetches the findings, opens the panel, and counts errors, warnings, info and not evaluated <sub>`verification store`</sub>
- keeps the number of checks and whether the result is partly approximate <sub>`verification store`</sub>
- switches the sheet filter without checking again when all sheets were checked <sub>`verification store`</sub>
- checks all sheets before showing another sheet after a one sheet check <sub>`verification store`</sub>
- keeps the result of the latest check when an earlier one answers later <sub>`verification store`</sub>
- stays running until the latest check answers <sub>`verification store`</sub>
- drops a sheet choice when another check started while it was waiting <sub>`verification store`</sub>
- shows all sheets when the chosen sheet was deleted <sub>`verification store`</sub>
- does not pass a result in which nothing was checked <sub>`verification store`</sub>
- counts a finding of unknown severity under info <sub>`verification store`</sub>
- keeps the assumption, solve failure and approximation notices out of the rows and counts <sub>`verification store`</sub>
- passes when solved with no findings, or with info findings only <sub>`verification store`</sub>
- does not pass with any error, warning or unjudged finding <sub>`verification store`</sub>
- does not pass when the calculation failed or the solver is missing <sub>`verification store`</sub>
- passes a drawing that has nothing to calculate <sub>`verification store`</sub>
- marks the result stale and no longer passed after the drawing changes <sub>`verification store`</sub>
- treats a result as stale when the drawing changed while it was running <sub>`verification store`</sub>
- does not treat a result as stale when the drawing's change arrives after the result <sub>`verification store`</sub>
- close hides the panel but keeps the findings <sub>`verification store`</sub>
- opens the panel with the reason and drops the old findings when the check cannot run <sub>`verification store`</sub>
- clears the failure reason on the next successful run <sub>`verification store`</sub>

### wireNumberLabels

- asks as soon as the drawing is open and draws without groups until the answer arrives <sub>`線番のまとまりの問い合わせ`</sub>
- keeps one request in flight during fast edits, uses its answer, and asks once more at the end <sub>`線番のまとまりの問い合わせ`</sub>
- drops the answer of the sheet that was left and asks for the sheet on the screen <sub>`線番のまとまりの問い合わせ`</sub>
- draws without groups when the request fails and asks again after the next edit <sub>`線番のまとまりの問い合わせ`</sub>
- does not ask when the sheet has no numbers or every wire has its own number <sub>`線番のまとまりの問い合わせ`</sub>
- ignores an answer that arrives after the last number was removed <sub>`線番のまとまりの問い合わせ`</sub>
- asks for a blank sheet when another sheet of a numbered drawing may lend a number <sub>`線番のまとまりの問い合わせ`</sub>
- asks for a single labelled sheet of a numbered drawing so that supply names can be drawn <sub>`電源・接地の名前の問い合わせ`</sub>
- asks for the numbers of connections, also after the rule is set back to one number per net <sub>`電源・接地の名前の問い合わせ`</sub>

### blockPlacement

- shows a ghost shaped by the pin table that is about to be placed <sub>`placing a block with a pin table`</sub>
- adds the block with its pin table in a single add_entity <sub>`placing a block with a pin table`</sub>
- selects a tall block anywhere inside its outline, far from its origin <sub>`picking a symbol on the canvas`</sub>
- does not select the block when the click is outside its outline <sub>`picking a symbol on the canvas`</sub>
- selects a small symbol inside its own outline <sub>`picking a symbol on the canvas`</sub>
- leaves a small symbol alone when the click is well outside it <sub>`picking a symbol on the canvas`</sub>
- selects a device-block coil anywhere inside the block it draws, not just the small coil <sub>`picking a symbol on the canvas`</sub>
- still lets a block with broken attributes be picked near where it was placed <sub>`picking a symbol on the canvas`</sub>

### boxSelect

- dragging left to right, or straight down, is a window selection <sub>`box selection`</sub>
- dragging right to left is a crossing selection <sub>`box selection`</sub>
- a window selection takes a wire fully inside and not one half inside <sub>`box selection`</sub>
- a crossing selection takes a wire that only passes through the box <sub>`box selection`</sub>
- a crossing selection skips a slanted wire that misses the corner <sub>`box selection`</sub>
- a crossing selection takes an outline that overlaps the box <sub>`box selection`</sub>
- a crossing selection takes an outline that surrounds the whole box <sub>`box selection`</sub>
- a window selection needs the whole outline inside the box <sub>`box selection`</sub>
- a window selection needs both the lines and the outline inside <sub>`box selection`</sub>
- touching the border counts as inside for a window selection <sub>`box selection`</sub>
- touching the border counts for a crossing selection <sub>`box selection`</sub>
- the two corners can be given in any order <sub>`box selection`</sub>
- nothing is selected when there is no geometry <sub>`box selection`</sub>
- a wire becomes the segments between its points <sub>`default geometry for box selection`</sub>
- a wire with one point is a spot, and without points it has no geometry <sub>`default geometry for box selection`</sub>
- a junction is a spot at its position <sub>`default geometry for box selection`</sub>
- a harness includes the closing edge back to its first point <sub>`default geometry for box selection`</sub>
- a rectangle shape is judged by its four sides, not its diagonal <sub>`default geometry for box selection`</sub>
- a circle shape is window-selected only when the whole circle is inside <sub>`default geometry for box selection`</sub>
- a polyline shape becomes the segments between its points without closing <sub>`default geometry for box selection`</sub>
- an entity without a position point has no geometry <sub>`default geometry for box selection`</sub>

### connectedTransform

- shifts a point by the given amount when translating <sub>`transforming a point`</sub>
- turns a point by 90 degrees around the pivot <sub>`transforming a point`</sub>
- reflects a point left-right or up-down across the pivot <sub>`transforming a point`</sub>
- keeps every pin exactly where the transform of its old position says <sub>`transforming a part`</sub>
- adds 90 degrees to a net label when rotating <sub>`transforming other entities`</sub>
- swaps the direction of a net label when mirroring <sub>`transforming other entities`</sub>
- moves only the place of a text <sub>`transforming other entities`</sub>
- moves, rotates and mirrors the points of a shape <sub>`transforming other entities`</sub>
- turns a rectangle shape into one with its width and height swapped <sub>`transforming other entities`</sub>
- keeps the radius of a circle shape when rotating <sub>`transforming other entities`</sub>
- rotates and mirrors a harness boundary and keeps its name <sub>`transforming other entities`</sub>
- rotates and mirrors a cable definition line and keeps its cores <sub>`transforming other entities`</sub>
- rotates the run of a run cable too <sub>`transforming other entities`</sub>
- toggles a footprint between 0 and 90 degrees and turns its rectangle about the pivot <sub>`transforming other entities`</sub>
- mirrors only the place of a footprint <sub>`transforming other entities`</sub>
- swaps the width and height of a duct and an enclosure when rotating <sub>`transforming other entities`</sub>
- refuses to rotate a DIN rail, which can only be horizontal <sub>`transforming other entities`</sub>
- mirrors a DIN rail <sub>`transforming other entities`</sub>
- moves the centre of a standalone nameplate and keeps its size <sub>`transforming other entities`</sub>
- leaves a nameplate bound to a part alone, because it follows the part <sub>`transforming other entities`</sub>
- moves the centre of a legend table when its size is known <sub>`transforming other entities`</sub>
- transforms the corner of a legend table when its size is unknown <sub>`transforming other entities`</sub>
- swaps a dimension between horizontal and vertical when rotating <sub>`transforming other entities`</sub>
- mirrors the place of a dimension line only across its own direction <sub>`transforming other entities`</sub>
- returns every kind of entity to where it started after four rotations <sub>`transforming other entities`</sub>
- returns every kind of entity to where it started after mirroring twice <sub>`transforming other entities`</sub>
- uses the place of the part when only one part is selected <sub>`choosing the pivot of a selection`</sub>
- rotates several things about the centre of everything, shifted 1.25 mm sideways only when points would leave the grid <sub>`choosing the pivot of a selection`</sub>
- mirrors about the exact centre of everything <sub>`choosing the pivot of a selection`</sub>
- brings shapes and rails back after mirroring twice with the pivot the keys use <sub>`choosing the pivot of a selection`</sub>
- brings shapes and ducts back after four rotations with the pivot the keys use, staying on the grid <sub>`choosing the pivot of a selection`</sub>
- leaves a single circle where it is when mirrored or rotated <sub>`choosing the pivot of a selection`</sub>
- ignores a nameplate bound to a part when choosing the pivot <sub>`choosing the pivot of a selection`</sub>
- does not rotate or mirror a dimension bound to parts that stay <sub>`choosing the pivot of a selection`</sub>
- rotates a dimension together with the parts it is bound to <sub>`choosing the pivot of a selection`</sub>
- still moves a dimension bound to parts <sub>`choosing the pivot of a selection`</sub>
- turns a single footprint about the centre of its rectangle <sub>`choosing the pivot of a selection`</sub>
- brings a single footprint back after four rotations about its own centre <sub>`choosing the pivot of a selection`</sub>
- uses the centre of shapes, harnesses and cables when only those are selected <sub>`choosing the pivot of a selection`</sub>
- uses the centre of the rectangles of several panel elements <sub>`choosing the pivot of a selection`</sub>
- returns the origin for an empty selection <sub>`choosing the pivot of a selection`</sub>
- lengthens or shortens a straight wire when the part moves along it <sub>`wires following a moved part`</sub>
- bends a straight wire into a Z shape when the part moves sideways <sub>`wires following a moved part`</sub>
- slides the corner of an L-shaped wire <sub>`wires following a moved part`</sub>
- bends a vertical wire into a Z shape with vertical exits <sub>`wires following a moved part`</sub>
- keeps the direction of a wire attached by its first point <sub>`wires following a moved part`</sub>
- keeps the other fields of a following wire <sub>`wires following a moved part`</sub>
- moves the end of a diagonal wire straight to the new pin place <sub>`wires following a moved part`</sub>
- keeps two points when the moved end lands on the far end <sub>`wires following a moved part`</sub>
- moves a wire between two selected parts rigidly <sub>`wires following a moved part`</sub>
- lists a selected wire among the rigidly moved ids <sub>`wires following a moved part`</sub>
- leaves wires alone when following is turned off <sub>`wires following a moved part`</sub>
- does not touch wires that are not on a pin <sub>`wires following a moved part`</sub>
- changes no wire when the movement is zero <sub>`wires following a moved part`</sub>
- keeps both wires through the old connection place when two wires meet on the moved pin <sub>`wires following a part at a shared connection`</sub>
- keeps the wire through a junction that sits on the moved pin <sub>`wires following a part at a shared connection`</sub>
- keeps the wire on the rotated pin with only horizontal and vertical segments <sub>`wires following a rotated or mirrored part`</sub>
- keeps the wire on the mirrored pin with only horizontal and vertical segments <sub>`wires following a rotated or mirrored part`</sub>
- rotates a wire whose both ends are on the selected part <sub>`wires following a rotated or mirrored part`</sub>
- routes the wire around the part when a mirror moves its pin to the far side, without touching the other pin <sub>`following wires never touch another pin of the turned part`</sub>
- keeps the following wire off the other pin after a 90 degree turn <sub>`following wires never touch another pin of the turned part`</sub>
- keeps the plain shortest shape when no other pin is in the way <sub>`following wires never touch another pin of the turned part`</sub>
- still passes through a junction on its middle after the part moves <sub>`following wires keep what was connected along them`</sub>
- still passes under a net label placed on its middle <sub>`following wires keep what was connected along them`</sub>
- does not run over a pin of a neighbouring part <sub>`following wires keep what was connected along them`</sub>
- carries a wire between two moved parts together with the junction and the branch on it <sub>`following wires keep what was connected along them`</sub>
- stretches a zero-length wire between two touching pins when one part moves away <sub>`following wires keep what was connected along them`</sub>
- shows moved entities at their new place and reshaped wires in their new shape without changing the original <sub>`the sheet after a plan`</sub>
- reports the pin places of every part after the edit <sub>`the result of a plan`</sub>
- skips the pins of a part whose definition is unknown <sub>`the result of a plan`</sub>
- does not modify the sheet <sub>`the result of a plan`</sub>
- emits one move command followed by the wire updates <sub>`the result of a plan`</sub>
- emits only update commands for a rotation <sub>`the result of a plan`</sub>

### drawOps

- draws an L-shaped wire, horizontal first, from two clicks finished with Enter <sub>`wire tool`</sub>
- flips the corner to vertical first when / is pressed before the second click <sub>`wire tool`</sub>
- draws the next segment vertical first after V is pressed <sub>`wire tool`</sub>
- draws the next segment horizontal first after H is pressed <sub>`wire tool`</sub>
- discards the half-drawn wire on Esc and stays in the wire tool <sub>`wire tool`</sub>
- returns to the select tool on a second Esc <sub>`wire tool`</sub>
- finishes the wire on a right click and stays in the wire tool <sub>`wire tool`</sub>
- does not take the right click in the select tool <sub>`wire tool`</sub>
- finishes the wire as soon as the second click lands on a part's pin <sub>`wire tool`</sub>
- removes the last clicked point on Backspace <sub>`wire tool`</sub>
- never deletes a selected part on Backspace while drawing <sub>`wire tool`</sub>
- adds no duplicate point when the wire is finished with a double click <sub>`wire tool`</sub>
- adds the wire and a junction in one edit when its end lands on another wire <sub>`wire tool`</sub>
- adds no junction when the new wire only crosses another wire <sub>`wire tool`</sub>
- adds a junction where the new wire passes over the end of another wire <sub>`wire tool`</sub>
- draws a straight two-point wire when ortho is off <sub>`wire tool`</sub>
- keeps the wire on the pin when a part is dragged, as one edit <sub>`moving, rotating and mirroring`</sub>
- moves the part alone when Alt is held during the drag <sub>`moving, rotating and mirroring`</sub>
- sends a single move command for a part with no wires <sub>`moving, rotating and mirroring`</sub>
- rotates the selected part by 90 degrees in place with R <sub>`moving, rotating and mirroring`</sub>
- mirrors the selected part left to right with X <sub>`moving, rotating and mirroring`</sub>
- mirrors the selected part upside down with Y <sub>`moving, rotating and mirroring`</sub>
- keeps the wire end on the rotated pin when a part is rotated <sub>`moving, rotating and mirroring`</sub>
- does not handle R when nothing is selected <sub>`moving, rotating and mirroring`</sub>
- mirrors the placement preview with X while placing a part <sub>`moving, rotating and mirroring`</sub>
- places a mirrored part after X was pressed <sub>`moving, rotating and mirroring`</sub>
- moves the selection by one grid step with an arrow key <sub>`moving, rotating and mirroring`</sub>
- does not handle arrow keys without a selection <sub>`moving, rotating and mirroring`</sub>
- keeps the wire on the pin when an arrow key is pressed twice in quick succession <sub>`moving connected things again and again`</sub>
- turns the part twice when R is pressed twice in quick succession <sub>`moving connected things again and again`</sub>
- adds no second junction when two joined wires are moved together with their junction <sub>`moving connected things again and again`</sub>
- keeps the wire between two parts when one is moved until their pins touch, and stretches it again when moved away <sub>`moving connected things again and again`</sub>
- tells the screen that the tool went back to select when the sheet changes <sub>`what the screen sees after a sheet switch`</sub>
- places a wire point where the cursor points after zooming without moving the mouse <sub>`what the screen sees after a sheet switch`</sub>
- counts the variant sheet itself when placing on it <sub>`reference numbering`</sub>
- numbers a new part after the parts on every sheet of the project <sub>`reference numbering`</sub>
- ignores parts on a layout variant sheet when numbering <sub>`reference numbering`</sub>
- clears the selection when the tool changes <sub>`tools, selection and keys`</sub>
- clears the selection on Esc in the select tool <sub>`tools, selection and keys`</sub>
- deletes the selection with Delete in the select tool <sub>`tools, selection and keys`</sub>
- deletes nothing with Delete while the wire tool is active <sub>`tools, selection and keys`</sub>
- selects everything on the sheet with Cmd+A <sub>`tools, selection and keys`</sub>
- selects everything on the sheet with Ctrl+A <sub>`tools, selection and keys`</sub>
- leaves Cmd+W and Ctrl+W alone and does not start the wire tool <sub>`tools, selection and keys`</sub>
- starts the wire tool with a plain W <sub>`tools, selection and keys`</sub>
- redoes with Ctrl+Y <sub>`tools, selection and keys`</sub>
- answers at once with an action for a key it uses <sub>`tools, selection and keys`</sub>
- answers with nothing for a key it does not use <sub>`tools, selection and keys`</sub>
- selects only what is completely inside a box dragged left to right <sub>`tools, selection and keys`</sub>
- also selects what a box dragged right to left merely touches <sub>`tools, selection and keys`</sub>
- does not pick a wire 10 screen pixels away when zoomed in <sub>`tools, selection and keys`</sub>
- picks a wire that is 3 screen pixels away <sub>`tools, selection and keys`</sub>
- discards a half-drawn wire and returns to select when the sheet is switched <sub>`sheets and view`</sub>
- clears the selection when the sheet is switched <sub>`sheets and view`</sub>
- restores each sheet's zoom and position when you come back to it <sub>`sheets and view`</sub>
- fits the paper to the canvas when a sheet is opened for the first time <sub>`sheets and view`</sub>
- selects the targets and brings all of them into view <sub>`sheets and view`</sub>
- fits the whole sheet with F <sub>`sheets and view`</sub>
- centres the selection with Shift+F <sub>`sheets and view`</sub>
- zooms in by 1.15 with one notch of the mouse wheel <sub>`sheets and view`</sub>
- pans without zooming on a trackpad scroll <sub>`sheets and view`</sub>
- zooms with a pinch gesture <sub>`sheets and view`</sub>

### junctions

- asks for a dot where a new wire ends on the middle of another wire <sub>`adding junction dots so that edited wires connect`</sub>
- asks for a dot where a wire ends on a corner of another wire <sub>`adding junction dots so that edited wires connect`</sub>
- asks for a dot where a new wire passes over the end of an existing wire <sub>`adding junction dots so that edited wires connect`</sub>
- asks for nothing where two wires only cross <sub>`adding junction dots so that edited wires connect`</sub>
- asks for nothing where a wire end meets another wire end <sub>`adding junction dots so that edited wires connect`</sub>
- asks for nothing where a junction dot already exists <sub>`adding junction dots so that edited wires connect`</sub>
- asks for nothing at a symbol pin <sub>`adding junction dots so that edited wires connect`</sub>
- asks for two dots when both ends of a new wire land on two wires <sub>`adding junction dots so that edited wires connect`</sub>
- asks for a dot where one changed wire ends on the middle of another changed wire <sub>`adding junction dots so that edited wires connect`</sub>
- does not compare a changed wire with its own old shape <sub>`adding junction dots so that edited wires connect`</sub>
- returns one dot when two ends land on the same place <sub>`adding junction dots so that edited wires connect`</sub>
- does not ask for a dot where a wire ends on itself <sub>`adding junction dots so that edited wires connect`</sub>
- ignores wires with fewer than two points <sub>`adding junction dots so that edited wires connect`</sub>

### macroMirror

- moves each part across the base point and flips the part itself <sub>`mirroring a macro`</sub>
- moves wires, junctions, shapes and cable lines across the base point <sub>`mirroring a macro`</sub>
- turns a net label to face the other way <sub>`mirroring a macro`</sub>
- keeps wire ends on the mirrored pins <sub>`mirroring a macro`</sub>
- mirrors a macro whose parts leave out the rotation <sub>`mirroring a macro`</sub>
- mirrors every variant <sub>`mirroring a macro`</sub>
- keeps ids, core assignments, placeholders and value sets <sub>`mirroring a macro`</sub>
- leaves the original macro untouched <sub>`mirroring a macro`</sub>
- gives the original layout back when mirrored twice <sub>`mirroring a macro`</sub>

### macroPlacement

- switches to the macro tool with variant A and no rotation <sub>`starting macro placement`</sub>
- leaves macro placement on Escape, back to the select tool <sub>`starting macro placement`</sub>
- rotates the ghost a quarter turn per R, back to the start after four <sub>`R and Tab during macro placement`</sub>
- cycles the variants A, B, C and back to A on Tab <sub>`R and Tab during macro placement`</sub>
- keeps the single variant A on Tab when the macro has no other variants <sub>`R and Tab during macro placement`</sub>
- does not swallow Tab when no macro is being placed <sub>`R and Tab during macro placement`</sub>
- applies a library macro by id at the clicked point with the current variant and rotation <sub>`confirming a macro placement`</sub>
- applies a pasted macro by value instead of by id, since it has no file <sub>`confirming a macro placement`</sub>
- stays in macro placement after a click, so the same macro can be placed again <sub>`confirming a macro placement`</sub>
- passes the value set chosen in the dialog to the insert <sub>`placing a macro with a value set`</sub>
- inserts a macro with no value set chosen just as it was saved <sub>`placing a macro with a value set`</sub>
- copies the selection on Cmd+C and starts placing it on Cmd+V <sub>`Cmd+C / Cmd+V`</sub>
- does not swallow Cmd+C with an empty selection nor Cmd+V with an empty clipboard <sub>`Cmd+C / Cmd+V`</sub>

### panelPlacement

- draws the enclosure with one rectangle drag <sub>`panel drawing tools on a panel sheet`</sub>
- draws a DIN rail with one horizontal drag <sub>`panel drawing tools on a panel sheet`</sub>
- draws a duct with one rectangle drag <sub>`panel drawing tools on a panel sheet`</sub>
- sends nothing when the drawing is abandoned with Escape <sub>`panel drawing tools on a panel sheet`</sub>
- enters footprint placement for the chosen part <sub>`placing an unplaced part`</sub>
- commits the footprint on click and snaps it onto the rail <sub>`placing an unplaced part`</sub>
- toggles the footprint between 0 and 90 degrees on R <sub>`placing an unplaced part`</sub>
- returns to the select tool once the part is placed <sub>`placing an unplaced part`</sub>
- selects panel entities by clicking them <sub>`placing an unplaced part`</sub>
- snaps a footprint drag onto the rail <sub>`placing an unplaced part`</sub>
- refuses the schematic tools on a panel sheet <sub>`tools that do not belong to the sheet`</sub>
- refuses the panel tools on a schematic sheet <sub>`tools that do not belong to the sheet`</sub>
- does not start footprint placement on a schematic sheet <sub>`tools that do not belong to the sheet`</sub>
- keeps select, move and delete available on a panel sheet <sub>`tools that do not belong to the sheet`</sub>

### reference

- starts at 1 in an empty project <sub>`numbering the next reference designator`</sub>
- starts at 1 without a project <sub>`numbering the next reference designator`</sub>
- continues the numbering across all sheets <sub>`numbering the next reference designator`</sub>
- ignores layout-comparison sheets <sub>`numbering the next reference designator`</sub>
- ignores other prefixes that merely start with the same letters <sub>`numbering the next reference designator`</sub>
- takes the number after the largest one even when there are gaps <sub>`numbering the next reference designator`</sub>
- counts a number followed by suffix letters <sub>`numbering the next reference designator`</sub>
- ignores references with a second number or no number <sub>`numbering the next reference designator`</sub>
- ignores entities that are not symbols <sub>`numbering the next reference designator`</sub>

### selectionRules

- cannot be picked with a click <sub>`elements hidden by a display class`</sub>
- lets a visible wire under a hidden part be picked <sub>`elements hidden by a display class`</sub>
- applies to every kind of element <sub>`elements hidden by a display class`</sub>
- applies to panel elements on a panel sheet <sub>`elements hidden by a display class`</sub>
- are left out of a box selection <sub>`elements hidden by a display class`</sub>
- are left out of select all <sub>`elements hidden by a display class`</sub>
- drop out of the selection when their class is hidden <sub>`elements hidden by a display class`</sub>
- are not deleted by Delete after being hidden while selected <sub>`elements hidden by a display class`</sub>
- leave nothing to delete when everything selected was hidden <sub>`elements hidden by a display class`</sub>
- can be picked again once the class is shown <sub>`elements hidden by a display class`</sub>
- are shown again when a jump selects them <sub>`elements hidden by a display class`</sub>
- are not bound by the dimension tool <sub>`elements hidden by a display class`</sub>
- keep the selection when a class without elements is hidden <sub>`elements hidden by a display class`</sub>
- R turns a selected shape a quarter turn about its centre <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- X and Y mirror a selected shape <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- R turns a selected harness boundary and a cable <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- turns parts and shapes together as one edit <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- R toggles a selected footprint between 0 and 90 degrees in place <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- X mirrors several panel elements about their common centre <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- leaves a DIN rail alone on R and says how many items were left <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- sends no edit when nothing selected can be rotated <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- shows no left-alone message when everything was transformed <sub>`rotating and mirroring shapes, harnesses, cables and panel elements`</sub>
- X places the macro mirrored left to right <sub>`mirroring a macro while placing it`</sub>
- Y places the macro mirrored top to bottom <sub>`mirroring a macro while placing it`</sub>
- pressing X twice puts the macro back as it was <sub>`mirroring a macro while placing it`</sub>
- keeps the chosen variant and value set when mirrored <sub>`mirroring a macro while placing it`</sub>
- mirrors pasted items too <sub>`mirroring a macro while placing it`</sub>
- starts the next placement unmirrored <sub>`mirroring a macro while placing it`</sub>
- shows a toast and stays in macro placement <sub>`a macro that cannot be inserted`</sub>
- hides an internal reason behind a plain sentence <sub>`a macro that cannot be inserted`</sub>
- shows no toast when the macro is inserted <sub>`a macro that cannot be inserted`</sub>
- goes back to the basic hint when Esc leaves the wire tool <sub>`the status bar hint of a tool`</sub>
- does not keep the wire hint when switching straight to another tool <sub>`the status bar hint of a tool`</sub>
- clears a hint logged by the screen after entering a tool <sub>`the status bar hint of a tool`</sub>
- clears the macro placement hint on Esc <sub>`the status bar hint of a tool`</sub>
- clears the hint when a sheet switch ends the tool <sub>`the status bar hint of a tool`</sub>
- keeps a message when the select tool is chosen again <sub>`the status bar hint of a tool`</sub>
- shows the result message after a reserved contact is placed and the tool ends <sub>`the status bar hint of a tool`</sub>
- the startup hint names only keys that work <sub>`the status bar hint of a tool`</sub>
- zooms about the pinch position <sub>`pinch zoom from WebKit gesture events`</sub>
- zooms about the cursor when the event carries no position <sub>`pinch zoom from WebKit gesture events`</sub>

### shapePlacement

- draws a rectangle with one drag <sub>`drawing shapes`</sub>
- draws a line and a circle with one drag each <sub>`drawing shapes`</sub>
- creates nothing from a stray click <sub>`drawing shapes`</sub>
- draws a polyline by clicking each corner and finishing with a double click <sub>`drawing shapes`</sub>
- finishes a polyline with Enter and throws away a single stray point <sub>`drawing shapes`</sub>
- refuses the shape tools on a panel layout sheet <sub>`drawing shapes`</sub>
- picks a shape by its outline, not by the area inside it <sub>`selecting shapes`</sub>
- moves every point of a shape with one move_entities command <sub>`selecting shapes`</sub>

### wireLegendPlacement

- places one legend block with the clicked point as its top-left corner <sub>`wire legend block on the canvas`</sub>
- selects the legend block by clicking inside its table, and not outside it <sub>`wire legend block on the canvas`</sub>
- moves a selected legend block by dragging it <sub>`wire legend block on the canvas`</sub>

### wireRoute

- treats two points closer than 0.01 mm as the same place <sub>`telling whether two points are the same place`</sub>
- treats two points 0.01 mm or more apart as different places <sub>`telling whether two points are the same place`</sub>
- goes sideways first and then up or down when horizontal is first <sub>`routing one L-shaped leg of a wire`</sub>
- goes up or down first and then sideways when horizontal is not first <sub>`routing one L-shaped leg of a wire`</sub>
- adds no corner when the target is straight across or straight up <sub>`routing one L-shaped leg of a wire`</sub>
- adds nothing when the target is where the leg starts <sub>`routing one L-shaped leg of a wire`</sub>
- ends exactly at an off-grid target <sub>`routing one L-shaped leg of a wire`</sub>
- merges consecutive points at the same place <sub>`tidying a wire polyline`</sub>
- removes a point in the middle of a straight run <sub>`tidying a wire polyline`</sub>
- keeps the corners <sub>`tidying a wire polyline`</sub>
- keeps the tip of a line that doubles back <sub>`tidying a wire polyline`</sub>
- keeps the tip of a line that returns to its start <sub>`tidying a wire polyline`</sub>
- returns an empty or single-point line as it is <sub>`tidying a wire polyline`</sub>
- returns copies and leaves the given points untouched <sub>`tidying a wire polyline`</sub>
- joins clicked points with L-shaped legs using the arriving point's direction <sub>`building the wire from the clicked points`</sub>
- draws a straight leg when the leg is not orthogonal <sub>`building the wire from the clicked points`</sub>
- adds no point for a repeated click <sub>`building the wire from the clicked points`</sub>
- returns nothing for no clicks and one point for one click <sub>`building the wire from the clicked points`</sub>
- accepts a point in the middle of the segment <sub>`telling whether a point is on a line segment`</sub>
- accepts both ends of the segment <sub>`telling whether a point is on a line segment`</sub>
- rejects a point on the line beyond the end of the segment <sub>`telling whether a point is on a line segment`</sub>
- rejects a point 0.01 mm or more away from the segment <sub>`telling whether a point is on a line segment`</sub>
- treats a zero-length segment as a single point <sub>`telling whether a point is on a line segment`</sub>


## FreeCAD add-on (MadakeCAD Link)


### Link API client (Python)

- The client talks to MadakeCAD's Link API on localhost, port 9310 unless told otherwise. <sub>`test_base_url_points_at_the_local_link_api`</sub>
- The connection check and the project snapshot come back as decoded JSON. <sub>`test_health_and_project_are_decoded_from_json`</sub>
- Netlist and parts requests pass the sheet id, search text and category as query parameters. <sub>`test_netlist_and_parts_pass_their_filters_as_query_parameters`</sub>
- The connection list is read from the app, and an app too old to have it gives None so the add-on works by wire. <sub>`test_connections_are_read_and_an_older_app_without_them_gives_none`</sub>
- Commands are posted as a JSON array and one patch comes back per command, so every write goes through MadakeCAD's Command engine. <sub>`test_commands_are_posted_as_a_json_array_and_return_one_patch_each`</sub>
- Posting with batch asks for the whole array to be one edit (?batch=true), so a panel action costs the user a single undo in MadakeCAD. <sub>`test_a_batch_post_asks_madakecad_for_a_single_undo_step`</sub>
- A stream that dies while being read (app quit mid-message, socket reset, nothing arriving) is reported as a sentence naming the port and telling the user to connect again, never as a raw socket error. <sub>`test_errors_while_reading_the_event_stream_become_readable_link_errors`</sub>
- A refused connection, an HTTP error and invalid JSON all raise LinkError with a message that says what went wrong. <sub>`test_errors_are_reported_as_link_errors_with_a_readable_message`</sub>
- The event stream yields each patch as ("patch", {revision, ops}), joining multi-line data and skipping keep-alive comments. <sub>`test_events_yield_patches_from_the_sse_stream`</sub>
- Lines without an event name are "message" events, data is dispatched at the blank line, and a trailing event without a blank line is still delivered. <sub>`test_parse_sse_defaults_the_event_name_and_dispatches_on_blank_lines`</sub>

### Live follow & settings

- A patch is applied only when its revision is newer than the last one seen; duplicates and older patches are ignored. <sub>`test_only_newer_revisions_are_accepted`</sub>
- The panel reloads when the shown sheet's entities change or when sheets are added, removed, renamed or the project is replaced, but not for edits on another sheet. <sub>`test_refresh_is_needed_for_the_shown_sheet_and_structural_changes`</sub>
- Reordering sheets in MadakeCAD reloads the panel even when another sheet is shown, so the sheet list keeps the same order. <sub>`test_reordering_sheets_reloads_whatever_sheet_is_shown`</sub>
- Before a sheet has been chosen, any entity change reloads the panel so the first view is current. <sub>`test_with_no_sheet_shown_yet_any_entity_change_reloads`</sub>
- Adding, replacing or undoing a FreeCAD link in MadakeCAD reloads the panel even while a sheet is shown, so the linked-object and placement columns never show links that are gone. <sub>`test_a_change_to_the_freecad_links_reloads_whatever_sheet_is_shown`</sub>
- An op is scoped to the sheet named by its sheet_id or by the sheet it carries; an op naming no sheet is project-wide and always reloads, so a new project-wide op is never missed. <sub>`test_an_op_that_names_no_sheet_counts_as_project_wide`</sub>
- The port setting keeps integers from 1 to 65535 and falls back to 9310 for anything else (text, 0, too large). <sub>`test_port_setting_accepts_valid_ports_and_falls_back_to_the_default`</sub>

### link_initgui

- FreeCAD runs InitGui.py without telling it its own file name; the workbench still registers, and its icon is the file shipped in the add-on's resources folder. <sub>`test_the_workbench_registers_when_freecad_runs_initgui_without_a_file_name`</sub>
- When the workbench is first opened, its commands are registered once and placed on the "MadakeCAD Link" toolbar and menu. <sub>`test_opening_the_workbench_puts_its_commands_on_a_toolbar_and_a_menu`</sub>

### Part linking & wire-length write-back

- A device drawn with several symbols has one row, keyed by the device and showing the coil's sheet and part. <sub>`test_part_rows_have_one_row_per_device`</sub>
- Two parts that share a reference are listed with their function and location; other parts keep the reference of the drawing. <sub>`test_parts_with_one_reference_are_told_apart_by_location`</sub>
- A link stored with the id of one symbol is shown on the row of its device. <sub>`test_an_old_link_by_symbol_id_resolves`</sub>
- The link of a device is found from any of its symbols, so nets reach the linked object. <sub>`test_every_symbol_of_a_linked_device_finds_the_link`</sub>
- Unlinking a device also removes the id of its symbols that an older version wrote on FreeCAD objects. <sub>`test_untag_removes_old_symbol_ids_too`</sub>
- The parts list has one row per symbol, sorted by sheet and designator, with the 3D model of its part number and the FreeCAD object it is linked to. <sub>`test_part_rows_list_symbols_with_their_3d_model_and_linked_object`</sub>
- The wire list has one row per wire with its net or wire number, current length, where the length came from, and the linked route object. <sub>`test_wire_rows_show_net_length_source_and_linked_route`</sub>
- STEP/IGES/BREP files are inserted as shapes, .FCStd files are merged as documents, and anything else cannot be inserted. <sub>`test_model_kind_recognises_shape_files_and_freecad_documents`</sub>
- Linking sends a set_mech_link command with the entity id, the FreeCAD document path, the object name and the sync time; unlinking sends remove_mech_link. <sub>`test_link_commands_carry_the_entity_id_document_path_object_name_and_time`</sub>
- Linking an entity again keeps the placement FreeCAD has already synced for it, so inserting or re-linking a model never throws the panel layout's position away. <sub>`test_relinking_keeps_the_placement_freecad_already_synced`</sub>
- Route objects are matched to wires by their madake_id; lengths are converted from millimetres to metres (1 mm resolution) and objects that are not wires are ignored. <sub>`test_measured_route_lengths_are_converted_to_metres_and_matched_to_wires`</sub>
- The write-back is one set_wire_lengths command per sheet whose entries carry the metre length and the source "freecad", so MadakeCAD can warn before a manual overwrite. <sub>`test_write_back_is_one_command_per_sheet_with_the_freecad_source`</sub>
- Measuring also registers the route object as the wire's link, but only when the wire is not already linked to that same object. <sub>`test_routes_are_linked_only_when_not_already_linked_to_that_object`</sub>
- Pointing a wire at a different route object keeps the placement already synced for that wire, so measuring never erases geometry FreeCAD masters. <sub>`test_relinking_a_route_to_another_object_keeps_its_synced_placement`</sub>
- Unlinking takes the MadakeCAD id off every FreeCAD object that carried it, and leaves objects of other parts and wires as they are. <sub>`test_unlinking_removes_the_id_from_the_freecad_objects_of_that_entity_only`</sub>
- After a route is unlinked, the next measurement skips it: its length is not written and it is not linked to the wire again. <sub>`test_an_unlinked_route_is_not_measured_or_linked_again`</sub>
- If FreeCAD cannot remove the property from an object, the id is emptied instead, which also takes the object out of the next measurement. <sub>`test_an_object_whose_property_cannot_be_removed_gets_an_empty_id`</sub>
- If one object refuses to give up its id, the remaining objects are still cleared, and the one that kept its id is named so the user can clear it by hand. <sub>`test_an_object_that_refuses_the_change_is_reported_and_the_others_are_still_cleared`</sub>
- An empty id never matches: objects with an empty or missing id are left alone. <sub>`test_unlinking_without_an_id_touches_nothing`</sub>
- Routes tagged with a connection key become one command that writes each length by its key, with source freecad. <sub>`test_routes_tagged_with_a_connection_key_write_lengths_by_key`</sub>
- A route whose connection is gone, or whose tag cannot be read, writes nothing. <sub>`test_a_route_of_a_connection_that_no_longer_exists_is_left_out`</sub>

### Project overview & netlist view

- The project summary shows the project name, the revision and, per sheet, how many symbols, wires and other entities it holds. <sub>`test_summary_carries_name_revision_and_per_sheet_entity_counts`</sub>
- An empty or partial snapshot summarizes to an unnamed project with no sheets instead of failing. <sub>`test_an_empty_snapshot_summarizes_to_zero`</sub>
- Each netlist row shows the net name, wire number, label, the pins as "K1:A1, TB1:3" and how many wires form the net. <sub>`test_rows_show_net_name_wire_number_label_pins_and_wire_count`</sub>
- A pin whose symbol has no designator is shown as "?:<pin>" so the row still reads. <sub>`test_pins_without_a_designator_show_a_placeholder`</sub>
- A pin with a terminal number is listed by that number instead of the symbol pin. <sub>`test_pins_show_the_terminal_number`</sub>

### link_panel

- Unlinking a route takes the connection off that route only; a route with the same name in another open document keeps its connection. <sub>`test_unlinking_a_route_leaves_a_route_of_the_same_name_in_another_document_alone`</sub>
- A new stub is not registered on a wire that already has a route, so the link of the older route stays. <sub>`test_new_stubs_do_not_take_a_wire_that_another_route_is_linked_to`</sub>
- When the linked route was deleted from the document, the new stub becomes the route of the wire. <sub>`test_a_new_stub_replaces_the_link_of_a_route_that_was_deleted`</sub>
- When MadakeCAD does not answer with its connections, no length is written and the reason is shown. <sub>`test_lengths_are_not_written_when_the_connections_cannot_be_read`</sub>
- The other lengths are written, and the status names every route whose connection is not in MadakeCAD. <sub>`test_routes_without_a_connection_are_named_after_the_write_back`</sub>
- With a MadakeCAD that has no connection list, routes tagged with a wire are written and the others are named. <sub>`test_an_older_madakecad_still_gets_the_lengths_of_wire_routes`</sub>

### Route sync, net highlight & placements

- A wire whose net joins two linked parts gets one route stub from one part's placement to the other's, tagged with the wire id and named after the net. <sub>`test_a_wire_between_two_linked_parts_gets_one_stub_between_their_placements`</sub>
- Nets whose parts are not linked, or whose linked objects are missing from the FreeCAD document, produce no stub. <sub>`test_parts_without_a_link_or_not_in_the_document_produce_no_stub`</sub>
- Three linked parts on one net are chained in name order into two segments, assigned to the net's wires in order; extra wires get no stub and extra segments are dropped when wires run out. <sub>`test_a_net_with_three_parts_is_chained_and_segments_follow_the_wire_ids`</sub>
- Wires that already have a route object in the document are skipped, so creating stubs again never duplicates them. <sub>`test_rerunning_skips_wires_that_already_have_a_route_object`</sub>
- A stub whose two parts sit at the same position cannot be a line, so it is separated out to be reported to the user while the other stubs are still created. <sub>`test_stubs_between_parts_at_the_same_position_are_reported_instead_of_drawn`</sub>
- Ends closer together than a thousandth of a millimetre count as the same point (FreeCAD cannot make a line from them), anything further apart is drawn. <sub>`test_ends_a_thousandth_of_a_millimetre_apart_still_count_as_the_same_point`</sub>
- Highlighting a net selects the FreeCAD objects of its linked parts and of its linked route wires, each object once, ignoring unlinked pins. <sub>`test_highlighting_a_net_selects_its_linked_parts_and_routes_once_each`</sub>
- Syncing a placement sends set_mech_link with the object's base point in millimetres (1 µm resolution) and its rotation in degrees, keeping the existing link data. <sub>`test_placement_command_carries_the_base_in_mm_and_the_rotation_in_degrees`</sub>
- Sync placements writes one command per linked object present in the document and skips objects whose stored placement is already the same. <sub>`test_sync_placements_writes_only_linked_objects_whose_placement_changed`</sub>
- A rotation about Z is stored in degrees, signed by the axis direction; a part tilted about another axis has no panel rotation at all, so it is reported instead of being stored as that angle. <sub>`test_only_a_rotation_about_the_z_axis_is_stored_as_a_panel_rotation`</sub>
- Each connection between two linked parts gets one stub from the part of its own From end to the part of its To end, tagged with the connection key. <sub>`test_each_connection_between_linked_parts_gets_a_stub_between_its_own_two_parts`</sub>
- A jumper, a connection with an unlinked part and a connection between two terminals of one part get no stub. <sub>`test_jumpers_unlinked_parts_and_one_part_connections_get_no_stub`</sub>
- A connection that already has a route, tagged by connection key or by one of its wires as an older version did, gets no new stub. <sub>`test_a_connection_with_a_route_is_not_given_another`</sub>

