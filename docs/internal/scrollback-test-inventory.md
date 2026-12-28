# Attach scrollback: test inventory (Phase 5)

Specs: DASH-ATT-017 … DASH-ATT-024, DASH-PERF-010, DASH-PERF-011, amended DASH-ATT-003 and DASH-ATT-005 (`docs/specs/dash-specs.md`). LLD: `docs/llds/dash.md` § Attach → Scrollback.

How a "real terminal" is checked everywhere: the client's bytes go into an independent `vt100::Parser` with 10 000 lines of scrollback, which keeps rows scrolled off a top-anchored full region, as xterm does. Every client frame is also checked to never contain `CSI 2 J`, `?1049h`, `?47h` or `?1047h`.

## Pinned choices (approved)

1. The agent's `CSI 3 J` clears the kept history (numbering continues) and is passed to the attached terminal. `ESC c` clears nothing.
2. The dash writes a dim `── name·SIGIL ──` row before history from a session other than the last one it wrote. `muzzle attach` writes none.
3. `muzzle attach` always asks from 0. A capped or gapped history starts with `… N earlier lines not kept` (`line` when N is 1, plain digits).
4. History lives only in memory: never on disk, in the audit log or in the registry.
5. A history line is text plus SGR only. It is capped at 32 KiB, with attributes dropped past the cap. The history keeps the newest 1 000 lines and at most 1 MiB.

## Pinned during Phase 5

These came out of the subagents' findings and are folded into the specs:
- **Which rows count:** rows scrolled off by LF, IND or NEL at the region's bottom, or by `CSI S`. Rows moved by `CSI L` or `CSI M` are not kept, as in xterm. vt100 0.18 lacks IND and NEL, so Phase 6 adds them.
- **Which erase clears:** only `CSI 3 J`, with leading zeros allowed. `CSI ? 3 J` and `CSI 3;1 J` don't.
- **Text:** a line's text is kept exactly, bidi and zero-width characters included, as in live output.
- **Erased while detached:** if the agent erased scrollback after the client's last line, `cleared` comes before the lines, and no note is written. `history_from` 0 never gets this `cleared`.
- **Coalescing:** erasures with no line kept between them are one `cleared`, and an overflow sends exactly one (zero without an erase).
- **Pending events:** events stay bounded with nothing attached.
- **Existing bug found:** a second `attach` on an attached connection closes it without sending `error {code:"protocol"}`, which DASH-ATT-003 requires. Phase 6 fixes it.

## DASH-ATT-017: which rows become history, and how a line is stored

### `crates/sandbox-core/tests/dash_screen.rs`

**Basic scrolling and numbering**
- A fresh model, then output that never scrolls → range {0,0}, nothing kept, no events, `clears()` 0 → `att_017_a_fresh_model_has_no_history` (a guard)
- 10×3 screen, "one..four" → keeps exactly ["one"], range {0,1}; the rows are [two, three, four] → `att_017_a_line_feed_at_the_bottom_keeps_the_top_row`
- 10 lines on 2 rows → keeps L0..L8, numbered 0..8; range {0,9} → `att_017_lines_are_numbered_from_0_one_more_each`
- Line feeds → `att_017_a_bare_line_feed_scrolls_like_cr_lf_and_keeps_the_column`
  - a bare LF keeps the column, so the lines are ["a", " b"];
  - CRLF gives ["a", "b"];
  - VT and FF act as LF.

**IND, NEL and `CSI S`**
- IND at the bottom → keeps ["a"]; IND above the bottom keeps nothing → `att_017_ind_at_the_bottom_scrolls_and_keeps_the_top_row`
- NEL at the bottom → keeps ["a"]; the screen scrolls → `att_017_nel_at_the_bottom_scrolls_and_keeps_the_top_row`
- `CSI 2 S` keeps ["1","2"]; `CSI S` and `CSI 0 S` keep one each → `att_017_csi_s_keeps_the_rows_it_scrolls_off`
- `CSI 10 S` on 3 rows keeps each row once; `CSI 65535 S` then adds 3 empty lines, range {0,6} → `att_017_csi_s_beyond_the_row_count_keeps_each_row_once`
- Blank rows scrolled off → kept as empty lines → `att_017_blank_rows_that_leave_the_top_are_kept_as_empty_lines`

**Rows that are not kept**
- `CSI 2 L` / `CSI 9 L` at home → none kept → `att_017_csi_l_at_the_first_row_pushes_rows_off_the_bottom_and_keeps_none` (a guard)
- `CSI 2 M` / `CSI 9 M` at row 1 → none kept; the rows are exactly ["c","",""] / ["","",""] → `att_017_csi_m_at_the_first_row_keeps_none` (a guard)
- `CSI 2 T`, and RI twice at the top → none kept → `att_017_scrolling_down_keeps_none` (a guard)

