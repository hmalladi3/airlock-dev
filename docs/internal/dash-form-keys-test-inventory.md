# Test inventory: the dash form's keys, path completion, and prompt cycling

Specs: DASH-DET-004 (amended), DASH-DET-007 (new), DASH-UI-007 (amended), DASH-PERF-009 (new).
Unit and model tests: `crates/muzzle/tests/cli_dash_app.rs` (`mod form_keys`, plus the updated
form tests). Real binary in a pty: `crates/muzzle/tests/cli_dash_detach.rs`. Journeys:
`journeys/50-dash.toml`.

## DASH-DET-004: moving between the form's fields

| Case | Expected | Test |
|---|---|---|
| `↓` from each field | 0→1→2→3→0, wrapping from the last field to the first; sends nothing | `det_004_down_moves_to_the_next_field_and_wraps_from_the_last_to_the_first` |
| `↑` from each field | 0→3→2→1→0, wrapping from the first field to the last; sends nothing | `det_004_up_moves_to_the_previous_field_and_wraps_from_the_first_to_the_last` |
| `Shift-Tab` from each field | the same as `↑`, in every field | `det_004_shift_tab_moves_to_the_previous_field_from_every_field` |
| `Tab` in name, then description | name→description, description→directory | `det_004_tab_moves_to_the_next_field_in_the_name_and_description_fields_and_wraps` |
| `Tab` in name or description whose text matches a file | moves the field; the text is not completed | `det_004_tab_in_the_name_field_moves_even_when_the_name_matches_a_file` |
| `Tab` ×3 in directory, then in command, with nothing to complete | the field doesn't change, and neither does the text | `det_004_tab_never_moves_out_of_the_directory_or_command_field` |
| `←`/`→` in each of the four fields | text, field and error unchanged, nothing sent; typing still appends at the end | `det_004_left_and_right_do_nothing_in_any_field` |
| `hjklosdnXq` typed in every field, after a prompt's guard | text in each field; no answer, stop, start or quit; the prompt selection doesn't move | `det_004_vim_and_list_keys_are_text_in_every_field` |
| Text in command, name and description, then `↑ ⇧Tab ↓ ↑ ↑` | every field keeps its text; directory untouched | `det_004_each_fields_text_survives_moving_around` |
| `Enter` from each field | the same `Start` request (form dir, `["claude"]`, no name or desc) | `det_004_enter_submits_from_any_field` |
| `Esc` from each field | back to the list; nothing started | `det_004_esc_cancels_from_any_field` |
| The form header | names `↑/↓`, `Tab`, "complete", `Enter`, `Esc`; no longer says "Tab next field" | `det_004_the_form_header_names_the_field_and_completion_keys` |
| `↓` through the fields, typing in each (updated) | command, name and description get their text; Tab in the description wraps to the directory | `det_004_down_moves_through_the_fields_and_typing_edits_the_current_one` |
| Existing form tests (keys as text, Enter splits, unbalanced quote, empty command, fix then submit, last-command default) | unchanged expectations, now reaching the command field with `↓` instead of `Tab` | `det_004_keys_in_the_form_are_text_not_commands`, `det_004_enter_submits_the_split_command`, `det_004_an_unbalanced_quote_keeps_the_form_open_and_says_so`, `det_004_an_empty_command_keeps_the_form_open`, `det_004_fixing_the_problem_then_submits`, `det_006_the_next_form_defaults_to_the_last_command_started` |
| Real dash, real escape sequences: `ESC [ B`, `ESC [ A`, `ESC [ Z`, `ESC O B` | the highlight moves directory→command→directory→description→directory | `det_004_real_arrow_keys_move_between_the_forms_fields` |
| Real dash: `→ ← ←` then `z` | the directory field reads `…projz`; `Esc` closes the form; no session started; `q` exits 0 and the terminal is back in cooked mode | same test |
| Real dash, full flow with `↓` (updated) | the form starts, attaches, detaches, reattaches, stops | `det_005_the_form_starts_a_session_and_attaches_then_detach_returns_to_the_list` (and the other three detach-suite tests that open the form) |
| Journey, macOS and Linux VMs (updated) | `n`, `↓ ↓`, name, Enter: started, attached, stopped | "dash: n starts a detached session and attaches; Ctrl-] returns to the list; X stops it" |

