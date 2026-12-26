# Test inventory: detached sessions, attach, stop (Phase 5, 2026-12-26)

Every test written for the detach/attach/stop change, grouped by EARS ID: condition → exact
expected outcome (`test name`). Files: `sandbox-core/tests/{dash_proto,dash_screen,dash_registry,
gate_dash,pol_syntax,pol_resolve,aud_records_events_scrub}.rs`, `muzzle/tests/{cli_control,
cli_dash_app,cli_unit,cli_dash_detach}.rs` (`cli_dash_detach` is new and runs the real binary),
`journeys/50-dash.toml` (VM user journeys). Protocol messages in `cli_control` and
`cli_dash_detach` are written and read by hand, independently of `proto.rs`. Screen checks use
`vt100` as a stand-in for the developer's terminal, against hand-written expected screens.

## Protocol (DASH-PROTO-001, -007, DASH-REG-004)

**DASH-PROTO-007** (hello role)
- hello without `role` → `Role::Dash` (`proto_007_hello_without_a_role_is_a_dash`)
- `role: "dash"` / `"watch"` → Dash / Watch (`proto_007_hello_with_role_dash_or_watch`)
- role `"observer"`, `"Watch"`, `""`, `1`, `null`, `["watch"]` → `BadField("role")` (`proto_007_hello_with_an_unknown_or_non_string_role_is_refused`)
- encoded hello carries `"role": "dash"|"watch"` exactly (`proto_007_hello_encodes_its_role`)
- watch client sends answer, rename, ack, flood_override, stop → each `error invalid`; prompt still open, name unchanged, stop hook never called, no `session.stopped`; connection stays open and still gets `renamed` (`cli_control::proto_007_a_watch_client_cannot_act`)
- watch client gets welcome and `prompt.open` like a dash (`proto_007_a_watch_client_gets_events_like_a_dash`)
- non-interactive session with only a watch client → prompt denied `denied_noninteractive` in < 2 s; with a dash added → it queues (`proto_007_a_watch_client_is_not_a_connected_dash`)
- only an attach connection (role dash) → prompt denied at once (`proto_007_an_attached_dash_connection_is_not_a_connected_dash`)
- e2e: watch `stop` → `error invalid`, supervisor alive, no `session.stopped` (`cli_dash_detach::proto_007_watch_cannot_stop_or_answer`)

**DASH-PROTO-001** (new client types)
- `stop`, `detach` parse (`proto_001_parses_stop_and_detach`)
- `attach {120,39}`, `resize {80,23}` parse; `{0,65535}` accepted on the wire, unclamped (`proto_001_parses_attach_and_resize_sizes`)
- cols -1, rows 65536, 1.5, `"24"`, null, true, missing → `BadField("cols"|"rows")` (`proto_001_refuses_attach_and_resize_with_bad_sizes`)
- `in` "aGk=" → b"hi"; all 256 byte values round-trip; `""` → empty (`proto_001_in_decodes_base64_exactly`)
- `in` data without padding, with a space, double padding, URL-safe alphabet, junk, number, null, missing → `BadField("data")` (`proto_001_in_refuses_data_that_is_not_standard_base64`)
- 7 new client messages encode to one line and parse back equal (`proto_001_new_client_messages_round_trip_as_single_lines`)
- exact JSON on the wire for stop/detach/attach/resize/in (`proto_001_new_client_messages_on_the_wire`)

**DASH-ATT-001/003/008** (server types)
- exact JSON: `attached {cols,rows}`, `out {data}`, `detached {reason}` without `exit` for client/taken_over, with `exit` for ended (3, 143) (`att_server_messages_on_the_wire`)
- 5 server messages round-trip, incl. all 256 bytes and empty out (`att_server_messages_round_trip`)
- a 16 KiB `out` of 0xff is one line < 64 KiB, data exactly 21 848 chars (`att_out_of_16_kib_is_one_line_under_the_64_kib_limit`)

**DASH-REG-004** (`detached` in the facts)
- `detached: true` written and read back (`reg_004_facts_carry_detached`)
- facts without `detached` (older session) → false, otherwise equal (`reg_004_facts_from_an_older_session_without_detached_read_as_not_detached`)
- `detached: "yes"` → `BadField("detached")` (`reg_004_facts_with_a_non_bool_detached_are_refused`)
- `<id>.json` is exactly the 11 keys incl. `detached: false` (`dash_registry::reg_004_the_json_holds_exactly_the_facts`, `reg_004_never_holds_arguments`; `dash_proto::proto_005_welcome_on_the_wire`; updated)
- e2e: detached session's facts have `detached: true`, `interactive: false`, the name (`det_001_002_run_detach_returns_with_the_attach_line`)

## Screen model (DASH-ATT-001 repaint, DASH-ATT-006)

