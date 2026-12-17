#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
source deploy/ssh.sh
git -c core.autocrlf=false archive HEAD | deploy_ssh '
    set -eu
    install -d -m 700 /opt/spotify-charts
    cd /opt/spotify-charts
    release=$(mktemp -d release.XXXXXXXX)
    tar -xf - -C "$release"
    bash "$release/deploy/install.sh"
    ln -sfn "$release" current
'
