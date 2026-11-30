# Formats the workspace with the pinned nightly rustfmt (rustfmt.toml's comment wrapping is
# nightly-only, and stable rustfmt breaks some expressions differently). `-Check` only reports.
param([switch]$Check)
$toolchain = 'nightly-2026-10-20'
$root = Split-Path -Parent $PSScriptRoot
$extra = @()
if ($Check) { $extra += '--check' }
& cargo "+$toolchain" fmt --all --manifest-path (Join-Path $root 'Cargo.toml') @extra
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
# Included by the build scripts, so not part of any crate that `cargo fmt` walks.
$icon = Join-Path $root 'crates\icon_res.rs'
$iconArgs = @('--edition', '2024') + $extra + @($icon)
& rustup run $toolchain rustfmt @iconArgs
exit $LASTEXITCODE