- limits are exactly 2×1 and 500×200 (`att_001_size_limits_are_2x1_and_500x200`)
- clamp per dimension: 80×24 kept; 0×0→2×1; 1×0→2×1; 0×24→2×24; 80×0→80×1; 501×201 and 65535²→500×200; 3×500→3×200; 1000×1→500×1; 499×199 kept (`att_001_clamps_each_dimension_on_its_own`)
- model takes and changes its size (`att_001_model_takes_its_size_and_resizes`)
- "hello\r\nworld" in 20×4 → rows hello/world, cursor (1,5) (`att_001_repaint_of_plain_lines`)
- empty model → blank rows, cursor home, visible (`..._of_an_empty_screen_is_blank_with_the_cursor_home`)
- 5 lines in 3 rows → rows 3,4,5 (`..._shows_only_the_last_rows_after_scrolling`)
- after `2J H` → only what followed, cursor (0,3) (`..._after_a_clear_shows_only_what_followed`)
- CUP 6;12 → cursor (5,11); last row/column (`..._puts_the_cursor_where_the_agent_left_it`)
- `?25l` → hidden; then `?25h` → visible (`..._carries_cursor_visibility_both_ways`)
- bold red, underline blue bg, inverse, italic per cell; plain space between runs; truecolour and 256-colour (`..._carries_colours_and_attributes`)
- 日本, e+combining acute, 🙂 in the right cells, wide flags, cursor (0,7) (`..._of_wide_and_combining_characters`)
- 8 chars in 5 columns wrap, cursor (1,3) (`..._of_wrapped_lines`)
- full screen ending in the last cell: the next character lands where it would have (pending wrap) (`..._of_a_full_screen_in_the_last_cell`)
- agent in the alternate screen → repaint in alternate screen with its contents; leaving it afterwards shows the main screen ("main") (`att_001_repaint_carries_the_alternate_screen`) (user 2026-12-26: carry both; ATT-001 amended)
- left the alternate screen → main contents, not alternate (`..._after_leaving_the_alternate_screen`)
- bracketed paste, app cursor keys, mouse button-motion + SGR; also 1000, 1003, 9, 1005 modes (`att_001_repaint_carries_input_modes`)
- modes turned off → off (`att_001_modes_turned_off_are_off_in_the_repaint`)
- RIS (`ESC c`) resets modes and screen (`att_001_a_full_reset_is_carried`)
- every split point of a mixed stream, and byte-by-byte, = whole stream (`att_006_split_sequences_and_utf8_across_feeds_are_one_stream`)
- invalid UTF-8, NUL, BEL, DEL, huge CUP/SGR, empty OSC, DCS → no panic, repaint exact (`att_006_invalid_utf8_and_stray_controls_do_not_break_the_model`)
- stream cut mid-escape → no fragment drawn (`att_006_an_unterminated_sequence_at_the_end_is_held_not_drawn`)
- property: 400 random streams (text, controls, 50 sequence kinds, random bytes) at random sizes → repaint shows exactly what a terminal that saw everything shows (cells, attributes, cursor, visibility, modes) (`att_006_property_random_streams_repaint_exactly`)
- resize to 8×2, 40×10, 2×1, 16×3, 500×200 → matches a terminal resized the same way (`att_001_resize_then_repaint_matches_a_resized_terminal`)
- output after a resize draws at the new size (`att_001_output_after_a_resize_draws_at_the_new_size`)
- full 500×200 screen repaints exactly, < 256 KiB (`att_001_repaint_at_the_largest_size`)
- repaint twice → identical bytes (`att_001_repaint_is_repeatable_and_does_not_change_the_model`)

## Control socket, in process (DASH-ATT-001..009, DASH-STOP-001, DASH-SEC-007/-008)

**DASH-ATT-001**
- attach 120×39 → `attached 120×39`, port resized once to 120×39, next message is exactly the repaint, `attached()` true (`att_001_attach_resizes_replies_and_repaints`)
- 0×0→2×1, 1×300→2×200, 600×0→500×1, 65535²→500×200, 2×1, 500×200: reply and port both get the clamped size (`att_001_the_size_is_clamped_and_the_reply_says_what_was_applied`)
- role watch can attach (`att_001_a_watch_client_can_attach`)
- 1 attach + 7 dashes = 8; a ninth → `busy` (`att_001_an_attach_connection_counts_toward_the_8_client_limit`)
- e2e: output written before any attach is in the repaint; size 90×25 applied (`att_001_003_attach_repaints_relays_and_resizes`)

**DASH-ATT-002**
- session not detached: attach → `error not_attachable`, closed, port untouched, no `attach.started`, the session keeps serving (`att_002_a_session_that_isnt_detached_refuses_attach`; e2e `att_002_a_terminal_session_is_not_attachable`)

**DASH-ATT-003**
- 200 `in` chunks with ESC/NUL/DEL/CR, then all 256 bytes, then an empty one → the port gets exactly their concatenation, in order (`att_003_in_bytes_reach_the_master_in_order_exactly`)
- 50 outputs of varied size + END → concatenation exact, every `out` 1..16 384 bytes, only `out` arrives (`att_003_output_reaches_the_attached_connection_in_order_in_16_kib_pieces`)
- resize 100×30 then 0×999 → port 100×30 then 2×200; no `attached`, no repaint follows (`att_003_resize_applies_the_clamped_size_and_sends_nothing`)
- prompt, feed, rename while attached → the attached connection gets only `out` (`att_003_an_attached_connection_gets_no_events`)
- `in`/`resize`/`detach` on a connection that isn't attached → `error protocol`, closed, port untouched (`att_003_attach_messages_on_a_connection_that_isnt_attached_are_protocol_errors`)
- second `attach` on an attached connection → closed, second size never applied (`att_003_a_second_attach_on_the_same_connection_is_a_protocol_error`)
- `in` with invalid base64 → `error protocol`, nothing written, closed (`att_003_invalid_base64_input_is_a_protocol_error_and_writes_nothing`)
- e2e: typed "hello there" → agent echoes `GOT:hello there`; resize 70×20 then input still flows (`att_001_003_attach_repaints_relays_and_resizes`)

