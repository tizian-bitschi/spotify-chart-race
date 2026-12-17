#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
account() {
    ssh -o StrictHostKeyChecking=yes -o BatchMode=yes root@87.106.30.44 \
        bash /opt/spotify-charts/current/deploy/account.sh "$1"
}
trap 'account disable' EXIT
account enable | node deploy/login.cjs
