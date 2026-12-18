# Lokale Webanwendung

Die Testumgebung verwendet öffentliche Testpasswörter und feste Testschlüssel.
Verwende sie nur lokal mit synthetischen Daten.
Das Compose-Projekt `spotify-charts-test` verwendet für die simulierte Uhr
ein eigenes Auftragsvolume. Vor jedem Test mit Aufträgen springt die
simulierte Uhr um etwas mehr als eine Stunde vor. Stoppe vor dem Test die lokale Anwendung mit
`docker compose stop`, damit Port 8443 frei ist. Der letzte Befehl löscht
die Container und Volumes des Testprojekts.

```sh
docker compose -p spotify-charts-test -f compose.yaml -f web/compose.test.yaml up -d --build --wait
npm ci
npx playwright install chromium
npm run test:web
docker compose -p spotify-charts-test -f compose.yaml -f web/compose.test.yaml down -v
```

Die Testkonfiguration startet einen lokalen Medienserver im Webcontainer.
Er liefert rote und blaue Cover, Porträts und Prüftöne. Für die Tests mit
Medienlücken gibt er auch eine kurze Hörprobe und HTTP 404 zurück.
Der Filmtest prüft das heruntergeladene MP4 mit FFmpeg und FFprobe auf
dem Testrechner. Für echte Medien starte die Anwendung ohne Testkonfiguration
mit `docker compose up -d --build --wait`.

Öffne während des Betriebs https://charts.localhost:8443 in Chrome.
Caddy nutzt ein lokales Zertifikat. Playwright akzeptiert es für die Webtests.
Nur Caddy veröffentlicht einen Port auf dem Loopback-Interface. Er entfernt
`Remote-User` vor der Prüfung und setzt den Wert aus Authelias Antwort ein.
Der Webdienst lauscht ausschließlich auf dem Unix-Socket `/run/charts/web.sock`
(Modus `0660`). Nur Caddy und der Webdienst teilen das Volume `proxy`. Wer auf
diesen Socket schreiben darf, kann die Identität setzen.

Für einen Caddy auf dem Linux-Host binde statt des Volumes ein eigenes
Hostverzeichnis nach `/run/charts` im Webcontainer ein. Lege es bei jedem
Systemstart vor dem Container mit `install -d -o root -g caddy -m 2750 /run/charts`
an. Das gesetzte Setgid-Bit vererbt die Caddy-Gruppe an den Socket. Verwende
im Host-Caddy nach der Authentifizierung `reverse_proxy unix//run/charts/web.sock`.

## Charts herunterladen

Wähle das ZIP mit dem erweiterten Hörverlauf und mindestens eine Ansicht.
Die Song-Top-10 über 30 Tage ist vorausgewählt. Zusätzlich stehen die
Song-Top-10 über 7 Tage, die Artist-Top-10 über 30 Tage und die Gesamtwertung
der Artists als Balken oder Linien zur Auswahl.

Unter „Einstellungen“ legst du pro Ansicht die Zeitzone (Standard
`Europe/Berlin`) und die ausgeschlossenen Plattformen fest.
`chart-race time-zones` zeigt alle gültigen Zeitzonen an. „Plattformen erkennen“
liest die Audiohistorie lokal in einem Web Worker. Die Analyse endet nach
20 Sekunden und verarbeitet höchstens 64 MB pro JSON-Datei und 500 MB insgesamt.
Markiere die Plattformen, die du ausschließen möchtest. Nur wenn die Erkennung
fehlschlägt oder keine Plattformen findet, erscheint ein Textfeld. Gib dort
pro Zeile einen exakten Wert des Spotify-Felds `platform` ein.
Ein Dateiwechsel setzt die Ausschlüsse aller Ansichten zurück.
Die Zeitwertung zählt Wiedergaben über 30 Sekunden. Bei Songs kannst du
die Minuten pro Wiedergabe begrenzen oder zur Anzahlwertung wechseln.
Diese zählt ab 30 Sekunden und schließt übersprungene Songs aus.

Wähle mindestens eine Ausgabe. Die Auswahl gilt für alle Ansichten.
Nur der MP4-Gesamtfilm (`Gesamtfilm.mp4`) ist vorausgewählt. Du kannst ihn
abwählen oder mit Jahresfilmen (z. B. `2023.mp4`, `2024.mp4`), der interaktiven
Offline-HTML-Ansicht und einer CSV-Tabelle kombinieren. Die Tabelle enthält
die Spitzenreiter der Songs oder den Endstand der Artists.

Ohne MP4 entfällt das Rendering. Für Filme lädt die Anwendung Cover, Artist-Porträts
und Hörproben über Spotify und zeigt den aktuellen Schritt unter „Meine Aufträge“.
Bei der Gesamtwertung siehst du das Porträt des Spitzenreiters neben dem
Musikeinsatz. Seine Hördauer zählt über den Jahreswechsel weiter.

Bei fehlenden Covern und Porträts zeigt der Film Ersatzgrafiken. Fehlt eine
Hörprobe oder endet sie zu früh, bleibt der gesamte Musikeinsatz still.
Unter „Meine Aufträge“ siehst du vor dem Download je Ansicht die betroffenen
Songs und Artists. Die Hinweise gehören zum privaten Auftragsstatus und
verfallen zusammen mit dem Ergebnis. Fehlt die gesamte Tonspur, scheitert
der MP4-Export. Starte dann einen neuen Auftrag mit HTML oder CSV ohne Film.

