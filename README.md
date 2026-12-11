# Larp-Xies — Xeis Port

A community Windows **fork of [LarpCity](https://github.com/larpcity/larp)**
(`larp`) for NVIDIA cards, a compatibility layer that runs an Xbox Series title
on Windows from files the user supplies.

This port starts from LarpCity and combines selected LarpCity pull requests,
work adapted from other community Larp projects, and our own Xeis Port launcher
and package changes. The base and the selected sources are listed below.

This is **not** an official LarpCity release. It is not affiliated with or
endorsed by the game's developer or publisher.

**This repository contains no game files and no game artwork.** You need your
own copy of the game.

- Latest download: [Releases](https://github.com/ZxroXies/Larp-Xies/releases/latest)
- License: GPL-3.0-or-later. See [LICENSE](LICENSE) and the credits below.
- The package has a Windows launcher with saves, settings, keybinds, playtime,
  MFG setup and update checks.

---

## Download

Use the latest release. Extract the ZIP to a new folder outside the game
folder, then run `XeisPortLauncher.exe`.

### Guides

| Guide | What It Covers |
|---|---|
| **[Releases — Which One Do I Download?](docs/releases.md)** | Stable vs test channels, FULL vs UPDATE zips, updating without recompiling shaders, verifying SHA-256 |
| **[Setup, Quick Start & Save Migration](docs/setup-and-quickstart.md)** | Required folder structure, `nv-profile`, VRAM presets (`series-s` vs `series-x`), laptop iGPU fix, save transfers, AmericasLauncher, [MFG Unlocker + Streamline](docs/setup-and-quickstart.md#6-mfg-unlocker-and-streamline-dlss-frame-generation) |
| **[Troubleshooting, Exit Codes & Crash Offsets](docs/troubleshooting-and-crashes.md)** | Instant fixes for `-2005270523`, `-1073740791` (`WaterTarget`), `-2147483645` (`+0x3e42541`, `+0x247af2d`, etc.) |
| **[Controls, Mouse & Keyboard, DualSense & Mods](docs/controls-and-input.md)** | Raw Input mouse capture, default PC action-game keys, custom [`controls.example.ini`](docs/controls.example.ini), native DualSense USB/BT, `mods\` loader |
| **[Community FAQ (Q&A)](docs/faq.md)** | Why RAM/FPS is better (UMA), Ray Tracing & resolution defaults, 5–10 min 8 GB crash fix, Profile Inspector `victory.exe` mistake, building from source |
| **[Frame Generation](docs/frame-generation.md)** | Which generator works on which card, and the OptiScaler + MFG Unlocker setup for RTX 20/30 (2x–6x; method by maraciuca and ProcyonVan) |
| **[CLI & Environment Variables Reference](docs/environment-variables.md)** | Every `larp.exe` command and `LARP_*` environment switch |

The release note gives the SHA-256 of the ZIP and of `bin/larp.exe`.

## What this build includes

This is a combined community build. It does not match one upstream release. It
contains a mix of upstream fixes, selected pull requests, work adapted from
other community projects, and our own changes.

- **Base:** LarpCity [v1.3.1-rc.3](https://github.com/larpcity/larp/releases/tag/v1.3.1-rc.3)
  at commit `e142346`.
- **Selected pull requests on this branch (`v0.1.1` experimental):**
  - **CPU & command-list prep:** [#5408](https://github.com/larpcity/larp/pull/5408) (lock-free list state, dedup barrier reads, batched sparse unmaps), [#5409](https://github.com/larpcity/larp/pull/5409) (batched `fillclose`, lock-free `hudless` cache, `poolheap` packing, indexed `FreeRuns`), [#5402](https://github.com/larpcity/larp/pull/5402) (`LARP_SHARED_TABLES`), [#2581](https://github.com/larpcity/larp/pull/2581) (`LARP_COALESCE_SENDS`), [#5104](https://github.com/larpcity/larp/pull/5104) (offload list/shadow retire to `larp-reaper`), [#1432](https://github.com/larpcity/larp/pull/1432) (chunk-steal shadow workers).
  - **Memory, uploads & streaming:** [#5400](https://github.com/larpcity/larp/pull/5400) (`ownedslab` for `<= 1 MiB` uploaded/mirrored shadow copies), [#4911](https://github.com/larpcity/larp/pull/4911) (`shared_zeroed` pooled host copies), [#3900](https://github.com/larpcity/larp/pull/3900) (dirty-span buffer uploads), [#5399](https://github.com/larpcity/larp/pull/5399) (`mips` upload retirement dedup & `slots_showing_batch`), [#2253](https://github.com/larpcity/larp/pull/2253) (overlap copy-queue uploads ahead of `texture_send`), [#5404](https://github.com/larpcity/larp/pull/5404) (transient copy heap reuse + `LARP_FILES_BUFFERED`), [#5122](https://github.com/larpcity/larp/pull/5122) (shadow relay reference fix), [#392](https://github.com/larpcity/larp/pull/392) (clamp loose WC windows).
  - **Shaders & cache:** [#3765](https://github.com/larpcity/larp/pull/3765) (`RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES` + vectorized `trace_shadow_rays`), [#5403](https://github.com/larpcity/larp/pull/5403) (`XXH3-128` shader-cache keys), [#5406](https://github.com/larpcity/larp/pull/5406) (`LARP_CPU_REPORT=1`), [#5362](https://github.com/larpcity/larp/pull/5362) (warm-start blob index), [#5346](https://github.com/larpcity/larp/pull/5346) (old driver cache cleanup), [#5382](https://github.com/larpcity/larp/pull/5382) (keyboard state from window events).
  - **Earlier base picks:** `#4477`, `#5145`, `#4178`, `#3758`, `#3883`, `#3635`, `#3859` (with `test-5` `arena keep` reverted to relieve `16 GB` RAM commit pressure).
- **Community project sources:** [VODKA v0.4.15](https://github.com/skuza-oss/vodka/releases/tag/v0.4.15),
  [GimzzyLarp V4.5.1](https://git.gtahub.st/gimzzy/GimzzyLarp) and
  [LarpCity Neo](https://github.com/larpcity/larpcity-neo). Not every feature of
  those projects is included. The exact credit is in **Credits and license**
  below.

- **Stability and correctness work** from the 16-pick batch, including the
  Streamline camera fix, shader validation guards, DirectStorage and UI guards,
  the NVIDIA profile lookup fix, heap-span fixes, ray-query and interpolation
  fixes, XMA overlap handling, and shutdown audio guards.
- **Graphics and loading work**: shader optimizer passes, cull-first pipeline
  handling, filled-level clamping, optional mip bias, asynchronous pipeline
  builds, descriptor and heap caching, pager backoff, and retired descriptor
  slot clearing.
- **The AVG overlay option** in the small performance panel. It is off by
  default and can be enabled in the launcher settings.
- **The Xeis Port Launcher (`v0.1.1`)**: Play and Saves pages, playtime, save previews,
  settings editor, keybinds, MFG and Streamline installs, update checks, `symbol_logo.png`
  launcher icon, and automatic `full_size_logo.png` icon patching for `bin\larp.exe`.
- **Setup & tuning helpers**: `configure.cmd` (`bin\configure.ps1` folder picker for `game-dir.txt`),
  `2b-Optional-Defender-Exclusion-RunAsAdmin.cmd`, and `2c-Optional-High-Performance-GPU-RunAsAdmin.cmd`.
- **8 GB VRAM and 16 GB RAM tuning**: `stream_budget = default` in the release ZIP (full pool on 12/16+ GB cards; `3000–3300` + `kept_mips_mb = 128` recommended for 8 GB cards), `LARP_F16_RTZ_NATIVE=1`, `LARP_SHARED_TABLES=1`, `LARP_COALESCE_SENDS=1`, and `LARP_FILES_BUFFERED=0` for `16 GB` RAM systems.

## Run

1. Extract the whole ZIP. Keep the `XeisPort` folder together.
2. Run `XeisPortLauncher.exe`.
3. Choose the folder that contains your own game files.
4. Start the first run and let the shader and pipeline work finish.
5. Set your graphics options, then play.

The first start is slower. Later starts use the cache. The launcher does not
change or delete your saves; they stay in `data\7952987A` beside the launcher.
The package keeps `data`, `cache` and `logs` in its own folder.

You can also run `series-s.cmd` or `series-x.cmd` directly. The launcher sets
the recommended default settings.

## Launcher icon

The launcher EXE now has an embedded Xeis icon and Windows file details. The
in-window and taskbar icon uses the same image, even if the art folder is
missing. The launcher can also apply the Xeis mark to `bin\larp.exe` on the
first start; it keeps a backup beside the game executable.

## Measured performance (8 GB VRAM + 16 GB RAM)

Measured from `play.log` on **8 GB VRAM**, **AMD Ryzen 7 5800X**, **16 GB RAM**, 1080p, DLSS Balanced, Xbox Series S profile, FG off (frame-weighted gameplay windows):

| Build | Avg FPS | Median FPS | 1% Low (mean window p99) | Avg CPU `preparing` | Peak VRAM | Notes |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Baseline (`8a6d0535`, `diag`, `--stream-budget 2800`)** | `16.71 FPS` | `18.80 FPS` (`53.2 ms`) | `9.40 FPS` (`106.4 ms`) | `18.3 ms` | `8,223 / 7,070 MB` (`1,505 MB` shared spill) | `2.4M` refused loads/min, late `2.36 s` hitch |
| **`fatlto` + `#5408`/`#5409`/`#5402`/`#5400`/`#5404`/`#5399`/`#5104` + `#3765` + `#2581`** | `24.40 FPS` | `25.38 FPS` (`39.4 ms`) | `17.27 FPS` (`57.9 ms`) | `11.7 ms` | `6,444 / 7,080 MB` | City + highway explosions, `0` errors, `0` stalls |
| **`v0.1.1` (`b2e58701`, + `#3900` + `#2253` + `#4911` + `#5403` + `#1432` + `#392` + `kept_mips_mb=128`)** | **24.99 FPS** | **26.88 FPS** (`37.2 ms`) | **17.81 FPS** (`56.2 ms`) | — | **6,117 / 7,001 MB** (`791 MB` free in heaps) | Best minute `29.5 FPS` (`sessionwatch`) |
| **`v0.1.2` (XeSS 2 FG 2× + `Performance` preset + Vodka/Larp stability & input ports)** | **22.57 FPS** native (**37.03 FPS** FG) | **21.00 FPS** native (**37.60 FPS** FG) | **13.20 FPS** (5s window) | **3.78 ms** | **5,998 / 6,799 MB** (`975 MB` shared) | `50.1 FPS` max FG, `0.0 ms` GPU wait |

- **8 GB VRAM tip:** use `stream_budget = 3000`–`3300` and `kept_mips_mb = 128` to avoid both `2418 MB` auto-cap blurriness and `~6.9 GB` WDDM paging cliffs.
- **16 GB RAM tip:** total system commit can reach `30–32 GB` (`~18.7 GB` from `larp` + background apps). Close heavy background apps and keep Windows pagefile system-managed.
- **12 GB / 16 GB+ VRAM cards:** keep `stream_budget = default` in `options.ini` for full `3977` / `6236 MB` streaming pools; all CPU prep, heap pooling, and shader wins apply directly.

## Known issues

- **`v0.1.3` is the current XeisPort release** (includes `FULL.zip` and `UPDATE.zip`). Report issues on this repo, not upstream LarpCity.
- **Water reflections are still grainy.** The 4x4 tile bug is fixed, but the
  title's low sample count and reflection buffer remain.
- **The first combat scene can hitch.** Combat pipelines are built on first use.
  Run `prewarm.cmd` or relaunch after the pipeline counter reaches 100%.
- **MFG is experimental.** It needs an RTX card and a compatible setup. Some
  scenes can ghost or hitch.
- **16 GB RAM systems can hit high pagefile commit** if browsers/heavy apps run alongside the game.
- **No game art is included.** Save cards show the embedded Xeis fallback.
  Put your own `thumbs` images beside the launcher to use mission-specific
  pictures. Do not redistribute images you do not own.

## Build

Requirements: Windows 10/11 x64, Rust stable, Visual Studio 2022 C++ Build
Tools, `dxc.exe` from the Windows SDK, and `llvm-rc` or `windres` for the
launcher icon.

```powershell
$env:DXC = 'E:\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe'
$env:RUSTFLAGS = '-C target-cpu=x86-64-v3'
cargo test -p larp-gpu
cargo build --profile fatlto -p larp
cargo build --release --manifest-path launcher/Cargo.toml
```

Copy the built `larp.exe` into a full package, then copy
`launcher/target/release/xeis-port-launcher.exe` as `XeisPortLauncher.exe`.
The runtime needs `D3D12\`, `dlss\`, `fsr\`, `streamline\`, `mfg-unlocker\`,
`shader-replace\`, `bin\launch.ps1` and the scripts.

## Credits and license

- **[LarpCity](https://github.com/larpcity/larp)** — the base layer and many
  upstream fixes. GPL-3.0-or-later.
- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and
  contributors — the base of LarpCity. GPL-3.0-or-later.
- **CNF's original `larp`** — the original base, preserved on the
  `stock-original` branch. GPL-3.0-or-later.
- **[Darner](https://github.com/tyr0nsur/Darner)** — input and controller work
  used by LarpCity. GPL-3.0-or-later.
- **DILIH** — the cull-first watch that `LARP_CULL_FIRST` is ported from.
  GPL-3.0.
- **[VODKA](https://github.com/skuza-oss/vodka)** v0.4.15 — source of CPU,
  texture and upscaler ideas. Selected ports are named in this README.
  GPL-3.0-or-later.
- **[GimzzyLarp](https://git.gtahub.st/gimzzy/GimzzyLarp)** V4.5.1 — reference
  for shadow and shader work. Not every change is included. GPL-3.0-or-later.
- **[LarpCity Neo](https://github.com/larpcity/larpcity-neo)** — experimental C++
  edition. Used as an architecture and feature reference only. No Neo code is
  in this build.
- **MFG Unlocker** by dashdogy — the external DLL that enables the DLSS Frame
  Generation route. It is installed by the launcher, not committed here.
- **NVIDIA DLSS / Streamline** and **FidelityFX** runtime files are included
  in the FULL package under their own licenses.

Licensed under **GPL-3.0-or-later**. See [LICENSE](LICENSE).

Upstream documentation and troubleshooting:
[docs](https://github.com/larpcity/larp/tree/main/docs).