**DASH-ATT-004**
- second attach → first gets exactly `detached taken_over` with no exit, then closes; second gets `attached` + repaint 2; output goes to the second; its input reaches the pty; `attach.ended` reasons = [taken_over]; 2 × `attach.started` (`att_004_a_new_attach_takes_over`)
- the old connection's input after take-over never reaches the pty (`att_004_the_old_connection_s_late_input_never_reaches_the_pty`)
- event connections unaffected by a take-over (`att_004_event_connections_are_unaffected_by_a_take_over`)
- e2e: real take-over, then the end reaches the second (`att_004_008_take_over_then_the_end_reaches_the_attached_terminal`)

**DASH-ATT-005**
- 16 MiB written while the client reads nothing: every `output()` call < 50 ms, all < 2 s; afterwards < 8 MiB arrives, a later repaint was taken, everything after the last repaint marker is current output, ends with END (`att_005_a_stalled_terminal_never_blocks_output_and_gets_a_repaint`)
- a stalled attach never makes the session drop it as `slow` and never delays an event client (`att_005_the_attached_buffer_is_not_the_event_queue`)
- e2e: agent writes 64 MiB while the attach reads nothing → it finishes in < 25 s, supervisor RSS < 40 MiB (`att_005_a_stalled_terminal_never_stalls_the_agent`)

**DASH-ATT-007**
- `detach` → `detached client`, closed, not attached, attachable again, `attach.ended` [client] (`att_007_detach_replies_closes_and_the_session_keeps_running`)
- dropped without detach → not attached, `attach.ended` [closed]; 4 MiB output with nothing attached doesn't block; attach works again (`att_007_a_dropped_attach_is_a_detach_with_reason_closed`)
- `attach_changed` sequence: [true] through a take-over, then [true, false] after the last leaves (`att_007_attach_changes_are_reported_to_the_session`)
- e2e: detach, then a drop: the agent keeps running and answering; `attach.ended` client then closed (`att_007_detach_and_a_dropped_attach_keep_the_session`)

**DASH-ATT-008**
- exit 0, 3, 130, 143: pending output "last words" first, then exactly `detached ended exit N`, then close; `attach.ended` [ended] (`att_008_remaining_output_then_detached_ended_with_the_exit`)
- event clients still get `ended exit 7` (`att_008_event_clients_still_get_ended`)

**DASH-ATT-009**
- `attach.started` carries the peer pid 31337 (`att_009_attach_started_carries_the_client_pid`)
- typed and shown secrets, their base64 forms and the repaint marker never in any audit event (`att_009_terminal_bytes_never_reach_the_audit_log`)
- e2e: no typed or echoed bytes in the session log; 2 started, ended reasons include taken_over and ended (`att_004_008_...`)

**DASH-SEC-007**
- `dash.connected` role "dash" then "watch" (`sec_007_connected_records_the_role`)

**DASH-SEC-008**
- attach, in (`rm -rf ~`), resize, stop, detach as the first message → only an error, port untouched, no stop, not attached (`sec_008_attach_stop_and_input_before_hello_do_nothing`)
- another uid (told nothing), sandboxed, unknown sandbox state (`error sandboxed` only) followed by attach/in/stop → port untouched, no stop (`sec_008_a_refused_peer_cannot_attach_or_stop`)
- wrong token then attach/in → errors only, port untouched, `dash.refused` [token] (`sec_008_a_wrong_token_cannot_attach`)

**DASH-STOP-001**
- detached and terminal sessions: `stop` → stop hook with pid 4242, `session.stopped` with pid 4242, the client stays connected (`stop_001_stop_begins_shutdown_and_records_the_client_pid`)
- e2e: `stop` → the other client gets `ended`, the agent got SIGTERM, exactly one `session.stopped` naming the client's pid, `session.end` reason stopped, entries removed; a terminal session stops too and logs it (`stop_001_stop_ends_detached_and_terminal_sessions`)

**DASH-PROTO-005** (amended: `summary.guard`)
- guard {4, 1} on the wire exactly and round-trips; without it no `guard` key and round-trips (`proto_005_ended_carries_guard_counts_only_when_the_guard_acted`)
- guard `1`, negative count, missing `reverted`, `null` → `BadField("guard")` (`proto_005_a_bad_guard_object_is_refused`)

## Audit types (AUD-EVT-008, amended)
- the schema list includes `attach.started`, `attach.ended`, `session.stopped` (`aud_records_events_scrub` type-list test, updated)

## `[dash] detach_key` config (DASH-ATT-013, POL-FILE-008)
- user layer keeps any string verbatim (`ctrl-]`, `ctrl-a`, `ctrl-c`, `alt-x`, `""`, `Ctrl-]`, 日本); managed/preset → POL-FILE-008; project → POL-PROJ-008/POL-FILE-008 (`dash_detach_key_is_user_only_and_kept_verbatim`)
- together with prompt_timeout; neither implies the other; unknown keys still refused (`dash_detach_key_and_prompt_timeout_together`)
- resolves from the user layer; the policy hash is unchanged by it (`dash_detach_key_resolves_from_the_user_layer_and_is_not_policy`)

