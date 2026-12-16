# Persönliche Spotify-Charts

Spotify Chart Race zeigt, wie sich die Musikvorlieben einer Person ändern.
Die Grundlage ist der erweiterte Hörverlauf eines Spotify-Kontos.
Das Programm berechnet für jeden Kalendertag eine Rangliste.

Ein Wertungsfenster zeigt, welche Musik die Person zuletzt besonders oft oder lange gehört hat.
Die Gesamtwertung zeigt, welche Artists über den gesamten Hörverlauf die längste Hördauer erreichen.
Der Film verbindet die Rangfolge mit der Musik der Spitzenreiter.

[Glossar](../GLOSSARY.md) · [Installation und Befehle](../README.md)

## Die passende Ansicht wählen

| Frage | Ansicht | Aufruf mit der ZIP-Datei |
| --- | --- | --- |
| Welchen Song höre ich am längsten oder am häufigsten? | Song-Top-10 für 7 oder 30 Tage | `chart-race songs` |
| Welche Artists höre ich in den letzten 30 Tagen am längsten? | Artist-Top-10 | `chart-race artists --window 30` |
| Wer führt seit Beginn des Hörverlaufs? | Artist-Top-30 mit Balken | `chart-race artists` |
| Wann hat ein Artist aufgeholt? | Artist-Top-30 mit Linien | `chart-race artists --lines` |

Die Jahresfilme zeigen Ausschnitte derselben Auswertung. Am 1. Januar beginnt keine neue Wertung.

## Hörverlauf eingrenzen

[Import und Songwertung](songs.md) und [Artist-Wertung](artists.md) nutzen dieselben Regeln für Datum und Zuordnung.

- Das Programm liest die Dateien `Streaming_History_Audio*.json` direkt aus der ZIP-Datei.
- Ein Eintrag braucht einen Songtitel und einen Albuminterpreten. Einträge ohne diese Angaben entfallen.
- Jede passende Zeile zählt einzeln. Das Programm entfernt keine doppelten Einträge.
- Mit `--exclude-platform` schließt du alle Einträge mit genau diesem Wert im Feld `platform` aus.
  Wiederhole die Option für weitere Werte. Ohne Filter zählen alle Plattformen.
- Die Zeitzone bestimmt den Kalendertag. Die Vorgabe für `--zone` ist `Europe/Berlin`.
- Normalerweise bestimmt `ts` den Zeitpunkt. Bei `offline = true` prüft das Programm zusätzlich `offline_timestamp`.
  Es erkennt Sekunden und Millisekunden. Der Zeitpunkt darf höchstens 30 Tage vor `ts` liegen.
  Er darf nicht nach `ts` liegen. Bei fehlenden oder ungültigen Werten gilt `ts`.

Der erste und der letzte Tag mit einer gewerteten Wiedergabe begrenzen die Auswertung.
Dazwischen stehen auch Tage ohne Musik. Ohne gewertete Wiedergabe bricht das Programm ab.

### Songs und Artists zuordnen

Gleicher Titel und gleicher Artist ergeben einen Song. Die Schreibweise muss genau übereinstimmen.
Ein anderes Album oder eine andere Spotify-ID trennt den Song nicht auf.
Ein Zusatz wie „Live“ im Titel ergibt einen eigenen Song.

Das häufigste Album liefert den Albumnamen. Die häufigste gültige Track-ID liefert den Hauptlink.
Die Häufigkeit bezieht sich auf alle gewerteten Wiedergaben im Hörverlauf.
Auch ohne gültige Track-ID zählt der Song.

Jede Wiedergabe zählt für genau einen Artist. Maßgeblich ist der Albuminterpret.
Gastmusiker erhalten keine eigene Gutschrift. Die Artist-Wertung enthält auch Songs außerhalb der Song-Top-10.

## Rangfolge prüfen

| Wiedergabe | Wertung nach Hördauer | Wertung nach Anzahl |
| --- | --- | --- |
| 29 Sekunden | entfällt | entfällt |
| genau 30 Sekunden, ohne Sprung zum nächsten Song | entfällt | 1 Wiedergabe |
| 31 Sekunden, dann Sprung zum nächsten Song | 31 Sekunden | entfällt |
| 90 Sekunden, ohne Sprung zum nächsten Song | 90 Sekunden | 1 Wiedergabe |

