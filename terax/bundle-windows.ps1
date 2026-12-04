# Builds a portable Zed for Windows (terax branch) from a release-fast build and zips it.
#   cargo build --profile release-fast -p zed -p cli
#   terax/bundle-windows.ps1   -> target/release-fast/bundle/Zed-<version>-terax.<build>-windows-x86_64.zip
# Optional: -Build or TERAX_BUILD (release suffix, default 1).
# Layout like upstream's installer (script/bundle-windows.ps1), without the installer.
param([string]$Build = $(if ($env:TERAX_BUILD) { $env:TERAX_BUILD } else { "1" }))
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

$target = if ($env:CARGO_TARGET_DIR) { Join-Path $env:CARGO_TARGET_DIR "release-fast" } else { "target\release-fast" }
$version = (Select-String -Path crates\zed\Cargo.toml -Pattern '^version = "(.*)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$out = Join-Path $target "bundle"
$app = Join-Path $out "Zed"

if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force (Join-Path $app "bin"), (Join-Path $app "x64") | Out-Null
Copy-Item (Join-Path $target "zed.exe") (Join-Path $app "Zed.exe")
# The CLI finds Zed.exe one folder up, as in the installed layout.
Copy-Item (Join-Path $target "cli.exe") (Join-Path $app "bin\zed.exe")

# Newer ConPTY than the one in Windows, the same release upstream bundles.
# Expand-Archive only takes .zip, so the .nupkg is saved under that name.
$nupkg = Join-Path $out "conpty.zip"
Invoke-WebRequest -Uri "https://github.com/microsoft/terminal/releases/download/v1.25.1912.0/Microsoft.Windows.Console.ConPTY.1.25.260710002-preview.nupkg" -OutFile $nupkg
Expand-Archive -Path $nupkg -DestinationPath (Join-Path $out "conpty") -Force
Copy-Item (Join-Path $out "conpty\runtimes\win-x64\native\conpty.dll") (Join-Path $app "conpty.dll")
Copy-Item (Join-Path $out "conpty\build\native\runtimes\x64\OpenConsole.exe") (Join-Path $app "x64\OpenConsole.exe")

$zip = Join-Path $out "Zed-$version-terax.$Build-windows-x86_64.zip"
Compress-Archive -Path $app -DestinationPath $zip
Write-Output $zip
