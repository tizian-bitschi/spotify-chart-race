# Die Regeln gelten auch für Skripte und Konfigurationen im Repository.
$forbidden = '(?i)(?<![a-z0-9])(?:(?:lib|c|cy|embedded[-_])?python(?:w|[0-9.]+|w[0-9.]+)?|pypy[0-9]*|pip(?:x|env|[0-9.]+)?|pyo3|maturin|pyinstaller|pyoxidizer|pyembed|pyodide|yt[-_]dlp|node[-_]gyp|pyproject\.toml|Pipfile|setup\.cfg|\.python-version|tox\.ini|requirements[^\\/\s]*\.txt|poetry\.lock|uv\.lock|render\.ps1)(?![a-z0-9])|\.(?:py[ciwzd]?|whl)(?![a-z0-9])|\bpyw?\b'
$embedded = '(?i)python\d*(?:_d)?\.dll|libpython|Py_Initialize|PyRun_Simple|PyImport_|PyConfig_Init|PyEval_|PyInstaller|_MEIPASS|MEI\x0c\x0b\x0a\x0b\x0e|PYZ\x00|pyodide|python3\d+\.zip|__pycache__'

function Assert-CleanText([string]$Label, [string]$Text) {
    if ($Text -match $forbidden) { throw "Verbotener Eintrag in $Label ($($Matches[0]))" }
}

function Assert-Source {
    $files = git -c core.quotepath=false ls-files --cached --others --exclude-standard
    if ($LASTEXITCODE -ne 0 -or !$files) { throw 'Quellbestand fehlt' }
    foreach ($path in $files) {
        Assert-CleanText 'Dateiname' $path
        if ($path -match '\.(exe|dll|zip|7z|tar|gz|msi|node|wasm)$') { throw "Binärdatei im Quellbestand: $path" }
        $text = Get-Content -LiteralPath $path -Raw -Encoding utf8
        if ($text -match "\x00") { throw "Binärdatei im Quellbestand: $path" }
        # Nur die Erkennungsmuster und die absichtlich fehlerhaften Testdaten ausnehmen.
        if ($path -eq 'scripts/guard.ps1') {
            $text = $text -replace '(?m)^ *\$(forbidden|embedded|violations) = .+$', ''
        }
        Assert-CleanText $path $text
    }
}

function Assert-Archive([string]$Path, [string]$Exe) {
    $zip = [IO.Compression.ZipFile]::OpenRead($Path)
    try {
        if ($zip.Entries.Count -ne 1 -or $zip.Entries[0].FullName -cne 'chart-race.exe') {
            throw 'Falscher Paketinhalt'
        }
        $stream = $zip.Entries[0].Open()
        try {
            $buffer = [IO.MemoryStream]::new()
            $stream.CopyTo($buffer)
            $bytes = $buffer.ToArray()
        } finally { $stream.Dispose() }
        if ([Text.Encoding]::Latin1.GetString($bytes) -match $embedded -or
            [Text.Encoding]::Unicode.GetString($bytes) -match $embedded -or
            [Text.Encoding]::Unicode.GetString($bytes, 1, $bytes.Length - 1) -match $embedded) {
            throw 'Interpreter-Signatur im Paket'
        }
        $buffer.Position = 0
        if ((Get-FileHash -InputStream $buffer).Hash -ne (Get-FileHash -LiteralPath $Exe).Hash) {
            throw 'Paket weicht vom Build ab'
        }
    } finally { $zip.Dispose() }
}

function Test-Guard([string]$Folder) {
    $violations = @('bad.py', 'pyproject.toml', 'py -3 tool', 'python3 -V', 'pip install', 'outer > pyo3-ffi', 'node_modules/yt-dlp', 'pythonw.exe', 'Command::new("py").arg("-3")', "& 'py' -3", 'pyw -3', 'C:\tools\py -3', 'Command::new("pyw")', 'py', "echo test`r`npy`r`n", '"/tools/PYW"', 'C:\tools\pyw.exe')
    foreach ($value in $violations) {
        try { Assert-CleanText 'Negativtest' $value }
        catch { if ($_.Exception.Message.StartsWith('Verbotener Eintrag')) { continue }; throw }
        throw "Negativtest unerkannt: $value"
    }
    $signature = 'Py_Initialize'
    $fake = Join-Path $Folder 'chart-race.exe'
    $archive = Join-Path $Folder 'bad.zip'
    [IO.File]::WriteAllText($fake, "MZ$signature")
    Compress-Archive -LiteralPath $fake -DestinationPath $archive
    try { Assert-Archive $archive $fake }
    catch { if ($_.Exception.Message -eq 'Interpreter-Signatur im Paket') { return }; throw }
    throw 'Negativtest für das Paket unerkannt'
}
