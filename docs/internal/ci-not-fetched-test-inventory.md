# Test inventory: a new ref whose protected base isn't fetched (GATE-PUSH-033, GATE-MSG-004, GATE-PUSH-029)

Phase 5, 2026-12-27. Found in the dash bench round of 2026-12-27: with parallel agents merging to the host's `main`, a new-branch push asked "couldn't check against refs/heads/main (not in the local repository)", `s` couldn't cover it, and unattended agents waited 5 minutes on it.

Files: `crates/sandbox-core/tests/gate_ci.rs` (inspection and push facts), `crates/sandbox-core/tests/gate_engine.rs` (the decision), `crates/egress/tests/egr_units.rs` (the `ng` line), `journeys/32-ci.toml` + `journeys/agents/claude` (real git against the stand-in host), `bench/competitive/run.sh` (work row).

## GATE-PUSH-033: inspection (`gate_ci.rs`)

Real repositories: a bare host, the agent's clone, and a second clone that moves the host's `main` (`Hosted`).

| Case | Expected | Test |
|---|---|---|
| Another agent merged to main; this agent branches off its stale `origin/main` and pushes a new branch without fetching | `is_change`; `uninspectable = NotFetched(["refs/heads/main"])`; no base, no base commit; `new_commit` = the pushed commit | `push_033_parallel_agents_main_moved_since_the_last_fetch` |
| The same push after `git fetch` | not a change; no cause; base `Protected(refs/heads/main)` (fork point) | same |
| The branch really changes a workflow: before the fetch | `NotFetched(main)` | `push_033_after_the_fetch_a_real_ci_change_still_asks_with_its_list` |
| …after the fetch | inspected: `is_change`, no cause, changes `[ci.yml modified]` (an ordinary prompt) | same |
| The unseen main commit adds a workflow | `NotFetched` before the fetch; after it, the fork point (old main) matches: not a change | `push_033_main_moved_with_a_new_workflow_still_refuses_until_fetched` |
| A new tag (`refs/tags/v1`) with main moved | `NotFetched(main)` | `push_033_a_new_tag_is_treated_like_a_new_branch` |
| An update of an existing ref (old-oid not zero) with main moved | not a change; no cause; base `Old` | `push_033_an_update_of_an_existing_ref_never_needs_a_fetch` |
| One protected ref missing, another local but corrupt | `NotFetched` naming only the missing one | `push_033_missing_and_corrupt_together_refuse_naming_only_the_missing` |
| Only a corrupt protected tip | `Skipped(main)`: still asks | `push_029_corrupt_only_still_asks` |
| release/2 missing, main readable and matching | not a change, base main (unchanged) | `push_029_protected_refs_missing_locally` |
| release/2 missing, branch changes CI so main doesn't match | `NotFetched(release/2)`; changes still listed against main | same |
| Every protected ref missing | `NotFetched([main, release/2])` in GATE-PUSH-031's order | same |
| An advertised id of the wrong length | counts as missing: `NotFetched(main)` | same |
| A corrupt protected tip | `Skipped(main)` | same |
| No advertisement / an empty repository's / the pushed commit missing | `NoAdvertisement` / base `Empty`, no cause / `Missing(oid)`: unchanged, never `NotFetched` | `push_033_the_other_fail_closed_causes_are_unchanged` |
| Audit `ci` field | `{"commands":[{"ref":"refs/heads/feat","base":null,"changes":[],"ci_inspect":"couldn't check against refs/heads/main, refs/heads/release/2 (changed on the host since the last fetch)"}]}` | `push_033_audit_names_the_missing_refs` |
| Deciding "not fetched" is quick | median of 50 ≤ 2 ms (release; ×10 debug; × `MUZZLE_PERF_RELAX`) | `push_033_the_not_fetched_answer_is_quick` |

### Security (attack simulations)

