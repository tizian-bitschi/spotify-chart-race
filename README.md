# Spotify Chart Race

[Fachlicher Zweck und Funktionen](docs/funktionen.md) · [Glossar](GLOSSARY.md) · [Umstieg und Standardwerte](docs/umstieg.md) · [Windows-Paket](docs/paket.md)

Die Windows-EXE berechnet aus dem erweiterten Spotify-Hörverlauf Tagesstände und erzeugt lokale HTML-Ansichten. Kopiere `chart-race.exe` und das ZIP in einen privaten Ordner. Öffne dort PowerShell.

```powershell
.\chart-race.exe songs Verlauf.zip --mode data
.\chart-race.exe artists Verlauf.zip --window 30
.\chart-race.exe artists Verlauf.zip --out gesamt
```

Öffne `race-build/Songs.html`, `artist-build/30-Day-Artists.html` oder `gesamt/All-Time-Artists.html` im Browser. Die erzeugten Dateien enthalten persönliche Daten. Bewahre ZIP, Medien und Ergebnisse außerhalb des Repositorys auf. Die folgenden Beispiele setzen voraus, dass `chart-race` im Suchpfad liegt. Sonst verwende den Pfad zur EXE.

## Hörverlauf mit Rust prüfen

Mit Rust und Cargo baust und testest du die Windows-EXE im Projektordner.

```powershell
cargo test --locked
cargo build --release --locked
.\target\release\chart-race.exe history --help
.\target\release\chart-race.exe history .\Verlauf.zip
.\target\release\chart-race.exe history .\Verlauf.zip --ranking plays --zone UTC --exclude-platform web
```

Für den Aufruf reichen die EXE und das ZIP mit dem erweiterten Hörverlauf. Die EXE liest die Audio-JSON-Dateien direkt im Archiv und zeigt den ersten und letzten gewerteten Kalendertag sowie die Zahl der gewerteten Wiedergaben. Sie arbeitet offline.

Standardmäßig gilt die Zeitwertung (`minutes`) mit mehr als 30 Sekunden in der Zeitzone `Europe/Berlin`. Ohne `--cap-minutes` zählt die volle Hördauer. Eine positive ganze Zahl begrenzt die Minuten pro Wiedergabe. Die Anzahlwertung (`plays`) zählt ab genau 30 Sekunden, schließt übersprungene Songs aus und erlaubt keine Begrenzung. Standardmäßig zählen alle Plattformen. Wiederhole `--exclude-platform` für jeden exakt auszuschließenden Namen.

`--json` gibt die Tageswerte je Song (`days` mit `plays` und `ms`) und die Songdaten einschließlich Spotify-IDs (`tracks`) aus. Diese Ausgabe enthält persönliche Daten. Bewahre sie außerhalb des Projekts auf.

## Installation

Für die [MP4-Ausgabe](docs/export.md) benötigst du Node.js, Chrome, FFmpeg, FFprobe und HyperFrames. Die Zeitzonen sind bereits in der EXE enthalten.

```powershell
npm install --global hyperframes@0.10.44
hyperframes doctor
```

## Artist-Top-10 der letzten 30 Tage

`chart-race artists --window 30` nutzt dieselbe Tagesachse, Animation und Geschwindigkeit wie die Songcharts. Jede Tageswertung enthält die Minuten dieses Tages und der 29 vorherigen Kalendertage. Das Fenster läuft über Monats- und Jahresgrenzen weiter. Bei Gleichstand entscheiden zuerst die Zahl der Wiedergaben und dann der Name. Die Nummer eins zeigt den aktuellen Musiktitel, darunter stehen die übrigen neun Artists mit der Anzahl verschiedener Titel im Fenster.

```powershell
chart-race artists "D:\Daten\my_spotify_data.zip" --window 30 --out artists30 --prepare
chart-race artist-photos artists30/profiles.json --out artists30/portraits
chart-race artists "D:\Daten\my_spotify_data.zip" --window 30 --out artists30 --media mein-lauf/medien
chart-race export artists30/charts.json --out artists30/videos --media artists30/portraits
```

Die ersten zwei Befehle sind optional. Der Fotoimport fragt mit Spotify-Track-IDs die Artist-Profile ab. Du kannst im Ordner `portraits` auch eigene Bilder unter dem Schlüssel aus `profiles.json` ablegen. Fehlt ein Bild, erscheinen Initialen. Der Film spielt vorhandene lokale Hörproben des führenden Artists. Für jeden Einsatz sucht er zuerst den Song mit den meisten Hörminuten im aktuellen Fenster. Fehlt ein passender Titel, bleibt die Stelle still.

