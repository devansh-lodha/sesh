#!/usr/bin/env bash
# Makes an uploaded release live, and puts the previous one back if it fails its health check.
# Runs on the server as the sesh user: deploy/activate.sh <release-name>
set -euo pipefail

release="$1"
root=/srv/sesh
target="$root/releases/$release"
previous="$(readlink -f "$root/current" || true)"

switch_to() {
  ln -sfn "$1" "$root/current.next"
  mv -Tf "$root/current.next" "$root/current"
  sudo /usr/bin/systemctl restart sesh
}

healthy() {
  for _ in $(seq 1 30); do
    if curl -fsS --max-time 2 http://127.0.0.1:3000/health >/dev/null 2>&1; then
      return 0
    fi
    sleep 0.5
  done
  return 1
}

chmod 755 "$target/sesh"
switch_to "$target"
if healthy; then
  # Keep the five newest releases for rollbacks.
  ls -1dt "$root"/releases/*/ | tail -n +6 | xargs -r rm -rf
  echo "live: $release"
  exit 0
fi

echo "release $release failed its health check" >&2
if [ -n "$previous" ] && [ "$previous" != "$target" ]; then
  switch_to "$previous"
  echo "rolled back to $(basename "$previous")" >&2
fi
exit 1
