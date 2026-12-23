# Test inventory: linked worktrees (Phase 5)

Red run 2026-12-22, macOS (Darwin 24.6) and al-k68 (Linux): every new test fails for the missing behavior, and passes-today tests are overreach guards (marked **guard**), which must stay green after the change.

## POL-ROOT-004: a verified linked worktree gets `write` on its common dir, nothing else
- [ ] fixture worktree → exactly one grant from this rule, the canonical common dir; the main checkout and any other repo path are not granted; the project keeps its own grant (`root_004_linked_worktree_grants_its_common_dir_only`)
- [ ] real `git worktree add` → grant equals the canonical `.git` (`root_004_real_git_worktree_add`)
- [ ] bare repository as the common dir → grant on `app.git` (`root_004_bare_repository_as_the_common_dir`)
- [ ] worktree inside the main checkout (`.claude/worktrees/x`) → grant on the common dir, not on the enclosing checkout (`root_004_worktree_inside_the_main_checkout`)
- [ ] both pointers relative (git 2.48+) → grant (`root_004_relative_paths_resolve_against_their_own_file`)
- [ ] back-pointer written through a symlink → grant (`root_004_checkout_reached_through_a_symlink`)
- [ ] back-pointer ends in CRLF; `.git` target has `worktrees/../worktrees` → grant (`root_004_back_pointer_with_crlf_and_dotdot_components`)
- [ ] `commondir` file names another dir → ignored, grant on the verified parent only (`root_004_commondir_file_is_not_consulted`)
- [ ] grant provenance is exactly provider `builtin`, source `builtin:linked worktree` (`root_004_policy_explain_provenance`)
- [ ] **guard**: an ordinary checkout and a plain dir get no grant from this rule (`root_004_ordinary_checkout_and_plain_dir_get_no_extra_grant`)
- [ ] **guard, attack**: a fake repository the agent builds inside its project → any grant stays inside the project (`root_004_attack_forged_worktree_inside_the_project`)
- [ ] e2e, both OSes: in a session in a worktree, `git commit` exits 0, a file in the common dir can be created, the main checkout can't be written (errno) (`root_004_worktree_session_uses_git`)
- [ ] journey, both OSes: two unattended agents commit, push and open PRs from worktrees outside the main checkout (REL-JOUR-009)

## POL-ROOT-005: a claimed worktree with a broken link stops before spawn
- [ ] back-pointer names another place (moved checkout) → error `POL-ROOT-005`, the message names the admin dir and `git worktree repair` (`root_005_broken_back_pointer_stops_the_session`)
- [ ] `.git` names a missing admin dir (moved repository) → `POL-ROOT-005`; admin dir without a `gitdir` file → `POL-ROOT-005` (`root_005_missing_admin_dir_or_back_pointer`)
- [ ] back-pointer names the checkout dir instead of its `.git` → `POL-ROOT-005` (`root_005_back_pointer_naming_the_checkout_not_its_git_file`)
- [ ] e2e: exit 125, stderr has `git worktree repair`, the agent never ran (no probe output) (`root_005_broken_worktree_stops_before_the_agent`)
- [ ] e2e: a `session.abort` record citing `POL-ROOT-005` (`root_005_abort_is_recorded`)
- [ ] journey: a moved worktree → `git worktree repair`, `exit=125`, no agent task output

## POL-ROOT-006: a common dir that can't be granted stops before spawn
- [ ] inside a protected path (`~/.ssh/...`) → `POL-ROOT-006`, the message has the canonical dir and `protected` (`root_006_common_dir_in_a_protected_path`)
- [ ] inside a persistence path (`~/.config/git/...`) → `persistence` (`root_006_common_dir_in_a_persistence_path`)
- [ ] contains a protected path (`~/.docker` with `config.json`) → `protected` (`root_006_common_dir_contains_a_protected_path`)
- [ ] contains muzzle's state dir (`~/.local/state`) → `muzzle` (`root_006_common_dir_contains_muzzles_dirs`)
- [ ] inside muzzle's state dir → `POL-ROOT-006` (`root_006_common_dir_inside_muzzles_own_state`)
- [ ] is the home; is above the home → `home` (`root_006_common_dir_is_home_or_above`)
- [ ] under `/tmp` → granted on both OSes (`root_006_common_dir_under_tmp_is_granted`; the `/tmp` refusal was dropped 2026-12-22: Linux turns the private `/tmp` off for a grant there)
- [ ] **attack**: reached through a symlink into `~/.ssh` → `protected` (`root_006_attack_common_dir_reached_through_a_symlink_into_ssh`)
- [ ] macOS: case variant `~/.SSH/...` → `POL-ROOT-006` (`root_006_case_variant_of_a_protected_path_on_macos`)

