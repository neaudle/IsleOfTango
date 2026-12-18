# Create a worktree whose first build is incremental instead of cold.
#   powershell -NoProfile -File scripts/new-worktree.ps1 -Name build-speed [-Branch claude/build-speed] [-Base main] [-Donor <worktree>]
# Checks the branch out first, then copies a donor worktree's target\ so registry dependencies are
# already compiled. Workspace crates rebuild because the new sources are newer than the donor's
# outputs. Measured: first headless build 42-55 s -> 34 s; first integration run (graphics) 273 s -> 74 s.
# Never share one CARGO_TARGET_DIR between worktrees: Cargo trusts source mtimes for path crates, so a
# worktree can silently reuse another worktree's differing build. Copying keeps each target private.
param(
    [Parameter(Mandatory = $true)][string]$Name,
    [string]$Branch = "",
    [string]$Base = "main",
    [string]$Donor = ""
)
$ErrorActionPreference = "Stop"
$root = (git rev-parse --show-toplevel).Trim()
$path = Join-Path (Split-Path -Parent $root) "IsleOfTango-$Name"
if (-not $Branch) { $Branch = "work/$Name" }
git worktree add -b $Branch $path $Base
if ($LASTEXITCODE -ne 0) { throw "git worktree add failed" }
if (-not $Donor) { $Donor = $root }
$src = Join-Path $Donor "target"
if (Test-Path $src) {
    robocopy $src (Join-Path $path "target") /MIR /NFL /NDL /NJH /NJS /NP /MT:16 | Out-Null
    "seeded target\ from $Donor"
} else { "no donor target\ at $src; first build will be cold" }
"worktree ready: $path (branch $Branch)"
