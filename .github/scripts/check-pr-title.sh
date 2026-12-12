#!/usr/bin/env bash
set -euo pipefail

BUMP_LABELS=(
  "no version bump (none/chore/ci/docs/refactor/style/test/build/revert)"
  "a patch bump (fix: or perf:)"
  "a minor bump (feat:)"
  "a major/breaking bump (!: or BREAKING CHANGE)"
)

rank() {
  local subject="${1:-}"
  local body="${2:-}"
  local re_major='^[a-z]+(\([^)]+\))?!:'
  local re_breaking='(^|'$'\n'')BREAKING[ -]CHANGE: '
  local re_minor='^feat(\([^)]+\))?:'
  local re_patch='^(fix|perf)(\([^)]+\))?:'

  if [[ "$subject" =~ $re_major ]] || [[ "$body" =~ $re_breaking ]]; then
    echo 3
  elif [[ "$subject" =~ $re_minor ]]; then
    echo 2
  elif [[ "$subject" =~ $re_patch ]]; then
    echo 1
  else
    echo 0
  fi
}

infer_prefix_from_messages() {
  [[ $# -gt 0 ]] || return 1
  local re_conv='^([a-z]+)(\([^)]+\))?(!)?: .+'
  local re_type='^(build|chore|ci|docs|feat|fix|none|perf|refactor|revert|style|test)$'
  local re_breaking='(^|'$'\n'')BREAKING[ -]CHANGE: '
  local best_tier=-1 best_type="" bang="" scope="" scope_set=0 all_scope="" all_scope_set=0 msg

  for msg in "$@"; do
    [[ "${msg%%$'\n'*}" =~ $re_conv ]] || return 1
    local type="${BASH_REMATCH[1]}" c_scope="${BASH_REMATCH[2]:-}" c_bang="${BASH_REMATCH[3]:-}"
    [[ "$type" =~ $re_type ]] || return 1
    [[ -n "$c_bang" || "$msg" =~ $re_breaking ]] && bang="!"

    local tier=1
    [[ "$type" =~ ^(chore|none)$ ]] && tier=0
    [[ "$type" =~ ^(fix|perf)$ ]] && tier=2
    [[ "$type" == "feat" ]] && tier=3

    if (( tier > best_tier )); then
      best_tier=$tier
      best_type="$type"
    fi

    if (( all_scope_set == 0 )); then
      all_scope="$c_scope"; all_scope_set=1
    elif [[ "$c_scope" != "$all_scope" ]]; then
      all_scope=""
    fi

    if (( tier > 0 )); then
      if (( scope_set == 0 )); then
        scope="$c_scope"; scope_set=1
      elif [[ "$c_scope" != "$scope" ]]; then
        scope=""
      fi
    fi
  done

  (( scope_set == 0 )) && scope="$all_scope"
  echo "${best_type}${scope}${bang}"
}

infer_prefix_from_range() {
  local msgs=() sha
  for sha in $(git rev-list --no-merges --reverse "$1"); do
    msgs+=("$(git log -1 --format=%B "$sha")")
  done
  infer_prefix_from_messages "${msgs[@]}"
}

apply_prefix() {
  local prefix="$1" title="${2#"${2%%[![:space:]]*}"}" p_type="${1%%[\(!]*}"
  local re="^${p_type}(\\([^)]+\\))?!?(:[[:space:]]*|[[:space:]]+-[[:space:]]+|[[:space:]]+)"
  shopt -s nocasematch
  [[ "$title" =~ $re ]] && title="${title#"${BASH_REMATCH[0]}"}"
  shopt -u nocasematch
  echo "${prefix}: ${title}"
}

check_bump() {
  local title_rank="$1"
  local max_rank="$2"
  local max_commit_info="${3:-}"
  if (( title_rank < max_rank )); then
    if [[ -n "$max_commit_info" ]]; then
      echo "::error title=PR Title Bump Mismatch::PR title indicates ${BUMP_LABELS[$title_rank]}, but commit ${max_commit_info} requires at least ${BUMP_LABELS[$max_rank]}."
    else
      echo "::error title=PR Title Bump Mismatch::PR title indicates ${BUMP_LABELS[$title_rank]}, but commits require at least ${BUMP_LABELS[$max_rank]}."
    fi
    return 1
  fi
  return 0
}

run_self_test() {
  echo "Running check-pr-title unit tests..."

  assert_eq() {
    if [[ "$1" != "$2" ]]; then
      echo "FAIL: $3 (expected '$2', got '$1')" >&2
      exit 1
    fi
  }

  # Rank calculation tests
  assert_eq "$(rank "none: minor cleanup")" "0" "none is rank 0"
  assert_eq "$(rank "chore: fmt")" "0" "chore is rank 0"
  assert_eq "$(rank "refactor(scatter): simplify observers")" "0" "refactor is rank 0"
  assert_eq "$(rank "docs(wind): update docs")" "0" "docs is rank 0"
  assert_eq "$(rank "fix(chunking): resolve merge leak")" "1" "fix is rank 1"
  assert_eq "$(rank "perf(height_map): speed up sampler")" "1" "perf is rank 1"
  assert_eq "$(rank "feat: add density map support")" "2" "feat is rank 2"
  assert_eq "$(rank "feat(scatter,chunking): add LOD blending")" "2" "scoped feat is rank 2"
  assert_eq "$(rank "feat!: breaking feature")" "3" "feat! is rank 3"
  assert_eq "$(rank "refactor(wind)!: breaking refactor")" "3" "refactor! is rank 3"
  assert_eq "$(rank "feat: normal subject" "Some body"$'\n'"BREAKING CHANGE: removed old API")" "3" "BREAKING CHANGE footer is rank 3"

  # Bump comparison tests
  check_bump 2 2 >/dev/null
  check_bump 3 2 >/dev/null
  if check_bump 1 2 >/dev/null 2>&1; then
    echo "FAIL: patch title should fail when commits have minor (feat)" >&2
    exit 1
  fi
  if check_bump 2 3 >/dev/null 2>&1; then
    echo "FAIL: minor title should fail when commits have major (breaking)" >&2
    exit 1
  fi

  # Prefix inference tests
  assert_eq "$(infer_prefix_from_messages "fix(chunking): avoid panic")" "fix(chunking)" "single scoped commit"
  assert_eq "$(infer_prefix_from_messages "feat(wind): add gusts" "chore: fmt")" "feat(wind)" "feat beats chore and preserves scope"
  assert_eq "$(infer_prefix_from_messages "refactor(scatter): cleanup" "none: fmt")" "refactor(scatter)" "refactor beats none and preserves scope"
  assert_eq "$(infer_prefix_from_messages "fix(chunking): bug 1" "fix(wind): bug 2")" "fix" "different scopes omit scope"
  assert_eq "$(infer_prefix_from_messages "fix(chunking): bug 1" "fix: bug 2")" "fix" "missing scope on relevant commit omits scope"
  assert_eq "$(infer_prefix_from_messages "fix: bug 1" "perf: speed 1")" "fix" "same tier picks earliest commit"
  assert_eq "$(infer_prefix_from_messages "feat(wind): new api" "refactor(wind)!: remove old api")" "feat(wind)!" "breaking bang combines with highest tier and shared scope"
  assert_eq "$(infer_prefix_from_messages "fix(scatter): subject"$'\n\n'"BREAKING CHANGE: behavior changed")" "fix(scatter)!" "BREAKING CHANGE footer adds bang"
  assert_eq "$(infer_prefix_from_messages "chore(ci): step 1" "chore(ci): step 2")" "chore(ci)" "all housekeeping commits preserve shared scope"

  if infer_prefix_from_messages "not a conventional commit" >/dev/null 2>&1; then
    echo "FAIL: non-conventional commit should fail prefix inference" >&2
    exit 1
  fi

  # Title formatting / normalization tests
  assert_eq "$(apply_prefix "fix(chunking)" "Avoid panic on empty chunk")" "fix(chunking): Avoid panic on empty chunk" "plain title gets prefix prepended"
  assert_eq "$(apply_prefix "fix(chunking)" "Fix memory leak")" "fix(chunking): memory leak" "leading capitalized type word is deduplicated"
  assert_eq "$(apply_prefix "fix(chunking)" "Fix - memory leak")" "fix(chunking): memory leak" "leading type with dash is deduplicated"
  assert_eq "$(apply_prefix "fix(chunking)" "Fix: memory leak")" "fix(chunking): memory leak" "leading capitalized type with colon is deduplicated"
  assert_eq "$(apply_prefix "fix(chunking)" "Fix(core): memory leak")" "fix(chunking): memory leak" "leading capitalized scoped type is deduplicated"
  assert_eq "$(apply_prefix "fix(chunking)" "Fix(core) memory leak")" "fix(chunking): memory leak" "leading scoped type without colon is deduplicated"
  assert_eq "$(apply_prefix "fix" "Fixes memory leak")" "fix: Fixes memory leak" "word starting with type letters (Fixes) is preserved"
  assert_eq "$(apply_prefix "feat(wind)!" "Add directional gust zones")" "feat(wind)!: Add directional gust zones" "feat! prefix prepended cleanly"

  echo "All check-pr-title unit tests passed!"
}

if [[ "${1:-}" == "--test" ]]; then
  run_self_test
  exit 0
fi

if [[ $# -lt 1 ]]; then
  echo "Usage: $0 <pr-title> [commit-range]" >&2
  echo "       $0 --test" >&2
  exit 2
fi

PR_TITLE="$1"
RANGE="${2:-dev..HEAD}"

echo "Verifying PR title syntax with cocogitto..."
if ! cog verify -- "$PR_TITLE"; then
  echo "PR title is missing a valid Conventional Commit prefix. Attempting to infer prefix from commits in $RANGE..."
  if inferred_prefix=$(infer_prefix_from_range "$RANGE"); then
    NEW_TITLE=$(apply_prefix "$inferred_prefix" "$PR_TITLE")
    echo "Inferred PR title: $NEW_TITLE"
    cog verify -- "$NEW_TITLE"

    if [[ -n "${PR_NUMBER:-}" ]] && [[ -n "${GITHUB_REPOSITORY:-}" ]]; then
      echo "Updating PR #$PR_NUMBER title on GitHub..."
      if gh pr edit "$PR_NUMBER" --repo "$GITHUB_REPOSITORY" --title "$NEW_TITLE"; then
        echo "::notice title=PR Title Auto-Prefixed::Updated PR title to: $NEW_TITLE"
        PR_TITLE="$NEW_TITLE"
      else
        echo "::error title=Missing PR Title Prefix::Could not auto-update PR title (e.g. read-only token on fork PR). Please rename PR to: '$NEW_TITLE'"
        exit 1
      fi
    else
      echo "::error title=Missing PR Title Prefix::PR title is missing a Conventional Commit prefix. Suggested title: '$NEW_TITLE' (set PR_NUMBER and GITHUB_REPOSITORY to auto-update)."
      exit 1
    fi
  else
    echo "::error title=Invalid PR Title::PR title is not a valid Conventional Commit and a prefix could not be inferred from commits in $RANGE."
    exit 1
  fi
fi

title_rank=$(rank "$PR_TITLE")
max_rank=0
max_commit=""
for sha in $(git rev-list --no-merges "$RANGE"); do
  subject="$(git log -1 --format=%s "$sha")"
  body="$(git log -1 --format=%b "$sha")"
  r=$(rank "$subject" "$body")
  if (( r > max_rank )); then
    max_rank=$r
    max_commit="$(git log -1 --format=%h "$sha") (\"${subject}\")"
  fi
done

check_bump "$title_rank" "$max_rank" "$max_commit"
echo "✓ PR title SemVer check passed:"
echo "  Title bump:    ${BUMP_LABELS[$title_rank]}"
echo "  Required bump: ${BUMP_LABELS[$max_rank]}${max_commit:+ (from commit $max_commit)}"