Mit `--exclude-platform` kannst du Geräte bei beiden ZIP-Aufrufen identisch filtern. Standard sind drei Sekunden je Woche. Die interaktive Datei `30-Day-Artists.html` enthält die Bilder und folgt beim Suchen dem gewählten Tagesstand. `Top-10.csv` enthält den Endstand. Alle Ausgaben bleiben lokal.

## All-Time Artists

Der eigene Modus `chart-race artists` summiert die gehörte Zeit ab dem ersten Tag, auch für Songs außerhalb der Songcharts. Die Top 30 beginnen an Silvester nicht von vorn. Jeder Eintrag zählt einmal für den Albuminterpreten aus `master_metadata_album_artist_name`. Gastbeiträge werden nicht zusätzlich gezählt. Bei gleicher Hördauer entscheiden die Zahl der Wiedergaben und anschließend der Name.

```powershell
chart-race artists "D:\Daten\my_spotify_data.zip" --out artists --media mein-lauf/medien --seconds-per-day 0.06
Set-Location artists/film
hyperframes check
hyperframes render --fps 30 --output ../Top-30.mp4
```

Die Auswertung berücksichtigt auch Skips mit mehr als 30 Sekunden, korrigiert Offline-Zeiten und unterstützt `--exclude-platform` und `--zone`. Ein Jahr dauert bei 0,06 Sekunden pro Tag knapp 22 Sekunden. Die letzten vier Sekunden zeigen den Endstand.

`All-Time-Artists.html` läuft offline, enthält die durchsuchbare Rangliste aller Artists und zeigt das Rennen ohne Ton. Die Tabelle in `Top-30.csv` enthält den Endstand. Beide Dateien enthalten persönliche Daten. Für den Film wählt das Tool lokale Ausschnitte des jeweils führenden Artists aus und wechselt bei längeren Führungsphasen den Titel. Die verwendeten Dateien stehen in `film/cues.csv`. Ohne passende Audiodatei bleibt der Abschnitt still.

### Fortlaufende Linien

Mit `--lines` zeichnet der All-Time-Modus die kumulierten Hörminuten als Linien. Nutze dafür einen eigenen Ausgabeordner.

```powershell
chart-race artists "D:\Daten\my_spotify_data.zip" --out linien --media mein-lauf/medien --lines
Set-Location linien/film
hyperframes check
hyperframes render --fps 30 --output ../Verlauf.mp4
```

Die Zeitachse beginnt am ersten Hörtag und wächst bis zum aktuellen Tag im Film. Die Skala der Minuten passt sich dem Spitzenwert an. Die aktuellen Top 30 erscheinen mit ihrem gesamten bisherigen Verlauf. Die fünf führenden Artists sind direkt am Linienende beschriftet. In der Datei `All-Time-Artists-Lines.html` kannst du auch Artists außerhalb der Top 30 suchen und per Klick auf die Tabellenzeile hervorheben. Die Tabelle neben dem Graphen zeigt den Endstand. Die Auswahl zeigt den Wert am gewählten Datum.

## Gesamtfilm und Jahresfilme

Für einen vollständigen Lauf mit eigenen Audiodateien verwendest du einen neuen Zielordner. Die Zuordnung der Dateien steht unter „Bild und Ton“. Der optionale Spotify-Import lässt sich nach dem ersten Befehl ausführen.

```powershell
chart-race songs "D:\Daten\my_spotify_data.zip" --out mein-lauf --mode data
chart-race export mein-lauf/charts.json --media mein-lauf/medien --out mein-lauf/filme
```

`chart-race export` mischt eine durchgehende Tonspur, rendert die Jahre separat und prüft die Dauer der MP4-Dateien. Der Fortschritt steht in Fortschritt.txt. Bei fehlenden oder zu kurzen Aufnahmen stoppt das Programm vor dem Rendern. Mit --allow-missing bleiben die betreffenden Stellen still. Mindestens eine Audiodatei muss vorhanden sein.

## Vorschau und einzelne Projekte

Für jeden Export einen eigenen Ausgabeordner wählen. Dateien im gewählten Ausgabeordner werden neu geschrieben.

```powershell
chart-race songs "D:\Daten\my_spotify_data.zip" --out mein-lauf --mode all
Set-Location mein-lauf\preview
hyperframes check
hyperframes preview
hyperframes render --fps 30 --output ../vorschau.mp4
```

Die Modi preview, full, years, data und all erstellen die ersten maximal 60 Sekunden, den Gesamtfilm, Jahresprojekte, nur die Daten oder alles. Die MP4-Ausgabe erfolgt separat. Für einen Jahresfilm im entsprechenden Jahresordner dieselben HyperFrames-Befehle ausführen. Mit `chart-race render .\mein-lauf` erzeugst du alle Jahresfilme und die Gesamtfassung. Ohne `--allow-missing` bricht das Programm bei fehlenden oder zu kurzen Aufnahmen vor dem ersten Rendern ab.