**Scroll regions**
- Region 1;3 of 5 → `att_017_a_region_from_the_first_row_up_to_a_lower_bottom_keeps_its_top_row`
  - an LF at the region's bottom keeps ["a"], and rows d and e stay;
  - `CSI 5 S` keeps [a, b, c, ""].
- Region 2;5 or 2;3 → none kept, though the screen scrolls. After `CSI r`, lines are kept again, numbered from 0 → `att_017_a_region_starting_below_the_first_row_keeps_none`
- Region 1;3 with the cursor on row 5 of 5: LF, LF×3, IND and NEL → nothing kept and the screen unchanged → `att_017_lf_at_the_bottom_row_below_a_top_anchored_region_keeps_none` (a guard)

**The alternate screen**
- Modes 47, 1047 and 1049, with 20 lines, `S` and a region scroll in the alternate screen → only the main screen's "m0" is kept; after leaving, [m0, m1, x] → `att_017_the_alternate_screen_keeps_none_in_each_of_its_modes`
- Entering and leaving the alternate screen → nothing kept → `att_017_entering_and_leaving_the_alternate_screen_keeps_nothing` (a guard)

**Resizes**
- Shrinking 5→3 rows with the cursor at the bottom → keeps [a, b]; later lines keep numbering → `att_017_a_shrinking_resize_keeps_the_rows_pushed_off_the_top`
- Shrinking with the cursor high cuts the bottom and keeps none; 5→2 with the cursor on row 2 keeps ["a"] → `att_017_a_shrinking_resize_with_the_cursor_high_cuts_the_bottom_and_keeps_none`
- Growing → history unchanged, nothing pulled back; width-only resizes keep none → `att_017_a_growing_resize_keeps_the_history_and_pulls_nothing_back`
- A shrink on the alternate screen → none, before or after leaving it → `att_017_a_resize_on_the_alternate_screen_keeps_none` (a guard)

**What a stored line holds**
- A wrapped row is its own line, ["abcde","fghij"]; a full row that didn't wrap is one line → `att_017_a_wrapped_row_is_its_own_line`
- Wide characters ("日本語", "ab日日" at 5 columns, emoji) are kept whole → `att_017_wide_characters_are_kept_whole`
- Combining marks → the exact bytes "e\u301x\u308!" → `att_017_combining_characters_are_kept_with_their_base`
- A tab gap gives exactly `ab      c`; trailing blank cells are dropped → `att_017_a_line_without_attributes_is_its_text_exactly`
- Nine SGR rows (16, bright, 256 and truecolor fg/bg, bold, dim, italic, underline, inverse, inverse spaces, wide with attributes, a BCE-erased background) → each line drawn alone matches an independent terminal's row cell for cell → `att_017_sgr_attributes_are_kept_exactly`
- Each line carries its own attributes: a colour carried over from the row above is still red, and the next default line is exactly `plain` → `att_017_each_line_carries_its_own_attributes_and_inherits_none`
- U+202E, U+200B and U+2066 → kept as exactly those bytes → `att_017_bidi_and_zero_width_characters_are_kept_exactly`

**Security: only text and SGR are ever stored**
- OSC 52/0/2/8, DCS, APC, PM, SOS, DSR, DA and mode sets → the line is exactly `safelink end` → `att_017_strings_and_non_sgr_sequences_never_reach_a_line`
- BEL, SO, SI, DEL, TAB and BS → exactly `ABCDE   G`; raw and UTF-8 C1, NUL and `ESC ESC` are inert → `att_017_controls_are_obeyed_or_dropped_never_stored`
- 200 random streams → every line is valid UTF-8 with no C0, DEL or C1, and its only escape is `ESC [ … m` → `att_017_every_line_of_a_random_stream_is_text_and_sgr_only`

**The 32 KiB cap**
- 1 200 cells, each with its own truecolor fg and bg → `att_017_a_line_over_32_kib_keeps_its_text_and_drops_attributes_past_the_cap`
  - the line is at most 32 768 bytes and over 32 640;
  - the full text is there, in order;
  - attributes are exact up to cell k, and every cell after it is default;
  - no escape is left dangling;
  - the cap is used fully (cell k's SGR wouldn't fit).

**Repaint**
- Repaint and rows are unchanged by history, by taking events and by 3J; a repaint adds no scrollback → `att_017_repaint_and_rows_are_unaffected_by_history` (a guard)

### `crates/muzzle/tests/cli_dash_detach.rs` (a real detached session)
- These cases each run as their own session → `att_017_rows_kept_by_newline_csi_s_a_top_region_wrap_and_a_shrink`
  - `CSI 3 S` keeps {0,3}: S00..S02;
  - region 1;20 keeps {0,11}: Q00..Q10;
  - 300 `a`s wrap into 120 + 120 + 60 characters, then F00;
  - a shrink from 40 to 20 rows on attach keeps K00..K19.
