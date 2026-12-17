deploy_ssh() {
    ssh -o StrictHostKeyChecking=yes -o BatchMode=yes root@87.106.30.44 "$@"
}
