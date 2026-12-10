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

APT_ARGS=(
  -o Acquire::Retries=5
  -o Acquire::http::Timeout=15
  -o Acquire::https::Timeout=15
  -o Acquire::ForceIPv4=true
)

if [[ -z "$(find /var/lib/apt/lists -maxdepth 1 -mmin -60 -print -quit 2>/dev/null)" ]]; then
  sudo apt-get "${APT_ARGS[@]}" update
fi

sudo apt-get "${APT_ARGS[@]}" install -y --no-install-recommends "${PACKAGES[@]}"
