# Lokale Webanwendung

Die Testumgebung verwendet öffentliche Testpasswörter und feste Testschlüssel.
Verwende sie nur lokal mit synthetischen Daten.

```sh
docker compose up -d --build --wait
npm ci
npx playwright install chromium
npm run test:web
docker compose down
```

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

## Songcharts herunterladen

Wähle das ZIP mit dem erweiterten Hörverlauf und klicke auf „Auswertung
starten“. Sobald „Auftrag angenommen“ erscheint, kannst du den Browser
schließen. Melde dich später wieder an und öffne unter „Meine Aufträge“
den Link „ZIP herunterladen“. Entpacke das Ergebnis und öffne `Songs.html`
offline. Die Datei enthält private Hörgewohnheiten.

Der Browser sendet das ZIP als `application/zip` an `POST /charts`. Die
Antwort `202 Accepted` enthält die Adresse des Auftrags im Header `Location`.
`GET /jobs` listet die eigenen Aufträge auf. Ein Hintergrundprozess wertet
jeweils einen Hörverlauf mit den [Standardwerten](../docs/songs.md) aus.
Platz 1 bezeichnet den nächsten wartenden Auftrag. Nach der Verarbeitung
löscht die Anwendung die Arbeitsdateien. Ergebnisse liegen im Volume `jobs`.
Derzeit gehen die Auftragsinformationen bei einem Neustart verloren.
Lösche lokale Testergebnisse mit `docker compose down -v`.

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

## Uploadgrenzen

Das ZIP darf bis zu 95 MB (95.000.000 Byte) groß sein. Der Webdienst zählt
auch bei stückweiser Übertragung ohne Größenangabe alle Nutzdaten. Entpackt
gilt vorläufig ein Limit von 500 MB für alle Einträge zusammen. Unterstützt
sind unverschlüsselte ZIPs mit Deflate oder ohne Komprimierung. Der Webdienst
schreibt ausschließlich geprüfte Audio-JSON-Dateien in ein neues ZIP für die
Rust-Auswertung. Er entpackt keine Archivpfade ins Dateisystem.

Die Grenztests laufen mit Python 3.9 oder neuer im Verzeichnis `web`.

```sh
python -m unittest discover -s tests -p test_upload.py
```