## Wertung

Standardmäßig bestimmt die **gehörte Zeit** die Reihenfolge. Jede Wiedergabe über 30 Sekunden zählt mit ihrer gesamten Dauer, auch bei einem Skip. Genau 30 Sekunden zählen nicht. Das Tool addiert Millisekunden und rundet erst für die Minutenanzeige im Video. Bei gleicher Hördauer gewinnt die höhere Zahl an Wiedergaben. Bei erneutem Gleichstand entscheidet ein stabiler Titelschlüssel.

Mit `--cap-minutes 10` zählen pro Wiedergabe höchstens zehn Minuten. Ohne die Option gilt keine Obergrenze. Der alternative Modus `--ranking plays` zählt Wiedergaben ab einschließlich 30 Sekunden und verwirft Einträge mit `skipped = true` oder `reason_end = fwdbtn`. In diesem Modus entscheidet bei Gleichstand die Hördauer. Bestehende Datendateien ohne Wertungsangabe behalten beim Export ihre Play-Wertung.

Für Offline-Wiedergaben mit `offline = true` liest das Tool `offline_timestamp` als Unix-Zeit in Sekunden oder Millisekunden. Als Plausibilitätsgrenze gelten 30 Tage vor `ts` bis einschließlich `ts`. Fehlt der Wert oder liegt er außerhalb dieses Bereichs, zählt der Kalendertag von `ts`. Die Einstellung `--zone` gilt für beide Zeitstempel.

Mit `--exclude-platform` kannst du beim Einlesen der ZIP einzelne Geräte ausschließen. Verwende pro Gerät den exakten Wert des Feldes `platform`. Wiederhole die Option bei mehreren Werten. Ohne diese Option berücksichtigt das Tool alle Geräte. Bei Änderungen der Regeln musst du die Datei `charts.json` aus der ZIP neu erzeugen. Das gilt auch für die Vorschau.

Das Tool liest die Audio-JSON-Dateien aus der erweiterten Streaming-Historie und gruppiert Einträge mit gleichem Titel und Interpreten. Die Wertung umfasst jeden Kalendertag und die 29 Vortage. Mit `--window 7` verkürzt sich das Fenster auf sieben Tage. Die ersten Januartage beziehen den Dezember ein. Sobald das gesamte Fenster leer ist, fallen die Songs aus dem Bild und die Musik verstummt.

`--zone Europe/London` ändert die Zeitzone, `--step 5` setzt fünf Videosekunden pro Woche. Die Standardwerte sind Europe/Berlin und drei Sekunden pro Woche. In charts.json enthält das Feld `weeks` die Tagesstände. Jede Zeile enthält die Anzahl der Wiedergaben in `n` und die gewertete Dauer in `ms`.

## Bild und Ton

winners.csv enthält den Schlüssel und mögliche Spotify-IDs. Lege in media je Titel eine Musikdatei und optional ein Cover ab. Dateiname ist der Schlüssel oder eine zugehörige Spotify-ID, gefolgt von .mp3, .m4a, .wav, .flac, .ogg, .opus, .aac, .mp4 bzw. .jpg, .jpeg, .webp oder .png. Andere Ordner über --media angeben. Ohne Cover erzeugt das Tool ein grafisches Motiv. Ohne Musikdatei fehlt der entsprechende Ton. Fehlen alle Aufnahmen, enthält der Film keine Audiospur.

Optional in media/offsets.json pro Schlüssel einen Startpunkt in Sekunden eintragen, z. B. `{"0123456789abcdef": 42.5}`. Sonst beginnt der Ausschnitt bei Sekunde null. Bei mehreren Siegen in Folge läuft er weiter. Der Ton wird normalisiert und zwischen zwei Aufnahmen mit Sinus- und Kosinuskurven überblendet, bei drei Sekunden pro Woche rund 0,35 Sekunden lang. An Pausen und äußeren Rändern wird separat ein- und ausgeblendet. Zu kurze Quellreserven führen zu getrennten Blenden. cues.csv enthält Zeiten in Sekunden sowie ready, short, missing oder silence. Nach jeder Medienänderung `chart-race songs` erneut ausführen. HyperFrames-Projekte erst danach manuell bearbeiten.

## Freigegebene Downloads

[Freigegebene Quellen](docs/sources.md) beschreibt unterstützte Formate und Einschränkungen. Trage nur selbst geprüfte, zum Download freigegebene HTTPS-Links in eine Kopie von winners.csv mit zusätzlicher Spalte url ein. Trennzeichen ist das Semikolon. Ohne --download prüft das Programm nur die Einträge. Keine Spotify-Links, Logins, Cookies oder automatische Suche. Der Download benötigt Internet, die Zuordnung erfolgt lokal.