Die Anzahlwertung erkennt einen Sprung an `skipped = true` oder `reason_end = fwdbtn`.
Ein Merkmal genügt. Die Zeitwertung zählt bei mehr als 30 Sekunden die gesamte Hördauer.

| Wertung | Erstes Kriterium | Bei Gleichstand | Bei erneutem Gleichstand |
| --- | --- | --- | --- |
| Songs nach Hördauer, Vorgabe `--ranking minutes` | längere Hördauer | mehr Wiedergaben | kleinerer Songschlüssel |
| Songs nach Anzahl, `--ranking plays` | mehr Wiedergaben | längere Hördauer | kleinerer Songschlüssel |
| Artists in allen Ansichten | längere Hördauer | mehr Wiedergaben | Name in aufsteigender Reihenfolge |

Beim Namensvergleich zählt die Großschreibung erst im letzten Schritt.
Das Programm vergleicht Millisekunden. Die Rundung in der Anzeige ändert den Rang nicht.

Nur bei Songs nach Hördauer begrenzt `--cap-minutes` die Zeit je Wiedergabe.
Gib eine positive ganze Zahl an. Ohne Angabe gilt keine Grenze.
Bei einer Grenze von 10 Minuten zählen zwei Wiedergaben von 12 und 8 Minuten zusammen 18 Minuten.

### Tage mit und ohne Musik

Das Wertungsfenster enthält den angezeigten Tag. Bei 30 Tagen kommen 29 Vortage hinzu.
Mit `chart-race songs --window 7` kommen sechs Vortage hinzu.
Am Anfang zählen nur die vorhandenen Tage.

Ein Beispiel für sieben Tage zeigt die Wirkung einer Hörpause.
Eine Wiedergabe vom 28. Dezember zählt bis einschließlich 3. Januar.
Am 4. Januar entfällt sie. Dadurch kann ein anderer Song ohne neue Wiedergabe aufsteigen.
Bei einem leeren Wertungsfenster fehlen Spitzenreiter und Musik. Der Kalender läuft weiter.

Die Gesamtwertung behält alle bisherigen Hörzeiten. In einer Hörpause bleiben die Werte gleich.
Bei der Rückkehr in die Top 30 zählen auch die Zeiten außerhalb der Top 30.

## Tagesstände ansehen und vergleichen

### Top 10 im Film

Die [Animation](../scene.html) zeigt den Spitzenreiter groß und die Plätze 2 bis 10 darunter.
Ein Pfeil markiert den aktuellen Tag. Ein farbiger Streifen zeigt das Wertungsfenster.
Die Anzeige bewegt sich zwischen den Tagesständen. Die Musik folgt dem Spitzenreiter des jeweiligen Tages.
Für genaue Werte nutze `charts.json`. Das Feld `weeks` enthält Tagesstände.
`n` steht für die Zahl der Wiedergaben und `ms` für die gewertete Hördauer in Millisekunden.

- Bei Songs zeigt die Animation Titel, Artist und Minuten oder Wiedergaben.
  Das Cover beeinflusst die Farbe. Ohne Cover erscheint eine Grafik.
- Bei Artists zeigt sie die Minuten und das Porträt. Ohne Porträt erscheinen Initialen.
  Auf Platz eins steht zusätzlich der Song der Hörprobe oder ein Hinweis auf fehlenden Ton.
  Auf den anderen Plätzen steht die Zahl verschiedener Songs im Wertungsfenster.

### Interaktive Artist-Ansichten

Die [HTML-Ansichten](../artists.html) laufen lokal und ohne Ton. Beim Öffnen siehst du den Endstand.
Starte die Animation oder verschiebe den Zeitregler. Du kannst pausieren und das Tempo ändern.
Die Auswahl umfasst 0,5×, 1×, 2× und 4×.

Die Übersicht zeigt Zeitraum, Zahl der Artists und Hörminuten.
Die Tabelle enthält Rang, Name, Minuten, Wiedergaben und Zahl verschiedener Songs.
Die Suche findet auch Teile eines Namens. Sie behält die ursprünglichen Ränge bei.

