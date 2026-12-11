#!/usr/bin/env bash
set -euo pipefail

if [[ $# -gt 0 ]]; then
  PACKAGES=("$@")
else
  PACKAGES=(
    libasound2-dev
    libudev-dev
    libwayland-dev
  )
fi

if dpkg -s "${PACKAGES[@]}" >/dev/null 2>&1; then
  echo "✓ System dependencies already installed: ${PACKAGES[*]}"
  exit 0
fi

# On fresh AWS Ubuntu runners (e.g. ubuntu-26.04), cloud-init may still be
# configuring /etc/apt/sources.list.d/ubuntu.sources and /etc/apt/apt-mirrors.txt
# when early jobs finish restoring small caches.
if command -v cloud-init >/dev/null 2>&1; then
  timeout 60 sudo cloud-init status --wait >/dev/null 2>&1 || true
fi

APT_ARGS=(
  -o Acquire::Retries=5
  -o Acquire::http::Timeout=15
  -o Acquire::https::Timeout=15
  -o Acquire::ForceIPv4=true
)

apt_lists_fresh() {
  [[ -n "$(find /var/lib/apt/lists -mindepth 1 -maxdepth 1 -type f -mmin -60 -print -quit 2>/dev/null)" ]] \
    && apt-cache show "${PACKAGES[@]}" >/dev/null 2>&1
}

ensure_ubuntu_sources() {
  if grep -qsE 'ubuntu\.com' /etc/apt/sources.list /etc/apt/sources.list.d/* 2>/dev/null; then
    return 0
  fi
  if grep -qs 'apt-mirrors\.txt' /etc/apt/sources.list /etc/apt/sources.list.d/* 2>/dev/null \
    && [[ -s /etc/apt/apt-mirrors.txt ]]; then
    return 0
  fi

  local codename=""
  if [[ -r /etc/os-release ]]; then
    codename="$(. /etc/os-release && printf '%s' "${VERSION_CODENAME:-}")"
  fi
  if [[ -z "$codename" ]]; then
    return 0
  fi

  local arch uri
  arch="$(dpkg --print-architecture)"
  if [[ "$arch" == "amd64" || "$arch" == "i386" ]]; then
    uri="http://archive.ubuntu.com/ubuntu/"
  else
    uri="http://ports.ubuntu.com/ubuntu-ports/"
  fi

  echo "Ubuntu APT sources missing; adding fallback ${uri} for '${codename}'..." >&2
  {
    printf 'Types: deb\n'
    printf 'URIs: %s\n' "$uri"
    printf 'Suites: %s %s-updates %s-security\n' "$codename" "$codename" "$codename"
    printf 'Components: main universe\n'
    if [[ -f /usr/share/keyrings/ubuntu-archive-keyring.gpg ]]; then
      printf 'Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg\n'
    fi
  } | sudo tee /etc/apt/sources.list.d/ubuntu-fallback.sources >/dev/null
}

MAX_ATTEMPTS=3
for attempt in $(seq 1 "$MAX_ATTEMPTS"); do
  if (( attempt > 1 )) || ! apt_lists_fresh; then
    sudo apt-get "${APT_ARGS[@]}" update || true
  fi

  if sudo apt-get "${APT_ARGS[@]}" install -y --no-install-recommends "${PACKAGES[@]}"; then
    exit 0
  fi

  if (( attempt == MAX_ATTEMPTS )); then
    echo "Failed to install system dependencies after ${MAX_ATTEMPTS} attempts." >&2
    ls -la /etc/apt/sources.list /etc/apt/sources.list.d/ >&2 || true
    exit 1
  fi

  echo "APT install failed (attempt ${attempt}/${MAX_ATTEMPTS}); waiting before retry..." >&2
  if command -v cloud-init >/dev/null 2>&1; then
    timeout 30 sudo cloud-init status --wait >/dev/null 2>&1 || true
  fi
  sleep $((attempt * 5))
  if (( attempt == MAX_ATTEMPTS - 1 )); then
    ensure_ubuntu_sources
  fi
done
