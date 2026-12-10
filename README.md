# Larp-Xies — `play-boost` test build

A test branch of [LarpCity](https://github.com/larpcity/larp) (`larp`), a
compatibility layer that runs an Xbox Series title natively on Windows from
files the user supplies. This is a personal test build, not an official
LarpCity release.

**This repository contains no game files, code or assets.** You need your own
copy of the game. It is not affiliated with or endorsed by the game's
developer or publisher.

- Branch: `play-boost`, based on the 16 stability picks (`stability-picks`).
- Local test exe: `bin\larp.exe`, 17,570,304 bytes,
  sha256 `031c0c0bf354400e98826959ce77c3d6f6dd25f4148fcefef80c3cc150933ba6`.
  The hash changes with each test build.
- License: GPL-3.0-or-later. See [LICENSE](LICENSE) and the credits below.

---

## Measured on an RTX 3060 Ti 8 GB + 16 GB RAM

Test PC:

| Part | Value |
|---|---|
| GPU | NVIDIA RTX 3060 Ti, 8 GB |
| CPU | AMD Ryzen 7 5800X |
| RAM | 16 GB |
| Display | 1920x1080 |
| Profile | `series-s` |
| Upscaler | DLSS Balanced (render 1120x624) |
| Frame Generation | **off** for every number below |
| Stream budget | 2800 MB |
| Graphics | low/medium, RT directional and local shadows low, other RT off |

The numbers come from `play.log`, in 5-second windows. The in-game HUD can
show a different instant value. The 1% low is an estimate from the windows'
p99 values; p99 is the median of those window p99 values.

| Scene | Average | Median | 1% low | p99 frame |
|---|---|---|---|---|
| **Gameplay, warm cache (2nd launch)** | **21.2 FPS** | 20.5 FPS | about 12 FPS | 75.7 ms |
| Gameplay, first launch (cold cache) | 20.8 FPS | 20.8 FPS | about 13 FPS (HUD 10) | 64.9 ms |
| Waterfront view, standing still | 23.9 to 26 FPS | - | - | - |
| Heavy gunfight, first launch | 18 FPS | 18 FPS | - | 178 to 352 ms |

Read the table with care:

- The **second launch is smoother at the same speed**. The first launch had 19
  five-second windows with a frame over 100 ms; the warm launch had 12, and
  only one window over 200 ms. That one was a 1.69 s load into the world, not
  combat.
- The big gunfight spikes on the first launch came from the CPU and streaming,
  not the GPU. The card was only 73 to 75% busy. The pager refused 190,000
  requests in 60 s at the 2800 MB budget.
- **Do not use the 39.1 FPS session average as a gameplay number.** It includes
  7,252 frames at 60 FPS in the menu and loading screen. Real gameplay was
  21.2 FPS.
- FG is off in these tests. FG raises the shown FPS between frames, but it does
  not remove a long frame or a streaming hitch.

### First run vs second run

The shader optimizer changes the shader hashes, so the first run after a new
build translates the shaders again and builds the combat pipelines when it
first meets them. That is why the first gunfight can hitch. The run saves the
new pipeline blobs, and the next launch loads them. Wait for the pipeline
counter to reach 100%, play once, then relaunch before you judge the build.

---

## What is in this build

- Fat LTO with one codegen unit, built with `-C target-cpu=x86-64-v3`.
- Shader optimizer #3758 (CFG simplification) and #3883 (float phis).
- Cull-first: the culling chain waits for its pipelines and is never skipped
  (`LARP_CULL_FIRST`, on).
- Placed views clamp to the first mip whose bytes are resident
  (`LARP_FILLED_LEVELS`, on).
- `LARP_MIP_BIAS=auto-soft` in the test launcher.
- #2673: non-lasting pipelines build asynchronously after the world load. The
  default waits at most one frame; `LARP_ASYNC_PIPELINES=1` is opt-in.
- #3251: rounded reciprocals, so SSR reflections stop resolving in 4x4 squares
  on water, boats and glass. Also in the 16 picks: #3844 (draw-table rebuild)
  and the other stability fixes.
- #5145: retired staging descriptor slots are cleared before reuse.
- #3746: the pager refusal backoff was already in the 16 picks; this build
  keeps it.
- Water tile shader replacement: each tile takes its list slot on its own.
- The MFG Unlocker DLL is found in `bin\mfg-unlocker` as well as `bin\mfg`.

---

## Settings used for the test

In `options.ini`:

```ini
frame_rate = 60
stream_budget = 2800
streamline_dir = default
```

In the game's F10 menu:

- Upscaler: **DLSS**
- Mode: **Balanced**
- Sharpening: off
- Frame Generation: **off** for the measurements
- Reflex: on
- Texture detail: 1 level down
- Object and texture distance: 0.75
- Volumetrics: low
- Ray-traced directional and local shadows: low; the other RT switches: off

On a 16 GB PC, close the browser and Discord before you play. The log showed
only 1.3 GB of free RAM at the start, and the game paused pipeline retention
to avoid paging.

For water reflections, two settings are worth a test, one at a time:

```ini
ssro_sample_count = 4
water_reflection_res_x = 1024
water_reflection_res_y = 512
```

Set the two reflection sizes together. A mismatched pair can cause a blue line
at the shore. The build already has the #3251 fix; the remaining grain is from
the title's 2 screen-space samples and the low reflection buffer.

---

## How to run

1. Run `configure.cmd` once and point it at your own game folder. In the test
   package you can also edit `game-dir.txt`.
2. Run `prewarm.cmd` once after a new build. It boots to the menu, fills the
   caches, and exits.
3. Run `series-s-mfg.cmd` (or `series-s.cmd` without the MFG route).
4. Wait for the pipeline counter at the top of the window to reach 100%.
5. In the game: Pause > Settings > Graphics, set DLSS Balanced and leave Frame
   Generation off for the first test.
6. Play for a few minutes, then relaunch and compare. The second launch loads
   the pipelines the first one built.

Logs are in `%LOCALAPPDATA%\larp\nuxi-test\logs\`. The FPS and hitch summary is
in `play.log`; `tools/parse_play_log.py` prints the table above from it.

---

## Known issues

- **First gunfight can hitch.** Combat pipelines are built on first use. A
  relaunch fixes it. The warm run still has small hitches when new assets
  stream in.
- **Water reflections are grainy.** The 4x4 tile bug is fixed, but the title's
  2 samples and low reflection buffer remain. Try the two settings above.
- **16 GB RAM is tight.** The game uses about 5 GB; with a browser open the PC
  starts paging. Close other apps.
- **FG is not tested in this build's numbers.** It is useful after the hitches
  are gone, not as a fix for them.
- **Not a release.** There is no public zip for this branch yet.

---

## Building from source

Requirements: Windows 10/11 x64, Rust stable, Visual Studio 2022 C++ Build
Tools, and `dxc.exe` from the Windows SDK.

```powershell
$env:DXC = 'E:\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe'
$env:RUSTFLAGS = '-C target-cpu=x86-64-v3'
cargo test -p larp-gpu
cargo build --profile fatlto -p larp
```

Copy `target\fatlto\larp.exe` into a full `Larp\bin\` folder. The package's
`D3D12\`, `dlss\`, `fsr\`, `streamline\` and `shader-replace\` folders must sit
beside it. See the upstream
[building guide](https://github.com/larpcity/larp#building-from-source) for the
runtime pieces.

---

## Credits and license

- **[LarpCity](https://github.com/larpcity/larp)** — the base layer and the
  16 stability picks. GPL-3.0-or-later.
- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and
  contributors — the base of LarpCity. GPL-3.0-or-later.
- **CNF's original `larp`** — the original base, preserved on the
  `stock-original` branch. GPL-3.0-or-later.
- **[Darner](https://github.com/tyr0nsur/Darner)** — input, DualSense and
  related work used by LarpCity. GPL-3.0-or-later.
- **DILIH** — the cull-first watch that `LARP_CULL_FIRST` is ported from.
  GPL-3.0.
- **MFG Unlocker** — the external DLL that enables the DLSS Frame Generation
  route on RTX 20/30 cards. Not included in this repository.
- **VODKA** and **GimzzyLarp** — community forks we read and compare against.
  Their patches are not part of this build unless named above.

Licensed under **GPL-3.0-or-later**. See [LICENSE](LICENSE).

Upstream documentation, troubleshooting and the full release history:
[docs](https://github.com/larpcity/larp/tree/main/docs).
