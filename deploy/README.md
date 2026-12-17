# Betrieb auf spotify.bitschi.org

## Einrichten und aktualisieren

Voraussetzungen sind ein DNS-Eintrag für den VPS, ein geprüfter SSH-Hostschlüssel
in known_hosts, Root-Zugang per Schlüssel und ein laufender Host-Caddy mit
/etc/caddy/Caddyfile. Auf Ubuntu 24.04 als root installieren.

```sh
apt-get update
apt-get install docker.io docker-compose-v2 docker-buildx
systemctl enable --now docker
```

Vom lokalen Repository aus in Bash oder Git Bash den gewünschten Commit auschecken
und für die erste Installation sowie jede Aktualisierung denselben Befehl ausführen.

```sh
bash deploy/deploy.sh
```

Nur der Inhalt von HEAD wird übertragen. Ein Push startet kein Deployment.
Das Skript baut das Image auf dem VPS, startet Compose und prüft den Socket.
Es sichert die Hostkonfiguration unter /etc/caddy/spotify-backup.* und ergänzt
einmalig den Import für die Site. Vor dem Reload prüft Caddy die Konfiguration.
Bei einem Fehler im Build oder Start die Compose-Ausgabe prüfen. Eine vorherige
Version lässt sich durch erneutes Bereitstellen des früheren Commits starten.
Alte Release-Verzeichnisse unter /opt/spotify-charts bleiben erhalten.
Der Link current zeigt auf den letzten erfolgreichen Durchlauf.

Caddy übernimmt HTTPS und entfernt den Identitätsheader vor der Prüfung.
Authelia läuft auf 127.0.0.1:9091 unter /auth/. Der Webdienst hat keinen TCP-Port.
Der Host legt /run/charts über systemd-tmpfiles beim Booten an. Nur root und die
Caddy-Gruppe dürfen den Socket nutzen. Schlüssel und Konten liegen ausschließlich
auf dem VPS unter /etc/spotify-charts. Das Compose-Volume auth enthält die
Authelia-Datenbank. Schlüssel und Datenbank zusammen sichern.

## Mediencache

Der Webdienst speichert geprüfte Cover, Artist-Porträts und Hörproben im
Volume `media`. Das Volume bleibt bei Updates und nach dem Löschen eines
Auftrags erhalten. Es enthält keine Konto- oder Auftragsnummern und keine
Hörverläufe. Die Änderungszeit einer Datei markiert ihre letzte Nutzung.

`CHART_RACE_CACHE_BYTES` begrenzt die Summe der Dateigrößen auf 10 GB
(10.000.000.000 Byte). Für eine dauerhafte Änderung den Standardwert in
`deploy/compose.yaml` anpassen, committen und bereitstellen. Beim nächsten
Medienimport entfernt die Anwendung die am längsten ungenutzten Dateien
zuerst. Ein Medium, das allein das Limit überschreitet, bleibt im privaten
Arbeitsordner. Der Wert `0` leert den Cache beim nächsten Import.

## Nach einem Caddy-Fehler zur vorigen Version zurückkehren

Vor jeder Aktualisierung die Commit-ID des letzten erfolgreichen Deployments
festhalten. Schlägt die Validierung oder der Reload von Caddy fehl, stellt
das Skript die gesicherten Caddy-Dateien wieder her. Der Link `current` zeigt
weiter auf das vorige Release. Compose hat die neuen Container zu diesem
Zeitpunkt bereits gestartet. Sie laufen weiter.

Für die Rückkehr zur vorigen Version im lokalen Repository mit sauberem
Arbeitsverzeichnis die festgehaltene Commit-ID einsetzen und erneut deployen.

```sh
git switch --detach COMMIT_ID && bash deploy/deploy.sh
git switch -
```

## Abnahme

Bis zur Freigabe erlaubt die Authelia-Regel ausschließlich das Konto abnahme.
Es ist standardmäßig gesperrt. Lokal mit Node.js und Chrome prüfen.

```sh
npm ci
BROWSER_CHANNEL=chrome bash deploy/test.sh
```

Das Skript aktiviert das Testkonto mit einem neuen Zufallspasswort, leitet es
direkt an Playwright weiter und sperrt das Konto beim Beenden mit einem weiteren
Passwortwechsel. Jeder Wechsel startet Authelia neu und beendet Sitzungen.
Für einen längeren Test dieselbe Pipe und EXIT-Trap aus test.sh verwenden und
nur den Node-Aufruf ersetzen. Das Passwort ausschließlich über stdin lesen.
Bei Verbindungsabbruch auf dem VPS die Sperre nachholen und kontrollieren.

