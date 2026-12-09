# check-public.ps1: the check before a push. This folder is the public project; only what lies
# outside private\ and CLAUDE.local.md (both ignored by git) is public. The script changes
# nothing, contacts nothing and never pushes.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\check-public.ps1
#
# What it checks:
#   1. No tracked file lies under private\, and CLAUDE.local.md is not tracked.
#   2. Every tracked file, as it is in the working folder, against every kind in the private word
#      list (export-private-words.txt in the private folder: BEVEL95_PRIVATE, default this
#      checkout's untracked private\; kind|regex per line). A hit names the kind, the file and the
#      line, never the text itself. Without the list it stops: the list is never tracked, so that
#      it is never published. One exemption: binary picture data in art\assets and the tests'
#      golden pictures (core\tests\golden\*.png) is not searched for the general shape of an
#      e-mail address (chance bytes fall into it), only for the rest of the list (see
#      `$pictureData` below).
#   3. The commits not yet pushed (those that no remote branch known here holds): every author
#      and committer must be the public identity, and no message may hold a private word or a
#      note about an AI helper (Co-Authored-By, "Generated with"). The one exception: a message
#      line that is exactly "Co-authored-by: <entry>" for an entry of `$CoAuthors` below (a person
#      agreed to be credited, by their GitHub no-reply address) is taken out before those scans.
#      The script checks the entries and itself (`Test-CoAuthorRule`) every time it starts.
#      One more exception: an author or committer listed in `$AcceptedOutside` (the outside author
#      of a pull request the owner decided to take) passes, but only on a commit that a merge commit
#      of the public identity brings in; their messages and lines are scanned like any other.
#   4. Every line those commits add, file by file, against the same list (a private word committed
#      and then removed in a later commit would still go public in the history).
#   5. Every file name those commits add or change, and the bytes of every binary file they add or
#      change, as committed (git shows no lines of a binary file). Tag messages are not scanned.
# Exit code 0 when all is clean, 1 when anything was found.
param(
    [string]$Name = 'madkmedia',
    [string]$Email = '358349870+madkmedia@users.noreply.github.com'
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Split-Path -Parent $PSScriptRoot)).Path
$private = if ($env:BEVEL95_PRIVATE) { $env:BEVEL95_PRIVATE } else { Join-Path $root 'private' }
$failed = 0

# The people agreed to be credited in a commit message, each exactly as its trailer names them
# (the login, then its GitHub no-reply address in angle brackets). An entry is added only on the owner's word: it
# puts a name into the public history. Never an AI helper or a bot (refused below). (The at sign
# is put in by `$at`, so that this file holds no address for section 2 to find.)
$at = [char]64
$CoAuthors = @(
    "mattisking <412168+mattisking${at}users.noreply.github.com>",
    "ThePfeiffenator <306883484+ThePfeiffenator${at}users.noreply.github.com>"
)
# The outside authors of pull requests the owner decided to take, each exactly as their commits
# name them (author and committer). Allowed ONLY for commits that a merge commit made by the public
# identity brings in (reachable from its second parent, not from its first); anywhere else such an
# identity fails as before. An entry is added only on the owner's word, never an AI helper or a bot.
# (The at sign again by `$at`.)
$AcceptedOutside = @(
    "mflr0 <mflr0${at}onionmail.org>"
)
$coAuthorShape = '^(?<login>[A-Za-z0-9-]{1,39}) <\d+\+\k<login>\x40users\.noreply\.github\.com>$'
$aiName = '(?i)claude|anthropic|copilot|openai|gpt|gemini|\[bot\]'
$aiNote = '(?im)^\s*co-authored-by:|generated with'
foreach ($entry in $AcceptedOutside) {
    if ($entry -match $aiName -or $entry -notmatch '^[^<>]+ <[^<>\s]+\x40[^<>\s]+>$') { throw "Stopped: '$entry' in `$AcceptedOutside is not a name with an address, or names an AI helper or a bot." }
}

# Whether an entry may stand in `$CoAuthors`: a GitHub login with its own no-reply address, and no
# AI helper's or bot's name anywhere in it.
function Test-CoAuthorEntry([string]$entry) {
    ($entry -cmatch $coAuthorShape) -and -not ($entry -match $aiName)
}
foreach ($entry in $CoAuthors) {
    if (-not (Test-CoAuthorEntry $entry)) { throw "Stopped: '$entry' in `$CoAuthors is not a person's GitHub login with its no-reply address, or names an AI helper or a bot." }
}

