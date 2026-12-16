# Lokale Medien prüfen

```powershell
chart-race media .\Verlauf.zip --media .\media --portraits .\portraits
```

Ohne Pfadangaben sucht der Befehl in `media` und `portraits` unter dem aktuellen Arbeitsordner. Die Filter und Wertungsoptionen von `history` gelten auch hier. `chart-race media --help` listet sie auf.

Die Prüfung liest das Archiv und lokale Dateinamen offline. Sie benötigt keine Chartansicht und ändert keine Dateien. Sie prüft weder die Abspielbarkeit noch die Länge einer Aufnahme.

Die JSON-Ausgabe enthält unter `songs` für jeden Song-Schlüssel den Titel, den Artist, die Aufnahme (`recording`), das Cover (`cover`) und die Startposition in Sekunden (`start_s`). Unter `artists` stehen je Artist-Schlüssel der Name und das Porträt (`portrait`). Dateinamen beziehen sich auf den jeweiligen Ordner. `null` bedeutet, dass die Datei fehlt. Ein erneuter Aufruf berücksichtigt alle Änderungen.

Zuerst sucht das Programm nach dem Song-Schlüssel oder beim Porträt nach dem Artist-Schlüssel. Dann folgen die Spotify-Track-IDs nach Häufigkeit, bei Gleichstand nach erstem Vorkommen. Für Porträts zählen alle Songs des Artists in absteigender Reihenfolge ihrer gewerteten Hördauer. Bei Gleichstand zählt die Einlesereihenfolge der Tage und darin die der Songs.

Pro Dateiname gilt diese Reihenfolge.

- Aufnahmen in `media` — `.mp3`, `.m4a`, `.wav`, `.flac`, `.ogg`, `.opus`, `.aac`, `.mp4`
- Cover in `media` und Porträts in `portraits` — `.jpg`, `.jpeg`, `.png`, `.webp`

`media/offsets.json` ordnet Song-Schlüsseln Startpositionen in Sekunden zu, etwa `{"a9d9fb9e0c6389a1":1.75}`. Fehlt die Datei oder der Schlüssel, beginnt die Hörprobe bei Sekunde 0.

## Offline testen

`cargo test --offline --test media` verwendet ein künstliches ZIP-Archiv und temporäre Dateien. Die Rust-Abhängigkeiten müssen bereits lokal vorliegen.