```sh
cd /opt/spotify-charts/current/deploy
bash account.sh disable
grep 'disabled:' /etc/spotify-charts/users.yml
docker compose ps
```

## Manuelle Konten nach der Freigabe

Erst nach der Abnahme die Automatik für das Testkonto beenden. Auf dem VPS
die Datei /etc/spotify-charts/users.yml sichern und die erste Kommentarzeile
entfernen. Damit verweigert account.sh weitere Änderungen. Das gesperrte
Konto durch Einträge mit individuellen Namen, E-Mail-Adressen und jeweils
einem eigenen Passwort-Hash ersetzen. Die Dateirechte 0600 beibehalten.
Den Hash im Verzeichnis /opt/spotify-charts/current/deploy interaktiv erzeugen.

```sh
docker compose exec authelia authelia crypto hash generate argon2
```

```yaml
users:
  beispiel:
    disabled: false
    displayname: Beispiel
    email: beispiel@example.org
    password: 'HIER_DEN_ARGON2ID_HASH_EINSETZEN'
```

Im Repository in deploy/configuration.yml die Einschränkung auf user:abnahme
durch die gewünschten Konten ersetzen, etwa mit `subject: ["user:beispiel"]`.
Änderung committen und bereitstellen. Zum Sperren eines Kontos in users.yml
`disabled: true` setzen. Nach jeder manuellen Änderung auf dem VPS im aktuellen
deploy-Verzeichnis `docker compose restart authelia` ausführen und mit
`docker compose ps` den Zustand prüfen.

## Ressourcen und Fehlerbehandlung

Der Webcontainer teilt sich sein Budget mit allen Renderprozessen. Die CPU-Quote
beträgt 200.000 µs je 100.000 µs, also die Rechenzeit zweier Kerne. Von den
7,7 GiB RAM des VPS darf er 2 GiB ohne zusätzlichen Swap nutzen. Das lässt
mehr als das Vierfache der gemessenen Spitze zu. Die übrigen Dienste
haben weiterhin Zugriff auf den Großteil des Arbeitsspeichers.

- Ein Auftrag läuft zur Zeit. Pro Konto sind ein wartender oder laufender
  Auftrag und fünf Annahmen innerhalb von 60 Minuten erlaubt. Bei HTTP 429
  das Ende des laufenden Auftrags oder das Ende der Frist abwarten.
- Der Webdienst nimmt pro Konto einen Upload und insgesamt zwei Uploads
  gleichzeitig an. Die ZIP-Prüfung belegt den Platz bis zum Abschluss.
  Weitere Uploads erhalten HTTP 429. Die Übertragung hat fünf Minuten
  Zeit, die ZIP-Prüfung zwei Minuten.
- Das ZIP darf 95 MB groß sein. Der Webdienst zählt beim Entpacken alle
  Einträge zusammen und bricht über 500 MB mit HTTP 413 ab. Beide Werte sind
  dezimal. Das Entpacklimit bleibt bei knapp einem Viertel des RAM-Budgets
  und erlaubt stark komprimierte JSON-Dateien. Die Größe des Archivs allein
  sagt wenig über den RAM-Bedarf aus. Rust benötigt für die eingelesenen
  JSON-Werte und die Auswertung zusätzlichen Speicher.
- Ab Start der Verarbeitung gilt eine Stunde pro Auftrag einschließlich
  Medienabruf, aller Ansichten und ZIP-Erstellung. Die Wartezeit zählt separat.
  Bei Überschreitung beendet der Server die Prozessgruppe und verwaiste
  Browserprozesse. Der Auftrag schlägt fehl. Weniger Ansichten wählen oder
  zunächst nur HTML und CSV anfordern.
- Nach Abschluss, Fehler oder Abbruch löscht die Anwendung Eingaben und
  Arbeitsdateien sofort. Status und erfolgreiche Ergebnisse verfallen eine
  Stunde nach Abschluss. Bei Löschfehlern versucht die Anwendung es erneut.
  Nach einem Neustart scheitert der unterbrochene Auftrag, wartende Aufträge
  behalten ihre Reihenfolge. Der gemeinsame Mediencache bleibt erhalten.
- Bei fehlender Tonspur die Hinweise zum Export beachten. Bei anderen Fehlern
  zuerst ZIP und Filter prüfen. Bei unerwarteten Neustarts auf dem VPS unter
  /opt/spotify-charts/current/deploy mit `docker compose ps`,
  `docker compose logs --tail 50 web`, `df -h` und
  `docker compose exec web cat /sys/fs/cgroup/memory.events` die Ursache
  eingrenzen. Ein Anstieg von oom_kill zeigt vom Kernel beendete Prozesse.
  Protokolle enthalten potenziell private Angaben. Keine Rohdaten weitergeben.