- An agent in the alternate screen with 200 lines → {0,0}; after it leaves, only the main screen's lines; region 5;40 → {0,0} → `att_017_none_from_the_alternate_screen_or_a_region_below_the_top`
- Attack: a row carrying OSC 52, a title, OSC 8, DCS, `?1049l`, `CSI 6 n`, C1, BEL and BS → the kept lines are SGR-only, with no `52;` and no URL; the text `LINK` and `RED` stays → `att_017_attack_a_kept_line_carries_no_sequence_but_sgr`

## DASH-ATT-018: limits and erasing

### `dash_screen.rs`
- **1 000-line cap:** 1 500 lines → {499,1499}; 1 001 → {0,1000}; 1 002 → {1,1001} → `att_018_keeps_the_newest_1000_lines`
- **1 MiB cap:** 800 lines of 1 988 bytes → exactly lines 272..798 (528 would make 1 049 664 bytes) → `att_018_keeps_at_most_1_mib_dropping_the_oldest_first`
- **`CSI 3 J`:**
  - on the main screen → {4,4}, `clears()` 1, the screen untouched; the next lines are numbered 4 and 5 → `att_018_csi_3j_drops_every_kept_line_and_numbering_continues`
  - inside the alternate screen (47, 1047, 1049) → also clears → `att_018_csi_3j_on_the_alternate_screen_drops_them_too`
  - `CSI 0 3 J` clears → `att_018_csi_3j_with_a_leading_zero_is_still_3j`
- **Erases that don't clear:**
  - `CSI ? 3 J` and `CSI 3;1 J` drop nothing and leave `last_clear` None; `CSI 0003 J` clears, giving {3,3} → `att_018_csi_private_3j_drops_nothing`
  - J, 0J, 1J, 2J, K, 1K, 2K, 3K, 4J, X and 2;3J drop nothing; 2J doesn't push the screen into history → `att_018_other_erases_drop_nothing`
  - `ESC c` drops nothing, and numbering continues → `att_018_a_full_reset_drops_nothing_and_numbering_continues`
- **Numbering and counting:**
  - 1 200 lines, 3J, 50 lines, 3J, 3J, then 10 lines → the exact event list, with consecutive erasures as one Cleared; final range {1249,1259}; `clears()` 3 → `att_018_numbering_is_monotonic_across_caps_and_clears`
  - `clears()` counts every 3J on either screen; a 3J split over 3 feeds counts once; 2J, J, `ESC c` and 3K don't count → `att_018_clears_counts_every_3j_on_either_screen`
- **Perf (ignored):** 10 MB of colourful 120-column and wide 500-column output → each line reported once, within the caps, in under 3 s in a release build → `att_018_perf_10_mb_of_scrolling_output_stays_within_the_caps`

### `cli_dash_detach.rs`
- **1 MiB cap end to end:** heavy 500-column truecolor lines with combining marks → `att_018_019_heavy_lines_keep_1mib_and_split_into_64kib_messages`
  - total ≤ 1 MiB, with no more dropped than needed;
  - each line ≤ 32 KiB, with exact cells at the sampled columns;
  - several messages, each ≤ 64 KiB.
- **Erase and reset end to end:** `ESC c` keeps the history; 3J on the alternate screen clears {21,26}; 3J on the main screen gives {21,21} → `att_018_csi_3j_on_either_screen_clears_and_esc_c_does_not`
- **Attack: secret persisted?** A secret printed by the agent (assembled so it isn't in the agent's arguments) → found in no file under home, the project or the run dir, nor in the audit log, after detach and a SIGTERM shutdown → `att_018_attack_history_is_never_written_to_disk_the_log_or_the_registry`
- **Attack: flood with nothing attached:** 30.8 MB of scrolls and 200 000 erases →
  - finishes in under 60 s;
  - peak RSS stays within 8 MiB of the RSS before the flood;
  - a later attach gets exactly {29 999 961, 30 000 061} with the right lines and no `cleared`.
  
  → `att_018_attack_a_flood_of_scrolls_and_erases_with_nothing_attached_stays_bounded`

## DASH-ATT-019: history on attach

### `cli_dash_detach.rs` (raw protocol against a real session)
- **A first attach:** 100 lines, every third red, `history_from` 0 → `att_019_history_from_0_gives_the_range_then_every_kept_line_before_the_repaint`
  - welcome version is "1.1";
  - `attached` is exactly `{cols:120, rows:40, history:{oldest:0, next:61}}`;
  - lines L0000..L0060, numbered consecutively, with exact colours;
  - every message ≤ 64 KiB;
  - the repaint comes after the lines.
- **Where the batch starts** → `att_019_history_from_picks_the_first_line_and_above_next_means_all`

  | `history_from` | Lines sent |
  |---|---|
  | 30 | L0030 on |
  | 60 | L0060 only |
  | 61 (next) | none |
  | 62, 10¹², u64::MAX | all, from 0 |
  | 0, a second time | all again |

