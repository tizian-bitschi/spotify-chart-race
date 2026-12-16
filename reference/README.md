# Referenz für #21

[69 Tests und der separate MP4-Test](cases.md) stammen aus dem Git-Stand `8b6cee3`. Die Tabelle hält Eingaben und Sollwerte für die Migration fest. Der Dateivergleich unten deckt fünf ausgewählte CLI-Läufe ab. Die Tabelle beschreibt auch Fälle für spätere Browser-, Import- und Filmtests.

Die [Abnahmematrix](coverage.md) verknüpft alle Fälle mit den Tests.

## Vergleich starten

Im Projektordner mit Node.js 24, ohne Paketinstallation oder Netzwerkzugriff

```powershell
node --test reference/compare.test.mjs
```

Der Selbsttest prüft zunächst einen unveränderten Stand. Dann erhöht er die Hördauer auf Platz eins am 1. Januar 2024 um eine Millisekunde. Der Vergleich muss mit Status 1 abbrechen. Ein zweiter Test prüft die Fehlermeldung bei leerer Wertung.

Die fünf JSON-Dateien enthalten je einen künstlichen Hörverlauf (`history`), Aufruf (`command`, `args`), Exitcode (`status`) und die erwarteten Dateien (`files`). Die Ausgaben stammen aus der Song- und Artist-Auswertung unter Windows im Referenzstand. Beide verwenden dasselbe leere Verzeichnis für Medien und Ausgabe, bei film mit dem unten beschriebenen Testton. Keine persönlichen Archive oder Medien ins Repository kopieren.

| Fall | Geprüfte Ausgaben |
|---|---|
| songs7 | Anzahlwertung, 7 Tage, Schlüssel, Tagesstände, Pause, Wiedereintritt, Hauptlink und zweite ID |
| songs30 | Zeitwertung, 30 Tage, Wechsel der Führung, CSV mit Umlaut, Trennzeichen und Formelschutz |
| overall | Artist-Gesamtwertung und Endstand mit Dezimalkomma |
| film | 30-Tage-Artist-Wertung, Änderungen, Porträtdaten, Endstand und Musikeinsätze |
| empty | Fehlerstatus und Diagnose ohne gültigen Artist |

Für einen neuen CLI-Lauf mit PowerShell 7 z. B. die Eingabe für songs7 vorbereiten. Der Ordner liegt außerhalb des Projekts.

```powershell
$case = 'songs7'
$spec = Get-Content "reference/$case.json" -Raw | ConvertFrom-Json
$dir = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid()))
$file = Join-Path $dir 'Streaming_History_Audio.json'
ConvertTo-Json -InputObject $spec.history -Depth 10 | Set-Content $file -Encoding utf8NoBOM
Compress-Archive -LiteralPath $file -DestinationPath "$dir/history.zip"
```

Beim Fall film vor dem Aufruf den lokalen Testton erzeugen.

```powershell
ffmpeg -v error -f lavfi -i "aevalsrc=0.1*sin(2*PI*(220*t+20*t*t)):d=14" "$dir/AAAAAAAAAAAAAAAAAAAAAA.wav"
```

Sobald der jeweilige Unterbefehl verfügbar ist, die Ausgabe der zu prüfenden EXE vergleichen.

```powershell
$options = $spec.args
chart-race $spec.command "$dir/history.zip" --out $dir --media $dir @options 2> "$dir/stderr.txt"
node reference/compare.mjs $case $dir $LASTEXITCODE
```

Der Vergleich liest nur die aufgeführten Dateien. Bei empty liest er zusätzlich `stderr.txt`. JSON-Werte und Reihenfolgen in Listen müssen übereinstimmen. Bei CSV zählt jedes Byte einschließlich UTF-8-BOM und CRLF. Erfolg liefert Status 0, Abweichungen liefern Status 1.

## Bild und Ton

Für den separaten MP4-Test im Fall film vor dem Export `artist_mode` und `ranking` aus der erzeugten charts.json entfernen. Die Werte stammen aus den Prüfkriterien von `mp4_check.YearBoundary.test_jahreswechsel`.

* FFprobe muss 1080 × 1920 und 30/1 Bilder pro Sekunde melden. Chart-Race-2023-2024.mp4 dauert 12 s, 2023.mp4 und 2024.mp4 je 6 s. Die Abweichung bleibt beim Bild unter 0,12 s und beim Ton unter 0,15 s.
* Die dekodierten Graubilder bei 179/30 und 5,5 s im Dezember sowie 0 und 0,5 s im Januar müssen den Bildern im Gesamtfilm bytegenau entsprechen. Für Januar 6 s addieren. Am Schnitt steht links vom Schnitt 31 DEC 2023, rechts 01 JAN 2024. Bei 5,5 s lautet die Rangfolge ARTIST, BLUE, GREEN, bei 6,5 s ARTIST, GREEN, BLUE.
* Musikeinsaetze.csv muss die beiden Einsätze aus film/cues.csv enthalten. Bei 5,9 / 6,1 / 9,5 / 10,5 s im Gesamtfilm gelten 506 / 514 / 650 / 290 Hz mit je ±5 Hz. Den Ton mono bei 24 kHz dekodieren, in 200 ms um jeden Messpunkt positive Nulldurchgänge zählen und mit fünf multiplizieren. Der entsprechende Jahresfilm darf höchstens 5 Hz vom Messwert des Gesamtfilms abweichen.
* Für die WAV-Tests der Musikeinsätze steigt der Ton um 40 Hz je Sekunde. Im ersten Kanal über eine Sekunde um den Messpunkt zählen, Toleranz ±2 Hz. Bei durchgehender Führung muss jeder 100-ms-Block Ton enthalten und die Samplezahl der gesamten Mixdauer entsprechen. Erwartete Stille im PCM-Mix verlangt Nullwerte. Bei freigegebenen Lücken dauert der Mix 4 s, von 0,5 bis 1,5 s muss der Spitzenwert über 1000 liegen (16 Bit).