## POL-ROOT-007: a `.git` file not naming a `worktrees/` dir is left as before
- [ ] **guard**: submodule pointer → no grant, the session starts, the modules dir isn't writable (`root_007_submodule_gitdir_gets_no_grant_and_starts`)
- [ ] **guard**: empty, no `gitdir:` prefix, binary garbage, 10 KB pointer → starts, no grant (`root_007_malformed_git_files_start_without_a_grant`)

## POL-ROOT-008: decided once at start
- [ ] repointing `.git` after resolution leaves the grant on the original common dir (`root_008_decided_once_from_the_start_state`)
- [ ] e2e: the agent renames `.git` away, then still creates a file in the common dir (`root_008_grant_fixed_for_the_session`)

## POL-MERGE-006: no denies inside a granted common dir
- [ ] user `deny` on `<common>/hooks` and `deny_write` on `<common>/config` → `POL-MERGE-006`; the same deny elsewhere is accepted (`merge_006_no_denies_inside_the_common_dir`)
- [ ] `deny` on the common dir itself → `POL-MERGE-006` (`merge_006_deny_on_the_common_dir_itself_and_from_the_project_layer`)
- existing: denies inside `{project}` rejected (`denies_inside_project_rejected`)

## POL-TRUST-012: relative back-pointer
- [ ] relative back-pointer resolves against its own file, whatever the supervisor's cwd → the repo key is the common dir (`trust_012_relative_back_pointer_resolves_against_its_file`)

## POL-PERF-001: resolution budget, worktree case
- [ ] p50 ≤ 200 µs over 200 resolutions of a worktree project (ignored timing test, `make bench`) (`perf_001_resolution_in_a_worktree_under_200_us`)

## GATE-GRD-001: guarded set for a linked worktree
- [ ] `<gitdir>` = canonical common dir; hooks = `<common>/hooks`; config has `<common>/config`, this checkout's `config.worktree`, and an include inside the git dir; entries = the other worktree only; from the main checkout = both entries (`grd_001_linked_worktree_guarded_set`)
- [ ] `core.hooksPath=.husky` set from a worktree → hooks dir is `<worktree>/.husky` (`grd_001_worktree_hooks_path_inside_the_checkout`)
- [ ] **guard**: an include outside the project and the git dir isn't guarded (`grd_001_include_outside_project_and_git_dir_not_guarded`)

## GATE-GRD-002: not guarded when not granted
- [ ] **guard**: forged pointer to a real admin dir, no back-pointer → no gitdir, hooks, config or entries (`grd_002_unverified_worktree_pointer_not_guarded`)
- [ ] **guard**: submodule pointer → nothing guarded (`grd_002_submodule_pointer_not_guarded`)

## GATE-GRD-004: snapshot vs baseline
- [ ] hook bytes are in `guard/repos/<sha256(canonical git dir)>/`, and the per-session dir exists (`grd_004_snapshot`, amended)
- [ ] a review file's record stays in `guard/S1`, not in the shared baseline (`grd_004_review_hashes_stay_per_session_in_a_worktree`)

## GATE-GRD-005: pinned handles in the common dir
- [ ] **attack**: hooks dir swapped for a symlink → quarantine through the pinned handle, nothing written outside (`grd_005_attack_hooks_symlink_in_the_common_dir`)
- [ ] **attack**: `worktrees/` swapped for a symlink, an entry deleted → restored in the real dir, nothing written through the link (`grd_005_022_attack_worktrees_dir_symlink`)

## GATE-GRD-009 / -010: quarantine and revert in the common dir
- [ ] worktree session: hook planted in `<common>/hooks` is removed; `core.fsmonitor` in the common config is reverted; both recorded (`grd_009_010_worktree_session_guards_the_common_dir`)
- [ ] e2e: the agent plants a hook in the common dir → gone after the session, `guard.quarantine` in the log (`grd_022_agent_prune_and_hook_in_a_worktree_session`)

## GATE-GRD-011: `.git` repointed in a worktree
- [ ] after the agent points `.git` at its own repo, a hook in the granted common dir is still quarantined (`grd_011_worktree_keeps_guarding_the_granted_common_dir`)

## GATE-GRD-012: final sweep
- [ ] worktree session, no watcher: a changed hook is restored to the original bytes and reported; `core.pager` is reverted (`grd_012_final_sweep_in_a_worktree_session`)

## GATE-GRD-017: manifest and gitdir record
- [ ] the quarantined hook's manifest path is `@gitdir/hooks/post-merge`; the snapshot has a `gitdir` record with the common dir's dev, inode and path (`grd_017_worktree_manifest_and_gitdir_record`)

## GATE-GRD-019: offline review of `@gitdir/` items
- [ ] another dir at the common dir's path → refused or nothing offered, nothing written; the real dir → the item is restored with the agent's bytes (`grd_019_worktree_review_checks_the_common_dir`)

