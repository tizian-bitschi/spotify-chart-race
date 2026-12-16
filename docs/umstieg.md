# Auf die Windows-EXE umsteigen

Die erste Spalte nennt die bisherigen Dateinamen ohne Endung. Die zweite
zeigt den vollständigen neuen Befehl für eine Beispieleingabe. Setze für
`chart-race` den Pfad zur EXE ein, falls sie außerhalb des Suchpfads liegt.
Mit `chart-race --help` siehst du die Befehle und mit
`chart-race songs --help` die Optionen zur Songwertung.

## Auswertungen

| Bisher | Neuer Aufruf | Optionen und Vorgaben |
| --- | --- | --- |
| `race` | `chart-race songs Verlauf.zip` | `--out race-build --mode preview --window 30 --ranking minutes --step 3 --media media` |
| `artists` | `chart-race artists Verlauf.zip` | Gesamtwertung mit Balken, `--out artist-build --seconds-per-day 0.06 --media media`. Mit `--lines` erscheinen Linien. |
| `artists` mit Fenster | `chart-race artists Verlauf.zip --window 30` | 3/7 Sekunden pro Tag, sonst dieselben Ordner. `--portraits` verwendet standardmäßig den Unterordner `portraits` der Ausgabe. `--prepare` schreibt nur `profiles.json`. |

Alle ZIP-Befehle nutzen `--zone Europe/Berlin` und alle Plattformen. Wiederhole
`--exclude-platform NAME` für jeden exakt auszuschließenden Namen. Relative
Pfade wie `media` beziehen sich auf das aktuelle Arbeitsverzeichnis. Liegen
deine bisherigen Aufnahmen neben den früheren Programmen, gib ihren Ordner mit
`--media` an. Die Zeitzonen sind eingebaut.

- [Songs](songs.md) unterstützen 7 oder 30 Tage. Mit `--ranking plays` zählt
  die Anzahl. `--cap-minutes N` begrenzt die Zeitwertung je Wiedergabe auf
  eine positive ganze Minutenzahl. Ohne Angabe zählt die volle Hördauer.
- [Projektmodi](projects.md) sind `preview` (bis 60 Sekunden), `full`, `years`,
  `all` und `data` (nur Daten und Ansichten). `--step` akzeptiert 1 bis 30
  Sekunden pro Woche. Bei [Artists](artists.md) erlaubt `--seconds-per-day`
  1/30 bis 1 Sekunde pro Tag. `--lines` gilt nur für die Gesamtwertung.
- Zur Kontrolle zeigen `chart-race history Verlauf.zip` den Zeitraum und
  die Anzahl sowie `chart-race history Verlauf.zip --json` die Tageswerte.
  `chart-race media Verlauf.zip` meldet die lokale Auswahl als JSON.
  Für die Medienprüfung gelten `--media media --portraits portraits`.
  Beide Befehle unterstützen die Wertungsoptionen der Songs.
- Ohne Aufnahmen genügt die EXE. Für den Audiomix brauchst du FFmpeg,
  bei der Artist-Gesamtwertung zusätzlich FFprobe.

## Medien und Film

| Bisher | Neuer Aufruf | Optionen und Vorgaben |
| --- | --- | --- |
| `spotify_cover` | `chart-race cover LINK` | `-o` oder `--output` wählt das Ziel. Vorgabe ist `<ID>-cover` mit Bildendung. Auch Albumlinks sind möglich. |
| `spotify_preview` | `chart-race preview LINK` | `-o` oder `--output` wählt das Ziel. Vorgabe ist `<ID>-preview.mp3`. |
| `spotify_import` | `chart-race spotify-import race-build/charts.json` | `--media media --start 0 --weeks 20 --step 3`. Start und Länge in Wochen, `--weeks 0` bis zum Ende. Dieselbe positive Zahl von Sekunden pro Woche wie beim Film verwenden. |
| `artist_photos` | `chart-race artist-photos artist-build/profiles.json --out artist-build/portraits` | `--out` ist Pflicht. Vorhandene Bilder bleiben erhalten. |
| `quellen` | `chart-race sources freigabe.csv` | Standard ist der lokale Prüflauf. `--download` lädt nach `--media media`. Optional vertraut `--ca-cert DATEI` einem zusätzlichen PEM-Zertifikat. |
| `render` mit `-Folder` | `chart-race render race-build` | Der Ordner ist ein Pflichtargument. `--allow-missing` ersetzt `-AllowMissing`. Ohne Freigabe stoppen fehlende oder kurze Aufnahmen den Lauf. |
| `export` | `chart-race export race-build/charts.json --media media --out filme` | Beide Ordner sind Pflicht. Das Ziel muss neu sein. Bei Songs gilt `--step 3` (1 bis 30), bei Artists das gespeicherte Tempo. `--allow-missing` erlaubt Lücken, eine Tonspur bleibt erforderlich. |

[Spotify-Abrufe](spotify.md) brauchen Internet, für automatische Startpositionen
auch FFmpeg. [Freigegebene Downloads](sources.md) benötigen HTTPS und FFmpeg.
Für dynamische Player und anbieterspezifische Seiten ist die vollständige
Kompatibilität noch offen. [MP4-Ausgabe](export.md) benötigt Node.js,
HyperFrames, Chrome, FFmpeg und FFprobe. Die manuellen HyperFrames-Befehle
für Einzelprojekte bleiben erhalten.

## Tests und Paket

Die [Abnahmematrix](../reference/coverage.md) ersetzt die frühere
Testsuche und ordnet `mp4_check` dem separaten Filmtest zu. Die Browserfälle
laufen mit Node.js und Playwright, der Filmtest benötigt Tesseract mit
englischen Sprachdaten. Die [Windows-Paketprüfung](paket.md) verwendet
Git, Rust und PowerShell ab 7.4.
