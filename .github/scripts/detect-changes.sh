#!/usr/bin/env bash
set -euo pipefail

RUST_PATH_REGEX='(\.(rs|wgsl|wesl)$|(^|/)Cargo\.(toml|lock)$|^\.github/workflows/ci\.yml$|^\.github/scripts/(detect-changes|check-ci-results|install-deps)\.sh$|^\.cargo/|^\.config/nextest\.toml$|^Makefile\.toml$|^tests/snapshots/.*\.png$|^(rust-toolchain|rustfmt|clippy)\.toml$)'

has_rust_changes() {
  local changed="${1:-}"
  [[ -n "$changed" ]] || return 1
  grep -qE "$RUST_PATH_REGEX" <<< "$changed"
}

detect_changes() {
  local event_name="${1:-}"
  local base_sha="${2:-}"
  local head_sha="${3:-}"
  local before_sha="${4:-}"
  local push_sha="${5:-}"

  if [[ "$event_name" == "workflow_dispatch" ]]; then
    echo "Manual workflow_dispatch; running full Rust CI." >&2
    echo "true"
    return 0
  fi

  local range=""
  if [[ "$event_name" == "pull_request" ]] \
    && [[ -n "$base_sha" ]] \
    && [[ -n "$head_sha" ]] \
    && git cat-file -e "${base_sha}^{commit}" 2>/dev/null; then
    range="${base_sha}...${head_sha}"
  elif [[ "$event_name" == "push" ]] \
    && [[ -n "$before_sha" ]] \
    && [[ "$before_sha" != "0000000000000000000000000000000000000000" ]] \
    && [[ -n "$push_sha" ]] \
    && git cat-file -e "${before_sha}^{commit}" 2>/dev/null; then
    range="${before_sha}..${push_sha}"
  else
    echo "No base commit available; running full Rust CI." >&2
    echo "true"
    return 0
  fi

  local changed
  changed="$(git diff --name-only "$range")"
  echo "Changed files in ${range}:" >&2
  echo "$changed" >&2

  if has_rust_changes "$changed"; then
    echo "true"
  else
    echo "false"
  fi
}

run_self_test() {
  echo "Running detect-changes unit tests..."

  assert_match() {
    if ! has_rust_changes "$1"; then
      echo "FAIL: expected rust=true for: $2" >&2
      exit 1
    fi
  }

  assert_no_match() {
    if has_rust_changes "$1"; then
      echo "FAIL: expected rust=false for: $2" >&2
      exit 1
    fi
  }

  # Paths that MUST trigger Rust CI
  assert_match "src/lib.rs" "root Rust file"
  assert_match "src/scatter/plugin.rs" "module Rust file"
  assert_match "src/wind/wind.wgsl" "embedded WGSL shader"
  assert_match "src/instancing/instanced.wgsl" "instancing WGSL shader"
  assert_match "src/wind/wind.wesl" "WESL shader"
  assert_match "examples/avian.rs" "example Rust file"
  assert_match "Cargo.toml" "root Cargo.toml"
  assert_match "Cargo.lock" "Cargo.lock"
  assert_match ".github/workflows/ci.yml" "ci.yml workflow"
  assert_match ".github/scripts/detect-changes.sh" "detect-changes.sh script"
  assert_match ".github/scripts/check-ci-results.sh" "check-ci-results.sh script"
  assert_match ".github/scripts/install-deps.sh" "install-deps.sh script"
  assert_match ".cargo/config_fast_builds.toml" ".cargo config"
  assert_match ".config/nextest.toml" "nextest.toml config"
  assert_match "Makefile.toml" "Makefile.toml"
  assert_match "tests/snapshots/instanced_wind.png" "golden snapshot PNG"
  assert_match "rust-toolchain.toml" "rust-toolchain.toml"
  assert_match "rustfmt.toml" "rustfmt.toml"
  assert_match "clippy.toml" "clippy.toml"
  assert_match $'README.md\nsrc/wind/core.rs' "mixed docs + Rust"

  # Paths that MUST NOT trigger Rust CI
  assert_no_match "" "empty diff"
  assert_no_match "README.md" "root README"
  assert_no_match "CONTRIBUTING.md" "CONTRIBUTING.md"
  assert_no_match "examples/EXAMPLES.md" "examples README"
  assert_no_match "assets/grass.glb" "binary asset"
  assert_no_match "renovate.json" "renovate.json"
  assert_no_match "release-plz.toml" "release-plz.toml"
  assert_no_match ".actrc" ".actrc"
  assert_no_match "LICENSE-MIT" "LICENSE-MIT"
  assert_no_match ".github/workflows/commit-check.yml" "unrelated workflow"
  assert_no_match ".github/workflows/release-plz.yml" "release workflow"
  assert_no_match ".github/scripts/check-pr-title.sh" "unrelated script"
  assert_no_match $'README.md\nrenovate.json\nrelease-plz.toml' "multiple non-Rust files"

  # workflow_dispatch and missing-base fallbacks
  if [[ "$(detect_changes "workflow_dispatch" 2>/dev/null)" != "true" ]]; then
    echo "FAIL: workflow_dispatch must return true" >&2
    exit 1
  fi
  if [[ "$(detect_changes "push" "" "" "0000000000000000000000000000000000000000" "HEAD" 2>/dev/null)" != "true" ]]; then
    echo "FAIL: push with zero before SHA must return true" >&2
    exit 1
  fi

  echo "All detect-changes unit tests passed!"
}

if [[ "${1:-}" == "--test" ]]; then
  run_self_test
  exit 0
fi

RESULT="$(detect_changes \
  "${EVENT_NAME:-}" \
  "${BASE_SHA:-}" \
  "${HEAD_SHA:-}" \
  "${BEFORE_SHA:-}" \
  "${PUSH_SHA:-}")"

echo "rust=${RESULT}"
if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
  echo "rust=${RESULT}" >> "$GITHUB_OUTPUT"
fi