- **After the cap:** 1 500 lines → {461,1461}; `history_from` 0, 5, 460 or 461 starts at 461; 1000 → 461 lines; 1460 → 1 line → `att_019_after_1000_lines_the_oldest_kept_is_the_start`
- **An old client:** no `history_from` → `attached` has no history key, and no history messages come, even while lines scroll → `att_019_without_history_from_no_history_and_no_range` (a guard)
- **Bad `history_from`:** −1, "0", 1.5, null, true, [0], {} and 2⁶⁴ → `error {code:"protocol"}` with nothing before it, then close; a valid attach afterwards works → `att_019_a_history_from_that_is_not_a_non_negative_integer_is_a_protocol_error`
- **Erased while detached:** after a 3J and 10 lines while detached, the range is {61,71} → `att_019_an_erase_since_history_from_is_a_cleared_before_the_lines`

  | `history_from` | `cleared` first | Lines |
  |---|---|---|
  | 61, 30, 1 | yes | 61..70 |
  | 62 | no | 62..70 |
  | 70 | no | 70 |
  | 71 | no | none |
  | 72 | no | 61..70 |
  | 0 | no | 61..70 |

### `dash_screen.rs`
- **`history_since` boundaries** at {499,1499} → `att_019_history_since_boundaries`

  | `from` | Result |
  |---|---|
  | 0, 498, 499 | (499, all) |
  | 500 | (500, …) |
  | 1498 | one line |
  | 1499 | (1499, []) |
  | 1500, u64::MAX | (499, all) |

- **Empty or erased history:** an empty model gives (0,[]); after a 3J at {5,5}, any `from` gives (5,[]) → `att_019_history_since_on_an_empty_or_erased_history`
- **`last_clear`:** None at first, Some(5) after the first 3J, Some(8) after the next; unchanged by `ESC c`, ?3J, 2J, 3;1J and taking events; Some(12) after a 3J on the alternate screen → `att_019_last_clear_records_next_at_the_last_3j`

### `crates/sandbox-core/tests/dash_proto.rs` (the wire)
- **Version:** `VERSION` is (1,1) and `MAX_LINE` 65 536 → `att_019_protocol_version_is_1_1`; welcome carries "1.1" → `proto_005_welcome_on_the_wire` (updated)
- **Parsing `history_from`:**
  - 0, 1, 999, 1000, 4096, 2⁵³, MAX−1 and MAX → Some(n) → `att_019_attach_parses_history_from_0_through_u64_max`
  - absent → None → `att_019_attach_without_history_from_is_an_old_client_wanting_none` (a guard)
  - −1, i64::MIN, 1.5, 1.0, 0.0, 1e3, "5", "", null, booleans, [0], {}, 2⁶⁴, 1E2 and −0.5 → BadField("history_from") → `att_019_attach_refuses_a_history_from_that_is_not_a_non_negative_integer`
  - bad cols or rows still refused alongside a good `history_from` → `att_019_attach_with_history_from_still_checks_its_sizes` (a guard)
  - unknown extra fields ignored → `att_019_attach_ignores_unknown_extra_fields`
- **Encoding `attach`:** the exact JSON for Some(0), Some(1499) and Some(MAX); None leaves the key out → `att_019_attach_encodes_history_from_only_when_given`; round trips → `att_019_attach_round_trips_with_and_without_history_from`
- **`attached`:**
  - with a range ({499,1499}, {0,0}, {0,1000}, {7,7}, {MAX,MAX}) → exact JSON and a round trip → `att_019_attached_carries_the_history_range_when_given`
  - without one → the key is left out and parses as None → `att_019_attached_without_history_leaves_the_key_out_and_parses_as_none` (a guard)
  - a bad history object → BadField("history") → `att_019_attached_refuses_a_bad_history_object`
- **`history` messages:**
  - lines → exactly `{"type":"history","from":7,"lines":["YQ==","","G1sxbXg="]}` → `att_019_history_lines_on_the_wire`
  - all 256 byte values, 32 KiB of 0xff and invalid UTF-8 → exact base64 round trips → `att_019_history_lines_carry_arbitrary_bytes_exactly`
  - a 1 000-line batch → under 64 KiB, round trips in order → `att_019_a_thousand_line_batch_round_trips_in_order`
  - bad `lines`, `from` or `cleared` → BadField → `att_019_history_refuses_bad_fields`
  - sent by a client → UnknownType → `att_019_history_is_a_server_message_only` (a guard)
- **The 64 KiB line limit:** a history line of exactly 65 536 bytes parses, and one more byte is TooLong → `att_019_a_history_line_of_exactly_64_kib_parses_and_one_more_byte_is_refused`; a 48 KiB batch round trips → `att_019_a_batch_sized_under_the_limit_round_trips`

## DASH-ATT-020: history while attached (and amended DASH-ATT-003 and -005)