# A commit message without its agreed co-author lines: only lines that are exactly
# "Co-authored-by: <entry>" (case and every character as written, the whole line) go.
function Remove-AgreedCoAuthors([string]$message) {
    $agreed = @($CoAuthors | ForEach-Object { "Co-authored-by: $_" })
    $kept = foreach ($line in ($message -split "`n")) {
        if (@($agreed | Where-Object { $_ -ceq $line }).Count -gt 0) { continue }
        $line
    }
    @($kept) -join "`n"
}

# The rule proven on made-up messages each time the script starts: the agreed line passes; the same
# line with another address, another login, other case or a word after it, and any AI helper's line,
# are still refused; an AI helper or a bot can never be an entry.
function Test-CoAuthorRule {
    $agreed = "Co-authored-by: $($CoAuthors[0])"
    $passes = @("A change`n`n$agreed", "A change`n`n$agreed`n")
    $noreply = "${at}users.noreply.github.com"
    $refused = @(
        "A change`n`nCo-authored-by: mattisking <412168+someone$noreply>",
        "A change`n`nCo-authored-by: mattisking <999+mattisking$noreply>",
        "A change`n`nCo-authored-by: someone <412168+someone$noreply>",
        "A change`n`nco-authored-by: $($CoAuthors[0])",
        "A change`n`nCo-authored-by: Mattisking <412168+Mattisking$noreply>",
        "A change`n`n$agreed and others",
        "A change`n`n $agreed",
        "A change`n`nCo-authored-by: Claude <noreply${at}anthropic.com>",
        "A change`n`nCo-Authored-By: Claude Opus 5.5 <noreply${at}anthropic.com>",
        "A change`n`n$agreed`nCo-authored-by: copilot <1+copilot$noreply>",
        "A change`n`nGenerated with an AI helper`n$agreed"
    )
    $wrong = 0
    foreach ($m in $passes) { if ((Remove-AgreedCoAuthors $m) -match $aiNote) { $wrong++ } }
    foreach ($m in $refused) { if (-not ((Remove-AgreedCoAuthors $m) -match $aiNote)) { $wrong++ } }
    foreach ($e in @("claude <123+claude$noreply>", "copilot-bot <9+copilot-bot$noreply>", "gpt4 <5+gpt4$noreply>",
            "dependabot[bot] <49699333+dependabot[bot]$noreply>", "mattisking <412168+someone$noreply>",
            "mattisking <mattisking${at}example.org>")) {
        if (Test-CoAuthorEntry $e) { $wrong++ }
    }
    if ($wrong) { throw "Stopped: the co-author rule's own check failed in $wrong case(s); nothing was checked." }
    Write-Host "The co-author rule's own check: $($passes.Count + $refused.Count + 6) cases as they must be."
}
Test-CoAuthorRule

# The private word list.
$wordsFile = Join-Path $private 'export-private-words.txt'
if (-not (Test-Path -LiteralPath $wordsFile -PathType Leaf)) {
    throw "Stopped: the private word list $wordsFile is missing, so nothing could be checked. It lists the private words (kind|regex per line)."
}
$kinds = @(Get-Content -LiteralPath $wordsFile | Where-Object { $_.Trim() -and -not $_.StartsWith('#') } | ForEach-Object {
    $kind, $regex = $_ -split '\|', 2
    if (-not $regex) { throw "Stopped: a line of $wordsFile has no 'kind|regex' shape." }
    [pscustomobject]@{ Kind = $kind.Trim(); Regex = [regex]::new($regex, 'IgnoreCase') }
})
if ($kinds.Count -eq 0) { throw "Stopped: $wordsFile lists nothing." }

# 1. What is tracked.
$tracked = @(git -C $root -c core.quotepath=off ls-files)
if ($LASTEXITCODE -ne 0) { throw "Stopped: git could not list the tracked files." }
$wrong = @($tracked | Where-Object { $_ -like 'private/*' -or $_ -ieq 'CLAUDE.local.md' })
foreach ($w in $wrong) { Write-Host "  PRIVATE FILE TRACKED: $w" -ForegroundColor Red; $failed++ }