## Prompts with an attached terminal (GATE-Q-012, GATE-UI-011, GATE-GRD-026)

**GATE-Q-012** (gate, fake overlay)
- nothing attached → `denied_noninteractive` < 500 ms, nothing drawn (`q_012_nothing_attached_is_non_interactive`)
- attached → drawn with the host, `o` → allowed once, via terminal (`q_012_while_attached_prompts_are_drawn_on_the_terminal_and_answered_there`)
- attach then detach → new prompts denied at once again (`q_012_after_detaching_new_prompts_are_denied_at_once_again`)
- prompt waiting in the dash, terminal attaches 500 ms later → drawn; times out at 1.5 s from opening, not from the attach (`q_012_a_terminal_attaching_shows_a_prompt_waiting_in_the_dash`)
- shown on both, dash denies first → `user_cancelled`, overlay closed, a late key answers nothing, one decision via dash (`q_012_first_answer_wins_between_the_dash_and_the_attached_terminal`)
- detached while shown, dash connected → overlay closed, still open, answerable from the dash (`q_012_detaching_while_shown_with_a_dash_leaves_it_waiting_with_its_deadline`)
- same, unanswered → times out at the original 1.5 s (`q_012_detaching_while_shown_with_a_dash_keeps_the_original_deadline`)
- detached while shown, no dash → `denied_noninteractive` < 500 ms, overlay closed (`q_012_detaching_while_shown_without_a_dash_denies_it`)
- the shown and a queued prompt both denied on detach without a dash (`q_012_queued_prompts_behind_the_shown_one_follow_the_same_rule`)
- e2e: detached, no dash, nothing attached → curl gets 403, log has `denied_noninteractive` (`q_012_detached_with_nothing_attached_denies_at_once`)
- e2e: on `muzzle attach`, the overlay shows the host; `o` inside the guard ignored; `d` → one decision via terminal, not approve_once; status line still there (`q_012_a_prompt_is_drawn_on_the_attached_terminal_and_answered_there`)
- e2e: detach (Ctrl-]) while shown with a dash connected → the request keeps waiting; the dash gets the prompt and answers it (`q_012_detaching_while_shown_leaves_it_to_the_dash_or_denies_it`)
- journey: a prompt on the attached terminal answered with `o`, decision via terminal, approve_once
- journey: detached, no dash, nothing attached → `denied_noninteractive`

**GATE-UI-011**
- `redraw` while shown → the prompt is written again (`ui_011_redraw_draws_the_shown_prompt_again`)
- `redraw` restarts the guard: a key 50 ms after it ignored, a key after the guard answers (`ui_011_redraw_restarts_the_input_guard`)
- `redraw` with nothing shown → nothing written (`ui_011_redraw_with_nothing_shown_draws_nothing`)
- the attached terminal gets GATE-UI-006's guard (`ui_011_the_attached_terminal_gets_the_same_guard_as_any_terminal`)
- e2e: a take-over during a prompt → the new terminal shows it; an immediate `o` ignored; `d` answers; the old `muzzle attach` exits 0 (`ui_011_a_take_over_during_a_prompt_redraws_it_with_a_fresh_guard`)

**GATE-GRD-026**
- e2e: agent plants `.git/hooks/pre-commit` and exits while attached → `muzzle attach` exits 0 and prints `muzzle guard review` (`grd_026_the_guard_summary_goes_to_ended_not_stderr`); journey of the same (user 2026-12-26: carried as `summary.guard`, PROTO-005 amended)

## run --detach (DASH-DET-001..003, CLI-CMD-008, CLI-EXIT-004, CLI-NEST-005, PROC-PTY-009, PROC-SIG-004, PROC-EXIT-006)

- parse: `--detach`; `--report-fd 7` / `=9`; together with `--name`; after the command they belong to it (`cmd_008_run_takes_detach_and_report_fd`)
- parse: `--report-fd` with no value, `x`, `-1`, empty, `=`, 99999999999, `3.5` → usage (`cmd_008_bad_report_fd_values_are_usage_errors`)
- usage line names `--detach` (`cmd_008_usage_line_names_detach`)
- e2e: `--detach --non-interactive` either order, `--report-fd` without `--detach`, fd 9 not open, fd 0 read-only → exit 2 with usage, no socket, no log (`cmd_008_bad_combinations_are_usage_errors_before_anything_starts`)
- e2e: `--report-fd 7` on a pipe → exactly "<ID>\n" then EOF; the ID matches the facts (`cmd_008_report_fd_gets_the_session_id_then_eof`)
- e2e: exit 0 in < 15 s; last stderr line exactly `attach: muzzle attach bg`; a startup line; nothing on stdout; supervisor alive after the caller, leads its own session, its fds 0–2 are /dev/null; exactly one session log (`det_001_002_run_detach_returns_with_the_attach_line`)
- e2e: missing agent → 127, non-executable → 126, the command named, no attach line, nothing left running (`det_002_exec_failures_reach_the_caller_with_their_codes`)
- e2e: untrusted policy, no terminal → 125 in the caller, no attach line, nothing registered, and the same record types as a plain run's abort (`det_001_a_pre_spawn_abort_stays_in_the_caller`)
- e2e: `--trust-policy <UPPERCASE hash>` → supervisor argv carries `--trust-policy <hash>` and the same `--name`; desc reaches the facts; no policy file → no `--trust-policy` (`det_001_the_supervisor_is_pinned_to_the_accepted_policy`)
- e2e: caller on 100×30 → agent sees `30 100`; no terminal → `40 120` (`pty_009_the_pty_takes_the_caller_s_size_else_120x40`)
- e2e: `run --detach` inside a session → 125, one line naming nested, no inner session (`nest_005_detach_inside_a_session_is_refused`); journey of the same
- e2e, attached and not: SIGINT reaches the agent and the session lives; SIGTSTP stops it, SIGCONT resumes (the agent sees CONT); SIGHUP shuts down and seals (`sig_004_signals_to_a_detached_supervisor_are_handled_as_non_interactive`)
- e2e: agent exit 7 → `session.end` carries 7 (`att_004_008_...`)
- journey: start, attach from a new terminal, `pause`, detach, `muzzle sessions` lists it, re-attach at another width shows the same screen, `exit` → 0; log has attach.ended client and ended, no terminal text