### `dash_screen.rs`
- **Event order:** "a, b, 3J, c" → exactly [Lines{0,[a]}, Cleared, Lines{1,[b]}] → `att_020_take_history_reports_lines_and_clears_in_stream_order`
- **Batching:** two feeds give one batch; then empty; then the next batch → `att_020_take_history_batches_consecutive_lines_across_feeds_then_empties`
- **Consecutive erasures:** collapse to one Cleared → `att_020_consecutive_3js_are_one_cleared_event`
  - one feed or split feeds, with 2J and ?3J between them;
  - `3J, line, 3J` gives [Cleared, Line, Cleared].
- **Taking events doesn't change what's kept** → `att_020_take_history_does_not_change_the_kept_history`
- **A resize's lines** come in order with the output → `att_020_a_resize_reports_its_lines_in_order_with_the_output`
- **An exact stream:** a hand-written stream gives exact events, range and `clears()` → `att_020_a_hand_written_stream_gives_exact_history`
- **Split feeds:**
  - the same stream split at every byte gives identical results → `att_020_a_stream_split_anywhere_gives_the_same_history_as_whole`
  - 150 random streams in random splits give identical results → `att_020_property_random_streams_split_randomly_give_the_same_history`
- **Events never taken stay bounded:** 200 000 rounds of 150 LFs and a 3J →
  - heap under 8 MiB;
  - at most 1 000 lines and 2 MiB of lines;
  - no two Cleared in a row, numbers rising;
  - exactly `history_since(0)` after the last Cleared.
  
  → `att_020_events_never_taken_stay_bounded`

### `cli_dash_detach.rs`
- **Lines before the `out` that scrolled them:** checked against an emulator fed each `out` → `att_020_live_lines_come_before_the_out_that_scrolled_them`
  - no `out` scrolls more rows than history already sent;
  - numbering is consecutive from the initial batch on;
  - only out, history and detached messages arrive.
- **Attach mid-stream** into 20 000 lines → every number arrives exactly once, with no line missing or doubled at the seam → `att_020_an_attach_mid_stream_misses_and_doubles_no_line`
- **3J while attached** → exactly one `cleared`, in stream order; the 3J bytes never appear in `out`; a later attach sees {31,42} → `att_020_csi_3j_while_attached_is_a_cleared_in_stream_order`
- **Overflow** (3 MB unread):
  - one 3J in the dropped part → exactly one `cleared`, placed between the lines; every kept line after it once, in order; then the repaint → `att_020_after_an_overflow_cleared_then_every_kept_line_then_the_repaint`
  - no 3J → zero `cleared` → `att_020_an_overflow_without_an_erase_sends_no_cleared`
  - three 3Js → exactly one → `att_020_several_erases_in_the_dropped_output_are_one_cleared`
- **Attack: 20 MiB of 3J to a client that doesn't read** →
  - RSS stays bounded and the agent isn't slowed;
  - at most one `cleared` past what was already in flight, then the repaint;
  - input still relays.
  
  → `att_020_attack_a_flood_of_erases_on_a_stalled_attach_is_one_cleared_then_the_repaint`
- **Take-over** → the new attach gets its own batch; the old one gets only `detached taken_over` → `att_020_a_take_over_gets_its_own_batch_and_the_old_one_nothing_more`
- **Shrinking resize** → the pushed-off rows arrive before the next `out` → `att_020_a_shrinking_resize_sends_the_pushed_off_rows_before_the_next_out`
- **DASH-ATT-003:** input still relays on a history connection; a second `attach` gets `error protocol`, then close → `att_003_an_attach_on_an_attached_history_connection_is_a_protocol_error` (red because of the existing bug)

## DASH-ATT-021: the client writes history into the terminal's scrollback

### `crates/muzzle/tests/cli_dash_app.rs`, module `scrollback` (the View, a stand-in terminal)

**Order and placement**
- 3 lines → scrollback exactly [first, second, third]; the screen is the agent's plus the status line; `history_next` 3 → `att_021_a_batch_goes_into_the_terminals_scrollback_in_order`
- Batches of 1, 4, 5, 6, 10, 11, 23 and 1 000 lines at 5 rows → each lands whole and in order → `att_021_batches_of_every_size_around_a_screenful_land_whole_and_in_order`
- 1 000 lines into an 80×24 terminal → exactly 1 000 rows, in order → `att_021_a_thousand_lines_into_a_24_row_terminal_in_order`
- Agent rows and the status line never enter the scrollback → `att_021_agent_rows_and_the_status_line_never_reach_the_scrollback`
- Agent output that scrolls adds no scrollback by itself → `att_021_output_that_scrolls_the_agent_screen_adds_no_scrollback_by_itself` (a guard)
- The terminal's earlier scrollback stays above the history → `att_021_the_terminals_earlier_scrollback_stays_above_the_history`
- Batches in one frame and across frames keep their order, and nothing is written twice → `att_021_batches_in_one_frame_and_across_frames_keep_order_and_never_repeat`
- History before, between and after `out`s in one frame → `att_021_history_before_between_and_after_outs_in_one_frame`; across frames, history is written before later output → `att_021_history_across_frames_is_written_before_the_later_output`

