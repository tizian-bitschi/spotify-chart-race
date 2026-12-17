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
