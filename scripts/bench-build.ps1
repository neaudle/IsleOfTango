# Measure incremental build latency after a representative sim_core source edit.
# usage: powershell -NoProfile -File scripts/bench-build.ps1 [-Label name] [-Edits 3]
# Honors CARGO_TARGET_DIR / CARGO_PROFILE_* from the environment. Restores the edited file afterwards.
param([string]$Label = "run", [int]$Edits = 3)
$ErrorActionPreference = "Continue"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$file = "crates/sim_core/src/sky.rs"
$orig = Get-Content $file -Raw
function Time-Cmd($name, [scriptblock]$b) {
    $t = (Measure-Command { & $b *>$null }).TotalSeconds
    "{0,-34} {1,7:N1}s" -f $name, $t
}
"== $Label"
Time-Cmd "warm no-op: test -p sim_core" { cargo test -p sim_core --lib --no-run }
$cmds = [ordered]@{
    "check -p sim_core"            = { cargo check -p sim_core }
    "test -p sim_core --no-run"    = { cargo test -p sim_core --lib --no-run }
    "test --workspace --no-run"    = { cargo test --workspace --no-run }
}
foreach ($k in $cmds.Keys) {
    $ts = @()
    for ($i = 1; $i -le $Edits; $i++) {
        Set-Content $file ($orig + "`npub fn __bench_$i$($k.GetHashCode() -band 0xffff)() -> u32 { $i }`n") -NoNewline
        $ts += (Measure-Command { & $cmds[$k] *>$null }).TotalSeconds
    }
    "{0,-34} {1}" -f "edit+$k", (($ts | % { "{0:N1}s" -f $_ }) -join "  ")
}
Set-Content $file $orig -NoNewline