## muzzle attach (DASH-ATT-010..015, CLI-CMD-001)

- parse: `attach api`, `attach -x` (a target); no target, two targets → usage; COMMANDS has attach (16); usage names `<name|sigil|id>` (`cmd_001_attach_is_a_command_with_one_target`, `cli_unit::cmd_001_commands`)
- resolve: name; sigil exact and lowercase; ID prefixes; none; names are case-exact; empty list (`att_014_name_then_sigil_then_id_prefix`)
- resolve: a name that equals another's sigil wins; lowercase falls to the sigil step; a name "01" beats three ID prefixes (`att_014_the_first_step_that_matches_decides`)
- resolve: same name twice, shared prefixes → `Many` in order (`att_014_several_matches_at_one_step_are_ambiguous`)
- e2e: lowercase sigil, 10-char ID prefix, name each attach and detach with 0 (`att_014_targets_by_name_sigil_and_id_prefix`)
- e2e: no match → 1 naming it; prefix "0" over two sessions → 2 listing both names, sigils, IDs; a terminal session → 1 mentioning detach; an ended session → 1 (`att_014_failures_and_their_exit_codes`)
- e2e: from inside a session → 2, one line, nothing attached (`att_014_attach_inside_a_session_refuses_in_one_line`); journey of the same
- e2e: status line exactly `shop·<SIGIL> · Ctrl-] detach` on the bottom row; agent output above; raw mode; keys echo; Ctrl-] → exit 0, cooked again, the session still running, no 0x1d in the agent's screen (`att_010_muzzle_attach_draws_the_agent_and_the_status_line_then_detaches`)
- e2e: on 100×31 the agent sees 30 100; resized to 80×20 it sees 19 80 (`att_010_the_agent_sees_a_pty_one_row_shorter_and_follows_resizes`)
- e2e: another session's prompt → `1 prompt waiting in api` on the status line, cleared when it goes (`att_011_the_status_line_follows_other_sessions_prompts`)
- e2e: `detach_key = "ctrl-b"` → status `Ctrl-B detach`, Ctrl-] forwarded, Ctrl-B detaches; `"ctrl-c"` → a notice naming `detach_key` and the default works (`att_013_a_configured_detach_key_and_a_bad_one`)
- e2e: agent modes reach the real terminal (bracketed paste, mouse, title, bell); OSC 52, DSR, kitty keyboard, OSC 8 don't; bracketed paste and mouse reset at detach (`att_012_mode_passthrough_and_dangerous_sequences_on_the_real_terminal`)
- e2e: session ends while attached: exit 7 → 7, SIGTERM → 143, 0 → 0; cooked again; a summary printed (`att_015_the_session_ending_while_attached_exits_with_its_outcome`)
- e2e: supervisor killed → exit 1, cooked, says gone (`att_015_a_vanished_session_restores_and_exits_1`)
- e2e: SIGINT, SIGTERM, SIGHUP to `muzzle attach` → terminal restored, session keeps running (`att_015_signals_restore_the_terminal_and_keep_the_session`)
- journey: the session ending prints `muzzle guard review` and exit 0; `muzzle attach nope` → 1

