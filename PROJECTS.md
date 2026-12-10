# Projects and sources we use

Last checked: 2026-12-10. Keep this file current when a source changes.

## 1. LARP (our main source)

- Upstream: https://github.com/larpcity/larp
- GTA Hub backup: https://git.gtahub.st/gamingwithhomie69/larpcity
- Our fork: https://github.com/ZxroXies/Larp-Xies
- Local repo: this folder; branch `play-boost`, based on `stability-picks` (`600197d5`).
- Rules: `AGENTS.md` in this repo. One change at a time, measured evidence for
  performance work, no new `LARP_*` switch without a plan to promote or remove it,
  no game files or binaries in commits.
- Where changes come from: merged PRs, open PRs, review comments, and issues.
  Check `gh pr list -R larpcity/larp --state open`.

### Backup mirror
- `../LarpCity-backup.git` (beside this folder): a bare mirror of
  https://git.gtahub.st/gamingwithhomie69/larpcity, fetched 2026-12-10.
  485 branches and 80 tags; main `5bceac4` merges upstream `3fe1d518`.
  It is a separate copy, so `cargo clean` or a broken clone cannot delete it.
  Update it with
  `git --git-dir=../LarpCity-backup.git remote update --prune`.
- Current test build: `target/test-series-s/bin/larp.exe`,
  17,570,304 bytes, sha256 `031c0c0bf354400e...` (#5145, fat LTO).
- Rollbacks: `bin/larp.exe.pre-5145` (`35a153d7...`), `bin/larp.exe.pre-2673`
  (before #2673) and `bin/larp.exe.stability-picks` (the 16 picks).
- Test setup: RTX 3060 Ti 8 GB, Ryzen 7 5800X, 16 GB RAM, 1080p,
  DLSS Balanced, FG off for measurements, `stream_budget = 2800`.
- Logs: `%LOCALAPPDATA%\larp\nuxi-test\logs\play.log` and `prewarm.log`.
- Do not edit `C:\Users\Gaming\Downloads\foxhound-windows-x64\Larp` or
  `E:\Game\GTA_VI`.

### Ported and in the test build

#3758, #3883, cull-first, mip bias `auto-soft`, #764 filled levels,
#2673 async pipelines (one-frame default; `LARP_ASYNC_PIPELINES=1` is opt-in),
#3251 rounded reciprocals (SSR 4x4 squares), water tile shader replacement,
#3746 pager wake-on-free backoff (`ca23bff7`), #5145 retired staging
slots cleared before reuse.

### Test branch `test-5` (2026-12-10)

- Commits: `1c28a9de` #3859, `216cf0ed` #3635, `0f889b61` #4477,
  `eb6dde48` libdeflate 1.27, `ed257bb4` arena keep, `5ce856cb`
  `panel_average` (AVG in the small panel).
- Builds: `1c8faa9d` (batch) and `944d09cc` (batch + AVG). Merged into
  `main` on 2026-12-10; not merged into `play-boost`.
- City result for the batch: 20.96 average, 20.90 median, p99 82.0 ms,
  slowest 1% 11.3 FPS, 17 frames over 100 ms, one 1.86 s load. Worse tail
  than #5145 (21.4 / 21.0 / 68.9 / 12.2 / 8). The batch is in `main` for
  testing; bisect #3635, #4477 and arena keep before a stable release.
- AVG is opt-in in code (`panel_average`, default off), enabled in the local
  `menu_style.ini`. It is included in this batch.
- PGO: the `pr-5008-pgo` trial was reverted. It is not in this batch or
  `main`. The installed game binary is this test-5 + AVG build (`944d09cc`).

### Merged upstream, not yet in our branch

- `#4477` hooks: replace title fence spin with WaitOnAddress, +216/-3, 8 files
  (hand port; conflicts in `apps/larp/src/hooks.rs`).
- `#4414` warn when the launch stream budget starves streaming, +64/-2
  (diagnostic only).

### Open, not merged (use with care)

- `#4448` release the mip lock before reading upload memory, +54/-22, draft.
- `#3859` heap feed: 8 shards, bytes copied outside the lock, +718/-31.
- `#3635` split large detiles into row bands, +369/-23.
- `#4648` Intel CLZERO patch, +766/-1 (Intel only; not for this PC).

### Skip or do not merge

- VODKA `#3145` shader optimizer: 11k-line shader rewrite, high risk.
- VODKA `sendprep`/`placeline`: conflicts with our newer heap and submission code.
- `#4097` full `pager.rs`: superseded by `ca23bff7`; the full file was reverted.
- `#3291`, `#4969`, `#3772`, `#3062`: startup or Linux/5090 work, no gain here.

## 2. VODKA

- GitHub: https://github.com/skuza-oss/vodka
- GTA Hub mirror (the one its launcher falls back to):
  https://git.gtahub.st/skuza/vodka — it lags GitHub; on 2026-12-10 it was at
  v0.4.13 while GitHub had v0.4.14.
- GTA Hub read-only GitHub copy (fresher):
  https://git.gtahub.st/github/skuza-oss--vodka
- Active Windows D3D12 layer, 363 stars, v0.4.14 (`b957aa72`, 2026-12-09;
  latest `e665d89`, 2026-12-10). It is a CNF-based fork, not the larpcity base.
- It ports open LARP performance PRs rather than writing its own:
  `bcda79bd` = #3859 heap feed, #3746 pager backoff, #4648 CLZERO, #3635 detile.
- `682324b9` = Bandaid Tier 1 CPU pack: libdeflate, libopus, XMA VLC,
  arena keep. Adds vendored `third-party/libdeflate-1.27` and new crates.
- Also has DLAA/native and Ultra Quality modes, CPU overlay, ultrawide.
- What to take, in order:
  1. `#3859` 8-shard heap feed: one file (`heapfeed.rs`), +718/-31, applies
     cleanly to this branch (checked 2026-12-10). VODKA's v0.4.14 notes claim
     +7.4% city median on an RTX 3070. Our city is GPU-bound, so expect less;
     the target is CPU prep and the 1% low.
  2. `#3635` MT detile: one file (`texture.rs`), +369/-23, applies cleanly.
     Splits large (>=16 MiB) detiles over up to 4 threads.
  3. `libdeflate` + 256 MB arena keep (Bandaid pack): bigger, new crate and
     vendored sources; only if the log shows load/stream CPU time.
- Already in our build: `#3746` pager backoff, `#2811`/`#433` NVIDIA user-data
  zero (black objects), cull-first, fat LTO.
- Not for this PC: DLAA/UQ (visual), 4K back-buffer (1080p), Intel CLZERO,
  libopus/XMA (audio).
- Skip for now: `LARP_ALIAS_DIRECT`/`LARP_ASYNC_COMPUTE` (prototype),
  sendprep/placeline (conflicts), `#3145` shader rewrite.
- Community reports put VODKA first, LARP second, Gimzzy third for smoothness
  on NVIDIA. The patch sets match that order: VODKA has #3859, #3635 and the
  CPU pack; LARP has the base and #3746; Gimzzy has shadow/audio fixes but not
  the CPU pack. Treat reports as claims, not evidence.
- Use it as a **source of patches to read**, not as a build to copy. Its ports are
  not merged in larp and are not measured on this PC.
- Check its commits for links to the original larp PR before porting anything.

## 3. GimzzyLarp

- https://git.gtahub.st/gimzzy/GimzzyLarp
- No separate GitHub repo found; the GTA Hub repo is the source.
- GPL-3.0-or-later, 14 commits, V4.5.1 (`489c750`, 2026-12-10), 20 MiB.
- Based on larp/CNF. No game files. Tested by its author on an RTX 4070 Ti Super.
- What it adds that we do not have:
  - `19391e0` shadow patch: WaveWide for
    `CS_RTConstantCostShadowsTileClassificationNormalCones`, stall guards for the
    tiled shadow programs, replacement shader fixes. Taken from
    `gamingwithhomie/larp#521` (still an open draft, +398/-210, 15 files).
  - `c2df55f` `LARP_WARM=auto` and `524beed` quick-start stamp: a new env var.
  - UI extras: F10 background picture, texture cache cap, key rebinding.
- Already in our build: #3251 rounded reciprocals and #3844 draw-table rebuild
  (V4.5.1 lists both).
- Do not take: `LARP_WARM` (new env var, AGENTS non-goal), UI-only work.
- The "25 FPS" claims are from an RTX 5060 Ti 16 GB at 1440p with RT on, not
  this PC. Treat them as claims, not evidence.

## 4. Other pieces

- MFG Unlocker: external `MFGUnlocker.dll`; DLSS Frame Generation route on
  RTX 20/30. Loaded from `bin\mfg-unlocker`.
- Streamline: `bin\streamline`; required by `series-s-mfg.cmd`.
- DILIH: source of cull-first (`LARP_CULL_FIRST`).
- Darner: source of mouse/keyboard on some forks.
- CNF and VIctory: upstream bases for other forks.
- BuildWatch / GTA Hub: public score claims only; never use as proof.

## 5. How we decide

1. Reproduce the problem in our log, with numbers.
2. Pick one change, port it, run `cargo test -p larp-gpu`.
3. Test in game, one change at a time, with the same scene.
4. Keep it only if the 1% low or the frame time improves, or the visual bug is
   gone. Otherwise revert.
5. Never mix a code change with a settings change in the same test run.
