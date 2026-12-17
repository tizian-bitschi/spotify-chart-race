# Lokale Webanwendung

Die Testumgebung verwendet öffentliche Testpasswörter und feste Testschlüssel.
Verwende sie nur lokal mit synthetischen Daten.

```sh
docker compose up -d --wait
npm ci
npx playwright install chromium
npm run test:web
docker compose down
```

Öffne während des Betriebs https://charts.localhost:8443 in Chrome.
Caddy nutzt ein lokales Zertifikat. Playwright akzeptiert es für die Webtests.
Nur Caddy veröffentlicht einen Port auf dem Loopback-Interface. Er entfernt
`Remote-User` vor der Prüfung und setzt den Wert aus Authelias Antwort ein.
Lass den Webdienst im eigenen Docker-Netz mit Caddy, da er diesem Header vertraut.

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
