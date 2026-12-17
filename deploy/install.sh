#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
umask 077
install -d -m 700 /etc/spotify-charts
for key in session storage; do
    file=/etc/spotify-charts/$key
    if [[ ! -e $file ]]; then openssl rand -hex 48 > "$file"; fi
done
if [[ ! -e /etc/spotify-charts/users.yml ]]; then bash account.sh disable; fi
echo 'd /run/charts 2750 root caddy -' > /etc/tmpfiles.d/spotify-charts.conf
systemd-tmpfiles --create /etc/tmpfiles.d/spotify-charts.conf

if [[ -f ../web/Dockerfile ]]; then export WEB_DOCKERFILE=web/Dockerfile; fi
docker compose build web
docker compose up -d --wait --wait-timeout 120
curl -fsS --retry 5 --retry-connrefused --unix-socket /run/charts/web.sock -H 'Remote-User: abnahme' http://localhost/ >/dev/null

config=/etc/caddy/Caddyfile
site=/etc/caddy/spotify-charts.caddy
backup=$(mktemp -d /etc/caddy/spotify-backup.XXXXXXXX)
cp -p "$config" "$backup/"
if [[ -e $site ]]; then cp -p "$site" "$backup/"; fi
echo "Caddy-Backup $backup"
install -m 644 Caddyfile "$site"
if ! grep -Fxq "import $site" "$config"; then
    printf '\nimport %s\n' "$site" >> "$config"
fi
if ! caddy validate --config "$config" || ! systemctl reload caddy; then
    cp -p "$backup/Caddyfile" "$config"
    if [[ -f $backup/spotify-charts.caddy ]]; then cp -p "$backup/spotify-charts.caddy" "$site"; fi
    exit 1
fi
