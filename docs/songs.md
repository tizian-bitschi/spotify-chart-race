# Song-Top-10 aus dem erweiterten Hörverlauf

Für die Tagesstände und die Liste der Spitzenreiter ersetzt `chart-race songs` den Aufruf von `race.py --mode data`. Die EXE liest das Spotify-ZIP lokal.

```powershell
.\chart-race.exe songs .\history.zip --mode data
.\chart-race.exe songs .\history.zip --mode data --ranking plays --window 7 --out .\woche
.\chart-race.exe songs .\history.zip --mode data --cap-minutes 10 --exclude-platform desktop --out .\begrenzt
```

Der erste Aufruf wertet pro Tagesstand den jeweiligen Tag und die 29 Vortage in `Europe/Berlin` aus. Die Zeitwertung (`--ranking minutes`) zählt Wiedergaben über 30 Sekunden. Ohne `--cap-minutes` gilt die volle Hördauer. Die Grenze im dritten Aufruf gilt für jede Wiedergabe einzeln.

Die Anzahlwertung im zweiten Aufruf zählt Wiedergaben ab 30 Sekunden ohne Sprung (`skipped` oder `fwdbtn`). Bei Gleichstand entscheidet die Hördauer in Millisekunden. In der Zeitwertung entscheidet bei gleicher Hördauer die Anzahl. Bei vollständigem Gleichstand steht der kleinere Song-Schlüssel vorn.

Mit `--zone` änderst du die Zeitzone. Wiederhole `--exclude-platform` für jeden weiteren exakten Plattformnamen. Im Datenmodus haben `--media` und `--step` (1 bis 30, Standard 3) keinen Einfluss auf das Ergebnis.

Im Ausgabeordner (`--out`, Standard `race-build`) ersetzt der Aufruf zwei Dateien.

- `charts.json` enthält alle Tagesstände von der ersten bis zur letzten gewerteten Wiedergabe einschließlich leerer Tage. Unter `tracks` stehen die Metadaten aller Songs, die mindestens einmal in der Top 10 waren.
- `winners.csv` enthält jeden Spitzenreiter einmal in der Reihenfolge seiner ersten Führung. Die Datei verwendet UTF-8 mit BOM, Semikolon und CRLF. Ein Apostroph schützt Felder, die mit `=`, `+`, `-` oder `@` beginnen.

Die Dateien enthalten private Hörgewohnheiten. Halte den Ausgabeordner außerhalb des Repositorys. Mit `cargo test --test songs` prüfst du beide Dateien anhand künstlicher Hörverläufe.