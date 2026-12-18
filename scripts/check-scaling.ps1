[CmdletBinding()]
param(
    [string] $CliPath = '',
    [ValidateRange(0, [long]::MaxValue)] [long] $Seed = 42,
    [ValidateRange(1, 365)] [int] $Days = 30,
    [ValidateRange(2, 64)] [int] $Workers = 4,
    [ValidateRange(1, 20)] [int] $Trials = 5,
    [string] $OutputRoot = ''
)
# $PSScriptRoot is empty inside parameter defaults on Windows PowerShell 5.1, so default here.
$root = if ($PSScriptRoot) { $PSScriptRoot } else { Split-Path -Parent $MyInvocation.MyCommand.Path }
if (-not $CliPath) { $CliPath = Join-Path $root '../target/release/sim_cli.exe' }
if (-not $OutputRoot) { $OutputRoot = Join-Path $root '../target/scaling-checks' }
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$binary = Get-Item -LiteralPath $CliPath
if ($binary.PSIsContainer) { throw 'CliPath must point to the sim_cli executable.' }
$hash = (Get-FileHash -LiteralPath $binary.FullName -Algorithm SHA256).Hash
$run = (New-Item -ItemType Directory -Force -Path (Join-Path $OutputRoot ([guid]::NewGuid().ToString('N')))).FullName
$metadata = [ordered]@{ seed=$Seed; days=$Days; workers=$Workers; trials=$Trials; executable_sha256=$hash }
$metadata | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $run 'run.json')
Write-Host "Results: $run"
$ci = [Globalization.CultureInfo]::InvariantCulture
$pattern = '^n=(?<n>\d+) workers=(?<w>\d+) minutes=(?<minutes>\d+) elapsed=(?<elapsed>[\d.]+)s sim_s/s=(?<sim>\d+) decisions/s=(?<decisions>\d+) events/s=(?<events>\d+) evaluate_ms=(?<evaluate>[\d.]+) commit_ms=(?<commit>[\d.]+) sqlite_ms=[\d.]+ queue=\d+ snapshot_bytes=(?<bytes>\d+)$'
$rows = [Collections.Generic.List[object]]::new()
for ($trial = 1; $trial -le $Trials; $trial++) {
    $log = Join-Path $run "trial-$trial.log"
    & $binary.FullName --bench --seed $Seed --days $Days --workers $Workers *> $log
    if ($LASTEXITCODE -ne 0) {
        throw "Benchmark trial $trial stopped early (exit $LASTEXITCODE). See $log. No aggregate was published."
    }
    $seen = @{}
    foreach ($line in Get-Content -LiteralPath $log) {
        if ($line -notmatch $pattern) { continue }
        $n = [int]$Matches.n
        $w = [int]$Matches.w
        if ($w -notin @(1, $Workers) -or [int]$Matches.minutes -ne $Days * 1440) {
            throw "Unexpected worker or duration on trial $trial. See $log"
        }
        $key = "$n/$w"
        if ($seen.ContainsKey($key)) { throw "Duplicate sizing row $key in $log" }
        $seen[$key] = $true
        $seconds = [double]::Parse($Matches.elapsed, $ci)
        if ($seconds -le 0) { throw "Benchmark reported a nonpositive duration in $log" }
        $rows.Add([pscustomobject][ordered]@{
            trial=$trial; population=$n; workers=$w
            seconds=$seconds; simulated_seconds_per_second=[long]$Matches.sim
            decisions_per_second=[long]$Matches.decisions; events_per_second=[long]$Matches.events
            evaluate_ms=[double]::Parse($Matches.evaluate, $ci); commit_ms=[double]::Parse($Matches.commit, $ci)
            snapshot_bytes=[long]$Matches.bytes
        })
    }
    $signature = (@($seen.Keys | Sort-Object) -join ',')
    $sizes = @($rows | Where-Object trial -eq $trial | Select-Object -ExpandProperty population -Unique)
    if ($sizes.Count -ne 5 -or $seen.Count -ne 10 -or
        ($sizes | Where-Object { -not $seen.ContainsKey("$_/1") -or -not $seen.ContainsKey("$_/$Workers") })) {
        throw "Incomplete sizing matrix in $log. No aggregate was published."
    }
    if ($trial -eq 1) { $expected = $signature }
    elseif ($signature -ne $expected) { throw "Sizing matrix changed during trial $trial." }
}
if ((Get-FileHash -LiteralPath $binary.FullName -Algorithm SHA256).Hash -ne $hash) {
    throw 'The executable changed while benchmarking. No aggregate was published.'
}
function Median($values) {
    $s = @($values | Sort-Object)
    $i = [int][Math]::Floor($s.Count / 2)
    if ($s.Count % 2) { return $s[$i] }
    ($s[$i - 1] + $s[$i]) / 2
}
$summary = foreach ($group in ($rows | Group-Object population | Sort-Object { [int]$_.Name })) {
    $one = @($group.Group | Where-Object workers -eq 1)
    $many = @($group.Group | Where-Object workers -eq $Workers)
    $a = Median $one.seconds
    $b = Median $many.seconds
    $singleRange = $one.seconds | Measure-Object -Maximum -Minimum
    [pscustomobject][ordered]@{
        population=[int]$group.Name
        single_seconds=$a; multi_seconds=$b
        multi_speedup=[Math]::Round($a / $b, 3)
        single_range_ms=[Math]::Round(1000 * ($singleRange.Maximum - $singleRange.Minimum), 2)
        single_commit_ms=[Math]::Round((Median $one.commit_ms), 2)
        multi_commit_ms=[Math]::Round((Median $many.commit_ms), 2)
        snapshot_bytes=($group.Group.snapshot_bytes | Measure-Object -Maximum).Maximum
    }
}
$rows | Export-Csv -LiteralPath (Join-Path $run 'trials.csv')
$summary | Export-Csv -LiteralPath (Join-Path $run 'summary.csv')
$summary | Format-Table