**Client view, against a stand-in terminal (DASH-ATT-010..012)**
- pty size: 80×24→80×23, 200×51→200×50, 80×1 and 80×2→80×1, 1×24→2×23, 900×400→500×200 (`att_010_the_pty_is_one_row_shorter_than_the_terminal`)
- resize returns the new pty size (`att_010_resize_returns_the_new_pty_size`)
- first frame: agent rows + status on the bottom row, the agent's cursor (`att_010_first_frame_draws_the_agent_screen_and_the_status_line`)
- first frame clears an old dash screen (`att_010_the_first_frame_clears_what_was_on_the_terminal`)
- 100 lines of scrolling, `2J`, drawing at row 99 + `J`, scroll regions, RI, SU/SD → the bottom row stays the status; the pty's last row is the terminal's second last (`att_011_agent_output_never_reaches_the_bottom_row`)
- new status → only the bottom row changes, cursor back to the agent's; nothing changed → empty frame (`att_011_a_changed_status_redraws_only_the_bottom_row`)
- full-width status doesn't wrap or move the cursor (`att_011_a_status_longer_than_the_width_never_wraps`)
- first frame > 4 000 bytes; one echoed char → 1..32 bytes (`att_010_redraws_are_differences`)
- after resize, the next frame repaints at the new size over junk (`att_010_after_a_resize_the_next_frame_redraws_at_the_new_size`)
- every split of a mixed stream across `out` messages draws the same (`att_010_split_output_across_out_messages_draws_as_one_stream`)
- bracketed paste, app cursor, mouse press-release + SGR, hidden cursor on, then all off (`att_012_input_modes_and_cursor_visibility_pass_through`)
- two bells → exactly two, not repeated on the next frame (`att_012_bell_passes_through_once_per_bell`)
- title "my agent" exact; bidi/zero-width escaped as `\u{...}` (`att_012_title_passes_through_sanitized`)
- OSC 52, DSR 6n/5n, DA/secondary DA, OSC 8, DCS, kitty keyboard push/set, modifyOtherKeys, window resize/report, RIS, OSC 10 query, palette set, alt screen, focus reporting → none reach the terminal; no clipboard write; status line survives (`att_012_no_other_agent_sequence_reaches_the_terminal`)

**Status line text (DASH-ATT-011)**
- `shop·K7QF · Ctrl-] detach`; `… · 1 prompt waiting in api · …`; `4 prompts waiting in api`; `3 prompts waiting in 2 sessions` (`att_011_status_line_text`)
- configured key named: `Ctrl-B`, `Ctrl-\` (`att_011_status_line_names_the_configured_key`)
- width 0,1,5,10,20,n-1,n → prefix of exactly that many chars; wide chars count two and never split (`att_011_status_line_is_truncated_to_the_width_in_characters`)
- ESC, RLO, ZWSP, BEL from names/sigils escaped (`att_011_status_line_escapes_session_strings`)
- model: counts other live sessions' prompts only (not its own, quiet or ended ones), follows a close (`att_011_waiting_elsewhere_counts_other_live_sessions_prompts`)

**Detach key (DASH-ATT-013)**
- default 0x1d, label `Ctrl-]`, no notice (`att_013_default_is_ctrl_right_bracket`)
- 14 allowed keys with exact bytes and labels; allowed letters exactly `abefgklnoprtuvwxy` (`att_013_allowed_keys_and_their_bytes`)
- refused: the 9 reserved letters, `ctrl-[` (ESC), `ctrl-@`, `ctrl-?`, digits, malformed, spacing, other modifiers, `ctrl-é` (`att_013_refused_keys`)
- bad setting → default + one one-line notice naming `detach_key` and `Ctrl-]` (`att_013_a_bad_setting_uses_the_default_with_one_notice_naming_it`)
- filter: plain passes; key mid-chunk → prefix only + detach; key alone, twice; every other byte incl. Ctrl-C passes; escape sequences and pastes untouched (`att_013_filter_never_forwards_the_key_and_drops_what_follows`)
- with ctrl-b configured, 0x1d is an ordinary key (`att_013_filter_uses_the_configured_key_only`)

## The dash (DASH-DET-004..006, DASH-ATT-016, DASH-STOP-002, DASH-UI-005/-007)

**DASH-UI-005**
- `Row.detached` follows the facts (`ui_005_rows_say_whether_a_session_is_detached`)
- the marker changes only that row's line (`ui_005_the_detached_marker_is_drawn_on_its_row_only`)

**DASH-DET-004** (form)
- `n` → form {dir = dash cwd, command `claude`, name "", desc "", field 0, no error} (`det_004_n_opens_the_form_with_its_defaults`)
- `n` works with and without sessions (`det_004_n_works_with_no_sessions_and_with_sessions`)
- Esc → back to Normal, nothing started, next form starts from defaults (`det_004_esc_cancels_without_starting_anything`)
- Tab moves dir→command→name→desc→dir; typing edits only the current field (`det_004_tab_moves_through_the_fields_and_typing_edits_the_current_one`)
- `osadqXnrex?F` typed long after a prompt's guard → only text, no answer/quit/stop/start (`det_004_keys_in_the_form_are_text_not_commands`)
- a prompt arriving while the form is open doesn't move the selection (`det_004_a_prompt_arriving_while_the_form_is_open_moves_nothing`)
- Enter → `Start {dir, words [codex, "two words", a "q", x y], name api, desc}` and Normal (`det_004_enter_submits_the_split_command`)
- empty name/desc → None (`det_004_empty_name_and_description_mean_the_defaults`)
- relative `sub` → `<cwd>/sub` (`det_004_a_relative_directory_is_taken_from_the_dash_s_directory`)
- 3 unbalanced lines → no start, text kept, error mentions quote and is drawn (`det_004_an_unbalanced_quote_keeps_the_form_open_and_says_so`)
- "", spaces, tab → error mentions command (`det_004_an_empty_command_keeps_the_form_open`)
- missing dir, a file, empty → error mentions directory (`det_004_a_missing_directory_or_a_file_keeps_the_form_open`)
- fixing the quote then Enter starts (`det_004_fixing_the_problem_then_submits`)
- split_words: 21 cases incl. tabs, both quotes, backslash in and out of quotes (only `$ \` " \` escaped inside double quotes), empty words, concatenation, unicode (`det_004_split_words_like_a_shell_with_quotes_and_backslashes_only`)
- `$HOME ~ ~/x *.rs $(rm -rf /) \`id\` a;b a|b a&&b > f ${X} !! #c` → 16 literal words (`det_004_split_words_expands_nothing`)
- 8 unbalanced → `UnbalancedQuote`; 3 blank → `Empty` (`det_004_split_words_refuses_unbalanced_quotes_and_empty_lines`)

