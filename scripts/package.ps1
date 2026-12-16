#Requires -Version 7.4
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
if (!$IsWindows) { throw 'Windows erforderlich' }
Set-Location (Join-Path $PSScriptRoot '..')
. "$PSScriptRoot/guard.ps1"
$work = New-Item -ItemType Directory -Path "target/audit-$([guid]::NewGuid())"
$log = Join-Path $work 'build.log'

function Invoke-Checked([string]$Tool, [string[]]$Options) {
    Write-Host "$Tool $Options"
    & $Tool @Options 2>&1 | ForEach-Object {
        $line = "$_"
        Assert-CleanText "Protokoll von $Tool" $line
        $line
    } | Out-File -LiteralPath $log -Append -Encoding utf8
    if ($LASTEXITCODE -ne 0) { throw "$Tool fehlgeschlagen, siehe $log" }
}

# Dieselbe Suche wie beim Export unter Windows, einschließlich der PATH-Reihenfolge.
function Test-HyperFrames {
    $hf = foreach ($dir in $env:PATH.Split(';')) {
      $dir = $dir.Trim('"')
      if (![IO.Path]::IsPathFullyQualified($dir)) { continue }
      $candidate = Join-Path $dir 'node_modules/hyperframes'
      if (Test-Path -LiteralPath "$candidate/bin/hyperframes.mjs" -PathType Leaf) { $candidate; break }
    }
    if (!$hf) {throw 'HyperFrames fehlt'}
    $options = @('--prefix', $hf, 'ls', '--all', '--omit=dev')
    Invoke-Checked npm.cmd $options
    $paths = npm.cmd @options --parseable
    if ($LASTEXITCODE -ne 0 -or !$paths) { throw 'HyperFrames-Abhängigkeiten fehlen' }
    foreach ($path in $paths) {
        $manifest = Get-Content -LiteralPath "$path/package.json" -Raw | ConvertFrom-Json -AsHashtable
        foreach ($hook in 'preinstall', 'install', 'postinstall') {
            $command = $manifest.scripts.$hook
            if ($command) {
                Assert-CleanText "$($manifest.name) $hook" $command
                "$($manifest.name) $hook $command" | Add-Content -LiteralPath $log
            }
        }
        if (!$manifest.scripts.install -and !$manifest.scripts.preinstall -and
            (Test-Path -LiteralPath "$path/binding.gyp")) {
            throw "Impliziter nativer Build in $($manifest.name)"
        }
    }
}

function Test-Portable([string]$Archive, [string]$Folder) {
    $spec = Get-Content reference/songs7.json -Raw | ConvertFrom-Json
    $data = Join-Path $Folder 'Streaming_History_Audio.json'
    ConvertTo-Json -InputObject $spec.history -Depth 10 | Set-Content $data -Encoding utf8NoBOM
    $run = New-Item -ItemType Directory -Path (Join-Path $Folder 'portable')
    Expand-Archive -LiteralPath $Archive -DestinationPath $run
    Compress-Archive -LiteralPath $data -DestinationPath (Join-Path $run 'history.zip')
    $savedPath = $env:PATH
    Push-Location $run
    try {
        $env:PATH = ''
        Invoke-Checked '.\chart-race.exe' (@('songs', 'history.zip') + $spec.args)
        Invoke-Checked '.\chart-race.exe' @('artists', 'history.zip')
    } finally {
        $env:PATH = $savedPath
        Pop-Location
    }
    Invoke-Checked node @('reference/compare.mjs', 'songs7', "$run/race-build", '0')
    Invoke-Checked node @('reference/compare.mjs', 'overall', "$run/artist-build", '0')
}

# Alle beobachteten Nachkommen erfassen. Nur deren Programmnamen speichern.
function Start-ProcessAudit($Signal) {
    Start-ThreadJob -ArgumentList $PID, $Signal -ScriptBlock {
        param($root, $signal)
        $ErrorActionPreference = 'Stop'
        $tree = @{ $root = [Diagnostics.Process]::GetCurrentProcess().StartTime }
        $seen = @{}
        do {
            $next = @{}
            foreach ($proc in [Diagnostics.Process]::GetProcesses()) {
                try {
                    $id = $proc.Id
                    if ($seen.ContainsKey($id)) { $next[$id] = $true; continue }
                    if (!$signal.Ready) { $next[$id] = $true; continue }
                    $parent = $proc.Parent
                    if (!$parent) { continue }
                    # Windows vergibt Prozessnummern erneut. Deshalb auch die Startzeit prüfen.
                    if ($tree.ContainsKey($parent.Id) -and $tree[$parent.Id] -eq $parent.StartTime) {
                        $tree[$id] = $proc.StartTime
                        $proc.ProcessName + '.exe'
                        $next[$id] = $true
                    }
                } catch [InvalidOperationException], [ComponentModel.Win32Exception] {
                    # Der Prozess ist während der Abfrage beendet worden.
                } finally { $proc.Dispose() }
            }
            $seen = $next
            $signal.Ready = $true
            Start-Sleep -Milliseconds 10
        } until ($signal.Done)
    }
}

Write-Host "Prüfprotokolle: $work"
Test-Guard $work
Assert-Source
$signal = [hashtable]::Synchronized(@{ Ready = $false; Done = $false })
$job = Start-ProcessAudit $signal
try {
    while (!$signal.Ready -and $job.State -in 'NotStarted', 'Running') { Start-Sleep -Milliseconds 50 }
    if (!$signal.Ready) { throw 'Prozessüberwachung nicht verfügbar' }
    Invoke-Checked cargo @('tree', '--locked', '--target', 'all', '--edges', 'all')
    Invoke-Checked npm.cmd @('ci', '--ignore-scripts', '--no-fund', '--no-audit')
    Invoke-Checked npm.cmd @('ls', '--all')
    Test-HyperFrames
    Invoke-Checked cargo @('build', '--locked', '--release', '-v', '--target-dir', "$work/build")
    Invoke-Checked cargo @('test', '--locked')
    Invoke-Checked node @('--test', 'reference/compare.test.mjs')
    $exe = Join-Path $work 'build/release/chart-race.exe'
    $env:CHART_RACE = $exe
    $env:BROWSER_CHANNEL = 'chrome'
    Invoke-Checked npm.cmd @('test')
    Invoke-Checked cargo @('test', '--locked', '--test', 'film', '--', '--ignored', '--nocapture')
    $archive = Join-Path $work 'chart-race.zip'
    Compress-Archive -LiteralPath $exe -DestinationPath $archive
    Assert-Archive $archive $exe
    Test-Portable $archive $work
} finally {
    $signal.Done = $true
    $names = Receive-Job -Job $job -Wait -AutoRemoveJob
    $names | Set-Content -LiteralPath (Join-Path $work 'processes.log')
    Assert-CleanText 'Prozesse' ($names -join "`n")
}
foreach ($name in 'cargo.exe', 'rustc.exe', 'node.exe', 'chart-race.exe') {
    if ($name -notin $names) { throw "Prozessbeobachtung unvollständig: $name" }
}
Copy-Item -LiteralPath $archive -Destination 'target/chart-race.zip'
Get-FileHash -LiteralPath 'target/chart-race.zip'
