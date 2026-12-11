#!/usr/bin/env bash
set -euo pipefail

check_results() {
  if [[ $# -lt 1 ]]; then
    echo "::error::No job results provided to check-ci-results.sh." >&2
    return 1
  fi

  local failed=0
  local entry name result
  for entry in "$@"; do
    name="${entry%%=*}"
    result="${entry#*=}"
    printf '%-10s %s\n' "${name}:" "$result"

    if [[ "$name" == "$entry" ]] || [[ -z "$name" ]]; then
      echo "::error::Invalid job result entry: '$entry' (expected name=result)." >&2
      failed=1
      continue
    fi

    if [[ "$name" == "changes" ]]; then
      if [[ "$result" != "success" ]]; then
        echo "::error::Job '${name}' did not succeed (result: '${result}')." >&2
        failed=1
      fi
    elif [[ "$result" != "success" ]] && [[ "$result" != "skipped" ]]; then
      echo "::error::Job '${name}' did not pass (result: '${result}')." >&2
      failed=1
    fi
  done

  return "$failed"
}

run_self_test() {
  echo "Running check-ci-results unit tests..."

  assert_pass() {
    local desc="$1"
    shift
    if ! check_results "$@" >/dev/null 2>&1; then
      echo "FAIL: expected pass for: $desc" >&2
      exit 1
    fi
  }

  assert_fail() {
    local desc="$1"
    shift
    if check_results "$@" >/dev/null 2>&1; then
      echo "FAIL: expected failure for: $desc" >&2
      exit 1
    fi
  }

  assert_pass "all jobs succeed" \
    changes=success fmt=success clippy=success docs=success examples=success test=success snapshots=success

  assert_pass "docs-only PR skips Rust jobs" \
    changes=success fmt=skipped clippy=skipped docs=skipped examples=skipped test=skipped snapshots=skipped

  assert_fail "one job fails" \
    changes=success fmt=success clippy=failure docs=success examples=success test=success snapshots=success

  assert_fail "one job is cancelled" \
    changes=success fmt=success clippy=cancelled docs=success examples=success test=success snapshots=success

  assert_fail "changes job fails and downstream skipped" \
    changes=failure fmt=skipped clippy=skipped docs=skipped examples=skipped test=skipped snapshots=skipped

  assert_fail "changes job skipped" \
    changes=skipped fmt=skipped clippy=skipped docs=skipped examples=skipped test=skipped snapshots=skipped

  assert_fail "empty status value" \
    changes=success fmt= clippy=success

  assert_fail "malformed entry without equals" \
    changes=success invalid_entry

  assert_fail "no arguments"

  echo "All check-ci-results unit tests passed!"
}

if [[ "${1:-}" == "--test" ]]; then
  run_self_test
  exit 0
fi

check_results "$@"
