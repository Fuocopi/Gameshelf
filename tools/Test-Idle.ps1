# Run a trusted local GameShelf build with a disposable, offline portable profile.
# One fully occupied logical processor is 100%, regardless of the core count.
[CmdletBinding()]
param(
    [string]$Executable = (Join-Path (Split-Path -Parent $PSScriptRoot) 'Gameshelf.exe'),
    [ValidateSet('Empty', 'Library', 'ReducedMotion')][string]$Scenario = 'Empty',
    [ValidateRange(1,5000)][int]$GameCount = 2,
    [ValidateRange(6,120)][int]$Warmup = 8,
    [ValidateRange(5,300)][int]$Seconds = 10
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$source = (Resolve-Path -LiteralPath $Executable).Path
$work = Join-Path $root ('target\idle-test-' + [guid]::NewGuid().ToString('N'))
$data = Join-Path $work 'data'
$null = New-Item -ItemType Directory -Path $data -Force
$exe = Join-Path $work 'gameshelf.exe'
Copy-Item -LiteralPath $source -Destination $exe
$sha = (Get-FileHash -LiteralPath $exe).Hash
if ($sha -ne (Get-FileHash -LiteralPath $source).Hash) { throw 'Copy mismatch' }
$cfg = @{
    steam = @{enabled=$false}
    stores = @{
        epic=$false; gog=$false; ea=$false; ubisoft=$false; xbox=$false; minecraft=$false
        rockstar=$false; battlenet=$false; riot=$false; hoyoplay=$false; itch=$false
    }
    emulators = @{autoDetect=$false}
    launch = @{introMs=0; steamPrewarm=$false; ambientBackdropWaves=$true}
    audio = @{soundEnabled=$false; rumble=$false}
    appearance = @{reducedMotion=($Scenario -eq 'ReducedMotion')}
    ui = @{onboardingCompleted=$true; steamCategoriesImported=$true}
    display = @{startFullscreen=$false}
}
if ($Scenario -eq 'Library') {
    $cfg.customGames = @(
        for ($i=1;$i -le $GameCount;$i++) {
            $file=Join-Path $work "fixture-$i.exe"
            [IO.File]::WriteAllBytes($file,[byte[]]@(0))
            @{id="fixture-$i"; title="Fixture $i"; source='custom'; shelf='pc'; exe=$file}
        }
    )
}
[IO.File]::WriteAllText((Join-Path $data 'config.json'), ($cfg | ConvertTo-Json -Depth 5))
$child = Start-Process -FilePath $exe -WorkingDirectory $work -PassThru -WindowStyle Hidden -ArgumentList '--portable','--offline','--windowed' -RedirectStandardError (Join-Path $work 'stderr.txt')
try {
    Start-Sleep -Seconds $Warmup
    $child.Refresh()
    if ($child.HasExited) { throw 'Exited during warmup' }
    $expected = if ($Scenario -eq 'Library') { $GameCount } else { 0 }
    $log = Join-Path $data 'gameshelf.log'
    if (-not (Select-String -Quiet -LiteralPath $log -SimpleMatch "Background scan completed: $expected games,")) {
        throw 'Unexpected profile or unfinished scan'
    }
    $start = $child.TotalProcessorTime.TotalMilliseconds
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $memory = for ($i=0; $i -lt (2 * $Seconds); $i++) {
        Start-Sleep -Milliseconds 500
        $child.Refresh()
        if ($child.HasExited) { throw 'Exited during sampling' }
        $child.WorkingSet64
    }
    $elapsed = $timer.Elapsed.TotalMilliseconds
    $cpu = $child.TotalProcessorTime.TotalMilliseconds - $start
    [PSCustomObject]@{
        Build = [IO.Path]::GetFileName($source)
        Scenario = $Scenario
        Games = $expected
        ElapsedMs = [int]$elapsed
        CpuMs = [int]$cpu
        OneCorePercent = [Math]::Round(100 * $cpu / $elapsed, 2)
        MeanWorkingSetMiB = [Math]::Round(($memory | Measure-Object -Average).Average / 1MB, 1)
        SHA256 = $sha
    }
} finally {
    # Never close the user's instance or stop a game.
    if (-not $child.HasExited -and $child.Path -eq $exe) {
        $null = $child.CloseMainWindow()
        if (-not $child.WaitForExit(2000) -and $child.Path -eq $exe) {
            Stop-Process -InputObject $child -Force
        }
    }
    $child.Dispose()
    # Discard only the executable copy in this run's unique test directory.
    if (Test-Path -LiteralPath $exe -PathType Leaf) { Remove-Item -LiteralPath $exe -Force }
}
