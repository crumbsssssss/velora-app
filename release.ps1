# Builds the finished program and the setup, in the folder dist.
# The names of your own folders are taken out of the program, so your user name isn't in it.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
# (crt-static: it needs no other file from Microsoft, so it starts on a new Windows too.)
$env:RUSTFLAGS = "-C target-feature=+crt-static --remap-path-prefix=$env:USERPROFILE\.cargo=cargo --remap-path-prefix=$env:USERPROFILE\.rustup=rustup --remap-path-prefix=$PSScriptRoot=velora"
cargo build --release
if ($LASTEXITCODE) { exit $LASTEXITCODE }
New-Item -ItemType Directory -Force dist | Out-Null
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
Copy-Item $target\release\velora-canvas.exe dist\Velora-Canvas-Setup.exe -Force
