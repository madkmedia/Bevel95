# release.ps1: makes the one file a stranger downloads (docs/decisions.md, "Bevel95 Setup").
#   - REFUSES when the working tree differs from the commit (a changed tracked file, or a file git
#     does not know that is not ignored: either could enter the build), and when HEAD changed
#     while it built (the audit of 2026-12-02, finding 4: it only warned, and a release could hold
#     code that no commit holds, under a commit's name)
#   - runs `cargo test --workspace` and Clippy as GitHub's check does, and refuses on a failure
#   - builds every program in release mode
#   - makes the shared art file bevel95.dat (core/examples/artfile.rs)
#   - appends the nine companions and the art file to the bar's own program, each with its SHA-256
#     fingerprint (core/src/package.rs says how; core/examples/pack.rs does it and reads the result back)
#   - writes it to private\dist\<build>\Bevel95-<version>.exe and prints its size and SHA-256
# Nothing is installed, started or published, and nothing that is already in private\ is changed:
# if that file exists, the script stops (move it away first).
#
# Run it (from anywhere):
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\release.ps1
# A rehearsal (-Rehearsal) skips the tests, Clippy and the refusals, and writes its files to
# private\dist\<build>-rehearsal instead: never a file to publish.
param([switch]$Rehearsal)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
$manifest = Join-Path $root "Cargo.toml"
# cargo takes .cargo\config.toml (the statically linked C runtime) from the folder it is started
# in, not from the manifest's folder: start it in the project's root, wherever this was run from.
Set-Location -LiteralPath $root

