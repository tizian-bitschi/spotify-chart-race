param([Parameter(Mandatory=$true)][string]$Folder,[switch]$AllowMissing)
$ErrorActionPreference='Stop'
$root=(Resolve-Path -LiteralPath $Folder).Path
$jobs=Get-ChildItem -LiteralPath $root -Directory | Where-Object { $_.Name -match '^(\d{4}|full)$' }
if (!$jobs) {throw 'Keine Jahres- oder Gesamtprojekte gefunden.'}
foreach ($job in $jobs) {
  $missing=Import-Csv -LiteralPath (Join-Path $job.FullName 'cues.csv') -Delimiter ';' | Where-Object { $_.status -in 'missing','short' }
  if ($missing -and !$AllowMissing) {throw "Fehlende oder zu kurze Audiodateien in $($job.Name). Siehe cues.csv."}
  if (Test-Path -LiteralPath (Join-Path $root ($job.Name+'.mp4'))) {throw "Ausgabe existiert bereits: $($job.Name).mp4"}
}
foreach ($job in $jobs) {
  Push-Location -LiteralPath $job.FullName
  try {
    hyperframes.cmd check
    if ($LASTEXITCODE -ne 0) {throw 'HyperFrames check fehlgeschlagen'}
    hyperframes.cmd render --fps 30 --output (Join-Path $root ($job.Name+'.mp4'))
    if ($LASTEXITCODE -ne 0) {throw 'Export fehlgeschlagen'}
  } finally {Pop-Location}
}