**Attributes and cutting**
- Every SGR kind is kept exactly, cell by cell → `att_021_history_cells_keep_their_exact_attributes`
- Attributes are reset before and after each line: an unterminated colour doesn't bleed into the next line or the status line, and the agent's own pending SGR is restored → `att_021_attributes_are_reset_before_and_after_each_line`
- Lines are cut at the width, never wrapped → `att_021_lines_are_cut_at_the_width_and_never_wrap`
  - a line exactly the width is kept whole;
  - a wide character split by the cut is dropped;
  - combining marks stay with their base;
  - SGR past the cut doesn't leak.
- Empty, blank and SGR-only lines are kept as lines → `att_021_empty_and_blank_lines_are_kept_as_lines`
- Tiny terminals (2×2, 10×1) → `att_021_tiny_terminals`
- Bidi and zero-width characters reach the scrollback cells exactly → `att_021_bidi_and_zero_width_chars_reach_the_scrollback_cells_exactly`

**The screen after a history write**
- An agent scroll region doesn't change where history goes → `att_021_a_scroll_region_the_agent_set_doesnt_change_where_history_goes`
- The cursor and modes after a write are the agent's, and the next echo is a small diff → `att_021_the_cursor_and_modes_after_a_history_write_are_the_agents`
- The title and bell still pass through → `att_021_title_and_bell_still_pass_through_with_history`
- A resize between batches cuts at the new width → `att_021_resize_between_batches_cuts_at_the_new_width`

**Erase**
- Cleared writes `CSI 3 J` once, between the lines → `att_021_cleared_writes_csi_3j_in_order_with_the_lines`
- Cleared alone erases the whole scrollback and keeps the screen → `att_021_cleared_alone_erases_the_whole_scrollback_and_keeps_the_screen`
- The agent's own 3J or 2J in `out` writes no 3J → `att_021_no_csi_3j_without_cleared`

**Notes and separators**
- A first batch above what was asked starts with `… 5 earlier lines not kept` → `att_021_a_first_batch_above_what_was_asked_starts_with_a_note`
- Continuous batches get no note; a gap writes one (between and inside frames) → `att_021_continuous_batches_have_no_note_and_a_gap_writes_one`
- A batch from where the client asked has no note; a restart from 0 has none either → `att_021_a_batch_from_where_the_client_asked_has_no_note`
- An empty batch writes nothing → `att_021_an_empty_batch_writes_nothing`
- The note's wording: N=1 gives `… 1 earlier line not kept`; 2, 1000 and 1234567 are plain digits → `att_021_the_gap_note_says_line_for_one_and_lines_otherwise_in_plain_digits`
- Cleared, then lines above what was asked → `CSI 3 J`, and no note → `att_021_cleared_then_lines_above_what_was_asked_writes_no_note`
- A note (the separator) is a dim line written before the following lines → `att_021_a_note_is_a_dim_line_written_before_the_following_lines`
- Notes keep their place among batches → `att_021_notes_keep_their_place_among_batches`
- A note is cut at the width → `att_021_a_note_is_cut_at_the_width`
- A separator is one exact whole row, every cell dim; the next line isn't dim → `att_021_a_separator_is_one_exact_whole_dim_row_and_the_next_line_isnt_dim`

**Security**
- 36 hostile lines (OSC 52, titles, hyperlinks, DCS, 2J/3J, alternate-screen modes, queries, mouse and paste modes, regions, cursor moves, C1 and C0 controls) → none of them in the frame bytes. Clipboard, title and bell are untouched, every line is one row, and the screen is exact → `att_021_history_lines_cant_carry_other_sequences_to_the_terminal`
- A note can't carry sequences either → `att_021_a_note_cant_carry_sequences_either`

### `cli_dash_detach.rs` (a real `muzzle attach` in a pty)
- Scrollback is exactly L0000..L0060 with exact attributes, then L0000..L0080 after 20 live lines; no 2J, no alternate-screen mode, no separator → `att_021_muzzle_attach_writes_the_history_into_the_terminal_s_scrollback_once_in_order`
- 200-column lines shown at 120 columns are cut, never wrapped, and a split wide character is dropped → `att_021_a_line_wider_than_the_terminal_is_cut_never_wrapped`
- After 1 500 lines, exactly `… 461 earlier lines not kept`, then L0461..L1460 → `att_021_a_capped_history_starts_with_how_many_earlier_lines_were_not_kept`
- The agent's 3J erases the terminal's scrollback, leaving exactly the later lines → `att_021_the_agent_s_erase_scrollback_erases_the_terminal_s`
- An erase while the dash was detached → the dash re-asks from 61 and gets `cleared`; scrollback is exactly L0061..L0070 with no note → `att_021_an_erase_while_the_dash_was_detached_erases_its_scrollback_without_a_note`

