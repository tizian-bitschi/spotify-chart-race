# Jahresfilme und Gesamtfilm exportieren

Installiere Node.js, die HyperFrames-CLI (getestet mit `npm install -g hyperframes@0.10.44`), FFmpeg und FFprobe. Die Programme müssen über PATH erreichbar sein. Unter Windows ruft das Programm das installierte HyperFrames-Modul direkt mit Node auf. Bei Bedarf setzt du `HYPERFRAMES_BROWSER_PATH` auf die lokale Chrome-EXE.

## Aus Tagesständen

```powershell
chart-race songs history.zip --mode data --out songs
chart-race export songs/charts.json --media media --out filme --step 3
```

Der zweite Befehl funktioniert auch mit einer vorhandenen `charts.json`. Er erwartet tägliche Werte für ein Fenster von 7 oder 30 Tagen. Für Songs legt `--step` die Sekunden pro Woche fest (1 bis 30, Standard 3). Bei älteren Songdaten ohne `ranking` gilt die Anzahlwertung.

```powershell
chart-race artists history.zip --window 30 --media media --out artists
chart-race export artists/charts.json --media media --out artist-filme
```

Artist-Filme behalten die Tagesdauer und verwenden die Zeitwertung. Fehlt `artist_mode`, erkennt der Export Artists am Feld `isArtist`. Der Ordner `film` neben `charts.json` enthält die benötigten Porträts, `cues.csv` und `assets/mix.wav`. Hebe ihn zusammen mit den Tagesständen auf.

Wähle für jeden Export einen neuen Ausgabeordner. In `Fortschritt.txt` siehst du die Arbeitsschritte. `Musikeinsaetze.csv` zeigt fehlende (`missing`) und zu kurze (`short`) Aufnahmen. Beide stoppen den Export vor dem Rendern. Ergänze die Aufnahmen oder starte den Export mit `--allow-missing` und einem neuen Ausgabeordner. Dann bleiben Lücken stumm. Ohne Tonspur bricht der Export auch mit dieser Option ab.

HyperFrames rendert jedes Jahr einzeln. FFmpeg erstellt daraus `YYYY.mp4` pro Jahr und `Chart-Race-YYYY-YYYY.mp4` mit der durchgehenden Tonspur. FFprobe prüft Auflösung (1080 × 1920), Bildrate (30 Bilder/s) und Dauer der Bild- und Tonspur.

## Bestehende Projekte

```powershell
chart-race songs history.zip --mode all --media media --out projekte
chart-race render projekte
```

`render` prüft zuerst die Musikeinsätze und Zieldateien aller vierstelligen Jahresordner und des Ordners `full`. Vorhandene MP4-Dateien bleiben erhalten und stoppen den Lauf. Auch hier erlaubt `--allow-missing` Lücken. Danach führt das Programm pro Projekt `hyperframes check` und den Renderlauf aus. Die Filme liegen direkt im Projektordner neben den Unterordnern.

## Abnahme

```powershell
cargo test --locked --test export
cargo test --locked --test film -- --ignored --nocapture
```

Der erste Testlauf ersetzt HyperFrames durch ein einfarbiges Testvideo mit passender Bildanzahl. Der zweite verwendet HyperFrames und benötigt zusätzlich Tesseract mit englischen Sprachdaten auf PATH. Er prüft die beiden sechssekündigen Jahresfilme und den zwölfsekündigen Gesamtfilm mit künstlichen Daten. Er vergleicht Datum, Rangfolge und Einzelbilder am Jahreswechsel 2023/2024 und misst den Testton vor und nach dem Schnitt bei Sekunde 6 sowie dem Neustart bei Sekunde 10.