# 2. The tracked files' contents (and their paths).
$latin = [Text.Encoding]::GetEncoding(28591)
# The one exemption (brief 120): binary picture data in art\assets (Windows' pictures and letters as
# raw pixels: .rgba, .png, .glyphs, .i4, .palrle) is not searched for the SHAPE of an e-mail
# address, because a few random bytes (a digit, the at sign, a letter, a dot, two letters) fall into
# that shape by chance (six did, in art/assets/seven/orb-150-pm.rgba). The shape is the list's
# e-mail kind that matches any address (a made-up one, built below so that this file holds none);
# every other kind of the list, the owner's own addresses included, is still searched in those
# files, and every text or source file is searched for everything, the shape included.
# The tests' golden pictures (compressed pixels drawn by the tests themselves) are the same case:
# six bytes of core/tests/golden/winxp-folder-header-hot.png fell into the shape on 2026-12-09.
$pictureData = '^(art/assets/.*\.(rgba|png|glyphs|i4|palrle)|core/tests/golden/.*\.png)$'
$madeUp = 'someone' + [char]64 + 'example.org'
$shapeOnly = @($kinds | Where-Object { $_.Kind -ieq 'e-mail' -and $_.Regex.IsMatch($madeUp) })
function Scan([string]$text, [string]$where, [bool]$pixels = $false) {
    $n = 0
    foreach ($k in $kinds) {
        if ($pixels -and $shapeOnly -contains $k) { continue }
        # The public identity's own no-reply address is public (it is on every commit).
        $found = @($k.Regex.Matches($text) | Where-Object { $_.Value -ine $Email })
        if ($found.Count -eq 0) { continue }
        $n += $found.Count
        $lines = @($found | ForEach-Object { ($text.Substring(0, $_.Index) -split "`n").Count } | Select-Object -Unique -First 10)
        Write-Host ("  PRIVATE: {0} x{1} in {2}, line(s) {3}" -f $k.Kind, $found.Count, $where, ($lines -join ', ')) -ForegroundColor Red
    }
    $n
}
$scanned = 0
foreach ($rel in $tracked) {
    $path = Join-Path $root ($rel -replace '/', '\')
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { continue }
    $failed += Scan $latin.GetString([IO.File]::ReadAllBytes($path)) $rel ($rel -match $pictureData)
    $failed += Scan $rel "the name of $rel"
    $scanned++
}
Write-Host "Scanned $scanned tracked files against $($kinds.Count) patterns."

# 3. The commits not yet pushed.
git -C $root rev-parse --verify --quiet HEAD | Out-Null
if ($LASTEXITCODE -ne 0) {
    Write-Host "No commit yet: no author to check."
} else {
    $range = @('HEAD', '--not', '--remotes')
    $count = [int](git -C $root rev-list --count @range)
    Write-Host "Commits not yet pushed: $count. Their authors and committers:"
    $public = "$Name <$Email>"
    # The commits that merge commits of the public identity bring in (from the merge's second
    # parent, not reachable from its first): only there may an accepted outside author stand.
    $merged = @{}
    foreach ($row in @(git -C $root log --merges --format="%H|%P|%an <%ae>|%cn <%ce>" @range)) {
        $hash, $parents, $author, $committer = $row -split '\|', 4
        $p = @($parents -split ' ')
        if ($p.Count -ne 2 -or $author -cne $public -or $committer -cne $public) { continue }
        foreach ($c in @(git -C $root rev-list $p[1] --not $p[0])) { $merged[$c] = $true }
    }
    $seen = @{}
    $outside = 0
    foreach ($row in @(git -C $root log --format="%H|%an <%ae>|%cn <%ce>" @range)) {
        $hash, $author, $committer = $row -split '\|', 3
        foreach ($p in @($author, $committer)) {
            if ($p -ceq $public) {
                if (-not $seen.ContainsKey($p)) { Write-Host "  $p"; $seen[$p] = $true }
            } elseif ($merged.ContainsKey($hash) -and @($AcceptedOutside | Where-Object { $_ -ceq $p }).Count -gt 0) {
                $outside++
            } else {
                Write-Host "  NOT THE PUBLIC IDENTITY: one author or committer of $($hash.Substring(0, 7)) (not shown here: see git log)" -ForegroundColor Red; $failed++
            }
        }
    }
    if ($outside) { Write-Host "  ($outside author/committer entries are accepted outside authors of pull requests merged by the public identity: `$AcceptedOutside)" }
    $added = 0
    $binaries = 0
    foreach ($hash in @(git -C $root rev-list @range)) {
        # Without the agreed co-author lines (`$CoAuthors`); everything else is scanned as before.
        $message = Remove-AgreedCoAuthors ((git -C $root log -1 --format=%B $hash) -join "`n")
        $failed += Scan $message "the message of $($hash.Substring(0, 7))"
        if ($message -match $aiNote) {
            Write-Host "  AI NOTE in the message of $($hash.Substring(0, 7))" -ForegroundColor Red; $failed++
        }
        # 4. Every line each unpushed commit ADDS (the audit of 2026-12-02, finding 9): a private
        # word committed and removed again in a later commit is gone from the working files, but
        # it would go public in the history. Per file, so the picture data keeps its exemption;
        # binary files (git shows no lines of them) are covered by the working files' scan.
        # A file's header is taken only between its "diff --git" line and its first "@@" (the
        # review of 2026-12-03, C6: an added line that starts with "++" looked like a header).
        $file = ''
        $inHeader = $false
        $lines = @{}
        foreach ($line in @(git -C $root -c core.quotepath=off show --format= --unified=0 --no-color --no-ext-diff --no-renames $hash)) {
            if ($line.StartsWith('diff --git ')) { $inHeader = $true; $file = ''; continue }
            if ($inHeader) {
                if ($line.StartsWith('+++ ')) { $file = $line.Substring(4) -replace '^b/', '' }
                elseif ($line.StartsWith('@@')) { $inHeader = $false }
                continue
            }
            if ($line.StartsWith('+') -and $file) {
                if (-not $lines.ContainsKey($file)) { $lines[$file] = New-Object Text.StringBuilder }
                [void]$lines[$file].AppendLine($line.Substring(1))
            }
        }
        foreach ($f in $lines.Keys) {
            $failed += Scan $lines[$f].ToString() "the lines $($hash.Substring(0, 7)) adds to $f" ($f -match $pictureData)
            $added++
        }
        # 5. Every file NAME the commit adds or changes (also one renamed or removed later), and
        # the bytes of every binary file it adds or changes, as committed (the review of
        # 2026-12-03, C6: git shows no lines of a binary file, and a name taken away later was
        # never seen by section 2).
        foreach ($row in @(git -C $root -c core.quotepath=off diff-tree --no-commit-id -r --numstat --diff-filter=AMR --no-renames $hash)) {
            $parts = $row -split "`t", 3
            if ($parts.Count -lt 3) { continue }
            $f = $parts[2]
            $failed += Scan $f "a file name $($hash.Substring(0, 7)) adds ($f)"
            if ($parts[0] -eq '-' -and $parts[1] -eq '-') {
                $tmp = [IO.Path]::GetTempFileName()
                try {
                    $p = Start-Process -FilePath git -ArgumentList @('-C', "`"$root`"", 'cat-file', 'blob', "${hash}:`"$f`"") -NoNewWindow -Wait -PassThru -RedirectStandardOutput $tmp
                    if ($p.ExitCode -eq 0) {
                        $failed += Scan $latin.GetString([IO.File]::ReadAllBytes($tmp)) "the binary file $f as $($hash.Substring(0, 7)) has it" ($f -match $pictureData)
                        $binaries++
                    }
                } finally { Remove-Item -LiteralPath $tmp -ErrorAction SilentlyContinue }
            }
        }
    }
    Write-Host "Scanned the added lines, the file names and the binary files ($binaries) of every unpushed commit ($added file change(s)). Tag messages are not scanned (no tag is pushed without the owner's word)."
}

if ($failed) {
    Write-Host "Found $failed problem(s): DO NOT PUSH. Repair them first." -ForegroundColor Red
    exit 1
}
Write-Host ("Clean: nothing private found, every unpushed commit is the public identity's{0}. Nothing was pushed." -f $(if ($outside) { " (or an accepted outside author's, in a pull request it merged)" } else { '' }))
