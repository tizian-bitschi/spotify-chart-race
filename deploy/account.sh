#!/bin/bash
set -euo pipefail
umask 077
cd "$(dirname "$0")"
image=$(docker compose config --images authelia)
cd /etc/spotify-charts
case "${1:-}" in
  enable|disable) ;;
  *) echo "usage: account.sh enable|disable" >&2; exit 1 ;;
esac
if [[ -f users.yml ]] && (! grep -qx '# Managed acceptance account' users.yml || [[ $(wc -l < users.yml) != 7 ]]); then
    echo "Manuell gepflegte Konten bleiben unverändert." >&2
    exit 1
fi

values=$(docker run --rm "$image" authelia crypto hash generate argon2 --random --random.length 48)
digest=$(awk '/^Digest:/ {print $NF}' <<< "$values")
password=$(awk '/^Random Password:/ {print $NF}' <<< "$values")
[[ $digest == '$argon2id$'* && ${#password} == 48 ]]
disabled=true
if [[ $1 == enable ]]; then disabled=false; fi
cat > users.new <<EOF
# Managed acceptance account
users:
  abnahme:
    disabled: $disabled
    displayname: abnahme
    email: abnahme@example.org
    password: '$digest'
EOF
mv users.new users.yml
if [[ -d /opt/spotify-charts/current ]]; then
    cd /opt/spotify-charts/current/deploy
    docker compose restart authelia >&2
    docker compose up -d --wait --no-recreate authelia >&2
fi
if [[ $1 == enable ]]; then printf '%s\n' "$password"; fi
