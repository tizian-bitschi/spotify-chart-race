# Freigegebene Quellen

## Ausgangslage vor dem Austausch

Stand 8b6cee3, README.md, docs/funktionen.md und dem Quellenimport.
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
| Bandcamp | Songseite mit einer Aufnahme in data-tralbum |

## Vergleich mit dem früheren Downloader

[Der Aufruf in 8b6cee3](https://github.com/tizian-bitschi/spotify-chart-race/blob/8b6cee3/src/chart_race/media/quellen.py)
wählte mit `--no-playlist --max-downloads 1 -f bestaudio/best` eine Aufnahme aus.
Die folgenden Quelltextverweise beziehen sich auf die Vergleichsversion
2026.12.12. Die damals installierte Version ist unbekannt.

- [Bandcamp](https://github.com/yt-dlp/yt-dlp/blob/2026.12.12/yt_dlp/extractor/bandcamp.py)
  liest auf Songseiten `trackinfo[0].file` aus `data-tralbum`. Rust erkennt diese
  Struktur unter `/track/` bei genau einem Eintrag und nimmt die erste gültige
  HTTPS-Adresse in alphabetischer Reihenfolge der Formatschlüssel.
  Separate Downloadseiten und Alben fehlen.
- Die [allgemeine Seitenerkennung](https://github.com/yt-dlp/yt-dlp/blob/2026.12.12/yt_dlp/extractor/generic.py)
  verwendet [JSON-LD und JW Player](https://github.com/yt-dlp/yt-dlp/blob/2026.12.12/yt_dlp/extractor/common.py).
  Rust liest `contentUrl` aus dem ersten passenden `AudioObject` oder
  `VideoObject`, auch in Arrays und `@graph`. Bei JW Player muss das Skript
  allein aus `jwplayer("id").setup({"sources":[{"file":"/aufnahme"}]});`
  mit gültigem JSON bestehen. Eine Quelle mit MIME-Typ `audio/*` hat Vorrang.
  Der Import überspringt DRM-Quellen und führt kein JavaScript aus.

Nach HTML-Audio und Open Graph Audio prüft Rust die eingebetteten Daten
vor Videoelementen und iframes. Die Tests in `tests/sources.rs` mit dem
Namensbestandteil `embedded` prüfen lokale Nachbildungen, die abgerufenen
Pfade und FLAC mit 32 kHz. Sie belegen die unterstützten Datenstrukturen.
Echte Anbieter und der frühere Downloader wurden dafür nicht aufgerufen.

## Blocker für #33

Der frühere Import delegiert die Erkennung an die jeweils installierte
Version eines externen Downloaders. Im Referenzstand fehlen eine feste Version, eine Anbieterliste
und reproduzierbare Anbieterantworten. Die Tabelle beschreibt Prüffälle.
Sie belegt keine historische Unterstützung einzelner Anbieter. Für einen
vollständigen Vergleich fehlen insbesondere Fälle mit dynamischen Playern,
anbieterspezifischen Schnittstellen und Streaming-Manifesten.

## Aufruf

```powershell
chart-race sources freigabe.csv
chart-race sources freigabe.csv --download --media media
cargo test --locked --test sources
```

Speichere die Liste als UTF-8 mit Semikolon. Trage unter `key` den Song-Schlüssel
aus 16 kleinen Hexadezimalzeichen ein und unter `url` nur freigegebene
HTTPS-Adressen ohne Anmeldedaten. Lasse die URL für alle übrigen Songs leer.
Verwende keine Spotify-Links. Prüfe auch, ob du den verlinkten Seiten vertraust.
Beim Download folgt der Import Weiterleitungen und eingebetteten HTTPS-Quellen,
auch auf anderen Hosts.

Der erste Aufruf prüft die Liste offline und zeigt Schlüssel und Host. Erst
`--download` startet Abrufe. FFmpeg muss im Suchpfad liegen. Standardziel ist
`media/<key>.flac` im Arbeitsverzeichnis. Bei einem Fehler bricht der Import ab.
Bereits fertige Aufnahmen bleiben erhalten. Für eigene HTTPS-Server akzeptiert
`--ca-cert datei.pem` ein zusätzliches vertrauenswürdiges Zertifikat.

Die Tests benötigen FFmpeg und FFprobe. Sie starten einen lokalen TLS-Server
mit kurzlebigem Zertifikat und erzeugen alle Medien selbst. Sie prüfen WAV,
Matroska mit zwei Tonspuren, HTML-Audio und -Video, iframe, Open Graph und
ein HLS-Mastermanifest mit zwei AAC-Segmenten. Sie kontrollieren auch den
Schutz vorhandener Dateien und den Abbruch bei unvollständigen Antworten.

Bei HTML haben Audioelemente und Audio-Metadaten Vorrang vor Video und
eingebetteten Playern. Pro Kategorie zählt der erste passende HTTPS-Link.
Der Import verarbeitet höchstens sechs aufeinanderfolgende Seiten, Manifeste
und Mediendateien vor dem Segmentabruf. Seiten und Manifeste dürfen jeweils
bis zu 8 MiB groß sein. HLS unterstützt abgeschlossene Aufnahmen mit bis zu
10.000 vollständigen Segmenten ohne Verschlüsselung, Bytebereiche oder
Diskontinuitäten. Die Auswahl bevorzugt die Variante mit der höchsten Bandbreite
und deren separate Standardtonspur.

Für statisches DASH mit genau einer Periode wählt der Import die Audiofassung
mit der höchsten angegebenen Bandbreite. Rust prüft die HTTPS-Adressen und
lädt die Dateien vor der Konvertierung. FFmpeg erhält nur die lokale Aufnahme.
Die Tests prüfen eine einzelne M4A-Datei über BaseURL sowie zwei von FFmpeg
erzeugte Varianten mit Initialisierungsdatei und je zwei MP4-Fragmenten.
Eine Variante verwendet SegmentList, die andere SegmentTemplate mit
SegmentTimeline und nummerierten Dateien.

Bei HLS und DASH stoppt der Import am ersten leeren Segment. Das gilt auch
für die Initialisierungsdatei.

Der Import lehnt Live-Manifeste und Manifeste mit ContentProtection ab.
Für Segmentlisten und Vorlagen gilt eine Obergrenze von 10.001 Dateien
einschließlich Initialisierung. Bytebereiche in SegmentList, Vorlagen ohne
explizite Zeitleiste und offene Wiederholungen unterstützt er nicht.
Weitere DASH-Profile, dynamische Player und weitere Anbieter sind
nicht durch die lokalen Tests abgedeckt. #33 bleibt offen.