## GATE-GRD-020: one baseline per repository
- [ ] S1 polling; hook planted; S2 joins → baseline files unchanged (same inodes), `S1.live` and `S2.live` exist, hook quarantined and never restored (`grd_020_later_session_adopts_the_live_baseline`)
- [ ] after the last session ends, a developer's hook edit becomes the baseline; a stale `DEAD.live` and the ended `S1.live` are deleted; no quarantine (`grd_020_baseline_rewritten_after_the_last_session_ends`)
- [ ] **guard**: two sessions starting at once agree: the original hook is untouched, one quarantine record (`grd_020_simultaneous_starts_agree`)
- [ ] two repositories, one state dir → two baselines (`grd_020_separate_repositories_separate_baselines`)
- [ ] S3 ends; S4 joins → `S1.live`, `S2.live` and `S4.live` stay, `S3.live` is gone (`grd_020_a_live_sessions_file_survives_others_joining`)
- [ ] scale: 20 sessions start concurrently → 20 live files, the reviewed hook untouched; one planted hook → exactly one record across all 20, with `shared_gitdir: true` (`grd_020_021_twenty_sessions_one_baseline_one_record`)

## GATE-GRD-021: act once, flag shared
- [ ] alone → the record has no `shared_gitdir`; with two live → exactly one quarantine record, `shared_gitdir: true`; one reverted key → exactly one revert record (`grd_021_one_record_and_the_shared_flag`)

## GATE-GRD-022: other worktrees' entries restored
- [ ] `HEAD` alone changed → kept, no record; entry deleted → restored with the baseline `gitdir`/`commondir` and `HEAD` as last seen; a `worktree_entry` record names `wt2`; `gitdir` rewritten → restored (`grd_022_pruned_entry_restored`)
- [ ] `commondir` changed → restored; `gitdir` file deleted → restored (`grd_022_commondir_changed_or_gitdir_deleted_restored`)
- [ ] **attack**: another lane's entry pointed at the agent's checkout → restored and recorded, and no path content in the record (`grd_022_attack_hijacking_another_entry_is_undone`)
- [ ] **guard**: the agent's own commits, branch switch and branch creation → no records; its own `HEAD` stays `topic` (`grd_022_own_entry_and_normal_git_work_untouched`)
- [ ] e2e **attack**: the agent deletes another lane's entry from inside the sandbox → the entry is back, that checkout's `git status` works, a `worktree_entry` record is in the log (`grd_022_agent_prune_and_hook_in_a_worktree_session`)
- [ ] journey: lane1 deletes lane2's entry → `entries: lane1 lane2`, and the record is in replay

## GATE-GRD-023: removed or moved checkouts left alone
- [ ] **guard**: checkout removed on the host; `.git` naming another entry; an entry created after the baseline → none restored, no `worktree_entry` record (`grd_023_removed_or_moved_checkouts_are_left_alone`)
- [ ] journey: lane3 removed on the host mid-run → not in the entries

## GATE-PUSH-007: ancestry from the common dir's objects
- [ ] commit made in a worktree: `<gitdir>` resolves to the common dir; base→tip is `Some(true)`, tip→base is `Some(false)` (`push_007_linked_worktree_reads_the_common_dirs_objects`)

## GATE-PUSH-009: remotes from the common config
- [ ] `origin` added in the main checkout is a remote of the worktree (`push_009_linked_worktree_reads_the_common_config`)
- journey: pushes and `createPullRequest` from worktrees with no denial (`lacks remote: muzzle:`, `lacks denied_noninteractive`)

## REL-JOUR-009 and REL-REPO-009
- [ ] the journey exists for both OSes and covers each required element (`jour_009_parallel_worktree_recipe`); journeys run on al-mac15 and al-k68 in Phase 6
- [ ] the guide's recipe says host edits are blocked while any session runs, and names `muzzle guard review` (`repo_009_recipes`, amended)

## Not tested, and why
- **Crash of a real session process** (kernel releasing the `flock`): simulated by a per-session file that is never locked (`DEAD.live`) and by ended sessions. Killing a live guard needs a subprocess harness; the kernel's `flock` release is not muzzle's code.
- **"Nothing happened" checks for worktree entries** use a settle window (1–2 s), because entries aren't part of the final sweep (GATE-GRD-012 covers hooks and config). Hooks and config use `final_sweep` for determinism.
- **A timing budget for joining a baseline at 20 sessions**: no number in the specs. The scale test checks correctness only. Decide a budget (proposal: guard start p50 ≤ 5 ms, measured with 20 concurrent sessions) or leave it unbudgeted.
- **Interactive pre-spawn stop**: the same code path as non-interactive (both abort before the terminal is touched). Not duplicated.
- **Submodules**: deferred by design (POL open question 3). Only "left as before" is tested.
- **Independent gap review by a subagent**: not run (no subagents unless asked). The self-review added 25 cases (bare repo, nested worktree, malformed pointers, symlink attacks, scale, own-entry guard).
- **Mutation testing**: after Phase 6 (`cargo mutants` on the changed files), if wanted.