## DASH-DET-007: completion in the directory field (`complete(base, text, Directory)`)

| Case | Expected | Test |
|---|---|---|
| `pro`, `p` with `project/` and `notes.txt` | `project/` | `det_007_dir_one_directory_match_fills_in_with_a_slash` |
| `no` | `notes.txt`, no slash | `det_007_dir_one_file_match_fills_in_without_a_slash` |
| `src` exactly, a directory | `src/` | `det_007_dir_an_exact_directory_name_gets_its_slash` |
| `a` with `alpha1/`, `alpha22/`, `beta/` | `alpha`; `alpha` stays `alpha`; `alpha2` → `alpha22/` | `det_007_dir_several_matches_extend_to_their_longest_common_prefix` |
| `notes` with `notes.txt` and `notes.txt.bak` | `notes.txt`, no slash, and it stays there | `det_007_dir_an_exact_file_that_prefixes_another_stays_as_it_is` |
| No match; missing parent `nope/pro` | unchanged | `det_007_dir_no_match_leaves_the_field_unchanged` |
| `a/b/c`, `a/b/o`, `a/` | `a/b/cfile`, `a/b/other/`, `a/b/` | `det_007_dir_completes_below_nested_directories` |
| Empty field with one entry; `sub/` with `xa`, `xb`; empty field with `p/`, `q/` | `only/`; `sub/x`; unchanged | `det_007_dir_an_empty_word_or_trailing_slash_lists_the_directory` |
| An absolute path, with an unrelated base | completed from the root | `det_007_dir_absolute_paths_complete_from_the_root_not_the_base` |
| `my`, `my d` with `my dir/`; `it` with `it's/` | `my dir/` unescaped, the whole field as the word; `it's/` raw | `det_007_dir_names_with_spaces_and_quotes_go_in_as_they_are` |
| A quote in the typed word (`it'`) | unchanged | `det_007_dir_a_quote_in_the_typed_word_leaves_it_alone` |
| `~/` | unchanged: no tilde expansion | `det_007_dir_tilde_is_not_expanded` |

## DASH-DET-007: completion in the command field (`complete(base, text, Command)`)