| Attack | Expected | Test |
|---|---|---|
| The agent writes a loose object file named after the advertised tip holding its own commit | hash verification fails: `Skipped(main)` (asks); nothing from the forged object is trusted | `push_033_security_a_forged_object_at_the_tips_name_is_not_a_fetch` |
| The agent points its local `refs/heads/main` and `refs/remotes/origin/main` at its branch | only the host's advertised id counts: still `NotFetched(main)` | `push_033_security_local_refs_dont_stand_in_for_the_advertised_tip` |
| A protected ref name from the host carrying `ESC [2J` and `BEL` | the hint reads `release/\u{1b}[2J\u{7} changed on the host since your last fetch` | `facts_not_fetched_security_names_are_escaped_and_cut` |
| A 300-character protected ref name | names cut to exactly 100 characters in the middle with `…`, `release/yyy…yyy` | same |

## Texts (`gate_ci.rs`)

| Case | Expected | Test |
|---|---|---|
| `NotFetched([main])` display | `couldn't check against refs/heads/main (changed on the host since the last fetch)` | `ch_008_cause_texts` |
| `NotFetched([main, refs/tags/v1])` | `couldn't check against refs/heads/main, refs/tags/v1 (changed on the host since the last fetch)` | same |
| `Skipped` display (now corrupt only) | `couldn't check against refs/heads/main, refs/heads/release/2 (its commit failed verification or doesn't parse)` | same; `ch_008_uninspectable_in_place_of_the_list` (prompt line) |
| `ng_action` for `NotFetched` (used if a deny rule's refusal is the one shown) | `push changing CI definitions (not inspectable)` | `msg_003_ng_action` |

## GATE-PUSH-033 / GATE-MSG-004: push facts (`gate_ci.rs`, `request_facts`)

| Case | Expected | Test |
|---|---|---|
| New branch, main moved | kinds `[CiChange]`; `not_fetched = [("refs/heads/feat", "main changed on the host since your last fetch")]`; key non-empty (ref and commit, like any uninspected change); `ng` `not inspectable`; audit `ci_inspect` as above | `facts_not_fetched_carries_the_hint_per_ref` |
| main, master and release/2 all missing | `main, master, release/2 changed on the host since your last fetch` (short names, GATE-PUSH-031 order, `, `) | `facts_not_fetched_names_several_refs_short_in_order` |
| A protected tag missing | `refs/tags/` stripped: `stable changed …` | `facts_not_fetched_strips_refs_tags_too` |
| One update and two new refs in one push | `not_fetched` lists `new1` and `new2` only, in push order | `facts_not_fetched_lists_only_the_commands_it_applies_to` |
| An inspected CI change / no advertisement / an unreadable push | `not_fetched` empty | `facts_not_fetched_is_empty_when_anything_else_is_the_cause` |
| Existing CI-change facts | `not_fetched: []` (field pinned in the full-shape test) | `facts_push_changing_ci` |

## GATE-PUSH-033: the decision (`gate_engine.rs`)

| Case | Expected | Test |
|---|---|---|
| `git-push-ci` prompts and `not_fetched` is non-empty | `Deny` reason `ci_base_not_fetched` in under 1 s; no prompt opened; nothing drawn; body starts `muzzle: POST github.com/o/r.git/git-receive-pack`, contains the hint and `run git fetch and push again`, no bare code, ends in `\n`; one `gate.decision`: `decision deny`, `outcome deny`, `reason ci_base_not_fetched`, `ci` = the facts' audit | `push_033_refused_at_once_without_a_prompt` |
| Unattended | `ci_base_not_fetched`, not `denied_noninteractive`; outcome `deny` | `push_033_unattended_gets_the_fetch_hint_not_nobody_at_the_terminal` |
| Audit log degraded | `audit_degraded` comes first | `push_033_a_degraded_audit_log_comes_first` |
| Flood guard active (11 prompts, then `auto_denied_flood`) | `ci_base_not_fetched` | `push_033_during_a_flood_the_hint_still_wins` |
| 15 refusals in a row | no prompt opened; a later network prompt opens and is answered; no flood notice | `push_033_refusals_dont_count_toward_the_flood_guard` |
| 3 refusals, then the same push fetched | prompts (not `auto_denied_repeat`) | `push_033_refusals_dont_count_as_developer_denials` |
| Developer denied key K1 twice, then K1 with `not_fetched` | `ci_base_not_fetched`, not `auto_denied_repeat`; still 2 prompts opened | `push_033_the_hint_wins_over_a_repeated_denial` |
| A deny rule (`git-push-protected-rewrite`) also matches | `gate_denied:git-push-protected-rewrite`; no prompt | `push_033_a_deny_rule_keeps_its_own_reason` |
| Policy sets `git-push-ci` to `allow` | `Allow(None)`; no prompt | `push_033_where_policy_allows_ci_changes_the_push_is_allowed` |
| Only `git-push-force` prompts (no CI rule) | the force prompt opens as before; `d` → `user_cancelled` | `push_033_without_the_ci_rule_prompting_another_rule_asks_as_before` |
| CI rule plus `git-push-force`, `git-push-foreign-repo` or `git-push-delete` prompting | each: `ci_base_not_fetched`, no prompt | `push_033_with_other_prompting_rules_the_refusal_wins` |
| A session approval for the same push (force + CI, key K1) | the unfetched version is still refused; 1 prompt total | `push_033_a_session_approval_doesnt_cover_it` |
| `not_fetched` empty | prompts as before | `push_033_an_empty_not_fetched_list_prompts_as_before` |
| Plain reason | `so muzzle can't check this push's CI files; run git fetch and push again` | `msg_004_plain_reason_of_ci_base_not_fetched` |

## GATE-MSG-004: what git prints (`egr_units.rs`)

| Case | Expected | Test |
|---|---|---|
| `report-status`, and `side-band-64k` | `unpack ok`; `ng refs/heads/main muzzle: blocked: main changed on the host since your last fetch, so muzzle can't check this push's CI files; run git fetch and push again`; the other ref `ng refs/tags/v1 muzzle: blocked: push to tag v1, so muzzle can't check …` | `msg_004_not_fetched_refs_get_the_fetch_hint` |

## End to end (journeys, real git, stand-in GitHub)

| Journey | Checks |
|---|---|
| `parallel agents: a new branch pushed after another agent moved main…` (32-ci) | Another clone pushes to the host's main outside muzzle. In `muzzle run -- claude`, task `push-unfetched` prints the exact hint line and exits 1, with no `[d] deny` prompt and no `not inspectable`; task `fetch-push` (`git fetch` + push again) exits 0; `muzzle replay last --denied` shows `ci_base_not_fetched`, `git-push-ci` and `changed on the host since the last fetch`; the host has `agent/unfetched`. |
| `unattended: the same stale push gets the fetch hint…` (32-ci) | `muzzle run --non-interactive`: the hint, not `nobody at the terminal to approve`; the retry goes through; replay shows `ci_base_not_fetched`; the host has the branch. |

The session wiring (`session.rs`: the `ng` overrides come from `not_fetched` when the reason is `ci_base_not_fetched`) is tested by these journeys: it has no unit seam.

## Benchmark (competitor suite)

No row. A row `push-after-main-moved` was tried and dropped (2026-12-27): moving main from a second clone inside the same sandbox can't stand in for another agent, because muzzle reads only the project's object store, so that clone's push to main looks like a possible rewrite and is refused (fail-closed, `git-push-protected-rewrite`). The journeys move main from outside muzzle, as another session would.

## Not tested, and why

- Remembering protected tips from fetches (`ls-refs`): rejected design (user, 2026-12-27).
- Protocol v2 receive-pack: git and GitHub still use v0/v1 advertisements for pushes (GATE-PUSH-025 unchanged).
- The dash's feed text for the refusal: the dash shows decisions it receives generically (DASH segment unchanged).


## Red run (2026-12-27, on stubs)

- `gate_ci`: 16 failed, 72 passed, 1 ignored; every failure an assertion on the missing behavior (`Skipped` where `NotFetched` is expected, empty `not_fetched`, old texts).
- `gate_engine`: 8 failed, 41 passed. The 7 new ones that pass guard behavior that must not change (degraded first, deny rule wins, policy allow, other rule prompts, empty list prompts, refusals not counted as developer denials while prompts still time out).
- `egr_units`: `msg_004_…` fails with today's `muzzle's policy refuses it`.
- Journeys (al-k68): `parallel agents: …` fails at step 4 — muzzle draws the old prompt `agent/unfetched: couldn't inspect the CI files: couldn't check against refs/heads/main (not in the local repository)` (the bench bug, reproduced); `unattended: …` fails at step 2 — git prints `push changing CI definitions (not inspectable), nobody at the terminal to approve`.
- `make check`: green.

## Gap review (subagent, 2026-12-27) and what changed

15 findings. One changed the design (user decision 2026-12-27): refuse only when no protected ref is readable; when one is readable but doesn't match, ask as before with the list and the skipped refs (a fetch may never bring a ref in a `--single-branch` clone, a push to another remote, or a tip only in alternates). A wrong-length id asks. GATE-PUSH-029/033 and the LLD amended. Tests added or changed:

| Case | Expected | Test |
|---|---|---|
| release/2 missing, main readable and not matching | `Skipped(release/2)` (asks), list against main | `push_029_protected_refs_missing_locally` |
| Wrong-length advertised id | `Skipped(main)` (asks) | same |
| Real `--single-branch` clone; host's release/2 never fetched; a workflow change | `Skipped(release/2)`, changes `[ci.yml modified]` against main | `push_029_a_single_branch_clone_asks_with_the_list_rather_than_refusing_forever` |
| Objects packed before and after the fetch | `NotFetched` before; not a change after, with 0 loose objects | `push_033_packed_objects_count_as_fetched` |
| Tip commit local, its tree deleted | a cause other than `NotFetched` (asks) | `push_033_only_a_missing_tip_commit_means_not_fetched` |
| An update, two new refs with different commits, and a new ref whose pushed commit is missing | `not_fetched` holds `new1`, `new2` only | `facts_not_fetched_lists_only_the_commands_it_applies_to` |
| release/10 and release/2 | `release/10, release/2` (byte order) | `facts_not_fetched_orders_the_others_by_byte_order` |
| 15 missing refs | the joined list cut to exactly 100 with `…`, `release/10, release/11 … release/24` | `facts_not_fetched_cuts_the_joined_names_after_escaping` |
| A name of 40 ESC characters | at most 100 after escaping, no raw ESC, starts `release/\u{1b}` | same |
| `ng` actions by reason | `ci_base_not_fetched` → the hint; a deny rule, `user_cancelled`, `timeout`, `denied_noninteractive`, `audit_degraded` → the CI action; no CI facts → none | `msg_004_which_ng_actions_a_refusal_uses` (the `session.rs` seam) |
| CI rule `allow` while `git-push-force` prompts | the force prompt opens; `d` → `user_cancelled` | `push_033_ci_allowed_while_another_rule_prompts_asks_that_rule` |
| Policy sets `git-push-ci` to `deny` | `gate_denied:git-push-ci` | `push_033_policy_denying_ci_changes_keeps_its_reason` |
| Another prompt is open and unanswered | refused in under 1 s; still 1 prompt open; the other still pending | `push_033_isnt_queued_behind_an_open_prompt` |
| The decision record | `rules` `[{"action":"prompt","id":"git-push-ci","layer":"builtin"}]`; no `via`; `wait_ms` under 1000 | `push_033_the_record_names_the_rule_and_no_wait` |
| A hint holding a newline | the report stays 3 well-formed lines; no forged `ng` | `msg_004_not_fetched_refs_get_the_fetch_hint` |
| Journeys: the refused push | the host has no `agent/unfetched` right after the refusal | both 32-ci journeys |

Corrected during Phase 6: the facts tests first claimed a not-fetched push's session key is empty. It is keyed by ref and commit like any uninspected change (GATE-CH-009); only an unreadable push has an empty key. The engine comment that said otherwise is corrected, and so is an LLD sentence.

Not added: a journey with a user `[[gate]]` deny rule (`ng_overrides` is unit-tested instead, and the deny-rule decision in the engine); the bench row can't fail on this bug (noted above).
