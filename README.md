<p align="center"><img src="assets/monumental-logo.png" alt="Monumental" width="560"></p>

<p align="center">
  <a href="https://github.com/v-maxson/Monumental/releases/latest"><img src="https://img.shields.io/badge/Download-Latest%20release-2EA043?style=for-the-badge&logo=github&logoColor=white" alt="Download the latest release" height="48"></a>
</p>

<p align="center"><b><a href="https://github.com/v-maxson/Monumental/releases/latest">Download the latest release</a></b> to play.</p>

Monumental is an unofficial PC port of Demon's Souls (PS5) for Windows. It runs the game's own PS5 program from your copy of the game, with no CPU emulation. The PS5's system libraries are reimplemented for Windows, and the game's graphics run on Vulkan.

**You need your own copy of the game.** Monumental contains no game data, no game code and no keys, and it decrypts nothing. It needs Demon's Souls for PS5 (PPSA01341, or the US release PPSA01342) at version 01.007.000, with its executable and two libraries decrypted. See the [install guide](docs/install.md).

Not affiliated with, endorsed or sponsored by Sony Interactive Entertainment, Bluepoint Games, FromSoftware or any other rights holder. Demon's Souls is a trademark of Sony Interactive Entertainment.

This is an early version.

## Origin

Monumental is a modified version of [Regaliant](https://github.com/SulphurS16/Regaliant) by SulphurS16, taken from its release 0.1.9 (commit `5763f88`, 2026-11-27) and changed since 2026-11-29. It keeps Regaliant's history and license; the changes are in this repository's commit log and the [changelog](CHANGELOG.md). Monumental is developed separately and is not supported by Regaliant's author.

## Features

- No CPU emulation: the game's own x86-64 code runs directly on your processor.
- A PC tab in the game's own SETTINGS screen. Most settings take effect at once.
- Windowed, borderless or exclusive fullscreen with a choice of monitor, resolution and refresh rate.
- 16:9, 16:10, 21:9 and 32:9 without stretching. A wider screen shows more to the sides, and the HUD can stay in a 16:9 or 21:9 area.
- HDR output through the game's own HDR mode.
- NVIDIA DLSS, AMD FSR and Intel XeSS, fed the game's own motion vectors and jitter: upscaling to your screen's resolution (Quality, Balanced, Performance, Ultra Performance) or anti-aliasing at it (Native AA). DLSS needs NVIDIA's DLSS file, which the launcher can download for you.
- Every language of the game's releases, Thai, Korean and Chinese included.
- Render scale, sharpening, quality presets, geometry detail, shadow distance, texture filtering, bloom and vignette.
- A frame rate limit of 30, 60 or uncapped. The game keeps its normal speed at any frame rate.
- A performance overlay with the frame rate, its 1% and 0.1% lows, and the CPU, GPU and memory use.
- Even frame pacing at any refresh rate, with G-SYNC and FreeSync.
- Keyboard and mouse with raw mouse look, a mouse pointer in menus and prompts for the keys you bound. Every key can be changed in the game.
- Xbox and PlayStation controllers with their own button prompts. A DualSense works directly over USB or Bluetooth, without Steam Input.
- 5.1 and 7.1 sound, and headphone output of the game's 3D sound, also through Windows Sonic or Dolby Atmos for Headphones.
- Trophies as achievements with a pop-up and a list.
- A launcher that checks your game files, sets the display before the game starts, prepares the shaders ahead (a few minutes, once), backs up, restores and imports saves, offers a safe mode, and updates Monumental when you choose.
- The game can also be one .zar archive, about two thirds of the folder's size and read in place. The launcher makes one from your game folder ([what you trade](docs/install.md#save-disk-space-with-a-zar-archive)).

## Performance

The game runs at 60 fps in quieter places and about 45 to 55 fps in the busiest ones. The processor's single-core speed matters most.

**Your results may vary.** The numbers below come from one PC, the developer's:

| Part | |
|---|---|
| Processor | AMD Ryzen 7 9700X (8 cores, 16 threads) |
| Graphics | NVIDIA GeForce RTX 5070 (driver 617.42) |
| Memory | 32 GB DDR5-4800 |
| Storage | WD Blue SN5000 2 TB NVMe SSD |
| Windows | Windows 11 Home (build 26300) |

They are from Monumental 0.2.0's built-in benchmark (`monumental.exe --prepare-play bench`), which walks a fixed route through each world's first level and holds three views in each. Settings were the defaults: borderless, 3840x2160 output rendered at 2560x1440, no upscaler, 60 fps limit.

| Level | Average fps | 1% low | First load |
|---|---|---|---|
| Boletaria 1-1 | 45 | 25 | 51 s |
| The Nexus | 57 | 30 | 25 s |
| Stonefang 2-1 | 54 | 23 | 38 s |
| Tower of Latria 3-1 | 44 | 25 | 48 s |
| Shrine of Storms 4-1 | 48 | 25 | 37 s |
| Valley of Defilement 5-1 | 44 | 25 | 43 s |
| **Whole route** | **48** | **28** | |

A frame that misses the 60 Hz screen's 16.7 ms shows for 33 ms, so the 1% lows sit near 30 fps. A level's first load includes compiling the shaders it needs; later loads are faster. Over the route the game used up to 19 GB of memory and 9.9 GB of video memory.

Shader preparation happens once. The first time you press Play, the launcher compiles the shaders played sessions used, from a list that comes with Monumental: about 5.5 minutes on the PC above. After a graphics driver or port update, it compiles them again. Shaders the list does not have are compiled while you play.

## Known issues

- In a window on a 144 or 165 Hz screen the game shows an even 48 or 55 fps. Borderless or fullscreen with G-SYNC or FreeSync, or a 120 Hz screen, gives 60 ([more](docs/settings.md#frame-rate-and-refresh-rate)).
- Shaders the preparation did not meet (rare effects, spells) still compile on first sight, and a level's first arrival can pause briefly.
- A full playthrough has not been tested.
- AMD and Intel graphics cards, HDR screens and 16 GB of memory have not been tested.
- Online features are not available. The game plays offline.

See [all known issues](docs/known-issues.md). Found a bug? Here is [how to report a bug](docs/report-a-bug.md).

## Roadmap

Goals, roughly in order. They are aims, not promises or dates.

- A steady 60 fps everywhere, the busiest places included, then higher frame rates for high-refresh screens.
- Shorter shader preparation, then none. Shaders get compiled in the background while you play, without stutter.
- A native Linux build, once the Windows version runs stable. Until then, Linux, Proton and the Steam Deck are not supported.
- Mod support: a mods folder whose files the game loads in place of its own, so mods never change your game files.
- Online play: messages, bloodstains, co-op and invasions through a community server. This is the biggest goal and the furthest off.

## More

- [Install, update and uninstall](docs/install.md)
- [Controls](docs/controls.md)
- [Settings and saves](docs/settings.md)
- [System requirements](docs/requirements.md)
- [How it works](docs/how-it-works.md)
- [Building from source](docs/building.md)
- [License](docs/license.md)

Monumental is free software under the GNU General Public License version 3 or later, with an additional permission for DLSS and XeSS. See [License](docs/license.md).

Please don't share game files, keys, decrypted files or download links in this project's issues.
