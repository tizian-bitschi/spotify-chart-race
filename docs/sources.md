# Freigegebene Quellen

## Ausgangslage vor dem Austausch

Stand 8b6cee3, README.md, docs/funktionen.md und src/chart_race/media/quellen.py.
Eine Kopie der winners.csv enthält zusätzlich die Spalte url. Der Import ignoriert
spotify_url und Zeilen ohne URL. Suche, Anmeldung und Cookies sind ausgeschlossen.
Der bisherige Downloader übernimmt die Erkennung der HTTPS-Adresse, bevorzugt
eine reine Tonaufnahme und begrenzt die Auswahl auf einen Eintrag ohne Playlist.
FFmpeg übernimmt die erste Tonspur. Ein vorhandenes Ziel bleibt erhalten.

## Lokale Vergleichsfälle

Für jeden Fall eine eigene HTTPS-Adresse auf einem lokalen Testserver verwenden.
Aus einem synthetischen Sinuston mit FFmpeg eine WAV-Datei erzeugen.
Bei Video zwei Tonspuren mit unterschiedlichen Abtastraten einbetten.
Die erste Abtastrate und den FLAC-Codec mit FFprobe kontrollieren.

| Quellentyp | Testantwort |
| --- | --- |
| Direkte Datei | WAV oder Video mit zwei Tonspuren |
| HTML-Medien | audio mit relativem src oder video mit source |
| Eingebetteter Player | iframe mit eigener HTML-Medienseite |
| Seitenmetadaten | Open Graph mit Medienadresse |
| Segmentierter Stream | HLS-Manifest mit mehreren Segmenten |
| Anbieterspezifische Seite | erfordert pro Anbieter eine freigegebene Testantwort |

## Blocker für #33

Der frühere Import delegiert die Erkennung an die jeweils installierte
yt-dlp-Version. Im Referenzstand fehlen eine feste Version, eine Anbieterliste
und reproduzierbare Anbieterantworten. Die Tabelle beschreibt Prüffälle.
Sie belegt keine historische Unterstützung einzelner Anbieter. Für einen
vollständigen Vergleich fehlen insbesondere Fälle mit dynamischen Playern,
anbieterspezifischen Schnittstellen und Streaming-Manifesten.