| Datei | Diagramm | Tabelle und Suche |
| --- | --- | --- |
| `30-Day-Artists.html` | Top 10 mit eingebetteten Porträts | Alle Artists im gewählten Wertungsfenster, bis zu 10 Treffer sichtbar |
| `All-Time-Artists.html` | [Balken](../artists.js) für die bisherige Gesamtwertung | Alle Artists im Endstand, bis zu 30 Treffer sichtbar |
| `All-Time-Artists-Lines.html` | [Linien](../artist_lines.js) für die bisherige Gesamtwertung | Alle Artists im Endstand, bis zu 30 Treffer sichtbar |

Die Linien zeigen auch die Zeit vor dem ersten Aufstieg in die Top 30.
Die Zeitachse wächst mit dem Hörverlauf. Die Minutenskala folgt dem höchsten Wert.
Ohne Auswahl tragen die fünf führenden Linien Namen und Minuten.

Wähle eine Tabellenzeile per Klick, Eingabetaste oder Leertaste.
Die Ansicht hebt die Linie hervor und zeigt die Minuten am gewählten Datum.
Das funktioniert auch außerhalb der Top 30. Vor der ersten Wiedergabe steht der Wert auf null.
Mit „Zurücksetzen“ entfernst du die Auswahl.

### Ergebnisse weiterverwenden

| Ausgabe | Inhalt und Zweck |
| --- | --- |
| `winners.csv` | Jeder Song auf Platz eins erscheint einmal. Die Reihenfolge folgt dem ersten Tag auf Platz eins. Schlüssel, Album, IDs und Hauptlink helfen bei der Medienzuordnung. |
| `links.html` | Suche nach Songtitel oder Artist. Der Hauptlink und weitere Links wie „V2“ öffnen die Spotify-Versionen. |
| `Top-10.csv` | Die letzten 30 Tage am Ende des Hörverlaufs bestimmen den Endstand der Artists. |
| `Top-30.csv` | Die gesamte Hördauer bestimmt den Endstand der Artists. |
| `charts.json` | Tagesstände der Top 10 für Songs oder Artists und Angaben zu den Einträgen. |
| `changes.json` | Änderungen für die vollständige Artist-Tabelle im 30-Tage-Fenster. |
| `artists.json` | Tagesstände der Gesamtwertung und Musikeinsätze. Die Linienansicht enthält zusätzlich die Zeitreihen aller Artists. |

Beide Artist-Tabellen enthalten Rang, Artist, Minuten mit zwei Nachkommastellen, Wiedergaben und Zahl verschiedener Songs.
Die CSV-Dateien verwenden ein Semikolon als Trennzeichen.
Erzeuge die Auswertung nach Änderungen an den Wertungsregeln erneut aus der ZIP-Datei.

## Bilder und Musik ergänzen

Die Auswertung braucht keinen Spotify-Zugang. ZIP-Datei, Zeitstempel und Abspielzahlen bleiben lokal.
Die optionalen Abrufe senden Kennungen an Spotify oder öffnen die angegebenen Quellen.
Auch ein Klick auf einen Spotify-Link stellt eine Verbindung her.
Projekte, Tabellen, HTML-Dateien und Filme enthalten persönliche Daten.

### Eigene Medien verwenden

Wähle mit `--media` den Medienordner. Die Vorgabe ist `media` im Projektstamm.
Der Songschlüssel hat Vorrang vor den zugehörigen Track-IDs. Verwende einen dieser Werte als Dateinamen vor der Endung.

| Medium | Dateiendungen |
| --- | --- |
| Ton | `.mp3`, `.m4a`, `.wav`, `.flac`, `.ogg`, `.opus`, `.aac`, `.mp4` |
| Cover oder Porträt | `.jpg`, `.jpeg`, `.png`, `.webp` |

Für Porträts gilt der Artist-Schlüssel aus `profiles.json`.
Mit `--portraits` wählst du den Bildordner für die Artist-Top-10.
Die Vorgabe ist `portraits` im Ausgabeordner.
Erstelle das Filmprojekt nach einer Änderung der Medien erneut.

### Medien abrufen

| Werkzeug | Funktion |
| --- | --- |
| [`chart-race preview`](spotify.md) | Speichert die öffentliche Hörprobe eines Songs als MP3. |
| [`chart-race cover`](spotify.md) | Speichert das größte verfügbare Bild eines Songs oder Albums. Es prüft das Bildformat und die Dateiendung. |
| [`chart-race spotify-import`](spotify.md) | Sucht Hörproben für die Spitzenreiter und Cover für alle Songs der Top 10 im gewählten Zeitraum. |
| [`chart-race artist-photos`](spotify.md) | Sucht die passenden Spotify-Profile und speichert Porträts für die Artist-Top-10. |
| [`chart-race sources`](sources.md) | Prüft eine eigene Quellenliste und lädt auf Wunsch einzelne Aufnahmen als FLAC. |

