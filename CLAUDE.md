# Monumental

An unofficial PC port of Demon's Souls (PS5, PPSA01341 v01.007.000) for Windows, developed from
Regaliant 0.1.9 (see the README's Origin). The game's x86-64 code runs natively; the PS5 system
libraries are reimplemented (`crates/runtime/src/hle`); the GPU's command stream runs on the CPU
(`crates/runtime/src/gpu`) and its RDNA shaders are translated to SPIR-V
(`crates/rdna/src/translate`).

## Goals, in order

1. Shader compilation: the used shaders' list embedded in the executable, compiled behind a
   "Compiling Shaders" screen before the game starts, everything that would stutter within 5
   minutes, the rest in the background.
2. Load times and memory.
3. A stable 60 fps everywhere, as on the PS5: not 60 with dips to 30.

## Code

- Keep code concise. Write what the task needs and let code grow only when it must; remove dead
  code, unused options and leftovers. Prefer the simplest form that works, never at the cost of
  functionality or performance.
- Formatting follows the original repository's (Regaliant's): 4-space indents, long lines as
  they are, no formatter. Don't reformat code a change does not touch.
- Comments follow the same rule: short, and only for what the code does not make obvious. They
  describe the code as it is: no dated history, no plans or milestones, no restating the code.
- `// SAFETY: FFI` on unsafe blocks that are unsafe only because of FFI.

## Changes

- Measure before rewriting and verify after: the benchmark (`--prepare-play bench`) for frames,
  loads and memory; the compile bench (`--compile-bench`, dev build) for shader compile time.
- Any translator change: check `dsport.exe --translation-fingerprint`. A changed fingerprint
  makes every player prepare shaders again, so change it only on purpose.
- Commit directly on `main`, finished and verified work only (no notes or handoffs).
- Nothing machine-specific in the repository: no local install folders, user folders or tool
  locations, in code, scripts or docs.

## Build and test

- `scripts\cargo.ps1 build --release` (ships `target\release\dsport.exe` as `monumental.exe`).
- `scripts\cargo.ps1 test --workspace --release`.
- Dev tools (`--features dev`): build into `target\dev-build` with `cargo.exe` directly
  (`CARGO_HOME=<repo>\.cargo-home`, `CARGO_TARGET_DIR=<repo>\target\dev-build`);
  `scripts\cargo.ps1` always writes to `target`.
- `scripts\install-local.ps1` installs into a game folder for testing; `scripts\package.ps1`
  makes a release zip, signed with `-SigningKey` (the update key's private half never goes in
  Git).
- Run tools from a checkout with `DSPORT_HOME=<folder>` holding a `game.txt`, never against a
  player's `user` folder. Run `dsport.exe` from a shell that waits for it (Bash, with output
  piped).
- `.gitattributes` keeps LF in the working tree (CRLF for `.cmd` and `.bat`).