**DASH-DET-005**
- `start_finished(Ok(id))` → `[Attach(id)]` (`det_005_a_successful_start_attaches_to_the_reported_session`)
- `Err(125|126|127|2|1)` → no out, Normal, notice contains the code (`det_005_a_failed_start_shows_its_exit_code_and_stays_on_the_list`)
- e2e: form → `/bin/sh` agent named "formed" → attached (READY, status `formed·…`), keys echo; Ctrl-] → list, facts detached; Enter → same screen; X → `Stop formed? y/n`; y → `session.stopped`; q → 0, cooked (`det_005_the_form_starts_a_session_and_attaches_then_detach_returns_to_the_list`)
- e2e: missing agent → 127 shown on the list, nothing running (`det_005_a_failed_start_shows_its_code_and_returns_to_the_list`)
- e2e: a variable only in the dash's environment reaches the agent (`det_005_the_form_s_session_gets_the_dash_s_environment`)
- journey: `n`, defaults, name, attach, `pause`, detach, Enter re-attach, X y, `muzzle sessions` lists it, log has `session.stopped`

**DASH-DET-006**
- the last submitted command line becomes the next default, as typed; name/desc not kept; a fresh model remembers nothing (`det_006_the_next_form_defaults_to_the_last_command_started`)
- e2e: no file under the home outside `sessions/` contains the command line (`det_005_the_form_starts_…`) (user 2026-12-26: the dash writes nothing; the session logs its argv as any run; DET-006 reworded)

**DASH-ATT-016**
- Enter on a detached row → `[Attach(B)]` (`att_016_enter_on_a_detached_row_attaches`)
- Enter on a terminal session → notice exactly `started in a terminal: attach from there`, no out (`att_016_enter_on_a_terminal_session_says_where_to_attach`; e2e and journey of the same)
- Enter with no rows, or on an ended detached row → nothing (`att_016_enter_on_an_ended_row_or_no_row_does_nothing`)
- `a` then Enter still allowlists, never attaches (`att_016_enter_after_a_then_still_allowlists_not_attaches`)
- `attach_ended(C)` selects C; an ended one stays selected (`att_016_after_an_attach_the_list_comes_back_with_that_session_selected`)
- help names new session, attach, stop, Enter (`att_016_help_names_the_new_keys`)
- e2e: while attached, a new session's prompt waits (the dash is connected to it), the status line counts it, and the list shows it after detach (`att_016_while_attached_the_dash_keeps_watching_other_sessions`)
- e2e: the agent exits 3 while attached → the list with the ended row showing 3 (`att_016_the_session_ending_while_the_dash_is_attached_returns_to_the_list`)

**DASH-STOP-002**
- X → `ConfirmStop(A)`, `Stop alpha? y/n` drawn; y → exactly `stop` to A (`stop_002_x_asks_and_y_sends_stop`)
- n, Y, X, q, Enter, Esc, Tab, Up, Backspace → no send, Normal (`stop_002_any_other_key_cancels`)
- works for terminal and detached sessions (`stop_002_works_on_detached_and_terminal_sessions_alike`)
- X with no rows or on an ended row → nothing, a later y sends nothing (`stop_002_x_on_an_ended_row_or_no_row_does_nothing`)
- a prompt elsewhere during the confirmation doesn't retarget it (`stop_002_the_confirmation_names_and_stops_the_session_it_was_asked_for`)
- lowercase x never stops (`stop_002_lowercase_x_still_acknowledges_and_never_stops`)

## Non-functional (ignored; `make bench`, reference hardware)
- DASH-PERF-005: 1 000 keystrokes through an attach vs `cat` on the test's own pty, p99 ≤ +1 ms (`perf_005_attached_keystroke_round_trip`)
- DASH-PERF-006: full coloured 200×50 screen, 50 attaches, median attach→repaint < 100 ms (`perf_006_a_full_200x50_repaint_within_100ms`)
- DASH-PERF-007: full coloured 500×200 model, nothing attached, supervisor RSS < 15 MB (`perf_007_...`)
- DASH-PERF-008: facts `start_ns` → the agent's first write, median of 20 < 5 ms (`perf_008_...`)

## Not tested, and why
- DASH-DET-002's 30 s timeout and "the supervisor exits without a report": no way to make a real supervisor hang or die before reporting without a test-only hook in the product. Review only (user 2026-12-26).
- DET-001's sign-in and certificate offer in the caller: the journeys' fake `claude` skips sign-in via `ANTHROPIC_API_KEY`; no test shows the offer before a detach.
- The trust-pin race itself (file changed between the caller's acceptance and the supervisor's read): not deterministic. Tested instead: the supervisor's argv carries the accepted hash, and `--trust-policy` mismatches already abort (existing tests).
- PROC-PTY-011 "saves and restores no terminal attributes": the supervisor has no terminal; covered only indirectly (stdio on /dev/null).
- GATE-UI-011's input flush on the attached connection (input not yet written dropped when the overlay opens): no in-process seam; e2e covers only the guard.
- PROC-EXIT-006's session index entry: only `session.end` is checked.

