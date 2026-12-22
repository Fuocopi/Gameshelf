# Run the portable contract directly with rustc. No UI, vendor client or Cargo dependencies.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$target = Join-Path $root 'target'
[void][System.IO.Directory]::CreateDirectory($target)
$source = Join-Path $root 'src/provider_core.rs'
$suffix = if ([System.IO.Path]::DirectorySeparatorChar -eq '\') { '.exe' } else { '' }
$binary = Join-Path $target "m3-provider-core$suffix"
& rustc --edition 2021 --crate-type lib $source -o (Join-Path $target 'libprovider_core.rlib')
if ($LASTEXITCODE -ne 0) { throw 'Provider core failed to build' }
& rustc --edition 2021 --test $source -o $binary
if ($LASTEXITCODE -ne 0) { throw 'Provider tests failed to compile' }
& $binary
if ($LASTEXITCODE -ne 0) { throw 'Provider tests failed' }