$meta = & $cargo metadata --format-version 1 --no-deps --manifest-path $manifest | ConvertFrom-Json
$version = ($meta.packages | Where-Object { $_.name -eq "bevel95" }).version
$build = (& git -C $root rev-parse --short=7 HEAD).Trim()
if ($LASTEXITCODE -ne 0 -or !$build) { $build = "unknown" }
$head = (& git -C $root rev-parse HEAD).Trim()
# What differs from the commit: changed tracked files and files git does not know (ignored ones,
# private\ and target\ among them, are not listed).
function Get-Differences { @(& git -C $root -c core.quotepath=off status --porcelain --untracked-files=all) }
if (-not $Rehearsal) {
    $differences = Get-Differences
    if ($differences.Count -gt 0) {
        throw "Refused: the working tree differs from commit $build in $($differences.Count) file(s) (git status shows which). Commit or put them away first; a release holds exactly one commit. (A rehearsal: -Rehearsal.)"
    }
    & $cargo test --workspace --manifest-path $manifest
    if ($LASTEXITCODE -ne 0) { throw "Refused: cargo test --workspace failed; no release was made." }
    & $cargo clippy --workspace --all-targets --manifest-path $manifest -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw "Refused: Clippy found something (as GitHub's check would); no release was made." }
}
$dist = Join-Path $root ("private\dist\" + $(if ($Rehearsal) { "$build-rehearsal" } else { $build }))
$out = Join-Path $dist "Bevel95-$version.exe"
if (Test-Path -LiteralPath $out) { throw "$out exists already; move it away first (nothing was changed)." }

# No other cargo or compiler may run meanwhile: another checkout or a test run building into the
# same build folder could replace the programs between this build and the packing (the review of
# 2026-12-03, C7). Their fingerprints are also taken right after the build and compared after the
# packing.
$others = @(Get-Process -Name cargo, rustc -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $PID })
if ($others.Count -gt 0) { throw "Refused: $($others.Count) other cargo or rustc process(es) run now and may build into the same folder; wait until they end (nothing was changed)." }
& $cargo build --workspace --release --manifest-path $manifest
if ($LASTEXITCODE -ne 0) { throw "The build failed; no release was made." }
# What was built is still that commit, and nothing changed meanwhile.
if (-not $Rehearsal) {
    if ((& git -C $root rev-parse HEAD).Trim() -ne $head) { throw "Refused: HEAD changed while the programs were built; run the release again." }
    if ((Get-Differences).Count -gt 0) { throw "Refused: the working tree changed while the programs were built; run the release again." }
}
$release = Join-Path $meta.target_directory "release"
$companions = @("bevel-help.exe", "folders.exe", "minefield.exe", "solitaire.exe", "hearts.exe", "calculator.exe", "explorer-web.exe", "paint.exe", "notepad.exe", "mail.exe")
$files = @("bevel95.exe") + $companions | ForEach-Object { Join-Path $release $_ }
foreach ($file in $files) { if (!(Test-Path -LiteralPath $file -PathType Leaf)) { throw "The build did not produce $file." } }
# Never a program built by cargo test (the third safety review of 2026-11-18, suspected 1); the
# packing checks again (core/examples/pack.rs).
. (Join-Path $PSScriptRoot "no-test-build.ps1")
Assert-NoTestBuild $files "packed"
# The shared art file (docs/decisions.md, "The shared art file"), made by its one maker from this
# build's pictures and the bar's build stamp; the one file carries it once, after the companions.
$art = Join-Path $release "bevel95.dat"
& $cargo run --quiet --release --manifest-path $manifest -p bevel-core --example artfile -- $art (Join-Path $release "bevel95.exe")
if ($LASTEXITCODE -ne 0) { throw "The art file could not be made; no release was made." }
$built = @(@($files) + $art | ForEach-Object { (Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash })

New-Item -ItemType Directory -Force $dist | Out-Null
& $cargo run --quiet --release --manifest-path $manifest -p bevel-core --example pack -- $out @files $art
if ($LASTEXITCODE -ne 0) { throw "The one file could not be made." }
$packed = @(@($files) + $art | ForEach-Object { (Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash })
if (($built -join '|') -ne ($packed -join '|')) {
    Remove-Item -LiteralPath $out -ErrorAction SilentlyContinue
    throw "Refused: a program in the build folder changed between the build and the packing (another build?); the one file was taken away. Run the release again."
}

$item = Get-Item -LiteralPath $out
$hash = (Get-FileHash -LiteralPath $out -Algorithm SHA256).Hash.ToLowerInvariant()
Write-Host ""
Write-Host "Made $($item.FullName)"
Write-Host ("  {0:N0} bytes ({1:N1} MB)" -f $item.Length, ($item.Length / 1MB))
Write-Host "  SHA-256 $hash"

# The portable zip beside it (the owner, 2026-11-23: "Yes, add the zip"; since 2026-12-03 the only
# way to a portable copy, Setup no longer makes one; docs/decisions.md, "Bevel95 Setup"): bevel95.exe
# (the bar as a plain program), programs\ with the nine companions, and settings.txt with Bevel95's
# mark (Bevel95's defaults: `pack --settings`). Made with .NET's own zip classes, the
# entries in a fixed order and dated with the commit's time, so the same commit gives the same zip.
# It is written under a temporary name and gets its real name only once its own checks below
# passed; a zip that fails them, and the temporary settings file, are removed whatever happens
# (the review before 0.1.5, C3).
$zip = Join-Path $dist "Bevel95-$version-portable.zip"
if (Test-Path -LiteralPath $zip) { throw "$zip exists already; move it away first (the one file was made)." }
$partial = "$zip.partial"
$settings = Join-Path $dist "settings.txt.portable"
Remove-Item -LiteralPath $partial, $settings -ErrorAction SilentlyContinue
try {
    & $cargo run --quiet --release --manifest-path $manifest -p bevel-core --example pack -- --settings $settings
    if ($LASTEXITCODE -ne 0) { throw "The portable settings.txt could not be made." }
    $time = [long](& git -C $root log -1 --format=%ct HEAD)
    # A zip cannot hold a date before 1980: without the commit's time, nothing is made.
    if ($LASTEXITCODE -ne 0 -or $time -lt 315532800) { throw "The commit's time could not be read; no zip was made." }
    $when = [DateTimeOffset]::FromUnixTimeSeconds($time)
    $entries = @(, @("bevel95.exe", (Join-Path $release "bevel95.exe")))
    $entries += , @("bevel95.dat", $art)
    foreach ($c in $companions) { $entries += , @("programs/$c", (Join-Path $release $c)) }
    $entries += , @("settings.txt", $settings)
    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $stream = [IO.File]::Open($partial, [IO.FileMode]::CreateNew)
    try {
        $archive = New-Object IO.Compression.ZipArchive($stream, [IO.Compression.ZipArchiveMode]::Create)
        foreach ($e in $entries) {
            $entry = $archive.CreateEntry($e[0], [IO.Compression.CompressionLevel]::Optimal)
            $entry.LastWriteTime = $when
            $w = $entry.Open()
            $bytes = [IO.File]::ReadAllBytes($e[1])
            $w.Write($bytes, 0, $bytes.Length)
            $w.Dispose()
        }
        $archive.Dispose()
    } finally { $stream.Dispose() }

    # The zip checks its own work: each program equals the one file's part of the same name (by
    # the fingerprints `pack --check` prints), the bar's stamp says this version and commit,
    # settings.txt holds Bevel95's mark, and nothing else is in it.
    $parts = @{}
    $stampVersion = ''; $stampBuild = ''
    foreach ($line in (& $cargo run --quiet --release --manifest-path $manifest -p bevel-core --example pack -- --check $out)) {
        if ($line -match '^\s+(\S+)\s+\d+ bytes\s+sha256 ([0-9a-f]{64})') { $parts[$Matches[1]] = $Matches[2] }
        if ($line -match 'build stamp: version (\S+) build (\S+)') { $stampVersion = $Matches[1]; $stampBuild = $Matches[2] }
    }
    if ($stampVersion -ne $version -or $stampBuild -ne $build) { throw "The bar's stamp says '$stampVersion $stampBuild', not '$version $build'." }
    $check = [IO.Compression.ZipFile]::OpenRead($partial)
    try {
        $names = @($check.Entries | ForEach-Object FullName)
        $want = @($entries | ForEach-Object { $_[0] })
        if (($names -join '|') -ne ($want -join '|')) { throw "The zip holds $($names -join ', ') instead of $($want -join ', ')." }
        $sha = [Security.Cryptography.SHA256]::Create()
        foreach ($entry in $check.Entries) {
            $s = $entry.Open(); $ms = New-Object IO.MemoryStream; $s.CopyTo($ms); $s.Dispose()
            $bytes = $ms.ToArray()
            if ($entry.FullName -eq 'settings.txt') {
                if (-not [Text.Encoding]::UTF8.GetString($bytes).StartsWith('# Bevel95 settings')) { throw "The zip's settings.txt has no mark." }
                continue
            }
            $digest = -join ($sha.ComputeHash($bytes) | ForEach-Object { $_.ToString('x2') })
            if ($parts[$entry.FullName] -ne $digest) { throw "The zip's $($entry.FullName) is not the one file's part." }
        }
    } finally { $check.Dispose() }
    Move-Item -LiteralPath $partial -Destination $zip
} catch {
    Remove-Item -LiteralPath $partial -ErrorAction SilentlyContinue
    throw "No portable zip was made: $_"
} finally {
    Remove-Item -LiteralPath $settings -ErrorAction SilentlyContinue
}
$zipItem = Get-Item -LiteralPath $zip
Write-Host ""
Write-Host "Made $($zipItem.FullName)"
Write-Host ("  {0:N0} bytes ({1:N1} MB); {2} files, each the one file's own; dated {3:u}" -f $zipItem.Length, ($zipItem.Length / 1MB), $entries.Count, $when.UtcDateTime)
Write-Host "  SHA-256 $((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant())"
