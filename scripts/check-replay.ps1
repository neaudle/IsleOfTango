[CmdletBinding()]
param(
    [string] $CliPath = '',
    [ValidateRange(0, [long]::MaxValue)] [long] $Seed = 42,
    [ValidateRange(2, 52560000)] [int] $EndMinute = 43200,
    [ValidateRange(1, 52559999)] [int] $SplitMinute = 12345,
    [ValidateRange(2, 64)] [int] $Workers = 4,
    [string] $OutputRoot = ''
)
# $PSScriptRoot is empty inside parameter defaults on Windows PowerShell 5.1, so default here.
$root = if ($PSScriptRoot) { $PSScriptRoot } else { Split-Path -Parent $MyInvocation.MyCommand.Path }
if (-not $CliPath) { $CliPath = Join-Path $root '../target/release/sim_cli.exe' }
if (-not $OutputRoot) { $OutputRoot = Join-Path $root '../target/replay-checks' }
$ErrorActionPreference = 'Stop'
if ($SplitMinute -ge $EndMinute) { throw 'SplitMinute must be less than EndMinute.' }
$binary = Get-Item -LiteralPath $CliPath
if ($binary.PSIsContainer) { throw 'CliPath must be the sim_cli executable.' }
$runName = 'seed-{0}-{1}' -f $Seed, [guid]::NewGuid().ToString('N')
$runDir = (New-Item -ItemType Directory -Path (Join-Path $OutputRoot $runName) -Force).FullName
function Invoke-ReplayStep {
    param([string] $Name, [string[]] $Arguments)
    $save = Join-Path $runDir "$Name.save"
    $log = Join-Path $runDir "$Name.log"
    # Retain native diagnostics and check the status ourselves, also on PowerShell 7.
    $PSNativeCommandUseErrorActionPreference = $false
    & $binary.FullName @Arguments --save $save *> $log
    if ($LASTEXITCODE -ne 0) { throw "$Name failed (exit $LASTEXITCODE). See $log" }
    if (!(Test-Path -LiteralPath $save -PathType Leaf) -or (Get-Item -LiteralPath $save).Length -eq 0) {
        throw "$Name did not produce a nonempty save. See $log"
    }
    $save
}
Write-Host "CLI: $($binary.FullName)"
Write-Host "Results: $runDir"
$one = Invoke-ReplayStep 'fresh-1-worker' @('--seed', "$Seed", '--until', "$EndMinute", '--workers', '1')
$many = Invoke-ReplayStep 'fresh-multi-worker' @('--seed', "$Seed", '--until', "$EndMinute", '--workers', "$Workers")
$checkpoint = Invoke-ReplayStep 'checkpoint' @('--seed', "$Seed", '--until', "$SplitMinute", '--workers', '1')
$resumed = Invoke-ReplayStep 'resumed-multi-worker' @('--load', $checkpoint, '--until', "$EndMinute", '--workers', "$Workers")
$oneHash = (Get-FileHash -LiteralPath $one -Algorithm SHA256).Hash
$manyHash = (Get-FileHash -LiteralPath $many -Algorithm SHA256).Hash
$resumedHash = (Get-FileHash -LiteralPath $resumed -Algorithm SHA256).Hash
Write-Host "Fresh (1 worker):         $oneHash"
Write-Host "Fresh ($Workers workers):        $manyHash"
Write-Host "Resumed ($Workers workers):      $resumedHash"
if ($oneHash -ne $manyHash) { throw "Worker-count replay mismatch. Saves retained in $runDir" }
if ($manyHash -ne $resumedHash) { throw "Save/resume replay mismatch. Saves retained in $runDir" }
Write-Host "PASS: same seed and final minute, identical snapshots across worker counts and save/resume."
