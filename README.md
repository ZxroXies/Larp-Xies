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
- **Selected pull requests on this branch:**
  [#5362](https://github.com/larpcity/larp/pull/5362) (warm-start blob index),
  [#5346](https://github.com/larpcity/larp/pull/5346) (old driver cache cleanup)
  and [#5382](https://github.com/larpcity/larp/pull/5382) (keyboard state from
  window events). Earlier selected work from LarpCity includes `#4477`, `#5145`,
  `#4178`, `#3758`, `#3883`, `#3635` and `#3859`.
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
- **The test-5 batch**: 8-shard heap feed, row-band texture detile, the
  WaitOnAddress fence wait, libdeflate 1.27, and committed arena pages.
- **The AVG overlay option** in the small performance panel. It is off by
  default and can be enabled in the launcher settings.
- **The Xeis Port Launcher**: Play and Saves pages, playtime, save previews,
  settings editor, keybinds, MFG and Streamline installs, and update checks.
- **Embedded Xeis art**: the symbol, full logo, background and a save-card
  fallback are inside the EXE. External `logos`, `backgrounds` and `thumbs`
  files are optional overrides. No game art or trademarked logos are included.
- **8 GB VRAM and 16 GB RAM tuning**: low kept-mip cache, texture-at cache off,
  soft mip bias, a 2800 MB stream budget, pager backoff, audio locking,
  recording priority, and a 60 FPS cap. These are defaults for the test PC,
  not a promise of the same FPS on every card.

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

## Known issues

- **The test-5 batch has a worse frame-time tail than the #5145 build.** In the
  city test it was 20.96 average, 20.90 median, 82.0 ms p99 and 11.3 FPS in the
  slowest 1%, against 21.4 / 21.0 / 68.9 ms / 12.2 FPS for #5145. Bisect #3635,
  #4477 and the arena change before calling it stable.
- **Water reflections are still grainy.** The 4x4 tile bug is fixed, but the
  title's low sample count and reflection buffer remain.
- **The first combat scene can hitch.** Combat pipelines are built on first use.
  A relaunch after the pipeline counter reaches 100% is smoother.
- **MFG is experimental.** It needs an RTX card and a compatible setup. Some
  scenes can ghost or hitch.
- **This package is for NVIDIA cards on Windows.** It is tuned and tested on
  an RTX 3060 Ti with 8 GB VRAM and 16 GB system RAM.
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