Klicke je nach Auswahl auf „Film starten“, „Filme starten“ oder „Auswertung starten“. Sobald „Auftrag angenommen“ erscheint,
kannst du den Browser schließen. Melde dich später wieder an und öffne
unter „Meine Aufträge“ den Link „ZIP herunterladen“. Entpacke das ZIP.
Pro Ansicht findest du einen Ordner mit den gewählten Ausgaben.
Die Dateien enthalten private Hörgewohnheiten.

Pro Konto darf höchstens ein Auftrag warten oder laufen. Innerhalb von
60 Minuten nimmt die Anwendung pro Konto bis zu fünf Aufträge an. Auch abgebrochene und fehlgeschlagene Aufträge zählen ab der
Annahme. Bei Überschreitung erklärt die Anwendung die Ablehnung (HTTP 429).
Abgelehnte Versuche zählen nicht.

Der Browser sendet das ZIP als `application/zip` an `POST /charts`. Die
Antwort `202 Accepted` enthält die Adresse des Auftrags im Header `Location`.
`GET /jobs` listet die eigenen Aufträge auf. Ein Hintergrundprozess wertet
jeweils einen Hörverlauf mit den gewählten Einstellungen aus.
Platz 1 bezeichnet den nächsten wartenden Auftrag. Nach der Verarbeitung
löscht die Anwendung die Arbeitsdateien. Ergebnisse liegen im Volume `jobs`.
Mit „Abbrechen“ beendest du einen wartenden oder laufenden Auftrag
(`DELETE /jobs/{id}`). Nach einem Abbruch oder Fehler löscht die Anwendung
auch unvollständige Ergebnisse. Lade für einen neuen Versuch das ZIP
erneut hoch. Nach einem Neustart zeigt „Meine Aufträge“ den unterbrochenen
Auftrag als fehlgeschlagen an. Wartende Aufträge behalten ihre Reihenfolge.
Das Volume enthält dazu pro Auftrag Konto, Zeitstempel und Status.
Eine Stunde nach Abschluss, Fehler oder Abbruch löscht die Anwendung den
Auftragsordner einschließlich Ergebnis und Status. Die Frist gilt auch
nach einem Neustart. Beim Start entfernt die Anwendung abgelaufene Aufträge.

Bei einem Schreibfehler zeigt die Seite „Auftragsstatus wird gespeichert …“.
Die Anwendung wiederholt den Schreibversuch jede Sekunde. Sie gibt das ZIP
erst frei, wenn sie den Abschluss gespeichert hat. Die Stunde zählt ab dem
ursprünglichen Abschluss. Startet der Dienst vor dem Speichern neu, verwirft
er das unbestätigte Ergebnis. Fehlen die Arbeitsdateien und der Abschlusszeitpunkt,
gilt für die Löschfrist der Zeitpunkt der Auftragsannahme.

Der Warteschlangentest hält die Rust-Auswertung kurz im Webcontainer an.
Die Webtests laufen deshalb nacheinander in einer eigenen lokalen Umgebung.

## Testzugänge verwalten

`anna` und `ben` haben das Passwort `test-charts`. Das Konto `gesperrt`
hat dasselbe Passwort und ist deaktiviert. Für einen weiteren Testzugang
kopiere einen Eintrag in [local/users.yml](local/users.yml), ändere den
Kontonamen, Anzeigenamen und die E-Mail-Adresse und ersetze den Passwort-Hash.
Erzeuge den Hash interaktiv im laufenden Container.

```sh
docker compose exec authelia authelia crypto hash generate argon2
```

Setze zum Sperren `disabled: true`. Starte nach Änderungen
`docker compose restart authelia`, um auch bestehende Sitzungen zu beenden.

## Mediencache

Das Volume `media` speichert Cover, Hörproben und Porträts nach Spotify-ID.
Ein Hash aus Artist-Name und bis zu drei Song-IDs verweist auf die Artist-ID.
Aufträge erhalten eigene Kopien. Die Testumgebung nutzt
`test-media` mit 250.000 Byte und leert den Cache vor jedem Auftragstest.
Lokal setzt die Umgebungsvariable `CHART_RACE_CACHE_BYTES` beim Start von
Compose die maximale Summe der Dateigrößen. Ohne Angabe gelten 10 GB.

## Uploadgrenzen

Pro Konto ist ein Upload gleichzeitig möglich, insgesamt sind es zwei.
Der Platz bleibt bis zum Ende der ZIP-Prüfung belegt. Bei HTTP 429 warte
auf einen freien Platz oder das Ende der angezeigten Frist. Für die
Übertragung stehen fünf Minuten zur Verfügung, für die Prüfung zwei Minuten.

Das ZIP darf bis zu 95 MB (95.000.000 Byte) groß sein. Der Webdienst zählt
auch bei stückweiser Übertragung ohne Größenangabe alle Nutzdaten. Entpackt
gilt ein Limit von 500 MB für alle Einträge zusammen. Unterstützt
sind unverschlüsselte ZIPs mit Deflate oder ohne Komprimierung. Der Webdienst
schreibt ausschließlich geprüfte Audio-JSON-Dateien in ein neues ZIP für die
Rust-Auswertung. Er entpackt keine Archivpfade ins Dateisystem.

Node.js 24 nimmt die Uploads entgegen, verwaltet die Warteschlange und
startet pro Auftrag die Auswertung. Das Rust-Programm `chart-web` prüft
die ZIP-Einträge, erstellt das Ergebnisarchiv und überwacht unter Linux
die Prozesse des Auftrags. Die Tests für Uploadgrenzen, ZIP-Verarbeitung
und Dateibereinigung laufen im Projektstamm.

```sh
node --test web/tests/*.test.mjs
cargo test --locked --test web
```