Die beiden Einzelabrufe akzeptieren Spotify-Links, Spotify-URIs und reine Track-IDs.
Mit `-o` wählst du die Zieldatei. Bestehende Dateien bleiben erhalten.

Der Sammelimport für Songs beginnt mit den ersten 20 Wochen.
`--start` überspringt ganze Wochen ab dem ersten Tag. `--weeks` begrenzt die Länge.
`--weeks 0` verarbeitet den Rest. Der Import nutzt vorhandene Dateien und weitere Track-IDs.
Songs desselben Artists auf demselben Album teilen sich ein Cover.

Der Import sucht in den ersten 60 Sekunden nach einem gleichmäßig lauten Abschnitt.
Er prüft die Lautstärke in Viertelsekunden und berücksichtigt die längste Führungsphase des Songs.
Verwende für `--step` dasselbe Tempo wie im Film.
Der Import ergänzt fehlende Startpunkte in `offsets.json`. Vorhandene Werte bleiben erhalten.

`chart-race artists --window 30 --prepare` erstellt nur `profiles.json`.
Die Datei enthält die Artists, die mindestens einmal in den Top 10 stehen.
Der Fotoabruf prüft je Artist bis zu drei Track-IDs und vergleicht die Namen ohne Beachtung der Großschreibung.
Verwende beim späteren Filmaufbau dieselbe Zeitzone und dieselben Filter.
Beide Sammelabrufe stoppen bei HTTP 403 oder 429.

Ergänze für eigene Quellen eine Kopie von `winners.csv` um die Spalte `url`.
Trage nur freigegebene HTTPS-Links ein. Ohne `--download` prüft das Programm Schlüssel und Adressformat.
Es überspringt leere Links. Die Prüfung umfasst weder die Erreichbarkeit noch die Nutzungsrechte.
Mit `--download` lädt das Programm einzelne Quellen. FFmpeg speichert die erste Tonspur unter dem Songschlüssel.
Vorhandene FLAC-Dateien bleiben erhalten.

### Musikeinsätze nachvollziehen

| Ansicht | Auswahl der Musik |
| --- | --- |
| Song-Top-10 | Der Song auf Platz eins läuft für die gesamte Führungsphase weiter. Eine neue Führungsphase beginnt wieder am Startpunkt. |
| Artist-Top-10 | Zu Beginn jedes Musikeinsatzes zählt die Hördauer im aktuellen Wertungsfenster. Der verfügbare Song des Spitzenreiters mit der längsten Hördauer hat Vorrang. |
| Artist-Top-30 | Die Auswahl berücksichtigt bis zu 18 lokale Aufnahmen des Spitzenreiters ab zwei Sekunden Länge. Bei längeren Führungsphasen wechselt der Song nach Möglichkeit. |

Bei der Song-Top-10 beginnt die Aufnahme normalerweise bei Sekunde null.
In `offsets.json` kannst du pro Songschlüssel einen Startpunkt in Sekunden angeben.
Bei der Artist-Top-10 beginnt der Ausschnitt bei 1,25 Sekunden.
Nach höchstens 10,8 Filmsekunden prüft das Programm die Auswahl erneut.

Bei der Gesamtwertung bestimmt die Hördauer im gesamten Hörverlauf die Vorauswahl.
Das Programm bevorzugt Songs, die bis zum angezeigten Tag schon vorkamen.
Es kann auch einen erst später gehörten Song verwenden.

Der Tonmischer gleicht die Lautstärke an. Bei ausreichender Aufnahmezeit überblendet er zwei Ausschnitte.
Sonst blendet er getrennt aus und ein. Fehlende Zeit füllt er mit Stille.
Ohne verwendbaren Ton entfällt die Tonspur.

`cues.csv` enthält Beginn und Ende in Filmsekunden, das erste Datum und den Startpunkt in der Aufnahme.
Bei einem Song enthält die Zeile auch Titel, Artist, verfügbare Track-IDs und den Hauptlink.

