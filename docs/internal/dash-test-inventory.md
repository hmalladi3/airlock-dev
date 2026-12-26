# muzzle dash: Phase 5 test inventory (2026-12-25)

Every test written for the dash design (`docs/specs/dash-specs.md`) and the cross-segment
amendments, grouped by the EARS ID it verifies. A test citing two IDs appears under both.
Generated from the `@spec` annotations; one line per case: what it checks — `file::test` · layer.

## Totals

| Layer | Where | Tests |
|---|---|---|
| Unit: protocol, names, status, registry/token/peer | `sandbox-core/tests/dash_{proto,names,status,registry}.rs` | 148 |
| Integration: real gate engine, fake terminal, recording sink | `sandbox-core/tests/gate_dash.rs` | 64 |
| Integration: real control socket + real gate, fake peer source | `muzzle/tests/cli_control.rs` | 75 |
| Unit: dash app model, keys, renderer, backoff, terminal guard, CLI parsing | `muzzle/tests/cli_dash_app.rs` | 57 |
| End to end: real `muzzle run` sessions, real sandbox, real `muzzle dash` on a pty | `muzzle/tests/cli_dash_session.rs` | 28 |
| Existing files, new or changed cases (POL, AUD, CLI) | `pol_syntax`, `pol_resolve`, `aud_writer`, `aud_records_events_scrub`, `cli_unit` | 14 |
| End-user journeys in the VM (`journeys/vm.sh`) | `journeys/50-dash.toml` | 5 |
| Performance gates (ignored; `--release --ignored`, `MUZZLE_PERF_RELAX`) | REG-007, PERF-001..004 | 5 |

Attack simulations (all in the e2e file, from inside a real sandbox): list, read and connect the
run dir; read the token, a session's facts and lock; reach the run dir through a symlink planted in
the project; write, create or rename entries in it; the same against the macOS Darwin-temp /
Linux `$XDG_RUNTIME_DIR` fallback; a sandboxed agent connecting to a reachable control socket (the
real `sandbox_check` / `Seccomp`/`NoNewPrivs` peer check); a dash under `sandbox-exec` /
`setpriv --no-new-privs`; the agent's environment and inherited fds scanned for the token, run dir
and socket paths. Socket-level hostile clients (in `cli_control`): oversize lines with and without
newlines, garbage before hello, slowloris and trickled hellos, wrong/short/long/flipped tokens, a
deleted token, another uid, unknown sandbox state, answers pipelined behind a refused hello, nine
clients, a client that never reads.

## Red run (2026-12-25, macOS arm64, debug)

- sandbox-core: 433 run; every new test fails on `todo!("DASH-…")` or on the missing behavior
  (`[dash]` table rejected, index line without `name`, schema list without the dash records).
  Passing now, by design: constants already defined by the skeleton (`VERSION`, `NAME_MAX`/
  `DESC_MAX`, `sun_path_max`, `BURST_*`, default `dash_timeout`), and the backward-compat guard
  `index_entries_written_before_names_existed_still_read`.
- muzzle: `cli_control` 70 fail / 3 pass (constants), `cli_dash_app` 55 / 2 (constants),
  `cli_unit` 1 fails (`dash` unknown), `cli_dash_session` 24 fail / 2 pass:
  `pr_005_without_a_dash_it_is_denied_at_once` (guards the unchanged GATE-Q-011 branch) and
  `reg_003_linux_long_path_without_xdg_runtime_dir` (Linux only; returns early on macOS).
- Three tests that first passed for the wrong reason (`--name` and `dash` were unknown options,
  which also exit 2) were tightened to also prove the valid form works.
- Infrastructure fixes found by the red run: `cli_unit::cmd_006` now walks `src/` recursively
  (it crashed on the new `src/dash/` directory); registry boundary tests run under `/tmp`.
- Whole workspace compiles with the skeleton (`cargo test --workspace --no-run`).
- Not yet run: Linux (al-k68 VM) and the journeys (they need the VM).

## Choices the tests pin that the specs leave open (please confirm or correct)

1. `argc` in `<id>.json` counts the agent's arguments after `argv[0]`.
2. `session.renamed` data keys: `old_name`, `old_desc`, `name`, `desc`.
3. DASH-REG-003's record: `sandbox.applied` carries a `control_socket` field naming the cause;
   the warning is the one stderr line containing `dash`.
4. Quit confirmation: `y` quits, `n`/Esc go back.
5. Screen text: title line contains `muzzle dash`; empty state says `no sessions`; ended rows use
   the dim attribute (`ESC[2m`).
6. `dash.connected` records the peer `pid`.
7. A `rename` is all or nothing: a valid name with an invalid description changes neither.
8. `x` on a prompt or flood item does nothing; the selection stays on the first session as
   others arrive; a new prompt never steals the selected prompt; leaving help restarts the guard.
9. `rename` in the dash starts from the current name (Backspace edits it).
10. DASH-PERF-003 compares the dash's per-request work against the bench's `latency.intercept.
    added_p50_ms` (strict: the proxy's added latency, not the whole request). A true end-to-end
    measurement needs the `latency` example to gain a dash mode in Phase 6.

## Not tested, and why

- DASH-UI-003 reconnect against a real session: a live session's socket can't be made to drop
  on demand without ending it; covered by the backoff schedule test and the model's
  reconnect-keeps-place test.
- DASH-SEC-004 constant-time comparison: timing tests can't separate it reliably on shared
  hardware; checked in code review (Phase 6 uses a constant-time compare).
- Token `verify` through a symlink: the specs don't decide it (the run dir is `0700` and
  user-owned); dropped rather than guessed.
- Whether a refused uid gets an `error` line before the close, and whether an `ack` of an unknown
  item answers anything: not decided by the specs; tests assert only what is decided.
- Discovery by kqueue/inotify versus the 2 s rescan: indistinguishable from outside; the e2e
  test holds the 2 s bound either way.

## Gap review (inline, against all 59 DASH specs and the amendments)

