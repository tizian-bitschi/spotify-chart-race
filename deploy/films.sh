#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
source deploy/ssh.sh
npx tsc --outDir target/accept
remote() {
    deploy_ssh "cd /opt/spotify-charts/current/deploy && $1"
}
remote 'grep -qx "# Managed acceptance account" /etc/spotify-charts/users.yml && grep -q "disabled: true" /etc/spotify-charts/users.yml'
cleanup() {
    local failed=0
    remote 'bash account.sh disable' || failed=1
    remote 'docker compose up -d --wait --force-recreate web && grep "disabled: true" /etc/spotify-charts/users.yml' || failed=1
    if (( failed )); then echo "Sperre und Webcontainer prüfen!" >&2; exit 1; fi
}
trap cleanup EXIT
remote 'docker compose -f compose.yaml -f - up --renew-anon-volumes --force-recreate -d --wait web' <<'EOF'
services:
  web:
    command:
      - sh
      - -ec
      - |
        grep -q ' /jobs tmpfs ' /proc/mounts
        grep -q ' /media-cache tmpfs ' /proc/mounts
        exec node media.mjs
    volumes: !override
      - /run/charts:/run/charts
      - ../web/tests/media.mjs:/app/media.mjs:ro
      - type: tmpfs
        target: /jobs
      - type: tmpfs
        target: /media-cache
EOF
remote 'docker compose exec -T web sh -ec "test -f /app/media.mjs; cat /sys/fs/cgroup/cpu.max /sys/fs/cgroup/memory.max; df -T /jobs /media-cache; grep -q \" /jobs tmpfs \" /proc/mounts; grep -q \" /media-cache tmpfs \" /proc/mounts"'
remote 'bash account.sh enable' | node deploy/login.cjs --films
remote 'docker compose exec -T web cat /sys/fs/cgroup/memory.peak /sys/fs/cgroup/memory.events'