## DASH-ATT-022: the real terminal stays on its main screen

- **View, alternate-screen modes 1049, 47 and 1047:** never written; the terminal never leaves its main screen; vim's screen shows; history sent meanwhile lands in scrollback; the main screen comes back after → `att_022_history_reaches_the_scrollback_while_the_agent_is_on_its_alternate_screen`
- **View, the sequences alone:** never reach the terminal → `att_022_alternate_screen_sequences_never_reach_the_terminal` (a guard)
- **`muzzle attach` (pty):** the terminal stays on main and the scrollback is unchanged while the agent is in its alternate screen; after it leaves, the new lines are kept → `att_022_the_terminal_stays_on_its_main_screen_while_the_agent_is_in_its_alternate`
- **`muzzle attach`, agent already in its alternate screen at attach:** its contents are drawn and the terminal stays on main → `att_022_an_agent_in_its_alternate_screen_at_attach_still_leaves_the_terminal_on_main`
- **The dash (pty):** between Enter and detach, none of the three modes appears; the emulator, fed byte by byte, is never on its alternate screen → `att_022_the_dash_s_terminal_stays_on_main_while_the_agent_is_in_its_alternate`

## DASH-ATT-023: the dash's per-session counter and separators

- **The dash, two sessions, through a recording proxy:** → `att_023_the_dash_asks_from_where_it_left_off_and_separates_sessions`
  - `history_from` asked is exactly 0, 61, 61, 71, 76 for one session and 0 for the other;
  - scrollback is exactly: separator, the lines, the new lines, the other session's separator and lines, then the first session's separator again before its new lines;
  - separators are exact whole rows, every cell dim; the next row isn't dim;
  - re-attaching with nothing new adds no separator.
- **Two dash processes** each ask from 0 → `att_023_a_new_dash_process_starts_from_0_again`
- **`muzzle attach` twice** asks 0 both times → `att_023_muzzle_attach_always_asks_from_0`

## DASH-ATT-024: the client never waits for history

- **View:** with no history, frames are byte-identical whatever `expect_history` was called with → `att_024_without_history_frames_are_byte_identical_to_a_view_that_never_asked` (a guard)
- **View:** the screen is drawn at once whether or not history comes → `att_024_the_screen_is_drawn_at_once_whether_or_not_history_comes` (a guard)
- **View:** history arriving after 5 frames is still written → `att_024_history_that_comes_after_frames_is_still_written`
- **Fake older session (1.0) and a session sending a range but no lines:** drawn within 5 s, live output drawn, scrollback empty with no note → `att_024_an_older_session_is_drawn_without_history` (red only on the client asking 0, which is DASH-ATT-023)

## DASH-PERF-010 and -011

- **Writing a batch, release build (ignored):** 1 000 lines × 200 columns with colours → median of 20 under 5 ms → `perf_010_a_batch_of_1000_lines_of_200_columns_within_5ms`
- **Writing a batch, debug build:** median of 5 under 500 ms × relax → `perf_010_a_batch_of_1000_lines_in_a_debug_build`
- **Attaching to a full history, on the wire (ignored):** median of 20 under 100 ms → `perf_010_an_attach_with_a_full_history_shows_the_screen_within_100ms`
- **Attaching to a full history, as a user sees it (ignored):** `muzzle attach` in a pty, timed until the screen shows the agent's last screen; median of 20 under 100 ms → `perf_010_muzzle_attach_shows_the_agent_s_screen_within_100ms_with_a_full_history`
- **Memory, model only:** a 500×200 screen plus 1 000 lines of history → heap under 8 MiB, under 12 MiB in the alternate screen → `perf_011_a_full_model_and_full_history_fit_the_idle_budget`
- **Memory, real supervisor (ignored, release):** RSS under 15 MB with a full model and history → `perf_011_a_detached_supervisor_with_a_full_model_and_history_stays_under_15mb`

## Journeys (`journeys/50-dash.toml`, on both VMs)

A new runner step checks what a real terminal of the step's size shows:
- `scrollback` checks what it keeps above its screen: texts in order, each as many times as listed, plus texts it must lack;
- `shows` checks its visible screen.

The runner's tests are in `xtask/tests/journeys.rs` (`scrollback_step_*`, `scrollback_is_what_a_terminal_keeps_above_its_screen` on a real pty, and `shows_reads_the_screen_a_terminal_draws`).

- `scrollback: lines from before the attach and while attached are in the terminal's scrollback, once each`
  - 300 lines while detached, then a new terminal attaches;
  - 0001..0270 are there once each, in order, then each once more after 300 live lines;
  - no status line and no note in the scrollback;
  - no history text on disk.
