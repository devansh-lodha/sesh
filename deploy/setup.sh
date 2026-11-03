#!/usr/bin/env bash
# One-time setup of a fresh Ubuntu 24.04 server for Sesh. Run as root:
#   sudo bash setup.sh sesh-iitgn.duckdns.org
# Installs Caddy (automatic HTTPS), creates the sesh user and folders, installs the service,
# and lets the sesh user restart it. Secrets go in /etc/sesh.env afterwards.
set -euo pipefail

domain="${1:?usage: setup.sh <domain>}"
here="$(cd "$(dirname "$0")" && pwd)"

apt-get update
apt-get install -y debian-keyring debian-archive-keyring apt-transport-https curl gnupg
curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/gpg.key' \
  | gpg --dearmor --yes -o /usr/share/keyrings/caddy-stable-archive-keyring.gpg
curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt' \
  > /etc/apt/sources.list.d/caddy-stable.list
apt-get update
apt-get install -y caddy unattended-upgrades

id sesh >/dev/null 2>&1 || useradd --system --create-home --home-dir /home/sesh --shell /bin/bash sesh
install -d -o sesh -g sesh -m 755 /srv/sesh /srv/sesh/releases
install -d -o sesh -g sesh -m 700 /srv/sesh/data
install -d -o sesh -g sesh -m 700 /home/sesh/.ssh

cat > /etc/caddy/Caddyfile <<CADDY
$domain {
	reverse_proxy 127.0.0.1:3000
}
CADDY
systemctl reload caddy || systemctl restart caddy

if [ ! -f /etc/sesh.env ]; then
  sed "s|https://sesh-iitgn.duckdns.org|https://$domain|" "$here/sesh.env.example" > /etc/sesh.env
  sed -i "s|^SESH_HMAC_SECRET=.*|SESH_HMAC_SECRET=$(openssl rand -hex 32)|" /etc/sesh.env
fi
chmod 600 /etc/sesh.env

install -m 644 "$here/sesh.service" /etc/systemd/system/sesh.service
echo 'sesh ALL=(root) NOPASSWD: /usr/bin/systemctl restart sesh' > /etc/sudoers.d/sesh
chmod 440 /etc/sudoers.d/sesh
systemctl daemon-reload
systemctl enable sesh

echo "Next: add GOOGLE_CLIENT_ID and GOOGLE_CLIENT_SECRET to /etc/sesh.env,"
echo "put the deploy public key in /home/sesh/.ssh/authorized_keys, then push to main."
