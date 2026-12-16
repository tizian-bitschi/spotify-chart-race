# Song-Top-10 aus dem erweiterten Hörverlauf

Für die Tagesstände und die Liste der Spitzenreiter ersetzt `chart-race songs` den Aufruf von `race.py --mode data`. Die EXE liest das Spotify-ZIP lokal.

```powershell
.\chart-race.exe songs .\history.zip --mode data
.\chart-race.exe songs .\history.zip --mode data --ranking plays --window 7 --out .\woche
.\chart-race.exe songs .\history.zip --mode data --cap-minutes 10 --exclude-platform desktop --out .\begrenzt
```

Der erste Aufruf wertet pro Tagesstand den jeweiligen Tag und die 29 Vortage in `Europe/Berlin` aus. Die Zeitwertung (`--ranking minutes`) zählt Wiedergaben über 30 Sekunden. Ohne `--cap-minutes` gilt die volle Hördauer. Die Grenze im dritten Aufruf gilt für jede Wiedergabe einzeln.

Die Anzahlwertung im zweiten Aufruf zählt Wiedergaben ab 30 Sekunden ohne Sprung (`skipped` oder `fwdbtn`). Bei Gleichstand entscheidet die Hördauer in Millisekunden. In der Zeitwertung entscheidet bei gleicher Hördauer die Anzahl. Bei vollständigem Gleichstand steht der kleinere Song-Schlüssel vorn.

Mit `--zone` änderst du die Zeitzone. Wiederhole `--exclude-platform` für jeden weiteren exakten Plattformnamen. Mit `--step` legst du die Sekunden pro Woche in der Songansicht fest (1 bis 30, Standard 3). Bei `--step 7` dauert jeder Tag eine Sekunde. `--media` bleibt im Datenmodus ohne Wirkung.

Im Ausgabeordner (`--out`, Standard `race-build`) ersetzt der Aufruf vier Dateien.

- `charts.json` enthält alle Tagesstände von der ersten bis zur letzten gewerteten Wiedergabe einschließlich leerer Tage. Unter `tracks` stehen die Metadaten aller Songs, die mindestens einmal in der Top 10 waren.
- `winners.csv` enthält jeden Spitzenreiter einmal in der Reihenfolge seiner ersten Führung. Die Datei verwendet UTF-8 mit BOM, Semikolon und CRLF. Ein Apostroph schützt Felder, die mit `=`, `+`, `-` oder `@` beginnen.

- `Songs.html` zeigt die Song-Top-10. Starte die Wiedergabe oder wähle mit dem Regler einen Tag aus. Leere Tagesstände zeigen „No listening activity“.
- `links.html` listet die Spitzenreiter in der Reihenfolge ihrer ersten Führung. Suche nach Titel oder Artist. „Spotify ↗“ öffnet die häufigste ID, „V2“ und weitere Links öffnen die anderen bekannten IDs. Songs ohne gültige ID bleiben ohne Link.

Beide HTML-Dateien lassen sich einzeln kopieren und offline öffnen. Erst ein Klick auf einen Spotify-Link öffnet eine externe Seite. Die EXE enthält die Vorlagen, den Canvas-Code und GSAP 3.15.0 mit dem [Lizenzhinweis von GreenSock](https://gsap.com/standard-license).

Die Dateien enthalten private Hörgewohnheiten. Halte den Ausgabeordner außerhalb des Repositorys. Mit `cargo test --test songs` prüfst du JSON und CSV anhand künstlicher Hörverläufe.
## Browserabnahme

Mit Node.js und einem installierten Chrome prüfst du beide Ansichten unter Windows.

```powershell
cargo build --locked
npm ci
$env:BROWSER_CHANNEL = "chrome"
npm test
```

Für Edge setze `BROWSER_CHANNEL` auf `msedge`. Ohne diese Variable verwendet Playwright sein eigenes Chromium (`npx playwright install chromium`). Die Tests kopieren die EXE in einen temporären Ordner und erzeugen dort ein künstliches ZIP. Über `CHART_RACE` kannst du den Pfad zu einer anderen gebauten EXE angeben.