## Filmabnahme vor der Freigabe

Nur mit dem gesperrten, automatisch verwalteten Konto vor Einrichtung
persönlicher Zugänge ausführen. Die Prüfung ersetzt vorübergehend den
Webcontainer. Den gewünschten Commit bereitstellen und auf dem Testrechner
neben Node.js 24 und Chrome auch ffmpeg und ffprobe im Suchpfad bereitstellen.

```sh
npm ci
BROWSER_CHANNEL=chrome bash deploy/films.sh
```

Der Test nutzt die geschützte Domain, Playwright und synthetische Antworten
eines lokalen Medienservers im Container. Er prüft die temporären Dateisysteme
für /jobs und /media-cache vor der Aktivierung. Beim Beenden sperrt er das
Konto und startet den Webcontainer wieder mit den regulären Volumes. Bei
Verbindungsabbruch auf dem VPS die Sperre und Rückkehr kontrollieren.

```sh
cd /opt/spotify-charts/current/deploy
bash account.sh disable
docker compose up -d --wait --force-recreate web
grep 'disabled:' /etc/spotify-charts/users.yml
docker compose ps
docker compose exec web test ! -f /app/media.mjs
```

### Messergebnisse vom 17.12.2026

Playwright prüfte Chrome mit 1280 × 720 und 360 × 800 Pixeln. Das
synthetische ZIP enthielt 316 Byte, entpackt 374 Byte. Am 31.12.2023 führt
West mit 60 Sekunden, am 01.01.2024 Ost mit 120 Sekunden. Pro Bildschirmgröße
entstand ein Auftrag mit den Songansichten für 7 und 30 Tage. Der Browser
schloss die Seite während des Renderings. Eine neue Sitzung meldete sich
erneut an und lud das ZIP mit sechs MP4-Dateien herunter.

Auf dem VPS lief Commit `3a270dc` mit Node.js 24.18.0 und den beiden
Rust-Programmen `chart-web` und `chart-race`. Für beide Läufe galten zwei
CPU-Kerne, 2 GiB RAM ohne Swap, 500 MB Entpacklimit und eine Stunde je
Auftrag. Jeder Aufruf von `BROWSER_CHANNEL=chrome bash deploy/films.sh`
prüfte zwölf MP4-Dateien. Beide Läufe blieben ohne Speicherabbrüche.

| Lauf | Desktop | Smartphone | Spitze des Webcontainers |
| --- | ---: | ---: | ---: |
| 1 | 17,910 s | 16,436 s | 483.614.720 Byte |
| 2 | 19,493 s | 16,458 s | 476.708.864 Byte |

Die Zeit beginnt vor dem Upload und endet beim sichtbaren Status „Fertig“.
Sie enthält die erneute Anmeldung. Nach beiden Aufträgen liest das Skript
`/sys/fs/cgroup/memory.peak` und `memory.events` aus. Die Spitze umfasst
auch den Speicher für Aufträge und Medien in tmpfs. Der Test mit zwei
Wiedergaben erlaubt keine Aussage zum Speicherbedarf mehrjähriger Hörverläufe.

FFprobe bestätigte für alle Filme 1080 × 1920 Pixel und 30 Bilder pro
Sekunde. Der Gesamtfilm enthält 26 Bilder (0,867 s), jeder Jahresfilm
13 Bilder (0,433 s). FFmpeg prüfte die Coverfarbe auf Platz eins und
gleichzeitig die Frequenz über 100 ms mit 10 Hz Toleranz. Im Gesamtfilm
erschienen bei 0,2 s Rot und 440 Hz, bei 0,65 s Blau und 880 Hz.
Die Jahresfilme zeigten bei 0,2 s jeweils das entsprechende Paar.
In beiden Läufen bestätigte FFmpeg für beide Bildschirmgrößen und beide
Zeitfenster (7 und 30 Tage) auch die Rangfolge am 01.01.2024. Unter Ost
blieb das rote Cover von West auf Platz zwei sichtbar, im Gesamtfilm
bei 0,7 s und im Jahresfilm 2024 bei 0,3 s.

Während des Renderings waren Caddy, SSH und Docker aktiv. Authelia meldete
einen gesunden Zustand. map.bitschi.org lieferte bereits vor dem Deployment
HTTP 502 und blieb unverändert. Nach der Prüfung lief wieder der Webdienst mit
leeren Auftrags- und Medienvolumes. Der unangemeldete Aufruf lieferte HTTP
302 zur Anmeldung. Das Testkonto blieb gesperrt. Es gibt keine Freigabe für
weitere Konten.