- `scrollback: past 1000 lines the terminal says how many earlier lines aren't kept` → the note, then 0300 and 1100; 0100 is absent.
- `scrollback: the agent's clear erases the attached terminal's scrollback too` → after-clear lines are there and before-clear lines are gone, also on a later attach.
- `scrollback: a full-screen program's lines (alternate screen) don't go into the scrollback` → main-screen lines kept, alternate-screen lines absent.
- `scrollback: the dash writes each session's lines once, with a separator between sessions` → Enter, detach, Enter on one session, then the other: `── aaa`, its lines once, `── bbb`, its lines once.

## Not tested, and why

- **Real outer terminals** (iTerm2, Terminal.app, kitty, VTE, tmux): no automated driver. The tests use xterm's rule, which vt100 mirrors: rows scrolled off a top-anchored full region are kept. A manual check in iTerm2 and Terminal.app is planned for Phase 6.
- **Text alone over 32 KiB:** it needs more than 500 columns, which can't happen. The cap is tested in the model at 1 200 columns.
- **Real Claude Code reprinting on resize:** not available on the VMs. The fake agent's `clear-later` task covers erase-then-reprint.
- **The 15 MB RSS bar in a debug build:** a debug supervisor already measures 19–23 MB before any history. That test is release-only and ignored, like PERF-007.
- **How many `cleared` messages were already in kernel buffers when a stall began:** the test can't control that. The stalled-reader attack allows up to 512 KiB already in flight.

## Red run (before Phase 6)

| Suite | Pass | Fail (red) | Ignored |
|---|---|---|---|
| `dash_screen` | 34 (26 earlier + guards) | 48 | 1 |
| `dash_proto` | 57 | 16 | 0 |
| `cli_dash_app` | 244 (earlier tests + 4 guards) | 36 | 3 |
| `cli_dash_detach` | 42 | 34 | 7 |
| `xtask journeys` | 14 (runner steps) | 0 | 0 |
| `cli_control` | 119 | 0 | 2 |

- Every red test fails on missing behaviour, not on setup: no range, empty history or scrollback, `UnknownType("history")`, `VERSION (1,0)`, `history_next()` 0. `att_003_…` fails on the existing bug.
- Journeys: all 5 `scrollback:` journeys fail at their `scrollback` step (empty scrollback) on al-k68 and al-mac15. Their setup steps pass.
- `make check` passes (fmt, clippy, deny).

## Phase 6 (2026-12-27)

**Code:**
- `proto.rs`: wire format, version 1.1.
- `screen.rs`: history capture through vt100's `on_scroll`.
  - IND and NEL handled (vt100 lacks them); `?1047` rewritten to `?47`.
  - A UTF-8 tail split across feeds is held back: vt100 dropped the character after it.
  - Bounded pending events; erasures collapse in the stream.
- `attach.rs` (View): history write, cell-exact re-parse, notes. The client also handles `?1047`.
- `control.rs`, `detach.rs`, `dashlink.rs`:
  - range, initial batches and live batches before `out`;
  - `cleared` in place of 3J;
  - per-attach cursor, and overflow streamed outside the 1 MiB buffer;
  - the ATT-003 bug fixed.
- `dash/client.rs`, `dash/mod.rs`: `history_from`, the per-session-ID `next`, the separator. `muzzle attach` no longer enters the alternate screen.
- **Separate bug fix:** the dash's 100 % CPU spin (`Retry::keep_only`; DASH-UI-003, DASH-PERF-012). New tests `perf_012_*` and `perf_013_*` in `cli_dash_session` and `cli_dash_detach` measured 99.8 % → 0.1 %.

**Test corrections (each wrong against the spec):**
- `dash_screen`:
  - three tests counted one scroll too many (the first LF only moves the cursor down);
  - two tests adjusted so their stated numbers hold;
  - `att_020_consecutive_3js_are_one_cleared_event` now reads "erasures with no line kept between them" over the stream, so the number of takes doesn't matter (consistent with the property test).
- `dash_proto`: the 48 KiB batch can't fit 64 KiB once base64-encoded, so it is now 47 KiB.
- `cli_dash_app`: a thousand-line test compared trimmed rows with untrimmed lines.
- `cli_control`:
  - the second-attach test now expects `error {protocol}`, as DASH-ATT-003 requires;
  - the version test expects 1.1.
- `cli_dash_detach`:
  - the shrinking-resize ordering: K00..K20 come before the first `out`;
  - the recording proxy filters the helper's own `history_from`-less attach;
  - the attack string's `?1049l` moved the cursor home, so it is now `?2004h`;
  - `settled()` retries.

**Bench:** `bench/idle.py` added to `make bench`, with `bench-check` bars for idle CPU (< 1 %) and RSS (REL-BENCH-002/003; tests in `bench_003_idle_cpu_and_rss_bars`).