## Red run (macOS, 2026-12-26)
- `make check` (fmt, clippy -D warnings, deny) green.
- Workspace: 1 616 passed, 179 failed (178 named), 16 ignored. Every failure is a new test or one of 5 deliberately updated existing tests (`cmd_001_dash_is_a_command`, `cli_unit::cmd_001_commands`: 16 commands; `proto_005_welcome_on_the_wire`, `reg_004_the_json_holds_exactly_the_facts`, `reg_004_never_holds_arguments`: the `detached` key). No previously green test is red.
- Reasons checked per suite: protocol (`todo!` / unknown type), screen (stub size 0×0), control (no `attached`, no `not_attachable`, no stop hook, roles ignored), gate (overlay never drawn), client (`todo!`), model (no form/stop/attach), e2e (`unknown option --detach`; dash keys do nothing; `attach` answered `protocol`).
- Passing guards: 6 in `cli_dash_app`, 3 `sec_008` + 1 `att_003` in `cli_control`, 3 in `gate_dash`, `cmd_008_bad_combinations` e2e, 2 in `dash_screen` (constants, repeatability) — "must not" checks that the stubs satisfy trivially.
- Satisfiability: a throwaway vt100-backed model passed 25/26 screen tests including the 400-case property test; the one miss is the main screen beneath an alternate screen (now in ATT-001).
- Journeys parse and pass `xtask` journey checks; not yet run on the VMs (they need the code).

## Phase 6: test corrections

Each was a fault in the test, not in the behavior it checks. Nothing was loosened.

- `cli_dash_detach` `Pty::termios`: reads through the master. macOS revokes the slave once its session leader exits, so a read through the slave got `ENOTTY` and looked "not restored".
- `att_004_008`: no longer looks for `GOT:` in the log. It is in the recorded argv (the agent's script); the typed text `TYPED-SECRET` is still checked.
- `grd_026`: the project is a real `git init` repository; the guard ignores an empty `.git`. The script also makes `.git/hooks`.
- `att_016_while_attached…`: the second session waits 5 s before asking, so the dash's 2 s rescan connects first. Detached with nothing attached and no dash, a prompt is denied at once (GATE-Q-012). After detach, `focus` is selected (ATT-016), so the test selects `api` with `k` before looking for its prompt.
- `att_016_the_session_ending…`: waits for the list's `Ended` section. The old condition also matched the status line (`short·<sigil>`), so `q` went to the ended agent.
- `att_014_failures…`: the `gone` session exits at once, so its facts may be gone before they are read. It is started without reading them.
- `Conn::attach`: skips events sent before the attach took effect. A `status` may come before `attached`.
- `sig_004`: waits until the agent's traps are set before signalling.
- `perf_005`: both agents run `stty raw -echo; exec cat`. A cooked pty without a newline fills macOS's 1 024-byte line buffer, then beeps and drops keys.
- `perf_007`: a warm-up session first, as the bench's idle RSS is measured warm. The first session in a fresh state dir makes the CA and caches, and that heap stays resident.
- `perf_008`: measures as CLI-PERF-002 does: `setup_ns` from the supervisor's `session.end`, one warm world, 5 warm-ups, 20 sessions in turn.
- `World` (detach suite) stops its sessions on drop, so a failed test leaves no supervisor behind.
- `cli_dash_session` `reg_001_004`: expects eleven facts, with `detached` false (DASH-REG-004).
- `cli_dash_session` `reg_002`: ignores sockets already in the shared macOS fallback dir before its session starts. Any live session of the user's can be there.
- `det_005` form test: after each detach it waits for the list's header and `> formed`. The status line also contains `formed`, so a wait on that alone could pass while still attached (CI, kernel 6.7).
- `q_012` nothing attached: waits for the `denied_noninteractive` record, which can land just after the 403 (CI, macos-26).
- `att_016` watching: `api` asks only after its log shows `dash.connected`, not after a 5 s sleep; and the dash quits while `api`'s prompt is open, since `q` asks only then (DASH-UI-007). Both raced under load on al-k68.
- `gate_dash` `ui_011_redraw_restarts_the_input_guard`: a 1 s guard, the first guard run out before the redraw, and the key pressed as soon as the redraw is written. With the 150 ms guard, a 50 ms sleep on a macOS CI runner overslept past the guard (all three macOS runners). Removing the restart from the gate makes it fail (`Allow(Some(Once))`).

## Phase 6: results

- macOS workspace: 72 test targets green. `cli_dash_detach`: 38 pass, 3 runs in a row.
- Release, this Mac (the reference hardware):
  - PERF-005: p99 49 µs through an attach, 27 µs direct (bar: +1 ms).
  - PERF-006: repaint median 50 µs (bar: 100 ms).
  - PERF-007: 11.8 MB (bar: 15 MB).
  - PERF-008: median 3.42 ms (bar: 5 ms).
- Code changes made for the bars:
  - One `vt100` parser. The main screen beneath an alternate screen is kept as bytes taken on entry, and follows resizes.
  - `vt100` and `vte` are built with `opt-level = 3` in the dev profile, so debug-build tests can feed 64 MiB in time (ATT-005).
