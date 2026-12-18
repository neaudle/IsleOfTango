# Create a worktree whose first build is incremental instead of cold.
#   powershell -NoProfile -File scripts/new-worktree.ps1 -Name build-speed [-Branch claude/build-speed] [-Base main] [-Donor <worktree>]
# Location: <project>\Worktrees\Game\<Name> when the standard layout exists (the main checkout is
# <project>\Game), otherwise a sibling folder IsleOfTango-<Name>. Set ISLE_WORKTREES to override.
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
# The main checkout, even when this runs inside another worktree.
$main = Split-Path -Parent (Resolve-Path (git rev-parse --git-common-dir).Trim()).Path
$project = Split-Path -Parent $main
if ($env:ISLE_WORKTREES) { $path = Join-Path $env:ISLE_WORKTREES $Name }
elseif (Test-Path (Join-Path $project "Worktrees")) { $path = Join-Path $project "Worktrees\Game\$Name" }
else { $path = Join-Path $project "IsleOfTango-$Name" }
if (-not $Branch) { $Branch = "work/$Name" }
git worktree add -b $Branch $path $Base
if ($LASTEXITCODE -ne 0) { throw "git worktree add failed" }
if (-not $Donor) { $Donor = $main }
# Copy only the dev-profile build that verify.py uses, not ad-hoc files or release builds.
$src = Join-Path $Donor "target\debug"
if (Test-Path $src) {
    robocopy $src (Join-Path $path "target\debug") /MIR /NFL /NDL /NJH /NJS /NP /MT:16 | Out-Null
    "seeded target\ from $Donor"
} else { "no donor target\ at $src; first build will be cold" }
"worktree ready: $path (branch $Branch)"