```powershell
chart-race sources quellen.csv
chart-race sources quellen.csv --download
```

Der Import legt FLAC-Dateien in media ab. Vor einer Veröffentlichung die Rechte für Musik und Cover prüfen. Die enthaltene GSAP-Laufzeit 3.15.0 stammt von https://cdn.jsdelivr.net/npm/gsap@3.15.0/dist/gsap.min.js und unterliegt der [GSAP-Lizenz](https://gsap.com/standard-license/).

## Spotify-Import und Links

Die Datei links.html enthält die Spitzenreiter mit Direktlinks. Die erste URL verweist auf die im Export am häufigsten gespielte Track-ID derselben Titel-Interpret-Kombination. Die weiteren Versionen sind separat verlinkt. In winners.csv und cues.csv steht der Hauptlink in spotify_url. Das Tool ruft Links erst bei Nutzung des optionalen Imports oder einem Klick auf.

`chart-race spotify-import` lädt Hörproben und Cover für ein ausgewähltes Zeitfenster. Dazu gehen Track-IDs an die öffentlichen Spotify-Embeds. ZIP, Abspielzahlen und Zeitstempel bleiben lokal. Bitte nur mit den passenden Nutzungsrechten verwenden. Verfügbarkeit und Seitenstruktur können sich ändern.

```powershell
chart-race songs "D:\Daten\my_spotify_data.zip" --out mein-lauf --mode data
chart-race spotify-import mein-lauf/charts.json --weeks 20 --media mein-lauf/medien
chart-race songs "D:\Daten\my_spotify_data.zip" --out mein-lauf --media mein-lauf/medien --mode preview
```

--weeks 20 verarbeitet die ersten 20 Wochen. Mit --start 20 beginnt der Import bei Woche 21. --weeks 0 verarbeitet den Rest. Für geänderte Wochendauern dasselbe --step bei beiden Befehlen übergeben. Vorhandene Dateien bleiben erhalten. Bei HTTP 403 oder 429 endet der Abruf. Pro Album und Interpret dient ein Cover für alle zugehörigen Songs. Der Import wählt den Startpunkt anhand der Signalenergie in Viertelsekunden und schreibt ihn in offsets.json. Manuelle Werte haben Vorrang.

Das Diagramm interpoliert zwischen Tagesständen. Die Musik folgt der täglichen Nummer eins. Bei drei Sekunden pro Woche kann der Titel alle 0,429 Sekunden wechseln. Die genauen Tageswerte stehen in charts.json. Das Feld date in cues.csv bezeichnet den ersten gewerteten Tag des jeweiligen Abschnitts.

Die Zeitachse läuft im 30-Tage-Modus mit 20 Pixeln pro Tag. Der feste Pfeil markiert den aktuellen Zeitpunkt. Die hervorgehobene Zahl zeigt den aktuellen Kalendertag. Der Streifen umfasst diesen Tag und die 29 Vortage. Die Monatsgrenzen und die Jahreszahl folgen dem Kalender, auch während Hörpausen.

## Tests

Die [Abnahmematrix](reference/coverage.md) ordnet alle 70 Referenzfälle den heutigen Tests zu. Die Tests erzeugen künstliche Hörverläufe und Medien. Installiere Rust, Node.js, Chrome, FFmpeg und FFprobe. Die Browsertests prüfen auch exportierte Filmprojekte.

Der separate MP4-Test nutzt die installierte HyperFrames-CLI und Tesseract OCR mit englischen Sprachdaten. Prüfe mit `tesseract --list-langs`, dass `eng` verfügbar ist. Führe für alle Tests inklusive Browser und echtem Export nach der Installation Folgendes in PowerShell aus.

```powershell
cargo build --locked
cargo test --locked
node --test reference/compare.test.mjs
npm ci --ignore-scripts
$env:BROWSER_CHANNEL = "chrome"
npm test
cargo test --locked --test film -- --ignored --nocapture
```

Der MP4-Test erzeugt aus älteren Artist-Daten ohne Modusangabe einen zwölfsekündigen Gesamtfilm und zwei Jahresfilme mit je sechs Sekunden. Er prüft Auflösung, Bildrate und Dauer. Am Schnitt liest er den 31. Dezember 2023 und den 1. Januar 2024 aus den Bildern. In der Mitte beider Tage prüft er, dass Artist führt und BLUE und GREEN die Plätze tauschen. Ein ansteigender Testton läuft über Sekunde 6 hinweg und beginnt laut Musikeinsaetze.csv bei Sekunde 10 erneut. Der Test misst die Frequenzen in allen drei Filmen und löscht anschließend den temporären Ordner.
