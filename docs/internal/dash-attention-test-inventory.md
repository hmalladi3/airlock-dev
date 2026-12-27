# Test inventory: dash attention reasons (Phase 5)

Specs: DASH-STAT-006, DASH-STAT-007, DASH-UI-011, DASH-UI-012, DASH-UI-013; amended DASH-PROTO-005, DASH-UI-005, DASH-UI-007, DASH-PR-013. LLD `dash.md` § Attention.

Files: `crates/sandbox-core/tests/dash_status.rs` (tracker), `crates/sandbox-core/tests/dash_proto.rs` (wire), `crates/muzzle/tests/cli_control.rs` (control server and DashLink over a real socket), `crates/muzzle/tests/cli_dash_app.rs` module `attention_reasons` (dash model and screen), `crates/muzzle/tests/cli_dash_session.rs` (real sessions), `journeys/50-dash.toml` (VM journeys).

## DASH-STAT-006: what each item says

| Case | Expected | Test |
|---|---|---|
| Prompts 2 and 9 open | both items read `prompt waiting` | `stat_006_a_prompt_says_prompt_waiting` |
| Welcome with an open prompt (real control server) | its item reads `prompt waiting` | `proto_004_welcome_carries_facts_status_prompts_attention_and_feed` |
| 3, 4 and 52 denials of one host | `3 denials of example.org`, then `4 …`, then `52 …` | `stat_006_a_network_burst_counts_its_denials` |
| 3 within a minute, then denials 10 min and 1 h later | `5 denials of x.example` (counted since raised, not windowed) | `stat_006_the_count_keeps_going_past_the_window` |
| 2 old denials out of the window, then 3 close together | `3 denials …` (the old 2 don't count) | `stat_006_denials_before_the_burst_outside_the_window_dont_count` |
| 4 action denials by one rule | `4 denials by rule git-push-force` | `stat_006_an_action_burst_names_its_rule` |
| Other host and a rule with the host's name after a burst | the burst stays `3 denials of a.example` | `stat_006_other_keys_dont_change_a_bursts_count` |
| 52 denials, ack, then 3 more | `3 denials …` (restarts) | `stat_006_after_an_ack_the_count_starts_again` |
| The count grows after a later item | ID and position unchanged (`burst:…` still before `flood`) | `stat_006_a_growing_count_keeps_the_items_id_and_place` |
| Host holding ESC, OSC, BEL, RLO | no raw control or bidi in the text; starts `3 denials of evil` | `stat_006_security_burst_reasons_are_escaped_and_capped` |
| A 500-character rule id | text exactly 200 characters, starts `3 denials by rule rrr` | same |
| Flood guard on; degraded log | `flood guard denying prompts`; `audit log failing` | `stat_006_flood_and_degraded_say_so` |
| Guard items given reasons | ids `guard:1`, `guard:2`, texts exactly as given | `stat_006_guard_items_carry_the_reason_given` |
| Guard reason with ESC and 400 characters | no ESC; exactly 200 characters | `stat_006_security_guard_reasons_are_escaped_and_capped` |
| Reasons of exactly 200 characters, 201, and 199 plus ESC | unchanged; 200 without the 201st; at most 200, no ESC | `stat_006_the_200_character_cap_at_its_boundary` |
| Quarantine inside the project (with or without a trailing slash on the project) | `quarantined: .git/hooks/pre-commit` | `stat_006_guard_reason_quarantine_is_project_relative` |
| Revert with one key; two keys; no keys | `git config reverted: core.hookspath in .git/config`; `… core.hookspath, core.fsmonitor in .git/config`; `git config reverted: .git/config` (choice) | `stat_006_guard_reason_revert_names_its_keys` |
| Shared git dir outside the project; sibling `shop2`; the project path itself | absolute paths, as recorded | `stat_006_guard_reason_outside_the_project_is_absolute` |
| Path with `..` | absolute, as recorded (not taken as inside) | `stat_006_guard_reason_dotdot_isnt_taken_as_inside` |
| Project `/`; a path with `/./`; the project with a trailing slash as the path; empty path; empty revert path; kind `review` | `quarantined: a/.git/hooks/x`; absolute as recorded; absolute; `quarantined: (path not recorded)`; `git config reverted: core.pager in (path not recorded)`; `guarded: .git/x` (choices) | `stat_006_guard_reason_path_edges` |
| Unknown kind | `guarded: .git/x` (choice) | `stat_006_guard_reason_unknown_kind_says_quarantined_only_for_quarantine` |
| Socket: 3, then 4, then 5 denials | statuses `3 …`, `4 …`, `5 …` (one per change); a new client's welcome shows `5 …` | `stat_006_each_further_denial_sends_the_new_count` |
| Socket: guard item handed to the control | the item and text reach the client exactly | `stat_006_guard_reasons_reach_the_dash` |
| Socket: the flood guard starts | item `flood` with `flood guard denying prompts` | `pr_011_flood_override_over_the_socket` |
| Socket: 600 denials in a row with a client reading | it sees `600 denials of storm.example`; never disconnected as `slow` | `stat_006_a_denial_storm_counts_every_one_and_keeps_the_client` |
| DashLink: a revert event with `config_file` and two keys, project `/P` | `guard:1` = `git config reverted: core.hookspath, core.fsmonitor in .git/config` | `stat_006_dashlink_names_a_revert_by_its_keys_and_file` |
| DashLink: a quarantine event after it | `guard:2` = `quarantined: .git/hooks/pre-commit` | same |
| DashLink: a review event | a feed entry, no `guard:3` | same |
| DashLink: non-UTF-8 hook path and config file (`{"b64": …}`) | `quarantined: .git/hooks/pre\u{fffd}commit`; `git config reverted: core.pager in .git/con\u{fffd}ig` (never empty) | `stat_006_dashlink_a_non_utf8_path_is_named_not_dropped` |
| Real session: 5 curls to an unknown host | the burst is raised (set-up check), not already at 5; then `5 denials of burst-e2e.example`, one item, activity sent; a later dash's welcome shows the same | `stat_006_a_real_burst_counts_each_denial` |
| Real session: the agent plants a hook and sets `core.hooksPath` | items `quarantined: .git/hooks/pre-commit` and `git config reverted: core.hookspath in .git/config` | `stat_006_real_guard_items_say_what_happened` |

## DASH-STAT-007: activity

| Case | Expected | Test |
|---|---|---|
| Nothing going on | `Idle` | `stat_007_activity_is_idle_with_nothing_going_on` |
| Burst, flood, prompt, guard and degraded all on, no requests | section Attention, activity Idle | `stat_007_activity_follows_the_working_signals_whatever_the_items` |
| A request at 10 ms | Working at 10 and 10 009 ms; Idle at 10 011 ms | same |
| A model request in flight for 15 min | Working | same |
| Over 2 % CPU | Working while the section stays Attention | same |
| Same signals with and without an item, at 0 … 40 000 ms, boundaries included | activity with = section without; never Attention | `stat_007_activity_matches_the_section_without_items` |
| Degraded with a model request in flight | detail `thinking` (not `audit log failing`), item `audit log failing`, activity Working | `pr_013_a_degraded_log_is_attention_with_its_detail` |
| Wire: `working`, `idle` | `Some(Working)`, `Some(Idle)` | `stat_007_activity_on_the_wire_parses_and_is_optional` |
| Wire: key absent; `null` | `None` | same |
| Wire: `attention`, `busy`, `""`, `1`, `["idle"]` | protocol error (choice) | same |
| Wire: welcome with `idle`; key absent; `attention` | `Some(Idle)`; `None`; error | same |
| Encoder: status or welcome holding `Some(Attention)` | key left out | `stat_007_an_encoder_never_sends_attention_as_activity`, `stat_007_welcome_without_activity_leaves_the_key_out` |
| Encoder: welcome with `None` | key left out; round trip equal | `stat_007_welcome_without_activity_leaves_the_key_out` |
| Exact wire: welcome; working, idle and no-activity statuses | `"activity": "working"` / `"idle"`; no key | `proto_005_welcome_on_the_wire`, `proto_005_prompt_close_status_renamed_ended_error_on_the_wire` |
| Every server message round trip (10, the no-activity status included) | equal after encode and parse, one line each | `proto_005_server_messages_round_trip_as_single_lines` |
| Socket: quiet session welcome | `(Idle, "", Some(Idle), [])` | `stat_007_welcome_and_status_carry_the_activity` |
| Socket: burst, then a request | `(Attention, Some(Idle))`, then `(Attention, Some(Working))`; a new welcome matches | same |
| Socket: guard item, a request, then 10 s with no event | a status with `(Attention, Some(Idle))`, 8–12 s later | `stat_007_an_activity_change_alone_sends_a_status` |
| Socket: request statuses; model thinking; window expiry; ack to idle | the old expectations with `activity` matching the section | `proto_005_status_is_sent_on_change_only`, `proto_005_model_requests_show_thinking`, `proto_005_status_returns_to_idle_after_the_working_window`, `stat_005_bursts_and_acks_over_the_socket` |
| Socket: degraded session welcome | detail `""`, activity Idle, item `degraded` / `audit log failing` | `pr_013_a_degraded_session_accepts_clients_but_refuses_answers` |

## DASH-PROTO-005: when status is sent

| Case | Expected | Test |
|---|---|---|
| Each count change | one status per denial after the 3rd | `stat_006_each_further_denial_sends_the_new_count` |
| Activity alone changes under attention | a status | `stat_007_an_activity_change_alone_sends_a_status` |
| Nothing changes for 2.5 s under attention | no message | `proto_005_status_stays_quiet_under_attention` |

## DASH-UI-011: the row

| Case | Expected | Test |
|---|---|---|
| One burst, no detail | `52 denials of example.org` | `ui_011_the_row_shows_the_reason` |
| A burst while running a command; degraded while thinking | `52 denials of example.org · running: cargo test (2m10s)`; `audit log failing · thinking` | `ui_011_the_reason_then_the_activity` |
| Three items while thinking; two items with no detail | `… (+2) · thinking`; `… (+1)` | `ui_011_more_items_are_counted` |
| An older burst, then a prompt | `prompt waiting (+1)` | `ui_011_a_new_prompt_leads_over_an_older_burst` |
| Guard, burst, flood; flood, degraded; guard, burst; two bursts | the flood leads; degraded leads; the burst leads; the first burst leads | `ui_011_the_lead_follows_the_kind_order` |
| A new count arrives | the row shows it | `ui_011_a_new_count_updates_the_row` |
| Working and Idle rows | their detail; none on Idle | `ui_011_working_and_idle_rows_are_unchanged` |
| An ended session that had an item | section Ended, no reason | `ui_011_an_ended_row_shows_no_reason` |
| Widths 60, 80, 100 | at most the width; whole text at 100; at 80 the reason stays and the activity is cut | `ui_011_the_row_is_cut_at_its_end_reason_first` |
| Every width from 40 to 140 | at most the width; the shown part is a prefix of the whole text; the reason shows at more than 50 widths | `ui_011_at_any_width_the_row_is_a_prefix_of_the_whole_text` |
| A detached row with a 200-character reason at 80 and 120 | ends with `[detached]`, at most the width, the reason still shown (choice: marker kept) | `ui_011_a_long_reason_never_hides_the_detached_marker` |
| Activity idle, detail `running: x (1s)` | `<reason> · running: x (1s)` | `ui_011_an_idle_activity_still_shows_its_detail` |
| Older session: degraded item and detail `audit log failing` | shown once (choice) | `ui_011_an_older_degraded_session_isnt_said_twice` |
| Reason with ESC sequences, BEL, newline, RLO, ZWSP | 40 lines exactly; no raw sequence; no line starting `fake row` | `ui_011_security_a_hostile_reason_cant_draw_or_add_lines` |

## DASH-UI-012: the detail pane

| Case | Expected | Test |
|---|---|---|
| Burst, two guard items, flood, degraded | exactly `  ! audit log failing`, `  ! flood guard denying prompts — F ends it`, `  ! 52 denials of example.org — x clears`, `  ! quarantined: .git/hooks/pre-commit — blocked; muzzle guard review after the session · x hides`, `  ! git config reverted: core.hookspath in .git/config — blocked; …` | `ui_012_each_kind_with_what_clears_it` |
| Seven items of every kind in mixed arrival | degraded, flood, the two bursts in arrival order, the two guard items in arrival order; the prompt isn't listed | `ui_012_kind_order_then_arrival_within_a_kind` |
| A prompt and a guard item | description line < item line < prompt line; no `! prompt` line | `ui_012_items_sit_above_the_prompts_below_the_description` |
| No description | the item's whole line right after the title | `ui_012_without_a_description_items_follow_the_title` |
| Two sessions with a `guard:1` each | only the selected session's exact line; hiding A's leaves B's visible and B under Needs attention | `ui_012_only_the_selected_sessions_items_are_listed` |
| Two guard items, `x` | one line left (the second); the row has no `(+N)` | `ui_012_a_hidden_item_isnt_listed` |
| Unknown kind `future:1` and a guard item | listed last as `  ! something new` with no hint; the row leads with the guard item `(+1)` (choice) | `ui_012_an_unknown_kind_is_listed_last_without_a_hint` |
| Reason holding SGR, a fake hint and a newline with a fake item | no raw SGR; one item line; it ends with the real guard hint | `ui_012_security_pane_lines_are_escaped_and_hints_cant_be_forged_into_keys` |

## DASH-UI-007: `x`

| Case | Expected | Test |
|---|---|---|
| An older guard item and a burst | `x` sends `Ack` for the burst, hides nothing; after the session clears it, `x` hides the guard item and sends nothing | `ui_007_x_takes_the_burst_before_an_older_guard_item` |
| Two bursts | `Ack` for the first to arrive | `ui_007_x_takes_bursts_in_arrival_order` |
| Only prompt, flood, degraded, unknown | nothing sent, nothing hidden, still Needs attention | `ui_007_x_skips_items_it_cant_clear` |
| `x` twice before the session answers | the same `Ack` twice; the guard item stays visible | `ui_007_x_twice_before_the_session_answers_acks_the_same_burst_again` |
| Earlier: `x` acks a burst (unchanged) | `Ack` sent | `ui_007_x_acknowledges_a_burst` |

## DASH-UI-013: hidden items and the section

| Case | Expected | Test |
|---|---|---|
| Only a guard item, activity Idle, `x` | Idle, no detail | `ui_013_all_hidden_goes_by_activity_idle` |
| Activity Working | Working with its own detail, no reason | `ui_013_all_hidden_goes_by_activity_working` |
| Hidden at 10 with I (1) and J (9) idle | order I, J, G | `ui_013_it_enters_the_section_when_hidden` |
| No activity sent (older muzzle) | stays Attention, detail alone, no item lines | `ui_013_without_activity_it_stays_under_needs_attention` |
| Activity flips while hidden | Working, then Idle | `ui_013_the_activity_keeps_placing_it_while_hidden` |
| Flip at 10 and back at 15 with K idle since 7 | order K, G | `ui_013_an_activity_flip_re_enters_at_the_flip` |
| A burst after hiding | Attention, the burst alone (hidden not counted); then a second guard item leads | `ui_013_a_new_item_brings_it_back` |
| Back in attention with A there since 1 | order A, G | `ui_013_back_in_attention_it_enters_after_those_already_there` |
| A prompt after hiding | Attention, `prompt waiting` | `ui_013_a_prompt_brings_it_back` |
| A prompt and a guard item, `x` four times; a degraded log and a guard item | stays Attention; the row shows `audit log failing` | `ui_013_security_a_prompt_or_degraded_log_is_never_hidden_away` |
| Activity `Some(Attention)` in the model | stays Attention | `ui_013_security_an_activity_of_attention_counts_as_none` |
| Status updates and a reconnect after hiding | still Idle, still hidden | `ui_013_hidden_survives_status_updates_and_a_reconnect` |
| No items, with and without activity | the session's own section | `ui_013_with_no_items_the_sessions_section_stands` |

## Journeys (VM, macOS and Linux)

| Journey | Checks |
|---|---|
| `dash: a denial burst says why and what clears it; x clears it and the session leaves Needs attention` | 4 curls to example.org; screen shows `4 denials of example.org`, then `4 denials of example.org — x clears`, never the old `within a minute`; `x` → `Idle`, no `Needs attention`; a second `muzzle dash` shows it Idle, no `Needs attention`, no `denials of example.org` (acknowledged in the session, not just hidden); the log has 4 task runs |
| `dash: guard items say what was blocked and when to review; x hides them and the session leaves Needs attention` | a hook and `core.hooksPath` planted; screen shows `quarantined: .git/hooks/pre-commit`, `git config reverted: core.hookspath in .git/config`, the hint, and the row `quarantined: .git/hooks/pre-commit (+1)`; `x x` → `Idle`, no `Needs attention`; on disk the hook isn't `pwned` and `core.hooksPath` isn't set |

## Non-functional

| Case | Expected | Test |
|---|---|---|
| 100 sessions × 41 items, 200×60 frame, release, reference hardware | median ≤ 5 ms (ignored: `make bench`) | `perf_ui_011_a_frame_of_100_sessions_with_41_items_each_within_5ms` |
| The same in a debug build | median ≤ 200 ms × `MUZZLE_PERF_RELAX`; row reads `flood guard denying prompts (+40) · thinking` | `perf_ui_011_a_crowded_frame_in_a_debug_build` |

## Pinned choices the specs don't decide (please confirm)

1. Revert with no keys → `git config reverted: <path>`; empty path → `(path not recorded)`.
2. Unknown guard kind (and `review`) → `guarded: <path>`.
3. `.` and `..` in guard paths aren't normalized; shown absolute as recorded.
4. A non-UTF-8 path is shown with U+FFFD for the bad bytes.
5. An unknown attention kind is listed last, with no hint, and leads the row only after every known kind.
6. An `activity` other than `working`/`idle` on the wire is a protocol error; an encoder never sends `attention`.
7. A long reason is cut so the `[detached]` marker always stays on the row.
8. An older session's detail equal to the lead reason is shown once.

## Not tested, and why

- Display width of wide (CJK, emoji) reasons: the dash measures in characters everywhere today; a separate, existing gap.
- A symlinked project path versus the guard's canonical paths: sessions record the canonical project; covered only by the real-session test's canonical tempdir.
- Guard events before the control socket is up: the session registers the Control before it spawns the agent, so no guard event can come first.
- A second dash's hidden set: hidden is per dash by design (DASH-UI-007); each model test is one dash.

## Red run (2026-12-27, stubs)

- `dash_status`: 21 failed / 36 passed. `dash_proto`: 4 failed / 51 passed. `cli_control`: 14 failed / 100 passed. `cli_dash_app`: 30 failed / 209 passed. `cli_dash_session`: 2 failed (set-up checks pass). The tests that already pass are regression pins (old behavior that must not change) or choices the stubs happen to meet.
- Journeys on al-k68: both fail at the first new text; the screens show the old `3+ denials of example.org within a minute` and `guard item 1 is unresolved`.
- `make check`: green.

## Gap review (subagent, 2026-12-27)

12 findings, no contradictions with the specs or decisions. All folded in above: non-UTF-8 and empty paths, the `[detached]` marker under a long reason, widths 40–140, DashLink's own guard handling, path edges (`/`, `.`, a trailing slash, `review`), status staying quiet under attention, a 600-denial storm, the out-of-order clock in the ordering test, stronger exact-line assertions, hidden items per session, `x` twice, welcome without activity on the wire, a second dash in the burst journey, `lacks = "Needs attention"`, `(+1)` pinned to its reason, the 200-character cap at 200/201/199+ESC, idle activity with a detail, and the older-session duplicate.

## Phase 6 (2026-12-27)

- Code: `status.rs` (counts, reasons, `guard_reason`, `activity`), `proto.rs` (`activity` on the wire), `control.rs` (activity in status and welcome), `dashlink.rs` (guard reasons, base64 paths, one denial per request), `model.rs`/`render.rs` (kind order, row text, pane hints, hidden placement, `[detached]` kept).
- Found by `stat_006_a_real_burst_counts_each_denial`: every gate-decided denial reached the dash twice (`gate.decision` and the proxy's network event), so 2 requests raised a "3 denials" burst and the feed showed each denial twice. Fixed in DashLink; LLD § Event Stream says so. New tests: `proto_005_a_network_denial_the_gate_decided_is_one_feed_entry`, `proto_005_an_action_denial_is_one_entry_keyed_by_its_rule` (3 action denials: one rule burst, no host burst), `proto_005_a_denial_only_the_proxy_decides_still_counts`.
- Test corrections: the 201-character reason is middle-truncated like every capped text (GATE-UI-004), so its end stays; at 80 columns the detached row has room for `quarantined: z` only. The journeys' mid-run `lacks` steps were dropped (the runner's `lacks` waits for the program to end and then kills it); the `Idle` header of the only session shows it left Needs attention.
- Release render of 100 sessions × 41 items: median 0.45 ms (bar 5 ms).
- Code review (subagent): nothing serious. Fixed: the gate and the proxy spell an IPv6 `dest` differently (now matched by host without brackets and port), and a gate denial whose proxy event never came now expires after 5 s instead of hiding a later denial (`proto_005_an_ipv6_denial_the_gate_decided_is_one_entry`, `proto_005_a_gate_denial_without_its_proxy_event_expires`); an ended detached row has no `[detached]` marker (`ui_005_an_ended_detached_row_has_no_attach_marker`; DASH-UI-005 says "live detached"). DASH-UI-011 now states the shown-once choice. Left: guard paths are compared without resolving symlinks (cosmetic: a canonical path under a symlinked project shows absolute); two concurrent requests to one host can swap which shows the rule (counts stay right).
