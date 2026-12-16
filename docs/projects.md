# Filmprojekte für HyperFrames

Kopiere die EXE und das ZIP in einen privaten Ordner. Der erste Aufruf erstellt die Song-Vorschau, der zweite zusätzlich den Gesamtzeitraum und jedes Kalenderjahr. Die drei weiteren Aufrufe erstellen Artist-Projekte.

```powershell
chart-race songs history.zip
chart-race songs history.zip --mode all --step 7 --out songs
chart-race artists history.zip
chart-race artists history.zip --lines --out lines
chart-race artists history.zip --window 30 --seconds-per-day 0.1 --out window
```

| Aufruf | Projekt unter dem Ausgabeordner | Filmdauer |
| --- | --- | --- |
| `songs --mode preview` (Standard) | `preview` | Die ersten vollständigen Tage bis höchstens 60 Sekunden |
| `songs --mode full` | `full` | Gesamter Hörverlauf |
| `songs --mode years` | Je ein Ordner pro Kalenderjahr, z. B. `2024` | Alle ausgewerteten Tage des Jahres |
| `songs --mode all` | Alle drei Varianten | Wie oben |
| `songs --mode data` | Kein Projekt, nur Daten und lokale Ansichten | Keine Tonspur |
| `artists` oder `artists --lines` | `film` | Gesamtwertung mit rund vier Sekunden Endstand |
| `artists --window 30` | `film` | Alle Tage der 30-Tage-Wertung |

Für [Songs](songs.md) ist der Standardordner `race-build`. `--step` bestimmt die Sekunden pro Woche (1 bis 30, Standard 3). Bei Jahresprojekten zählen die Vortage aus dem Dezember weiter. Bei durchgehender Führung setzt auch die [Tonspur](song-audio.md) an der erreichten Stelle ein.

Für [Artists](artists.md) ist der Standardordner `artist-build`. Ohne `--seconds-per-day` dauert jeder Tag der Gesamtwertung 0,06 Sekunden und jeder Tag der 30-Tage-Wertung 3/7 Sekunden. Mit `--window 30 --prepare` entsteht nur die Profilliste.

## Projekt kopieren und öffnen

Für die Erzeugung brauchst du keinen Renderer. Ohne Aufnahmen reicht die EXE. Für lokale Aufnahmen unter `--media` (Standard `media`) nutze FFmpeg und für die Gesamtauswertung zusätzlich FFprobe. Kopiere den ganzen Projektordner einschließlich `index.html`, `hyperframes.json`, `compositions` und `assets`. Öffne den Ordner als HyperFrames-Projekt. Die Startseite allein lädt die Szene im Browser nicht. Für die direkte Browseransicht öffne die jeweilige HTML-Datei im übergeordneten Ausgabeordner.

Das Projekt enthält die verwendeten Bilder, die Szene, GSAP mit Lizenzhinweis und bei vorhandenem Ton `assets/mix.wav`. Der Aufruf ersetzt gleichnamige Dateien. Ältere Bilder mit anderer Endung können im Ordner bleiben. Verwende für eine Weitergabe einen frischen Ausgabeordner und beachte, dass die Dateien persönliche Hörgewohnheiten enthalten.

Die [Browserabnahme](songs.md#browserabnahme) nutzt künstliche ZIP-Dateien und prüft die Projekte in einem temporären Verzeichnis ohne Netzwerk. Mit `npm test -- projects.spec.ts` prüfst du gezielt Vorschau, Kalender und Rangwechsel.
