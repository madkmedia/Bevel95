# xp-kit.ps1: brings the XP masters (4x PNGs with a see-through channel) into art\assets\xp4 as
# the raw RGBA files the program is built with (brief 121: XP upscaled above size 1).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\dev\xp-kit.ps1 [-Kit <folder>]
#
# The kit folder defaults to $env:BEVEL95_PRIVATE\probes\xp-assets\v1-kit (or private\... in this
# checkout). To replace a master: put the new PNG in the kit under the same file name (it must be
# exactly 4 times its 1x part, as before), run this script, then build and install as always
# (tools\install.ps1). Every file is checked for its size; nothing else is changed.
param([string]$Kit = '')
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if (-not $Kit) {
    $private = if ($env:BEVEL95_PRIVATE) { $env:BEVEL95_PRIVATE } else { Join-Path $root 'private' }
    $Kit = Join-Path $private 'probes\xp-assets\v1-kit'
}
$out = Join-Path $root 'art\assets\xp4'
New-Item -ItemType Directory -Force $out | Out-Null
Add-Type -AssemblyName System.Drawing
# kit file, art name, 1x width, 1x height
$parts = @(
    @('start-button-normal-4x.png', 'start-button-normal', 99, 33),
    @('start-button-hot-4x.png', 'start-button-hot', 99, 33),
    @('start-button-pressed-4x.png', 'start-button-pressed', 99, 33),
    @('start-word-4x.png', 'start-word', 41, 16),
    @('start-word-shadow-4x.png', 'start-word-shadow', 41, 16),
    @('start-flag-PLACEHOLDER-4x.png', 'start-flag', 25, 20),
    @('taskbar-background-4x.png', 'taskbar', 50, 28),
    @('task-button-normal-4x.png', 'task-button-normal', 26, 28),
    @('task-button-hot-4x.png', 'task-button-hot', 26, 28),
    @('task-button-in-front-4x.png', 'task-button-in-front', 26, 28),
    @('task-button-in-front-hot-4x.png', 'task-button-in-front-hot', 26, 28),
    @('task-button-flashing-4x.png', 'task-button-flashing', 26, 28),
    @('tray-background-4x.png', 'tray', 110, 28),
    @('start-menu-user-band-4x.png', 'menu-band', 120, 63),
    @('user-picture-frame-4x.png', 'menu-user-frame', 55, 55),
    @('start-menu-left-column-4x.png', 'menu-left', 156, 4),
    @('start-menu-right-column-4x.png', 'menu-right', 180, 6),
    @('start-menu-all-programs-row-4x.png', 'menu-more', 4, 2),
    @('all-programs-arrow-normal-4x.png', 'menu-more-arrow-normal', 16, 24),
    @('all-programs-arrow-hot-4x.png', 'menu-more-arrow-hot', 16, 24),
    @('start-menu-bottom-band-4x.png', 'menu-logoff', 97, 39),
    @('quick-button-4x.png', 'quick-button', 13, 168),
    @('tray-chevron-closed-normal-4x.png', 'tray-chevron-closed-normal', 19, 20),
    @('tray-chevron-closed-hot-4x.png', 'tray-chevron-closed-hot', 19, 20),
    @('tray-chevron-closed-pressed-4x.png', 'tray-chevron-closed-pressed', 19, 20),
    @('tray-chevron-open-normal-4x.png', 'tray-chevron-open-normal', 19, 20),
    @('tray-chevron-open-hot-4x.png', 'tray-chevron-open-hot', 19, 20),
    @('tray-chevron-open-pressed-4x.png', 'tray-chevron-open-pressed', 19, 20)
)
foreach ($p in $parts) {
    $file = Join-Path $Kit $p[0]
    if (-not (Test-Path -LiteralPath $file)) { throw "missing in the kit: $($p[0])" }
    $b = [Drawing.Bitmap]::new($file)
    try {
        $w = 4 * $p[2]; $h = 4 * $p[3]
        if ($b.Width -ne $w -or $b.Height -ne $h) { throw "$($p[0]) is $($b.Width)x$($b.Height), not 4 times $($p[2])x$($p[3])" }
        $data = $b.LockBits([Drawing.Rectangle]::new(0, 0, $w, $h), 'ReadOnly', [Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $bytes = New-Object byte[] ($w * $h * 4)
        [Runtime.InteropServices.Marshal]::Copy($data.Scan0, $bytes, 0, $bytes.Length)
        $b.UnlockBits($data)
        # BGRA (straight alpha, as GDI+ reads it) to RGBA
        for ($i = 0; $i -lt $bytes.Length; $i += 4) { $t = $bytes[$i]; $bytes[$i] = $bytes[$i + 2]; $bytes[$i + 2] = $t }
        [IO.File]::WriteAllBytes((Join-Path $out "$($p[1]).rgba"), $bytes)
        "  $($p[1]).rgba  ($w x $h)"
    } finally { $b.Dispose() }
}
# The icons (brief 122): every native size of each icon in the kit's icons folder, as XP stores it
# (not 4x masters: <icon>-<size>.png, square, the icon's own alpha), to art\assets\xp4\icons. A new
# icon also needs its lines in art\src\xp.rs and in the private art inventory.
$icons = Join-Path $Kit 'icons'
$iconsOut = Join-Path $out 'icons'
New-Item -ItemType Directory -Force $iconsOut | Out-Null
$n = 0
foreach ($f in Get-ChildItem -LiteralPath $icons -Filter '*.png' | Sort-Object Name) {
    if ($f.BaseName -notmatch '^[a-z0-9-]+-(16|24|32|48)$') { throw "an icon's name must end in its size: $($f.Name)" }
    $size = [int]$Matches[1]
    $b = [Drawing.Bitmap]::new($f.FullName)
    try {
        if ($b.Width -ne $size -or $b.Height -ne $size) { throw "$($f.Name) is $($b.Width)x$($b.Height), not $size square" }
        $data = $b.LockBits([Drawing.Rectangle]::new(0, 0, $size, $size), 'ReadOnly', [Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $bytes = New-Object byte[] ($size * $size * 4)
        [Runtime.InteropServices.Marshal]::Copy($data.Scan0, $bytes, 0, $bytes.Length)
        $b.UnlockBits($data)
        for ($i = 0; $i -lt $bytes.Length; $i += 4) { $t = $bytes[$i]; $bytes[$i] = $bytes[$i + 2]; $bytes[$i + 2] = $t }
        [IO.File]::WriteAllBytes((Join-Path $iconsOut "$($f.BaseName).rgba"), $bytes)
        $n++
    } finally { $b.Dispose() }
}
"  $n icons in art\assets\xp4\icons"
"Done: $($parts.Count) masters and $n icons in art\assets\xp4. Now build and install (tools\install.ps1)."
