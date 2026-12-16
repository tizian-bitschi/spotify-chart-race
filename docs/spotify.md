# Cover, Hörproben und Porträts von Spotify

Ersetze die Beispiel-ID durch die Spotify-ID des Songs.

```powershell
chart-race cover spotify:track:aaaaaaaaaaaaaaaaaaaaaa -o cover
chart-race preview aaaaaaaaaaaaaaaaaaaaaa -o probe.mp3
chart-race spotify-import race-build/charts.json --media media --start 0 --weeks 20 --step 3
```

## Einzelabruf

Beide Befehle akzeptieren Spotify-Links, Spotify-URIs und 22-stellige Song-IDs.
Für ein Album verwende bei `cover` den Album-Link oder `spotify:album:…`.
Ohne `-o` oder `--output` entstehen im aktuellen Ordner
`<ID>-cover.jpg` (je nach Format auch PNG oder WebP) und `<ID>-preview.mp3`.
Das Programm wählt das größte Bild. Gib beim Cover die passende Endung an oder
lass sie weg. Vorhandene Zieldateien bleiben erhalten.

## Sammelimport

`spotify-import` liest die von `songs` erzeugte Datei `charts.json`.
Die Beispielwerte sind die Standardwerte. `--start` überspringt ganze Wochen.
`--weeks 0` wählt den gesamten verbleibenden Zeitraum. Bei Tagesständen
entspricht eine Woche sieben aufeinanderfolgenden Einträgen. Ältere
Auswertungen ohne `days_per_sample` enthalten einen Eintrag je Woche.

Der Import sucht zuerst im Medienordner nach dem Songschlüssel und allen
bekannten Spotify-IDs. Er ergänzt Hörproben für Spitzenreiter und Cover für
alle ausgewählten Songs. Songs mit demselben Artist und demselben nicht
leeren Albumtitel teilen sich ein Cover. Vorhandene Bilder haben Vorrang.

Für Aufnahmen ohne Startposition benötigt das Programm `ffmpeg` im Suchpfad.
Es untersucht die ersten 60 Sekunden und sucht einen gleichmäßig lauten
Abschnitt für den längsten Musikeinsatz. `--step` gibt die Sekunden je Woche
an. Einträge in `offsets.json` bleiben erhalten.

Spotify erhält für den Abruf die Art des Eintrags und seine ID. Anschließend
ruft das Programm die angebotene Mediendatei ab. Hörverlauf, Tagesstände und
Abspielzahlen bleiben lokal. Fehlende Medien meldet der Sammelimport mit
`Missing` und dem Songschlüssel. HTTP 403 oder 429 beendet den Import sofort
mit Fehlerstatus. Bisher gespeicherte Dateien bleiben erhalten.

## Artist-Porträts

```powershell
chart-race artists Verlauf.zip --window 30 --prepare --out artists30
chart-race artist-photos artists30/profiles.json --out artists30/portraits
```

Hast du bereits eine Profilliste, reicht der zweite Aufruf. Er ersetzt
`artist_photos.py`. Der Zielordner ist Pflicht. Der Import verwendet vorhandene
JPG-, JPEG-, PNG- und WebP-Dateien mit dem Artist-Schlüssel oder einer
zugehörigen Song-ID als Dateinamen.

Für fehlende Bilder prüft der Import pro Artist die ersten drei gültigen
Song-IDs. Er vergleicht den Namen lokal ohne Beachtung der Groß- und
Kleinschreibung. Bei einem Treffer lädt er das größte Profilbild, prüft
die Bilddaten und speichert es unter dem Artist-Schlüssel.

Bis zu vier Abrufe laufen gleichzeitig. Bei HTTP 403 oder 429 starten keine
weiteren Abrufe und der Befehl endet mit Fehlerstatus. `Missing` nennt den
Schlüssel und den Namen jedes Artists ohne Bild. Die Zusammenfassung zählt
auch vorhandene Bilder mit.

## Test

`cargo test --locked --test spotify` verwendet künstliche Chartdaten, einen
lokalen HTTP-Server und FFmpeg. Die Tests setzen für den gestarteten Prozess
`CHART_RACE_SPOTIFY_TEST_PORT`. Damit gehen alle Abrufe an 127.0.0.1.
