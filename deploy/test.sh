#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
source deploy/ssh.sh
account() {
    deploy_ssh \
        bash /opt/spotify-charts/current/deploy/account.sh "$1"
}
trap 'account disable' EXIT
account enable | node deploy/login.cjs
