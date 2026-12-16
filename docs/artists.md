# Gesamtwertung der Artists

Die beiden Aufrufe legen getrennte Ausgaben für Balken und Linien an.

```powershell
chart-race artists history.zip
chart-race artists history.zip --lines --out artist-lines
```

Der erste Aufruf schreibt nach `artist-build`. Verwende für eigene Ausgaben mit `--out` einen privaten Ordner außerhalb des Projekts. Ein neuer Lauf ersetzt gleichnamige Dateien.

* `artists.json` enthält ab dem ersten gewerteten Tag die täglichen Top 30. An Tagen ohne Wiedergaben bleibt der Tagesstand erhalten. Bei Balken verweist der Index auf die alphabetisch geordneten Namen aller Artists, die einmal die Top 30 erreicht haben.
* Mit `--lines` folgen die Namen dem vollständigen Endstand. Für jeden Artist enthält `series` die Paare aus Tagesindex ab null und gesamter Hördauer in Millisekunden. Nur Tage mit Zuwachs erhalten einen Eintrag. Auch Zeiten vor dem ersten Eintritt zählen.
* `standings.json` stellt den vollständigen Endstand aus der bisherigen HTML-Ansicht als eigene Datei bereit. Jede Zeile enthält Artist, Millisekunden, Anzahl der Wiedergaben und Anzahl verschiedener Songs.
* `Top-30.csv` enthält die ersten 30 Plätze im Endstand. Erst hier rundet das Programm Minuten auf zwei Nachkommastellen.

Jede gewertete Wiedergabe zählt mit ihrer gesamten Hördauer für den Albuminterpreten. Bei gleicher Hördauer gewinnt die höhere Zahl an Wiedergaben. Danach entscheidet der Name zunächst ohne Beachtung der Groß- und Kleinschreibung und zuletzt in Originalschreibweise.

`--zone` legt die Zeitzone fest (Standard `Europe/Berlin`). Wiederhole `--exclude-platform` für jede auszuschließende Plattform. `--seconds-per-day` akzeptiert 1/30 bis 1 Sekunde als Dezimalzahl (Standard `0.06`). Die Dauer enthält rund vier Sekunden für den Endstand.

Öffne für die Balken `artist-build/All-Time-Artists.html` und für die Linien `artist-lines/All-Time-Artists-Lines.html` im Browser. Beide Dateien enthalten die Daten und Skripte und funktionieren offline. Die Ansichten sind stumm.

Mit dem Schieberegler wählst du den Tagesstand. Die Tabelle zeigt die ersten 30 Plätze des Endstands. Die Suche erfasst alle Artists im Endstand. Wähle in der Linienansicht einen Artist in der Tabelle, um seine Hördauer ab der ersten Wiedergabe zu verfolgen. „Zurücksetzen“ hebt die Auswahl auf.

Ohne lokale Aufnahmen reicht die EXE mit dem ZIP-Archiv.

## Artist-Top-10 für 30 Tage

```powershell
chart-race artists history.zip --window 30 --out artist-window
chart-race artists history.zip --window 30 --prepare --out artist-window
```

Der erste Aufruf wertet für jeden Kalendertag diesen Tag und die 29 Vortage aus. Alle Songs eines Artists zählen, auch außerhalb der Song-Top-10. Die Regeln für Gleichstände entsprechen der Gesamtwertung. Ein leerer Tagesstand beendet die Führungsphase. Das Wertungsfenster nutzt standardmäßig 3/7 Sekunden pro Tag. `--lines` gilt nur für die Gesamtwertung.

* `charts.json` enthält die täglichen Top 10 in `weeks`. Der Artist-Schlüssel in `k` verweist auf `tracks`. Leere Tage haben eine leere Liste in `rows`.
* `changes.json` enthält je Tag eine Liste der Artists mit neuen oder abgelaufenen Wiedergaben. Jede Zeile enthält Name, Hördauer in Millisekunden, Anzahl der Wiedergaben, Anzahl verschiedener Songs und den Sortierindex des Namens ab null. Null Millisekunden entfernen den Artist aus der Tabelle.
* `standings.json` enthält alle Artists im letzten Wertungsfenster. `Top-10.csv` enthält die ersten zehn Plätze.
* `profiles.json` ordnet den Artist-Schlüsseln der sichtbaren Artists Namen und Spotify-IDs ihrer Songs für die Porträtsuche zu. Mit `--prepare` schreibt das Programm nur diese Datei.

### Tagesstand im Browser ansehen

Öffne nach dem ersten Aufruf `artist-window/30-Day-Artists.html`. Die Ansicht startet beim Endstand. Ziehe den Regler auf einen früheren Tag oder starte die Wiedergabe mit „Abspielen“. Der Kalender markiert den gewählten Tag. Über der Tabelle steht das Wertungsfenster. Die Suche findet auch Artists ab Platz 11 und zeigt ihren Platz im Tagesstand. In einer Hörpause bleibt die Tabelle leer, sobald die letzte Wiedergabe aus dem Wertungsfenster fällt.

Ohne Porträt zeigt das Diagramm die Initialen. Speichere ein Bild unter dem Artist-Schlüssel aus `profiles.json` oder einer dort aufgeführten Spotify-ID im Ordner `artist-window/portraits`. Das Programm erkennt JPG, JPEG, PNG und WebP. Mit `--portraits D:\Bilder` wählst du einen anderen Ordner.

Führe den ersten Aufruf nach Änderungen erneut aus und öffne die HTML-Datei neu. Sie enthält die Porträts und Tagesstände und funktioniert allein offline. Bewahre die Datei privat auf.

## Tonspur für beide Artist-Wertungen

```powershell
chart-race artists history.zip --media media --out gesamt
chart-race artists history.zip --media media --window 30 --out fenster
```

Lege die Aufnahmen unter dem Song-Schlüssel oder der Spotify-ID im Ordner `media` ab. Das Programm nutzt FFmpeg für die Hörproben und zusätzlich FFprobe für die Aufnahmelängen der Gesamtwertung. Beide Programme müssen im Suchpfad stehen. Die Startpositionen aus `offsets.json` gelten nur für Song-Charts.

* Im Wertungsfenster beginnt bei jedem Wechsel des Spitzenreiters und spätestens nach 10,8 Sekunden ein neuer Musikeinsatz. Für die Auswahl zählt die Hördauer am ersten Tag des Einsatzes. Der verfügbare Song des Spitzenreiters mit der längsten Hördauer startet jeweils bei 1,25 Sekunden.
* In der Gesamtwertung wechseln sich bis zu 18 Songs des Spitzenreiters mit der höchsten Hördauer im gesamten Verlauf ab. Die Aufnahme muss mindestens zwei Sekunden dauern. Bereits gehörte Songs haben Vorrang. Die Einsätze teilen die Führungsphase möglichst gleichmäßig auf. Die letzte Phase umfasst auch die rund vier Sekunden Standzeit.

Im Ausgabeordner nennt `film/cues.csv` Beginn, Ende, Song und Startposition jeder Hörprobe. Fehlt eine passende Aufnahme oder ein Spitzenreiter, steht dort `silence`. Bei einer zu kurzen Hörprobe steht dort `short`. Sobald Ton vorliegt, enthält `film/assets/mix.wav` den vollständigen Stereomix mit 48 kHz. Lücken bleiben still.

`cargo test --locked --test music` prüft die Tabelle und misst an künstlichen Testtönen, welcher Song an welcher Stelle zu hören ist.
