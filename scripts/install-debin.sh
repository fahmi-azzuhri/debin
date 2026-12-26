#!/usr/bin/env bash
set -euo pipefail

repo_url="https://fahmi-azzuhri.github.io/debin"
keyring_path="/etc/apt/keyrings/debin-archive-keyring.gpg"
source_path="/etc/apt/sources.list.d/debin.list"

for command in apt-get dpkg curl; do
  if ! command -v "$command" >/dev/null 2>&1; then
    printf 'Error: required command not found: %s\n' "$command" >&2
    exit 1
  fi
done

architecture="$(dpkg --print-architecture)"
if [[ "$architecture" != "amd64" && "$architecture" != "arm64" ]]; then
  echo "Debin APT packages are currently available for amd64 and arm64 only." >&2
  exit 1
fi

if (( EUID != 0 )) && ! command -v sudo >/dev/null 2>&1; then
  echo "Please run this script as root or install sudo first." >&2
  exit 1
fi

as_root() {
  if (( EUID == 0 )); then
    "$@"
  else
    sudo "$@"
  fi
}

key_file="$(mktemp)"
trap 'rm -f "$key_file"' EXIT

curl --fail --silent --show-error --location \
  --output "$key_file" "$repo_url/debin-archive-keyring.gpg"

as_root install -d -m 0755 /etc/apt/keyrings
as_root install -m 0644 "$key_file" "$keyring_path"

printf 'deb [arch=%s signed-by=%s] %s stable main\n' \
  "$architecture" "$keyring_path" "$repo_url" \
  | as_root tee "$source_path" >/dev/null

as_root apt-get update
as_root apt-get install -y debin
