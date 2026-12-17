#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
git -c core.autocrlf=false archive HEAD | ssh -o StrictHostKeyChecking=yes -o BatchMode=yes root@87.106.30.44 '
    set -eu
    install -d -m 700 /opt/spotify-charts
    cd /opt/spotify-charts
    release=$(mktemp -d release.XXXXXXXX)
    tar -xf - -C "$release"
    bash "$release/deploy/install.sh"
    ln -sfn "$release" current
'