Every spec has at least one test. Three gaps found and filled: a starting dash sweeping stale
entries (DASH-REG-006's second half), a rename against a real session reaching the `.json`, the
log and the index (DASH-NAME-004/-005 end to end), and Working from CPU alone in a real session
(DASH-STAT-004). AUD-EVT-008 needed amending for the four new record types (done, reopened).
Finding: unknown hosts are denied outright by default (`network.unknown = "deny"`), so network
prompts only exist with the user's `prompt` opt-in; the e2e worlds and journeys set it. Action
prompts ask by default.

## Journeys (`journeys/50-dash.toml`, VM only)

1. An unattended session's unknown host approved from the dash with `o`: the request goes
   through and the log shows `via: dash`, `approve_once`.
2. Quitting with a prompt open asks first; after `y` the request is refused (403) and logged as
   `dash_disconnected` by `system`.
3. Two sessions in one project get `shop` and `shop·<sigil>`; `r` renames one; `muzzle sessions`
   shows the new name.
4. `muzzle dash` inside a session exits 2.
5. Ctrl-C in the dash leaves the shell in canonical mode.

## Inventory by spec

### DASH-EVT-001 (4)

- a slow client is dropped and publishing never blocks — `cli_control.rs::evt_001_a_slow_client_is_dropped_and_publishing_never_blocks` · integration: real socket + gate
- a dropped client resyncs from welcome — `cli_control.rs::evt_001_a_dropped_client_resyncs_from_welcome` · integration: real socket + gate
- queue is 1024 — `cli_control.rs::evt_001_queue_is_1024` · integration: real socket + gate
- a stuck client does not hold up the gate — `cli_control.rs::evt_001_a_stuck_client_does_not_hold_up_the_gate` · integration: real socket + gate

### DASH-EVT-002 (3)

- a ninth client is busy — `cli_control.rs::evt_002_a_ninth_client_is_busy` · integration: real socket + gate
- a slot frees when a client leaves — `cli_control.rs::evt_002_a_slot_frees_when_a_client_leaves` · integration: real socket + gate
- max clients is 8 — `cli_control.rs::evt_002_max_clients_is_8` · integration: real socket + gate

### DASH-EVT-003 (1)

- nothing is buffered without clients — `cli_control.rs::evt_003_nothing_is_buffered_without_clients` · integration: real socket + gate

### DASH-NAME-001 (8)

- default is the project basename — `dash_names.rs::name_001_default_is_the_project_basename` · unit
- worktree projects use their own name — `dash_names.rs::name_001_worktree_projects_use_their_own_name` · unit
- a trailing slash does not empty the name — `dash_names.rs::name_001_a_trailing_slash_does_not_empty_the_name` · unit
- appends the sigil when a live session has the name — `dash_names.rs::name_001_appends_the_sigil_when_a_live_session_has_the_name` · unit
- other live names do not add the sigil — `dash_names.rs::name_001_other_live_names_do_not_add_the_sigil` · unit
- compares names exactly — `dash_names.rs::name_001_compares_names_exactly` · unit
- sanitizes the directory name — `dash_names.rs::name_001_sanitizes_the_directory_name` · unit
- default names and collisions — `cli_dash_session.rs::name_001_default_names_and_collisions` · e2e: real sessions/sandbox/pty

### DASH-NAME-002 (11)

- accepts one to forty characters — `dash_names.rs::name_002_accepts_one_to_forty_characters` · unit
- refuses an empty name — `dash_names.rs::name_002_refuses_an_empty_name` · unit
- refuses forty one characters — `dash_names.rs::name_002_refuses_forty_one_characters` · unit
- counts characters not bytes — `dash_names.rs::name_002_counts_characters_not_bytes` · unit
- description may be empty and up to 120 — `dash_names.rs::name_002_description_may_be_empty_and_up_to_120` · unit
- limits are 40 and 120 — `dash_names.rs::name_002_limits_are_40_and_120` · unit
- run takes name and desc — `cli_dash_app.rs::name_002_run_takes_name_and_desc` · unit: dash app
- out of range values are usage errors — `cli_dash_app.rs::name_002_out_of_range_values_are_usage_errors` · unit: dash app
- a name that starts with a dash is a value — `cli_dash_app.rs::name_002_a_name_that_starts_with_a_dash_is_a_value` · unit: dash app
- usage line names the options — `cli_dash_app.rs::name_002_usage_line_names_the_options` · unit: dash app
- bad names are usage errors before any session — `cli_dash_session.rs::name_002_bad_names_are_usage_errors_before_any_session` · e2e: real sessions/sandbox/pty

### DASH-NAME-003 (6)

- escapes control bidi and zero width characters — `dash_names.rs::name_003_escapes_control_bidi_and_zero_width_characters` · unit
- counts length after escaping — `dash_names.rs::name_003_counts_length_after_escaping` · unit
- a name of only a control character is not empty — `dash_names.rs::name_003_a_name_of_only_a_control_character_is_not_empty` · unit
- plain text is unchanged — `dash_names.rs::name_003_plain_text_is_unchanged` · unit
- run stores names escaped — `cli_dash_app.rs::name_003_run_stores_names_escaped` · unit: dash app
- title and empty state — `cli_dash_app.rs::ui_005_title_and_empty_state` · unit: dash app

### DASH-NAME-004 (6)

- rename applies records and broadcasts — `cli_control.rs::name_004_rename_applies_records_and_broadcasts` · integration: real socket + gate
- a rename with one field keeps the other — `cli_control.rs::name_004_a_rename_with_one_field_keeps_the_other` · integration: real socket + gate
- invalid renames change nothing — `cli_control.rs::name_004_invalid_renames_change_nothing` · integration: real socket + gate
- rename is sanitized before it is applied or sent — `cli_control.rs::name_004_rename_is_sanitized_before_it_is_applied_or_sent` · integration: real socket + gate
- renaming to the same name still records — `cli_control.rs::name_004_renaming_to_the_same_name_still_records` · integration: real socket + gate
- a rename reaches the json the log and the index — `cli_dash_session.rs::name_004_a_rename_reaches_the_json_the_log_and_the_index` · e2e: real sessions/sandbox/pty

### DASH-NAME-005 (7)

- entries go after the log is sealed — `cli_dash_session.rs::reg_005_entries_go_after_the_log_is_sealed` · e2e: real sessions/sandbox/pty
- a rename reaches the json the log and the index — `cli_dash_session.rs::name_004_a_rename_reaches_the_json_the_log_and_the_index` · e2e: real sessions/sandbox/pty
- index entry carries the final name and description — `aud_writer.rs::index_entry_carries_the_final_name_and_description` · existing file, new/changed case
- index entry of an aborted session carries its name — `aud_writer.rs::index_entry_of_an_aborted_session_carries_its_name` · existing file, new/changed case
- index entry name set just before the seal is kept — `aud_writer.rs::index_entry_name_set_just_before_the_seal_is_kept` · existing file, new/changed case
- index entries written before names existed still read — `aud_writer.rs::index_entries_written_before_names_existed_still_read` · existing file, new/changed case
- index entry round trips escaped names — `aud_writer.rs::index_entry_round_trips_escaped_names` · existing file, new/changed case

### DASH-PERF-001 (1)

- prompt reaches a dash within 100ms median — `cli_control.rs::perf_001_prompt_reaches_a_dash_within_100ms_median` · integration: real socket + gate · ignored (timing, make bench)

### DASH-PERF-002 (1)

- dash with 100 idle sessions — `cli_dash_session.rs::perf_002_dash_with_100_idle_sessions` · e2e: real sessions/sandbox/pty · ignored (timing, make bench)

### DASH-PERF-003 (1)

- a connected dash adds at most 5 percent per request — `cli_control.rs::perf_003_a_connected_dash_adds_at_most_5_percent_per_request` · integration: real socket + gate · ignored (timing, make bench)

### DASH-PERF-004 (1)

- idle session rss without a dash — `cli_dash_session.rs::perf_004_idle_session_rss_without_a_dash` · e2e: real sessions/sandbox/pty · ignored (timing, make bench)

### DASH-PR-001 (14)

- approve once allows this request only — `gate_dash.rs::pr_001_approve_once_allows_this_request_only` · integration: real gate
- allow session allows the host for the session — `gate_dash.rs::pr_001_allow_session_allows_the_host_for_the_session` · integration: real gate
- allowlist persists the host — `gate_dash.rs::pr_001_allowlist_persists_the_host` · integration: real gate
- deny denies as the terminal does — `gate_dash.rs::pr_001_deny_denies_as_the_terminal_does` · integration: real gate
- dash denies count toward repeat denial — `gate_dash.rs::pr_001_dash_denies_count_toward_repeat_denial` · integration: real gate
- terminal and dash denies add up — `gate_dash.rs::pr_001_terminal_and_dash_denies_add_up` · integration: real gate
- action prompts take once session and deny — `gate_dash.rs::pr_001_action_prompts_take_once_session_and_deny` · integration: real gate
- every waiter of a deduplicated prompt gets the answer — `gate_dash.rs::pr_001_every_waiter_of_a_deduplicated_prompt_gets_the_answer` · integration: real gate
- answering a queued prompt behind the shown one — `gate_dash.rs::pr_001_answering_a_queued_prompt_behind_the_shown_one` · integration: real gate
- a non interactive session waits for and takes a socket answer — `cli_control.rs::pr_001_005_a_non_interactive_session_waits_for_and_takes_a_socket_answer` · integration: real socket + gate
- without a client the session denies at once — `cli_control.rs::pr_005_without_a_client_the_session_denies_at_once` · integration: real socket + gate
- a refused client does not count as connected — `cli_control.rs::pr_005_a_refused_client_does_not_count_as_connected` · integration: real socket + gate
- a client before hello does not count as connected — `cli_control.rs::pr_005_a_client_before_hello_does_not_count_as_connected` · integration: real socket + gate
- an unattended session waits for the dash — `cli_dash_session.rs::pr_005_an_unattended_session_waits_for_the_dash` · e2e: real sessions/sandbox/pty

### DASH-PR-002 (7)

- a second dash answer is closed — `gate_dash.rs::pr_002_a_second_dash_answer_is_closed` · integration: real gate
- a terminal answer first closes it for the dash — `gate_dash.rs::pr_002_a_terminal_answer_first_closes_it_for_the_dash` · integration: real gate
- a key after a dash answer does nothing — `gate_dash.rs::pr_002_a_key_after_a_dash_answer_does_nothing` · integration: real gate
- racing answers resolve once — `gate_dash.rs::pr_002_racing_answers_resolve_once` · integration: real gate
- an unknown prompt is closed — `gate_dash.rs::pr_002_an_unknown_prompt_is_closed` · integration: real gate
- close is sent once with the outcome — `gate_dash.rs::pr_002_close_is_sent_once_with_the_outcome` · integration: real gate
- a late answer over the socket is closed — `cli_control.rs::pr_002_a_late_answer_over_the_socket_is_closed` · integration: real socket + gate

### DASH-PR-003 (3)

- a dash answer closes the overlay and shows the next — `gate_dash.rs::pr_003_a_dash_answer_closes_the_overlay_and_shows_the_next` · integration: real gate
- the last dash answer closes the overlay — `gate_dash.rs::pr_003_the_last_dash_answer_closes_the_overlay` · integration: real gate
- the next prompt gets a fresh input guard — `gate_dash.rs::pr_003_the_next_prompt_gets_a_fresh_input_guard` · integration: real gate

### DASH-PR-004 (2)

- allowlist for an action is invalid and leaves it open — `gate_dash.rs::pr_004_allowlist_for_an_action_is_invalid_and_leaves_it_open` · integration: real gate
- allowlisting an action over the socket is invalid — `cli_control.rs::pr_004_allowlisting_an_action_over_the_socket_is_invalid` · integration: real socket + gate

### DASH-PR-005 (11)

- non interactive without a dash denies at once — `gate_dash.rs::pr_005_non_interactive_without_a_dash_denies_at_once` · integration: real gate
- non interactive with a dash waits for the answer — `gate_dash.rs::pr_005_non_interactive_with_a_dash_waits_for_the_answer` · integration: real gate
- non interactive actions also wait — `gate_dash.rs::pr_005_non_interactive_actions_also_wait` · integration: real gate
- after the dash leaves new requests are denied at once — `gate_dash.rs::pr_005_after_the_dash_leaves_new_requests_are_denied_at_once` · integration: real gate
- queued non interactive prompts are answered in any order — `gate_dash.rs::pr_005_queued_non_interactive_prompts_are_answered_in_any_order` · integration: real gate
- a non interactive session waits for and takes a socket answer — `cli_control.rs::pr_001_005_a_non_interactive_session_waits_for_and_takes_a_socket_answer` · integration: real socket + gate
- without a client the session denies at once — `cli_control.rs::pr_005_without_a_client_the_session_denies_at_once` · integration: real socket + gate
- a refused client does not count as connected — `cli_control.rs::pr_005_a_refused_client_does_not_count_as_connected` · integration: real socket + gate
- a client before hello does not count as connected — `cli_control.rs::pr_005_a_client_before_hello_does_not_count_as_connected` · integration: real socket + gate
- an unattended session waits for the dash — `cli_dash_session.rs::pr_005_an_unattended_session_waits_for_the_dash` · e2e: real sessions/sandbox/pty
- without a dash it is denied at once — `cli_dash_session.rs::pr_005_without_a_dash_it_is_denied_at_once` · e2e: real sessions/sandbox/pty

### DASH-PR-006 (10)

- with a dash the deadline is the dash timeout — `gate_dash.rs::pr_006_with_a_dash_the_deadline_is_the_dash_timeout` · integration: real gate
- without a dash the gating timeout applies — `gate_dash.rs::pr_006_without_a_dash_the_gating_timeout_applies` · integration: real gate
- the overlay counts down to the dash deadline — `gate_dash.rs::pr_006_the_overlay_counts_down_to_the_dash_deadline` · integration: real gate
- remaining ms counts from queue time — `gate_dash.rs::pr_006_remaining_ms_counts_from_queue_time` · integration: real gate
- a queued prompt does not get a fresh deadline when shown — `gate_dash.rs::pr_006_a_queued_prompt_does_not_get_a_fresh_deadline_when_shown` · integration: real gate
- a dash connecting later does not change the deadline — `gate_dash.rs::pr_006_a_dash_connecting_later_does_not_change_the_deadline` · integration: real gate
- a prompt queued after the dash connects uses the dash timeout — `gate_dash.rs::pr_006_a_prompt_queued_after_the_dash_connects_uses_the_dash_timeout` · integration: real gate
- default dash timeout is 300s — `gate_dash.rs::pr_006_default_dash_timeout_is_300s` · integration: real gate
- dash prompt timeout is user only — `pol_syntax.rs::dash_prompt_timeout_is_user_only` · existing file, new/changed case
- dash prompt timeout resolves from the user layer — `pol_resolve.rs::dash_prompt_timeout_resolves_from_the_user_layer` · existing file, new/changed case

### DASH-PR-007 (10)

- non interactive prompts are denied when the last dash leaves — `gate_dash.rs::pr_007_non_interactive_prompts_are_denied_when_the_last_dash_leaves` · integration: real gate
- one of two dashes leaving changes nothing — `gate_dash.rs::pr_007_one_of_two_dashes_leaving_changes_nothing` · integration: real gate
- no prompts means nothing happens — `gate_dash.rs::pr_007_no_prompts_means_nothing_happens` · integration: real gate
- interactive shown prompt falls back to the gating timeout from when shown — `gate_dash.rs::pr_007_interactive_shown_prompt_falls_back_to_the_gating_timeout_from_when_shown` · integration: real gate
- interactive shown prompt past its gating timeout is denied at once — `gate_dash.rs::pr_007_interactive_shown_prompt_past_its_gating_timeout_is_denied_at_once` · integration: real gate
- interactive queued prompts get the gating timeout when shown — `gate_dash.rs::pr_007_interactive_queued_prompts_get_the_gating_timeout_when_shown` · integration: real gate
- interactive disconnect never uses dash disconnected — `gate_dash.rs::pr_007_interactive_disconnect_never_uses_dash_disconnected` · integration: real gate
- the last client leaving denies non interactive prompts — `cli_control.rs::pr_007_the_last_client_leaving_denies_non_interactive_prompts` · integration: real socket + gate
- a slow drop counts as leaving — `cli_control.rs::pr_007_a_slow_drop_counts_as_leaving` · integration: real socket + gate
- the dash closing denies what it left open — `cli_dash_session.rs::pr_007_the_dash_closing_denies_what_it_left_open` · e2e: real sessions/sandbox/pty

### DASH-PR-008 (4)

- with a dash suspension keeps the deadline — `gate_dash.rs::pr_008_with_a_dash_suspension_keeps_the_deadline` · integration: real gate
- with a dash the deadline passes while suspended — `gate_dash.rs::pr_008_with_a_dash_the_deadline_passes_while_suspended` · integration: real gate
- a dash can answer while the session is suspended — `gate_dash.rs::pr_008_a_dash_can_answer_while_the_session_is_suspended` · integration: real gate
- without a dash resume still gives a fresh timeout — `gate_dash.rs::pr_008_without_a_dash_resume_still_gives_a_fresh_timeout` · integration: real gate

### DASH-PR-009 (6)

- via terminal and dash — `gate_dash.rs::pr_009_via_terminal_and_dash` · integration: real gate
- via system for timeout shutdown degraded and cancelled — `gate_dash.rs::pr_009_via_system_for_timeout_shutdown_degraded_and_cancelled` · integration: real gate
- via is recorded without any dash too — `gate_dash.rs::pr_009_via_is_recorded_without_any_dash_too` · integration: real gate
- decisions without a prompt carry no via — `gate_dash.rs::pr_009_decisions_without_a_prompt_carry_no_via` · integration: real gate
- an unattended session waits for the dash — `cli_dash_session.rs::pr_005_an_unattended_session_waits_for_the_dash` · e2e: real sessions/sandbox/pty
- the dash closing denies what it left open — `cli_dash_session.rs::pr_007_the_dash_closing_denies_what_it_left_open` · e2e: real sessions/sandbox/pty

### DASH-PR-010 (7)

- non interactive prompts are denied when the last dash leaves — `gate_dash.rs::pr_007_non_interactive_prompts_are_denied_when_the_last_dash_leaves` · integration: real gate
- one of two dashes leaving changes nothing — `gate_dash.rs::pr_007_one_of_two_dashes_leaving_changes_nothing` · integration: real gate
- no prompts means nothing happens — `gate_dash.rs::pr_007_no_prompts_means_nothing_happens` · integration: real gate
- interactive shown prompt falls back to the gating timeout from when shown — `gate_dash.rs::pr_007_interactive_shown_prompt_falls_back_to_the_gating_timeout_from_when_shown` · integration: real gate
- interactive shown prompt past its gating timeout is denied at once — `gate_dash.rs::pr_007_interactive_shown_prompt_past_its_gating_timeout_is_denied_at_once` · integration: real gate
- interactive queued prompts get the gating timeout when shown — `gate_dash.rs::pr_007_interactive_queued_prompts_get_the_gating_timeout_when_shown` · integration: real gate
- interactive disconnect never uses dash disconnected — `gate_dash.rs::pr_007_interactive_disconnect_never_uses_dash_disconnected` · integration: real gate

### DASH-PR-011 (5)

- flood override ends the auto deny period — `gate_dash.rs::pr_011_flood_override_ends_the_auto_deny_period` · integration: real gate
- flood override without a flood is invalid — `gate_dash.rs::pr_011_flood_override_without_a_flood_is_invalid` · integration: real gate
- a second override is invalid — `gate_dash.rs::pr_011_a_second_override_is_invalid` · integration: real gate
- terminal k also reports the flood ending — `gate_dash.rs::pr_011_terminal_k_also_reports_the_flood_ending` · integration: real gate
- flood override over the socket — `cli_control.rs::pr_011_flood_override_over_the_socket` · integration: real socket + gate

### DASH-PR-012 (3)

- prompts answered only from the dash count for the flood guard — `gate_dash.rs::pr_012_prompts_answered_only_from_the_dash_count_for_the_flood_guard` · integration: real gate
- interactive prompts the terminal never showed count — `gate_dash.rs::pr_012_interactive_prompts_the_terminal_never_showed_count` · integration: real gate
- without a dash unshown prompts do not count — `gate_dash.rs::pr_012_without_a_dash_unshown_prompts_do_not_count` · integration: real gate

### DASH-PR-013 (3)

- a degraded log is attention with its detail — `dash_status.rs::pr_013_a_degraded_log_is_attention_with_its_detail` · unit
- answers are refused while degraded — `gate_dash.rs::pr_013_answers_are_refused_while_degraded` · integration: real gate
- a degraded session accepts clients but refuses answers — `cli_control.rs::pr_013_a_degraded_session_accepts_clients_but_refuses_answers` · integration: real socket + gate

### DASH-PROTO-001 (33)

- parses hello — `dash_proto.rs::proto_001_parses_hello` · unit
- hello accepts uppercase token hex — `dash_proto.rs::proto_001_hello_accepts_uppercase_token_hex` · unit
- hello keeps other versions for the session to refuse — `dash_proto.rs::proto_001_hello_keeps_other_versions_for_the_session_to_refuse` · unit
- hello keeps a short token for the token check — `dash_proto.rs::proto_001_hello_keeps_a_short_token_for_the_token_check` · unit
- hello rejects malformed versions — `dash_proto.rs::proto_001_hello_rejects_malformed_versions` · unit
- hello rejects bad tokens — `dash_proto.rs::proto_001_hello_rejects_bad_tokens` · unit
- parses every answer choice — `dash_proto.rs::proto_001_parses_every_answer_choice` · unit
- answer accepts prompt ids 0 and u64 max — `dash_proto.rs::proto_001_answer_accepts_prompt_ids_0_and_u64_max` · unit
- answer rejects bad prompt ids — `dash_proto.rs::proto_001_answer_rejects_bad_prompt_ids` · unit
- answer rejects unknown choices — `dash_proto.rs::proto_001_answer_rejects_unknown_choices` · unit
- parses rename with either or both fields — `dash_proto.rs::proto_001_parses_rename_with_either_or_both_fields` · unit
- rename needs a field of string type — `dash_proto.rs::proto_001_rename_needs_a_field_of_string_type` · unit
- parses ack and flood override — `dash_proto.rs::proto_001_parses_ack_and_flood_override` · unit
- ignores unknown fields — `dash_proto.rs::proto_001_ignores_unknown_fields` · unit
- refuses unknown and server types — `dash_proto.rs::proto_001_refuses_unknown_and_server_types` · unit
- refuses a missing or non string type — `dash_proto.rs::proto_001_refuses_a_missing_or_non_string_type` · unit
- refuses json that is not an object — `dash_proto.rs::proto_001_refuses_json_that_is_not_an_object` · unit
- refuses text that is not json — `dash_proto.rs::proto_001_refuses_text_that_is_not_json` · unit
- refuses invalid utf8 — `dash_proto.rs::proto_001_refuses_invalid_utf8` · unit
- accepts a line of exactly 64 kib — `dash_proto.rs::proto_001_accepts_a_line_of_exactly_64_kib` · unit
- refuses a line one byte over 64 kib — `dash_proto.rs::proto_001_refuses_a_line_one_byte_over_64_kib` · unit
- size is checked before parsing — `dash_proto.rs::proto_001_size_is_checked_before_parsing` · unit
- client messages round trip as single lines — `dash_proto.rs::proto_001_client_messages_round_trip_as_single_lines` · unit
- encodes hello on the wire as specified — `dash_proto.rs::proto_001_encodes_hello_on_the_wire_as_specified` · unit
- encodes answer rename ack and override as specified — `dash_proto.rs::proto_001_encodes_answer_rename_ack_and_override_as_specified` · unit
- version is 1 0 — `dash_proto.rs::proto_001_version_is_1_0` · unit
- an oversize line gets a protocol error and closes — `cli_control.rs::proto_001_an_oversize_line_gets_a_protocol_error_and_closes` · integration: real socket + gate
- an oversize line without a newline is refused too — `cli_control.rs::proto_001_an_oversize_line_without_a_newline_is_refused_too` · integration: real socket + gate
- a line of exactly 64 kib is accepted — `cli_control.rs::proto_001_a_line_of_exactly_64_kib_is_accepted` · integration: real socket + gate
- bad lines get a protocol error and close — `cli_control.rs::proto_001_bad_lines_get_a_protocol_error_and_close` · integration: real socket + gate
- a protocol error leaves other clients connected — `cli_control.rs::proto_001_a_protocol_error_leaves_other_clients_connected` · integration: real socket + gate
- messages split across writes are reassembled — `cli_control.rs::proto_001_messages_split_across_writes_are_reassembled` · integration: real socket + gate
- several messages in one write are all handled — `cli_control.rs::proto_001_several_messages_in_one_write_are_all_handled` · integration: real socket + gate

### DASH-PROTO-002 (7)

- a first message other than hello closes and records protocol — `cli_control.rs::proto_002_a_first_message_other_than_hello_closes_and_records_protocol` · integration: real socket + gate
- garbage before hello is protocol — `cli_control.rs::proto_002_garbage_before_hello_is_protocol` · integration: real socket + gate
- no hello within the timeout closes and records timeout — `cli_control.rs::proto_002_no_hello_within_the_timeout_closes_and_records_timeout` · integration: real socket + gate
- a partial hello still times out — `cli_control.rs::proto_002_a_partial_hello_still_times_out` · integration: real socket + gate
- a trickled hello cannot extend the timeout — `cli_control.rs::proto_002_a_trickled_hello_cannot_extend_the_timeout` · integration: real socket + gate
- hello timeout is 2s — `cli_control.rs::proto_002_hello_timeout_is_2s` · integration: real socket + gate
- a silent client does not block others — `cli_control.rs::proto_002_a_silent_client_does_not_block_others` · integration: real socket + gate

### DASH-PROTO-003 (3)

- another major version is refused naming both — `cli_control.rs::proto_003_another_major_version_is_refused_naming_both` · integration: real socket + gate
- another minor version is accepted — `cli_control.rs::proto_003_another_minor_version_is_accepted` · integration: real socket + gate
- version is checked before the token — `cli_control.rs::proto_003_version_is_checked_before_the_token` · integration: real socket + gate

### DASH-PROTO-004 (7)

- open prompts lists shown and queued oldest first — `gate_dash.rs::proto_004_open_prompts_lists_shown_and_queued_oldest_first` · integration: real gate
- welcome carries facts status prompts attention and feed — `cli_control.rs::proto_004_welcome_carries_facts_status_prompts_attention_and_feed` · integration: real socket + gate
- welcome of a quiet session — `cli_control.rs::proto_004_welcome_of_a_quiet_session` · integration: real socket + gate
- welcome reflects a rename — `cli_control.rs::proto_004_welcome_reflects_a_rename` · integration: real socket + gate
- nothing is sent before welcome — `cli_control.rs::proto_004_nothing_is_sent_before_welcome` · integration: real socket + gate
- an acknowledged burst is not in welcome — `cli_control.rs::proto_004_an_acknowledged_burst_is_not_in_welcome` · integration: real socket + gate
- a real client is recorded in the session log — `cli_dash_session.rs::sec_007_a_real_client_is_recorded_in_the_session_log` · e2e: real sessions/sandbox/pty

### DASH-PROTO-005 (21)

- server messages round trip as single lines — `dash_proto.rs::proto_005_server_messages_round_trip_as_single_lines` · unit
- welcome on the wire — `dash_proto.rs::proto_005_welcome_on_the_wire` · unit
- prompt close status renamed ended error on the wire — `dash_proto.rs::proto_005_prompt_close_status_renamed_ended_error_on_the_wire` · unit
- prompt open and feed on the wire — `dash_proto.rs::proto_005_prompt_open_and_feed_on_the_wire` · unit
- every via value encodes — `dash_proto.rs::proto_005_every_via_value_encodes` · unit
- parse server refuses client types and oversize — `dash_proto.rs::proto_005_parse_server_refuses_client_types_and_oversize` · unit
- strings with newlines stay on one line — `dash_proto.rs::proto_005_strings_with_newlines_stay_on_one_line` · unit
- open is sent at queue time not show time — `gate_dash.rs::proto_005_open_is_sent_at_queue_time_not_show_time` · integration: real gate
- ids are unique and increasing — `gate_dash.rs::proto_005_ids_are_unique_and_increasing` · integration: real gate
- the sink sees open and close without any dash — `gate_dash.rs::proto_005_the_sink_sees_open_and_close_without_any_dash` · integration: real gate
- auto denials open no prompt — `gate_dash.rs::proto_005_auto_denials_open_no_prompt` · integration: real gate
- prompt open and close reach every client — `cli_control.rs::proto_005_prompt_open_and_close_reach_every_client` · integration: real socket + gate
- feed entries are sent in order — `cli_control.rs::proto_005_feed_entries_are_sent_in_order` · integration: real socket + gate
- guard events are fed — `cli_control.rs::proto_005_guard_events_are_fed` · integration: real socket + gate
- status is sent on change only — `cli_control.rs::proto_005_status_is_sent_on_change_only` · integration: real socket + gate
- status returns to idle after the working window — `cli_control.rs::proto_005_status_returns_to_idle_after_the_working_window` · integration: real socket + gate
- model requests show thinking — `cli_control.rs::proto_005_model_requests_show_thinking` · integration: real socket + gate
- running commands show in the detail — `cli_control.rs::proto_005_running_commands_show_in_the_detail` · integration: real socket + gate
- guard items and flood put the session in attention — `cli_control.rs::proto_005_guard_items_and_flood_put_the_session_in_attention` · integration: real socket + gate
- ended is sent last and closes — `cli_control.rs::proto_005_ended_is_sent_last_and_closes` · integration: real socket + gate
- a client at session end gets ended and shutdown — `cli_dash_session.rs::sec_007_a_client_at_session_end_gets_ended_and_shutdown` · e2e: real sessions/sandbox/pty

### DASH-PROTO-006 (4)

- network prompt facts — `gate_dash.rs::proto_006_network_prompt_facts` · integration: real gate
- action prompt facts — `gate_dash.rs::proto_006_action_prompt_facts` · integration: real gate
- sanitized and capped like the overlay — `gate_dash.rs::proto_006_sanitized_and_capped_like_the_overlay` · integration: real gate
- remaining ms never exceeds the timeout and is positive — `gate_dash.rs::proto_006_remaining_ms_never_exceeds_the_timeout_and_is_positive` · integration: real gate

### DASH-REG-001 (12)

- creates the run dir 0700 and three entries — `dash_registry.rs::reg_001_creates_the_run_dir_0700_and_three_entries` · unit, real fs
- the socket is a socket with mode 0600 — `dash_registry.rs::reg_001_the_socket_is_a_socket_with_mode_0600` · unit, real fs
- the socket accepts connections — `dash_registry.rs::reg_001_the_socket_accepts_connections` · unit, real fs
- the lock is held while registered — `dash_registry.rs::reg_001_the_lock_is_held_while_registered` · unit, real fs
- the lock is close on exec — `dash_registry.rs::reg_001_the_lock_is_close_on_exec` · unit, real fs
- keeps an existing 0700 run dir and others entries — `dash_registry.rs::reg_001_keeps_an_existing_0700_run_dir_and_others_entries` · unit, real fs
- two sessions register side by side — `dash_registry.rs::reg_001_two_sessions_register_side_by_side` · unit, real fs
- refuses to register an id whose lock is held — `dash_registry.rs::reg_001_refuses_to_register_an_id_whose_lock_is_held` · unit, real fs
- records a fallback run dir in state run dir — `dash_registry.rs::reg_001_records_a_fallback_run_dir_in_state_run_dir` · unit, real fs
- the default run dir writes no run dir file — `dash_registry.rs::reg_001_the_default_run_dir_writes_no_run_dir_file` · unit, real fs
- a stale socket file with a free lock is replaced — `dash_registry.rs::reg_001_a_stale_socket_file_with_a_free_lock_is_replaced` · unit, real fs
- entries and facts — `cli_dash_session.rs::reg_001_004_entries_and_facts` · e2e: real sessions/sandbox/pty

### DASH-REG-002 (14)

- uses state run when the path fits — `dash_registry.rs::reg_002_uses_state_run_when_the_path_fits` · unit, real fs
- macos 103 bytes fits 104 does not — `dash_registry.rs::reg_002_macos_103_bytes_fits_104_does_not` · unit, real fs
- linux 107 bytes fits 108 does not — `dash_registry.rs::reg_002_linux_107_bytes_fits_108_does_not` · unit, real fs
- macos falls back to the darwin temp dir — `dash_registry.rs::reg_002_macos_falls_back_to_the_darwin_temp_dir` · unit, real fs
- linux falls back to xdg runtime when it is the users and 0700 — `dash_registry.rs::reg_002_linux_falls_back_to_xdg_runtime_when_it_is_the_users_and_0700` · unit, real fs
- refuses an xdg runtime dir that is not 0700 — `dash_registry.rs::reg_002_refuses_an_xdg_runtime_dir_that_is_not_0700` · unit, real fs
- refuses an xdg runtime dir owned by someone else — `dash_registry.rs::reg_002_refuses_an_xdg_runtime_dir_owned_by_someone_else` · unit, real fs
- refuses a missing or symlinked xdg runtime dir — `dash_registry.rs::reg_002_refuses_a_missing_or_symlinked_xdg_runtime_dir` · unit, real fs
- no fallback is too long — `dash_registry.rs::reg_002_no_fallback_is_too_long` · unit, real fs
- a fallback that is itself too long is too long — `dash_registry.rs::reg_002_a_fallback_that_is_itself_too_long_is_too_long` · unit, real fs
- choosing creates nothing — `dash_registry.rs::reg_002_choosing_creates_nothing` · unit, real fs
- sun path sizes — `dash_registry.rs::reg_002_sun_path_sizes` · unit, real fs
- the dash reads run dir or defaults to state run — `dash_registry.rs::reg_002_the_dash_reads_run_dir_or_defaults_to_state_run` · unit, real fs
- a long state path uses the fallback — `cli_dash_session.rs::reg_002_a_long_state_path_uses_the_fallback` · e2e: real sessions/sandbox/pty

### DASH-REG-003 (2)

- no control socket is one warning and the session runs — `cli_dash_session.rs::reg_003_no_control_socket_is_one_warning_and_the_session_runs` · e2e: real sessions/sandbox/pty
- linux long path without xdg runtime dir — `cli_dash_session.rs::reg_003_linux_long_path_without_xdg_runtime_dir` · e2e: real sessions/sandbox/pty

### DASH-REG-004 (5)

- the json holds exactly the facts — `dash_registry.rs::reg_004_the_json_holds_exactly_the_facts` · unit, real fs
- facts json round trips — `dash_registry.rs::reg_004_facts_json_round_trips` · unit, real fs
- never holds arguments — `dash_registry.rs::reg_004_never_holds_arguments` · unit, real fs
- rewrite replaces the json atomically and leaves no temp file — `dash_registry.rs::reg_004_rewrite_replaces_the_json_atomically_and_leaves_no_temp_file` · unit, real fs
- entries and facts — `cli_dash_session.rs::reg_001_004_entries_and_facts` · e2e: real sessions/sandbox/pty

### DASH-REG-005 (4)

- remove deletes the entries and releases the lock — `dash_registry.rs::reg_005_remove_deletes_the_entries_and_releases_the_lock` · unit, real fs
- remove leaves other sessions alone — `dash_registry.rs::reg_005_remove_leaves_other_sessions_alone` · unit, real fs
- entries go after the log is sealed — `cli_dash_session.rs::reg_005_entries_go_after_the_log_is_sealed` · e2e: real sessions/sandbox/pty
- an aborted session removes its entries too — `cli_dash_session.rs::reg_005_an_aborted_session_removes_its_entries_too` · e2e: real sessions/sandbox/pty

### DASH-REG-006 (10)

- sweeps entries whose lock is free — `dash_registry.rs::reg_006_sweeps_entries_whose_lock_is_free` · unit, real fs
- keeps live sessions even with a dead socket — `dash_registry.rs::reg_006_keeps_live_sessions_even_with_a_dead_socket` · unit, real fs
- a socket with no lock file is stale — `dash_registry.rs::reg_006_a_socket_with_no_lock_file_is_stale` · unit, real fs
- leaves the token and unrelated files — `dash_registry.rs::reg_006_leaves_the_token_and_unrelated_files` · unit, real fs
- sweeping twice removes nothing more — `dash_registry.rs::reg_006_sweeping_twice_removes_nothing_more` · unit, real fs
- a missing run dir sweeps nothing — `dash_registry.rs::reg_006_a_missing_run_dir_sweeps_nothing` · unit, real fs
- does not follow a symlinked entry — `dash_registry.rs::reg_006_does_not_follow_a_symlinked_entry` · unit, real fs
- listed names only sessions with a socket — `dash_registry.rs::listed_names_only_sessions_with_a_socket` · unit, real fs
- a starting session sweeps stale entries only — `cli_dash_session.rs::reg_006_a_starting_session_sweeps_stale_entries_only` · e2e: real sessions/sandbox/pty
- a starting dash sweeps stale entries — `cli_dash_session.rs::reg_006_a_starting_dash_sweeps_stale_entries` · e2e: real sessions/sandbox/pty

### DASH-SEC-001 (2)

- the run dir is sealed from every sandbox — `cli_dash_session.rs::sec_001_the_run_dir_is_sealed_from_every_sandbox` · e2e: real sessions/sandbox/pty
- the fallback run dir is sealed too — `cli_dash_session.rs::sec_001_the_fallback_run_dir_is_sealed_too` · e2e: real sessions/sandbox/pty

### DASH-SEC-002 (6)

- same uid unsandboxed is accepted — `dash_registry.rs::sec_002_same_uid_unsandboxed_is_accepted` · unit, real fs
- another uid is refused even unsandboxed — `dash_registry.rs::sec_002_another_uid_is_refused_even_unsandboxed` · unit, real fs
- the uid is checked before the sandbox — `dash_registry.rs::sec_002_the_uid_is_checked_before_the_sandbox` · unit, real fs
- another uid is refused before anything is read — `cli_control.rs::sec_002_another_uid_is_refused_before_anything_is_read` · integration: real socket + gate
- the real peer check accepts this unsandboxed process — `cli_control.rs::sec_002_the_real_peer_check_accepts_this_unsandboxed_process` · integration: real socket + gate
- the real peer check refuses another uid — `cli_control.rs::sec_002_the_real_peer_check_refuses_another_uid` · integration: real socket + gate

### DASH-SEC-003 (14)

- a sandboxed peer is refused — `dash_registry.rs::sec_003_a_sandboxed_peer_is_refused` · unit, real fs
- an unknown sandbox state is refused — `dash_registry.rs::sec_003_an_unknown_sandbox_state_is_refused` · unit, real fs
- linux plain process is not sandboxed — `dash_registry.rs::sec_003_linux_plain_process_is_not_sandboxed` · unit, real fs
- linux seccomp filter mode is sandboxed — `dash_registry.rs::sec_003_linux_seccomp_filter_mode_is_sandboxed` · unit, real fs
- linux no new privs is sandboxed — `dash_registry.rs::sec_003_linux_no_new_privs_is_sandboxed` · unit, real fs
- linux muzzle agents show both — `dash_registry.rs::sec_003_linux_muzzle_agents_show_both` · unit, real fs
- linux strict seccomp is not the filter mode — `dash_registry.rs::sec_003_linux_strict_seccomp_is_not_the_filter_mode` · unit, real fs
- linux one field is enough to decide — `dash_registry.rs::sec_003_linux_one_field_is_enough_to_decide` · unit, real fs
- linux neither field is unknown — `dash_registry.rs::sec_003_linux_neither_field_is_unknown` · unit, real fs
- linux spacing and lookalike fields — `dash_registry.rs::sec_003_linux_spacing_and_lookalike_fields` · unit, real fs
- a sandboxed peer gets an error and is closed — `cli_control.rs::sec_003_a_sandboxed_peer_gets_an_error_and_is_closed` · integration: real socket + gate
- a sandboxed peer never sees session facts — `cli_control.rs::sec_003_a_sandboxed_peer_never_sees_session_facts` · integration: real socket + gate
- a real sandboxed peer is refused — `cli_dash_session.rs::sec_003_a_real_sandboxed_peer_is_refused` · e2e: real sessions/sandbox/pty
- a sandboxed dash says so — `cli_dash_session.rs::sec_003_a_sandboxed_dash_says_so` · e2e: real sessions/sandbox/pty

### DASH-SEC-004 (8)

- verify accepts the exact token — `dash_registry.rs::sec_004_verify_accepts_the_exact_token` · unit, real fs
- verify refuses any single bit flip — `dash_registry.rs::sec_004_verify_refuses_any_single_bit_flip` · unit, real fs
- verify refuses wrong lengths as mismatch — `dash_registry.rs::sec_004_verify_refuses_wrong_lengths_as_mismatch` · unit, real fs
- verify reports a missing or malformed file — `dash_registry.rs::sec_004_verify_reports_a_missing_or_malformed_file` · unit, real fs
- a wrong token closes and records token — `cli_control.rs::sec_004_a_wrong_token_closes_and_records_token` · integration: real socket + gate
- a missing or short token file refuses everyone — `cli_control.rs::sec_004_a_missing_or_short_token_file_refuses_everyone` · integration: real socket + gate
- the token is read at each hello so deleting it revokes — `cli_control.rs::sec_004_the_token_is_read_at_each_hello_so_deleting_it_revokes` · integration: real socket + gate
- nothing is read or answered after a refusal — `cli_control.rs::sec_004_nothing_is_read_or_answered_after_a_refusal` · integration: real socket + gate

### DASH-SEC-005 (7)

- creates a 32 byte 0600 token and its run dir — `dash_registry.rs::sec_005_creates_a_32_byte_0600_token_and_its_run_dir` · unit, real fs
- reads an existing token without rewriting it — `dash_registry.rs::sec_005_reads_an_existing_token_without_rewriting_it` · unit, real fs
- a deleted token is replaced by a new random one — `dash_registry.rs::sec_005_a_deleted_token_is_replaced_by_a_new_random_one` · unit, real fs
- a token that becomes complete is read after waiting — `dash_registry.rs::sec_005_a_token_that_becomes_complete_is_read_after_waiting` · unit, real fs
- a token that stays short fails after one second — `dash_registry.rs::sec_005_a_token_that_stays_short_fails_after_one_second` · unit, real fs
- concurrent dashes agree on one token — `dash_registry.rs::sec_005_concurrent_dashes_agree_on_one_token` · unit, real fs
- refuses a symlink at the token path — `dash_registry.rs::sec_005_refuses_a_symlink_at_the_token_path` · unit, real fs

### DASH-SEC-006 (1)

- no token or socket paths reach the agent — `cli_dash_session.rs::sec_006_no_token_or_socket_paths_reach_the_agent` · e2e: real sessions/sandbox/pty

### DASH-SEC-007 (4)

- connected and disconnected closed — `cli_control.rs::sec_007_connected_and_disconnected_closed` · integration: real socket + gate
- refused clients are never connected or disconnected — `cli_control.rs::sec_007_refused_clients_are_never_connected_or_disconnected` · integration: real socket + gate
- a real client is recorded in the session log — `cli_dash_session.rs::sec_007_a_real_client_is_recorded_in_the_session_log` · e2e: real sessions/sandbox/pty
- a client at session end gets ended and shutdown — `cli_dash_session.rs::sec_007_a_client_at_session_end_gets_ended_and_shutdown` · e2e: real sessions/sandbox/pty

### DASH-STAT-001 (15)

- a new session is idle — `dash_status.rs::stat_001_a_new_session_is_idle` · unit
- a request makes it working for ten seconds — `dash_status.rs::stat_001_a_request_makes_it_working_for_ten_seconds` · unit
- a later request extends working — `dash_status.rs::stat_001_a_later_request_extends_working` · unit
- cpu above two percent is working — `dash_status.rs::stat_001_cpu_above_two_percent_is_working` · unit
- cpu at or below two percent is idle — `dash_status.rs::stat_001_cpu_at_or_below_two_percent_is_idle` · unit
- cpu is averaged over the last ten seconds only — `dash_status.rs::stat_001_cpu_is_averaged_over_the_last_ten_seconds_only` · unit
- a single cpu sample is not a rate — `dash_status.rs::stat_001_a_single_cpu_sample_is_not_a_rate` · unit
- an open prompt is attention even while working — `dash_status.rs::stat_001_an_open_prompt_is_attention_even_while_working` · unit
- every open prompt is an item oldest first — `dash_status.rs::stat_001_every_open_prompt_is_an_item_oldest_first` · unit
- an unresolved guard item is attention — `dash_status.rs::stat_001_an_unresolved_guard_item_is_attention` · unit
- an active flood guard is attention — `dash_status.rs::stat_001_an_active_flood_guard_is_attention` · unit
- items keep the order they arose in — `dash_status.rs::stat_001_items_keep_the_order_they_arose_in` · unit
- cpu use makes the session working — `cli_control.rs::stat_001_cpu_use_makes_the_session_working` · integration: real socket + gate
- a little cpu keeps it idle — `cli_control.rs::stat_001_a_little_cpu_keeps_it_idle` · integration: real socket + gate
- a busy agent shows as working from its cpu — `cli_dash_session.rs::stat_004_a_busy_agent_shows_as_working_from_its_cpu` · e2e: real sessions/sandbox/pty

### DASH-STAT-002 (7)

- a model request in flight is working however long it takes — `dash_status.rs::stat_002_a_model_request_in_flight_is_working_however_long_it_takes` · unit
- after the response ends it counts as a request — `dash_status.rs::stat_002_after_the_response_ends_it_counts_as_a_request` · unit
- overlapping model requests end independently — `dash_status.rs::stat_002_overlapping_model_requests_end_independently` · unit
- an unknown end is ignored — `dash_status.rs::stat_002_an_unknown_end_is_ignored` · unit
- model hosts come from the preset — `cli_control.rs::stat_002_model_hosts_come_from_the_preset` · integration: real socket + gate
- only intercepted requests to model hosts are model requests — `cli_control.rs::stat_002_only_intercepted_requests_to_model_hosts_are_model_requests` · integration: real socket + gate
- a model request stays in flight until it ends — `cli_control.rs::stat_002_a_model_request_stays_in_flight_until_it_ends` · integration: real socket + gate

### DASH-STAT-003 (8)

- shows the newest command started after the last model request — `dash_status.rs::stat_003_shows_the_newest_command_started_after_the_last_model_request` · unit
- ignores processes older than the last model request — `dash_status.rs::stat_003_ignores_processes_older_than_the_last_model_request` · unit
- falls back to the next newest when one exits — `dash_status.rs::stat_003_falls_back_to_the_next_newest_when_one_exits` · unit
- thinking wins over a running command — `dash_status.rs::stat_003_thinking_wins_over_a_running_command` · unit
- a new model request hides commands started before it — `dash_status.rs::stat_003_a_new_model_request_hides_commands_started_before_it` · unit
- without any model request every descendant counts — `dash_status.rs::stat_003_without_any_model_request_every_descendant_counts` · unit
- sanitizes and caps the process name — `dash_status.rs::stat_003_sanitizes_and_caps_the_process_name` · unit
- age format — `dash_status.rs::stat_003_age_format` · unit

### DASH-STAT-004 (2)

- cpu is sampled once a second only while a client is connected — `cli_control.rs::stat_004_cpu_is_sampled_once_a_second_only_while_a_client_is_connected` · integration: real socket + gate
- a busy agent shows as working from its cpu — `cli_dash_session.rs::stat_004_a_busy_agent_shows_as_working_from_its_cpu` · e2e: real sessions/sandbox/pty

### DASH-STAT-005 (12)

- three denials of one host within a minute is a burst — `dash_status.rs::stat_005_three_denials_of_one_host_within_a_minute_is_a_burst` · unit
- two denials are not a burst — `dash_status.rs::stat_005_two_denials_are_not_a_burst` · unit
- denials spread over more than a minute are not a burst — `dash_status.rs::stat_005_denials_spread_over_more_than_a_minute_are_not_a_burst` · unit
- different keys do not add up — `dash_status.rs::stat_005_different_keys_do_not_add_up` · unit
- rule bursts are keyed by rule — `dash_status.rs::stat_005_rule_bursts_are_keyed_by_rule` · unit
- a burst stays until acknowledged — `dash_status.rs::stat_005_a_burst_stays_until_acknowledged` · unit
- after an ack only later denials count — `dash_status.rs::stat_005_after_an_ack_only_later_denials_count` · unit
- a second burst of one key is one item — `dash_status.rs::stat_005_a_second_burst_of_one_key_is_one_item` · unit
- acking an unknown item changes nothing — `dash_status.rs::stat_005_acking_an_unknown_item_changes_nothing` · unit
- constants — `dash_status.rs::stat_005_constants` · unit
- bursts and acks over the socket — `cli_control.rs::stat_005_bursts_and_acks_over_the_socket` · integration: real socket + gate
- acking a prompt or guard item does not clear it — `cli_control.rs::stat_005_acking_a_prompt_or_guard_item_does_not_clear_it` · integration: real socket + gate

### DASH-UI-001 (2)

- dash inside a session refuses — `cli_dash_session.rs::ui_001_dash_inside_a_session_refuses` · e2e: real sessions/sandbox/pty
- the refusal is one line — `cli_dash_session.rs::ui_001_the_refusal_is_one_line` · e2e: real sessions/sandbox/pty

### DASH-UI-002 (2)

- rescan every 2s — `cli_dash_app.rs::ui_002_rescan_every_2s` · unit: dash app
- a new session appears within 2s and ends dimmed — `cli_dash_session.rs::ui_002_a_new_session_appears_within_2s_and_ends_dimmed` · e2e: real sessions/sandbox/pty

### DASH-UI-003 (1)

- backoff doubles from 100ms to 5s — `cli_dash_app.rs::ui_003_backoff_doubles_from_100ms_to_5s` · unit: dash app

### DASH-UI-004 (9)

- sections in order attention working idle ended — `cli_dash_app.rs::ui_004_sections_in_order_attention_working_idle_ended` · unit: dash app
- within a section oldest entry first — `cli_dash_app.rs::ui_004_within_a_section_oldest_entry_first` · unit: dash app
- entry time is when it entered not when it started — `cli_dash_app.rs::ui_004_entry_time_is_when_it_entered_not_when_it_started` · unit: dash app
- a status with the same section keeps the entry time — `cli_dash_app.rs::ui_004_a_status_with_the_same_section_keeps_the_entry_time` · unit: dash app
- ended rows carry exit and counts until dismissed — `cli_dash_app.rs::ui_004_ended_rows_carry_exit_and_counts_until_dismissed` · unit: dash app
- ended rows are drawn dimmed — `cli_dash_app.rs::ui_004_ended_rows_are_drawn_dimmed` · unit: dash app
- a live session that reconnects keeps its place — `cli_dash_app.rs::ui_004_a_live_session_that_reconnects_keeps_its_place` · unit: dash app
- a session that vanished without ended is removed — `cli_dash_app.rs::ui_004_a_session_that_vanished_without_ended_is_removed` · unit: dash app
- a new session appears within 2s and ends dimmed — `cli_dash_session.rs::ui_002_a_new_session_appears_within_2s_and_ends_dimmed` · e2e: real sessions/sandbox/pty

### DASH-UI-005 (8)

- row fields — `cli_dash_app.rs::ui_005_row_fields` · unit: dash app
- section headers are drawn — `cli_dash_app.rs::ui_005_section_headers_are_drawn` · unit: dash app
- the selected sessions prompts are shown in full — `cli_dash_app.rs::ui_005_the_selected_sessions_prompts_are_shown_in_full` · unit: dash app
- unselected sessions prompts are not expanded — `cli_dash_app.rs::ui_005_unselected_sessions_prompts_are_not_expanded` · unit: dash app
- the last 50 feed entries of the selected session — `cli_dash_app.rs::ui_005_the_last_50_feed_entries_of_the_selected_session` · unit: dash app
- lines fit the screen — `cli_dash_app.rs::ui_005_lines_fit_the_screen` · unit: dash app
- renamed and status messages update the row — `cli_dash_app.rs::ui_005_renamed_and_status_messages_update_the_row` · unit: dash app
- prompt close removes the prompt — `cli_dash_app.rs::ui_005_prompt_close_removes_the_prompt` · unit: dash app

### DASH-UI-006 (14)

- keys send their choice after the guard — `cli_dash_app.rs::ui_006_keys_send_their_choice_after_the_guard` · unit: dash app
- guard is 400ms — `cli_dash_app.rs::ui_006_guard_is_400ms` · unit: dash app
- a then enter allowlists a network prompt — `cli_dash_app.rs::ui_006_a_then_enter_allowlists_a_network_prompt` · unit: dash app
- a then any other key cancels — `cli_dash_app.rs::ui_006_a_then_any_other_key_cancels` · unit: dash app
- a does nothing for an action prompt — `cli_dash_app.rs::ui_006_a_does_nothing_for_an_action_prompt` · unit: dash app
- a inside the guard is ignored — `cli_dash_app.rs::ui_006_a_inside_the_guard_is_ignored` · unit: dash app
- switching prompts restarts the guard — `cli_dash_app.rs::ui_006_switching_prompts_restarts_the_guard` · unit: dash app
- switching sessions restarts the guard — `cli_dash_app.rs::ui_006_switching_sessions_restarts_the_guard` · unit: dash app
- a prompt that takes the selected slot gets its own guard — `cli_dash_app.rs::ui_006_a_prompt_that_takes_the_selected_slot_gets_its_own_guard` · unit: dash app
- a new prompt arriving does not steal the selection — `cli_dash_app.rs::ui_006_a_new_prompt_arriving_does_not_steal_the_selection` · unit: dash app
- the first prompt arriving in a selected session starts its guard then — `cli_dash_app.rs::ui_006_the_first_prompt_arriving_in_a_selected_session_starts_its_guard_then` · unit: dash app
- help and rename screens hide the prompt so keys do nothing — `cli_dash_app.rs::ui_006_help_and_rename_screens_hide_the_prompt_so_keys_do_nothing` · unit: dash app
- no prompt no answer — `cli_dash_app.rs::ui_006_no_prompt_no_answer` · unit: dash app
- no sessions no crash — `cli_dash_app.rs::ui_006_no_sessions_no_crash` · unit: dash app

### DASH-UI-007 (14)

- arrows and jk move the selection in display order — `cli_dash_app.rs::ui_007_arrows_and_jk_move_the_selection_in_display_order` · unit: dash app
- the selection follows its session when rows reorder — `cli_dash_app.rs::ui_007_the_selection_follows_its_session_when_rows_reorder` · unit: dash app
- tab cycles the selected sessions prompts — `cli_dash_app.rs::ui_007_tab_cycles_the_selected_sessions_prompts` · unit: dash app
- r renames the selected session — `cli_dash_app.rs::ui_007_r_renames_the_selected_session` · unit: dash app
- rename starts from the current name and esc cancels — `cli_dash_app.rs::ui_007_rename_starts_from_the_current_name_and_esc_cancels` · unit: dash app
- e edits the description — `cli_dash_app.rs::ui_007_e_edits_the_description` · unit: dash app
- x acknowledges a burst — `cli_dash_app.rs::ui_007_x_acknowledges_a_burst` · unit: dash app
- x hides a guard item in this dash only — `cli_dash_app.rs::ui_007_x_hides_a_guard_item_in_this_dash_only` · unit: dash app
- x does not dismiss prompts or floods — `cli_dash_app.rs::ui_007_x_does_not_dismiss_prompts_or_floods` · unit: dash app
- shift f overrides an active flood after the guard — `cli_dash_app.rs::ui_007_shift_f_overrides_an_active_flood_after_the_guard` · unit: dash app
- f without a flood and lowercase f do nothing — `cli_dash_app.rs::ui_007_f_without_a_flood_and_lowercase_f_do_nothing` · unit: dash app
- help screen — `cli_dash_app.rs::ui_007_help_screen` · unit: dash app
- q quits at once without prompts — `cli_dash_app.rs::ui_007_q_quits_at_once_without_prompts` · unit: dash app
- q with prompts open asks first — `cli_dash_app.rs::ui_007_q_with_prompts_open_asks_first` · unit: dash app

### DASH-UI-008 (4)

- guard enters and restores the screen — `cli_dash_app.rs::ui_008_guard_enters_and_restores_the_screen` · unit: dash app
- guard restores on panic — `cli_dash_app.rs::ui_008_guard_restores_on_panic` · unit: dash app
- a new session appears within 2s and ends dimmed — `cli_dash_session.rs::ui_002_a_new_session_appears_within_2s_and_ends_dimmed` · e2e: real sessions/sandbox/pty
- signals restore the terminal — `cli_dash_session.rs::ui_008_signals_restore_the_terminal` · e2e: real sessions/sandbox/pty

### DASH-UI-009 (2)

- every session string is escaped — `cli_dash_app.rs::ui_009_every_session_string_is_escaped` · unit: dash app
- renamed and status strings are escaped too — `cli_dash_app.rs::ui_009_renamed_and_status_strings_are_escaped_too` · unit: dash app

### AUD-ANCHOR-002 (5)

- index entry carries the final name and description — `aud_writer.rs::index_entry_carries_the_final_name_and_description` · existing file, new/changed case
- index entry of an aborted session carries its name — `aud_writer.rs::index_entry_of_an_aborted_session_carries_its_name` · existing file, new/changed case
- index entry name set just before the seal is kept — `aud_writer.rs::index_entry_name_set_just_before_the_seal_is_kept` · existing file, new/changed case
- index entries written before names existed still read — `aud_writer.rs::index_entries_written_before_names_existed_still_read` · existing file, new/changed case
- index entry round trips escaped names — `aud_writer.rs::index_entry_round_trips_escaped_names` · existing file, new/changed case

### AUD-EVT-008 (1)

- schema defines all record types — `aud_records_events_scrub.rs::schema_defines_all_record_types` · existing file, new/changed case

### CLI-CMD-001 (2)

- dash is a command — `cli_dash_app.rs::cmd_001_dash_is_a_command` · unit: dash app
- commands — `cli_unit.rs::cmd_001_commands` · existing file, new/changed case

### CLI-CMD-006 (1)

- no env configuration — `cli_unit.rs::cmd_006_no_env_configuration` · existing file, new/changed case

### GATE-CH-006 (8)

- with a dash the deadline is the dash timeout — `gate_dash.rs::pr_006_with_a_dash_the_deadline_is_the_dash_timeout` · integration: real gate
- without a dash the gating timeout applies — `gate_dash.rs::pr_006_without_a_dash_the_gating_timeout_applies` · integration: real gate
- the overlay counts down to the dash deadline — `gate_dash.rs::pr_006_the_overlay_counts_down_to_the_dash_deadline` · integration: real gate
- remaining ms counts from queue time — `gate_dash.rs::pr_006_remaining_ms_counts_from_queue_time` · integration: real gate
- a queued prompt does not get a fresh deadline when shown — `gate_dash.rs::pr_006_a_queued_prompt_does_not_get_a_fresh_deadline_when_shown` · integration: real gate
- a dash connecting later does not change the deadline — `gate_dash.rs::pr_006_a_dash_connecting_later_does_not_change_the_deadline` · integration: real gate
- a prompt queued after the dash connects uses the dash timeout — `gate_dash.rs::pr_006_a_prompt_queued_after_the_dash_connects_uses_the_dash_timeout` · integration: real gate
- default dash timeout is 300s — `gate_dash.rs::pr_006_default_dash_timeout_is_300s` · integration: real gate

### GATE-Q-006 (4)

- with a dash suspension keeps the deadline — `gate_dash.rs::pr_008_with_a_dash_suspension_keeps_the_deadline` · integration: real gate
- with a dash the deadline passes while suspended — `gate_dash.rs::pr_008_with_a_dash_the_deadline_passes_while_suspended` · integration: real gate
- a dash can answer while the session is suspended — `gate_dash.rs::pr_008_a_dash_can_answer_while_the_session_is_suspended` · integration: real gate
- without a dash resume still gives a fresh timeout — `gate_dash.rs::pr_008_without_a_dash_resume_still_gives_a_fresh_timeout` · integration: real gate

### GATE-Q-008 (3)

- prompts answered only from the dash count for the flood guard — `gate_dash.rs::pr_012_prompts_answered_only_from_the_dash_count_for_the_flood_guard` · integration: real gate
- interactive prompts the terminal never showed count — `gate_dash.rs::pr_012_interactive_prompts_the_terminal_never_showed_count` · integration: real gate
- without a dash unshown prompts do not count — `gate_dash.rs::pr_012_without_a_dash_unshown_prompts_do_not_count` · integration: real gate

### GATE-Q-011 (6)

- non interactive without a dash denies at once — `gate_dash.rs::pr_005_non_interactive_without_a_dash_denies_at_once` · integration: real gate
- non interactive with a dash waits for the answer — `gate_dash.rs::pr_005_non_interactive_with_a_dash_waits_for_the_answer` · integration: real gate
- non interactive actions also wait — `gate_dash.rs::pr_005_non_interactive_actions_also_wait` · integration: real gate
- after the dash leaves new requests are denied at once — `gate_dash.rs::pr_005_after_the_dash_leaves_new_requests_are_denied_at_once` · integration: real gate
- queued non interactive prompts are answered in any order — `gate_dash.rs::pr_005_queued_non_interactive_prompts_are_answered_in_any_order` · integration: real gate
- without a dash it is denied at once — `cli_dash_session.rs::pr_005_without_a_dash_it_is_denied_at_once` · e2e: real sessions/sandbox/pty

### POL-FILE-008 (2)

- dash prompt timeout is user only — `pol_syntax.rs::dash_prompt_timeout_is_user_only` · existing file, new/changed case
- dash prompt timeout resolves from the user layer — `pol_resolve.rs::dash_prompt_timeout_resolves_from_the_user_layer` · existing file, new/changed case

### POL-FILE-009 (3)

- dash prompt timeout range is 10 to 3600 — `pol_syntax.rs::dash_prompt_timeout_range_is_10_to_3600` · existing file, new/changed case
- dash table has no other keys — `pol_syntax.rs::dash_table_has_no_other_keys` · existing file, new/changed case
- dash and gating timeouts are independent — `pol_syntax.rs::dash_and_gating_timeouts_are_independent` · existing file, new/changed case

### POL-MERGE-007 (1)

- policy hash covers the dash timeout — `pol_resolve.rs::policy_hash_covers_the_dash_timeout` · existing file, new/changed case
## Test corrections made while writing the code (Phase 6)

Each was a bug in the test, not a change of intent:

- `gate_dash.rs` pr_009 (cancelled): uses a non-interactive gate, since a shown prompt can't be cancelled (GATE-Q-003).
- `gate_dash.rs` pr_007 (interactive, queued): the shown prompt is denied at once (timeout) when the dash leaves; the queued one is then timed from its own show.
- `cli_control.rs`: `ends_within` ignores `EINVAL` from `set_read_timeout` (macOS, peer already closed); evt_001's slow-client test paces its publishing and allows 5 s; the stuck-client test uses 10 prompts, below the flood guard; evt_001 uses a 64-message queue and paces 1 ms per 4 messages, so a reader starved by a loaded Linux VM still keeps up.
- `cli_dash_session.rs`: the real binary takes home from the password database, not `$HOME`, so the pty and `muzzle sessions` runs pass the world's dirs through `XDG_*_HOME` (before this, they read the developer's real state dir); the pty is no longer the dash's controlling terminal (on macOS a session leader's exit revokes it, so termios after exit read as zeros; in real use the shell leads the session); ui_008 compares with a pty's cooked default (the dash can take the terminal before the test reads it).
- `cli_session.rs` run_009 (not a dash test): ignores power assertions of muzzle sessions already running on the machine.
- `journeys/50-dash.toml`: the config dir is created with `umask 077` (a group-writable `~/.config/muzzle` fails the integrity check, so the session aborted); no `sh` step runs while the dash is up (the runner ends the terminal's program before an `sh` step).

### DASH-UI-010 (7) and the UI-004/005 amendments (2), added 2026-12-25 after the demo

- a prompt in another session takes an empty selection; 'o' 100 ms after the move sends nothing, at 400 ms answers that prompt — `cli_dash_app.rs::ui_010_a_prompt_in_another_session_takes_an_empty_selection`
- a selected session with its own prompt keeps the selection; 'o' answers its prompt — `ui_010_the_selection_stays_on_a_session_with_its_own_prompt`
- of two askers, the first keeps the selection — `ui_010_the_first_asker_keeps_the_selection_when_a_second_asks`
- no move in Rename, Describe, Help or ConfirmQuit, and the mode is untouched — `ui_010_no_move_while_typing_a_name_or_description_or_confirming`
- an ended selected session gives way — `ui_010_an_ended_selected_session_gives_way`
- a session connecting (`welcome`) with prompts takes an empty selection, guard from the move — `ui_010_a_session_connecting_with_prompts_takes_an_empty_selection`
- after the moved-to prompt closes, the selection stays — `ui_010_the_selected_session_answering_its_last_prompt_does_not_jump_back`
- Idle rows show no detail; back in Working it shows — `ui_005_idle_rows_show_no_status_detail`
- "1 prompt", "2 prompts", "0 prompts" — `ui_004_summary_counts_are_singular_for_one`

### CI hardening (2026-12-25)

- End-to-end sessions live on `await <file>` (probe) released by the test (`Hold`), not `sleep N`; `curl_script` waits for `go`, released once the client has its welcome.
- `eventually` replaces sleep-then-check for the session log and the dimmed ended row.
- Waits for things that must happen and lateness past a specified deadline scale with MUZZLE_PERF_RELAX; earliness bounds stay exact.
- `stat_001` CPU tests grow CPU at an exact rate against elapsed wall time.
- New: `dash_registry.rs::reg_001_registration_leaves_exactly_the_three_entries`, `reg_001_a_visible_socket_always_accepts` (300 registrations with a watcher connecting the instant the socket appears; red before the fix), `reg_006_facts_and_a_free_lock_without_a_socket_are_swept`, `reg_006_a_free_lock_alone_is_swept`, `reg_006_a_live_sessions_entries_and_temporary_files_are_kept`, `reg_006_an_orphan_temporary_file_goes_only_once_older_than_60s`.