| Status | Bedeutung |
| --- | --- |
| `ready` | Die Aufnahme deckt den Musikeinsatz innerhalb der Toleranz ab. |
| `short` | Die Aufnahme endet zu früh. |
| `missing` | Für den vorgesehenen Song fehlt die Datei. |
| `silence` | Der Abschnitt hat keinen vorgesehenen Song. Das gilt auch bei einem Artist ohne passende Aufnahme. |

## Film erstellen

Wähle für jeden Lauf einen eigenen Ausgabeordner mit `--out`.
Die Projektgeneratoren schreiben vorhandene Ausgabedateien erneut.
Ein Filmprojekt enthält die Animation und die zugehörigen Medien.
Erst der Export erzeugt die MP4-Datei.

### Projekt und Tempo wählen

`chart-race songs` erstellt immer die Songdaten, `winners.csv` und `links.html`.
Die Vorgabe für den Ausgabeordner ist `race-build`.

| `--mode` | Zusätzliche Filmprojekte |
| --- | --- |
| `data` | keine |
| `preview` (Vorgabe) | die ersten vollständigen Tagesstände für höchstens 60 Sekunden |
| `full` | gesamter Hörverlauf |
| `years` | ein Projekt pro Kalenderjahr |
| `all` | Vorschau, Gesamtprojekt und Jahresprojekte |

Bei Songs legt `--step` die Filmsekunden pro Woche fest.
Erlaubt sind ganze Zahlen von 1 bis 30. Die Vorgabe ist 3.
Eine Führungsphase über den Jahreswechsel setzt die Aufnahme im nächsten Jahresprojekt an der erreichten Stelle fort.

`chart-race artists` erstellt das Projekt im Unterordner `film` des Ausgabeordners. Die Vorgabe für den Ausgabeordner ist `artist-build`.
`--seconds-per-day` erlaubt 1/30 bis 1 Filmsekunde pro Tag.
Die Artist-Top-10 nutzt standardmäßig drei Sekunden pro Woche.
Die Gesamtwertung nutzt 0,06 Sekunden pro Tag und zeigt den Endstand etwa vier Sekunden lang.
`--lines` gilt nur für die Gesamtwertung.

### Exportweg wählen

- **Einzelprojekt.** Prüfe das Projekt mit `hyperframes check`. Öffne es mit `hyperframes preview`.
  Erzeuge mit `hyperframes render` eine MP4-Datei. Dieser Weg funktioniert auch ohne Ton.
- **Vorhandene Songprojekte.** [`chart-race render`](export.md) verarbeitet die Jahresordner und `full` im angegebenen Ordner.
  Das Programm prüft vorab die Musikeinsätze und stoppt bei vorhandenen Zielvideos.
  `--allow-missing` erlaubt fehlende oder kurze Aufnahmen. Das Programm prüft und rendert jedes Projekt einzeln.
- **Jahresfilme und Gesamtfilm aus Tagesständen.** [`chart-race export`](export.md) verarbeitet `charts.json` aus beiden Top-10-Ansichten.
  Gib `--media` und einen neuen Ausgabeordner mit `--out` an.
  Für die Artist-Top-30 nutze das Einzelprojekt.

Bei Songs mischt `chart-race export` die Tonspur neu. Ohne Wertungsangabe in älteren Songdaten gilt die Anzahlwertung.
Bei Artists übernimmt es Tempo, Porträts und Tonspur aus der vorhandenen Auswertung.
Die Artist-Wertung bleibt eine Zeitwertung.

Der Export kopiert die Liste der Musikeinsätze nach `Musikeinsaetze.csv`.
Bei `missing` oder `short` stoppt er vor dem ersten Jahresfilm.
`--allow-missing` erlaubt diese Lücken. Eine Tonspur bleibt erforderlich.

Der Export erzeugt Jahresfilme mit 1080 × 1920 Pixeln und 30 Bildern pro Sekunde.
Bei einem fehlgeschlagenen Renderdurchlauf folgt ein zweiter Versuch mit einem Arbeitsprozess.
Der Gesamtfilm verbindet die Jahresabschnitte mit der durchgehenden Tonspur.
Das Programm prüft Bildgröße, Bilddauer und Tondauer. `Fortschritt.txt` enthält den Verlauf.

Die Jahresfilme heißen zum Beispiel `2024.mp4`. Der Name des Gesamtfilms enthält das erste und das letzte Jahr, etwa `Chart-Race-2023-2024.mp4`.