| Case | Expected | Test |
|---|---|---|
| `bench/da`, then `bench/dash/cl`; `sh -c x bench/pr` | `bench/dash/`, `bench/dash/claude`; only the last word changes | `det_007_cmd_completes_the_last_word_only` |
| `cat ` and `cat   ` with one entry; `cat ` with two unrelated entries | `cat only.txt`, spaces kept; unchanged | `det_007_cmd_an_empty_last_word_completes_from_the_directory` |
| Names with a space, `'`, `"`, `\`, and several spaces | each escaped with a backslash, and the result splits back into the exact name | `det_007_cmd_inserted_names_escape_space_quotes_and_backslash` |
| `cat my\ f`, and `my\ f` as the first word | `my\ file.txt` | `det_007_cmd_a_typed_escaped_space_is_part_of_the_word` |
| `cat a\\` with `a\b` | `cat a\\b` | `det_007_cmd_a_typed_escaped_backslash_matches_a_backslash` |
| `cat my` with `my file1`, `my file2` | `cat my\ file`, which splits to `my file` | `det_007_cmd_the_common_prefix_is_escaped_too` |
| `cat 'yf`, `cat "yf`, `cat 'y'f`, `cat y"f"`, `cat it'` | unchanged | `det_007_cmd_a_quote_in_the_last_word_leaves_the_field_alone` |
| `sh -c 'x yf` and `sh -c "x yf` (unbalanced) | unchanged, though `yf` would match | `det_007_cmd_an_unbalanced_quote_anywhere_leaves_the_field_alone` |
| `sh -c 'x y' yf` (balanced, earlier) | `sh -c 'x y' yfile` | `det_007_cmd_a_balanced_quote_in_an_earlier_word_doesnt_stop_completion` |
| `ls /abs/tar` | completed from the root | `det_007_cmd_absolute_words_complete_from_the_root` |
| `ls /abs/my` with `my dir/` | only the inserted name is escaped: `/abs/my\ dir/` | `det_007_cmd_an_absolute_path_with_a_space_gets_its_inserted_part_escaped_only` |
| `cat a\` (trailing lone backslash) with `a\b` | `cat a\\b` | `det_007_cmd_a_trailing_lone_backslash_is_a_literal_backslash` |

## DASH-DET-007: rules for both fields

| Case | Expected | Test |
|---|---|---|
| `Pro` with `project/` | unchanged, in both fields (case-sensitive) | `det_007_matching_is_case_sensitive` |
| Empty word with `.hidden/` and `visible/`; `.`; `ls .`; `.` with `.git/`, `.github/`; empty word with only `.env` | `visible/`; `.hidden/`; `ls .hidden/`; `.git`; unchanged | `det_007_hidden_entries_match_only_a_dot_component` |
| Links to a directory and a file, a dangling link, a link loop | `linkdir/`; `linkfile`; `dangling`; `loop`, none with a slash | `det_007_symlinks_to_directories_get_a_slash_and_others_dont` |
| `caf` with `café/`, `cafè/`; `日` with `日本語/`; `cd 日本` | `caf` (no half character); `日本語/`; `cd 日本語/` | `det_007_unicode_names_and_prefixes_split_on_characters_not_bytes` |
| `shut/in` in a 000 directory (skipped as root) | unchanged | `det_007_an_unreadable_directory_leaves_the_field_unchanged` |
| `notes.txt/x`, `cat notes.txt/` | unchanged | `det_007_a_file_where_a_directory_is_expected_leaves_the_field_unchanged` |
| A base that doesn't exist | unchanged, in both fields | `det_007_a_missing_base_leaves_the_field_unchanged` |
| Completing in both fields | the directory tree (names and sizes) is unchanged afterwards | `det_007_completion_writes_nothing_to_the_directory` |

## DASH-DET-007: through the model

| Case | Expected | Test |
|---|---|---|
| `Tab` in the directory field: `proj` | `projects/` against the dash's working directory; field stays 0; nothing sent | `det_007_model_tab_in_the_directory_field_completes_against_the_dash_cwd` |
| `Tab` in the command field with another directory in the form | completes against the form's directory, to `bench/dash/claude`, field stays 1; a file only in the dash's cwd isn't found | `det_007_model_tab_in_the_command_field_completes_against_the_forms_directory` |
| A relative form directory `sub` | the command completes in `<cwd>/sub` | `det_007_model_a_relative_form_directory_is_resolved_against_the_dash_cwd` |
| A form directory that doesn't exist | the command is unchanged | `det_007_model_a_form_directory_that_doesnt_exist_completes_nothing` |
| `my`, Tab, `g`, Tab, ` --flag`, Enter with `my tools/go.sh` | `Start` with words `["my tools/go.sh", "--flag"]` | `det_007_model_a_completed_command_submits_as_the_files_path` |
| Completion after a refused submit | completes, sends nothing, keeps the refusal message | `det_007_model_completion_keeps_a_refusal_message_and_sends_nothing` |
| Real dash: `my` Tab, `a` Tab in the command field, then `↓`, name, Enter | the field shows `my\ tools/`, then `my\ tools/agent.sh`; the session runs it (`READY`), is attached (status line `comp·`); `session.start` argv is exactly `["my tools/agent.sh"]`; it ends on `quit` | `det_007_real_tab_completes_a_path_and_the_session_runs_it` |
| Journey, macOS and Linux VMs: a wrapper `bench/dash/claude`, completed by `be` Tab, `da` Tab, `c` Tab | the field shows `bench/dash/claude`; the startup line says `presets claude-code`; attached (`wrapped·`, `claude>`); stopped with `X` `y`; `session.start` records the path | "dash: the form completes a wrapper's path with Tab and the session gets the claude-code preset" |

## DASH-DET-007: security

| Case | Expected | Test |
|---|---|---|
| Names holding an OSC sequence, a newline, a tab, DEL, or `\x01`, alone and next to `evsafe` | never offered, not even as part of a common prefix: `ev` stays `ev`, then completes to `evsafe` | `det_007_security_names_with_control_characters_are_never_offered` |
| A name that isn't UTF-8 (Linux; macOS refuses to create one) | never offered; `evok` beside it completes | `det_007_security_names_that_arent_utf8_are_never_offered` |
| A FIFO and a mode-000 file | both complete within 5 s, so nothing was opened | `det_007_security_completion_reads_no_file_contents` |
| A file named `x\e[2Jy`, completed through the model | the field stays `x`; the drawn screen has no `\e[2J` | `det_007_model_control_character_names_never_reach_the_screen` |

## DASH-UI-007: `←`/`→` and `h`/`l` cycle the selected session's prompts

| Case | Expected | Test |
|---|---|---|
| `→`, `l`, `Tab` ×3 over prompts 1, 2, 3 | 1, 2, 3, 1; nothing sent | `ui_007_right_and_l_cycle_the_prompts_forward_like_tab` |
| `←`, `h` ×3 | 1, 3, 2, 1 (wrapping back from the first) | `ui_007_left_and_h_cycle_the_prompts_backward_and_wrap_at_the_first` |
| `l →` then `h ←` | 3, then 2, then 1 | `ui_007_forward_then_back_returns_to_the_same_prompt` |
| Each key with a second session that also has a prompt | the selected session doesn't change | `ui_007_cycling_prompts_leaves_the_selected_session_alone` |
| Each key, then `o` 100 ms later, then `o` 450 ms later | the first is ignored (the guard restarted on the move); the second answers | `ui_007_moving_to_another_prompt_restarts_the_answer_guard` |
| Each key with a single prompt, then `o` 10 ms later | the prompt stays; the answer goes (nothing moved, so the guard didn't restart) | `ui_007_with_one_prompt_the_keys_keep_it_and_dont_restart_the_guard` |
| Each key with no sessions, and with sessions without prompts | nothing sent; mode, selection and prompt unchanged | `ui_007_the_keys_do_nothing_without_prompts_or_sessions` |
| `h ← l →` while renaming, `l → h` while describing | `hl` and `lh` are text; the arrows do nothing; no prompt moves | `ui_007_h_and_l_are_text_when_renaming_or_describing_and_arrows_do_nothing` |
| `l`, `h`, `→`, `←` at "quit?" | answers no: back to the list, no quit | `ui_007_l_or_an_arrow_at_the_quit_question_doesnt_quit` |
| `←`, `→`, `Shift-Tab`, `h`, `l` at "Stop …? y/n" | cancel the stop (added to the existing list) | `stop_002_any_other_key_cancels` |
| Help | names `←/→` and `h/l` | `ui_007_help_names_the_prompt_keys` |
| Existing list tests (`↑/↓/j/k` selection, `Tab` cycling) | unchanged | `ui_007_arrows_and_jk_move_the_selection_in_display_order`, `ui_007_tab_cycles_the_selected_sessions_prompts` |
| Real dash with two real prompts (`one.example`, `two.example`): `ESC[C`, `ESC[C`, `ESC[D`, `l`, `h`, `ESC O D` | the `>` marker moves other, first, other, first, other, first; no `gate.decision` is recorded | `ui_007_real_arrows_and_hl_cycle_a_sessions_prompts` |

## Key decoding (DASH-DET-004, DASH-UI-007)

| Bytes | Keys | Test |
|---|---|---|
| `ESC[C`, `ESC[D`, `ESC[Z` | `→`, `←`, `Shift-Tab` | `keys_decode_left_right_and_shift_tab` |
| `ESC O C`, `ESC O D` (application cursor mode) | `→`, `←` | same |
| `ESC[1;5C`, `ESC[1;2D` (with modifiers) | `→`, `←` | same |
| `ESC[A`, `ESC[B`, `ESC O A`, `\t`, a lone `ESC` | `↑`, `↓`, `↑`, `Tab`, `Esc` (unchanged) | same |
| `a ESC[C b ESC[D c ESC[Z` in one read | `a → b ← c ⇧Tab` | same |
| `ESC[3~x`, `ESC[Hy`, `ESC[Fz` (unbound keys) | only `x`, `y`, `z`: unbound keys don't eat the next key | same |

## DASH-PERF-009

| Case | Expected | Test |
|---|---|---|
| 10 000 entries all matching (common-prefix path), and one match among 10 000, release build, reference hardware | median of 20 ≤ 50 ms each; the result is `x file` | `perf_009_completion_in_10000_entries_within_50ms` (ignored: `make bench`) |
| 10 000 entries, any build | median of 5 ≤ 1 s × `MUZZLE_PERF_RELAX`: catches a quadratic slip, not the bar | `perf_009_completion_scales_linearly_in_a_debug_build` |

## Not tested, and why

- A lone `ESC` arriving in one read and `[B` in the next is decoded as `Esc` and closes the form. Terminals write a key's sequence in one write; this is the existing decoder's behavior for `↑`/`↓` too, and not changed here.
- Bidirectional-override and other format characters (Unicode category Cf) in file names: they aren't control characters, so the spec allows them. The field is drawn through the dash's sanitizer.
- Completing command names from PATH: not chosen (user, 2026-12-26).
- Cursor movement inside a field: there is no cursor (LLD).
- `Tab` completion while a refusal message is shown, beyond keeping the message: the specs don't decide when it clears.

## Red run (macOS, 2026-12-26, on stubs)

- `cli_dash_app` `form_keys`: 47 failed, 18 passed, 1 ignored. The 18 that pass check cases where the stub already does the right thing (field unchanged, nothing happens), and they guard against completion that changes too much. All 47 failures are assertion failures in the test file.
- `cli_dash_detach`: `det_004_real_…`, `det_007_real_…` and `ui_007_real_…` failed at the missing behavior (↓ didn't move the highlight, Tab didn't complete, → didn't move the `>` marker); `det_005_…` failed because ↓ doesn't reach the command field yet.
- Journeys al-mac15 `--only "dash:"`: 6 pass, 2 fail at the missing behavior (the form-start journey at `formed·`, the wrapper journey at `bench/`).
- No independent gap review: no subagent spawned (user rule).

## Phase 6 (code, 2026-12-27)

- Test correction: `perf_009_completion_in_10000_entries_within_50ms` expected `x file` for entries `file00000`–`file09999`; their longest common prefix is `file0`, so the expectation is now `x file0`. The test also prints its two medians.
- macOS: `cli_dash_app` 197 passed, 1 ignored; the ignored release test passes at a median of 2.8 ms (common prefix) and 2.6 ms (one match) against the 50 ms bar. `cli_dash_detach` 41 passed.
- Gap review (a subagent, after the code): no bugs; two spec changes. An empty form directory now completes nothing in the command field rather than completing against the dash's cwd (`det_007_model_an_empty_form_directory_completes_nothing`). An escaped quote is part of the name, so a second Tab works after a quote was inserted, and DASH-DET-007 now reads "an unescaped quote" (`det_007_cmd_an_escaped_quote_is_part_of_the_name_so_a_second_tab_works`). Left as is: the directory field isn't trimmed before completing (the spec says the whole field).
- Journeys `--only "dash:"`: al-mac15 8/8, al-k68 8/8.
