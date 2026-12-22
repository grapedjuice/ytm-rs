#!/usr/bin/env bash
# The shell side of .github/workflows/aeri-bot.yml.
#
#   context   (analyze job) writes the item, its comments and the duplicate lists to $CTX
#             for Claude to read, and hides Claude config files a pull request carries.
#   package   (analyze job) checks Claude's results and any edits, renders the comment,
#             and writes result.json, comment.md and fix.patch to $OUT for approval.
#   publish   (publish job, after approval) posts them with the maintainer's tokens.
#
# Nothing here runs code from a pull request. Text from Claude and from contributors only
# ever reaches files and API fields, never a command line.
set -euo pipefail

REPO="$GITHUB_REPOSITORY"
EVENT="$GITHUB_EVENT_PATH"

kind() { if jq -e '.pull_request' "$EVENT" >/dev/null; then echo pr; else echo issue; fi; }
number() { jq -r '.pull_request.number // .issue.number' "$EVENT"; }
summary() { printf '%s\n' "$@" >> "$GITHUB_STEP_SUMMARY"; }

# Files a pull request could add to steer Claude. They are moved aside before Claude
# runs and put back before the patch is made, so a fix never deletes them.
HIDDEN_LIST="${RUNNER_TEMP:-/tmp}/aeri-hidden.txt"
CTX="${CTX:-${RUNNER_TEMP:-/tmp}/aeri}"
OUT="${OUT:-${RUNNER_TEMP:-/tmp}/aeri-out}"

cmd_context() {
  local n; n=$(number)
  mkdir -p "$CTX"
  if [ "$(kind)" = pr ]; then
    gh pr view "$n" -R "$REPO" \
      --json number,title,body,author,labels,comments,reviews,files,additions,deletions,baseRefName,headRefName,maintainerCanModify,createdAt \
      > "$CTX/item.json"
    gh pr diff "$n" -R "$REPO" | head -c 400000 > "$CTX/pr.diff" || true
    gh pr list -R "$REPO" --state open --author "$(jq -r .pull_request.user.login "$EVENT")" \
      --json number,title > "$CTX/author-open-prs.json"
    : > "$HIDDEN_LIST"
    (cd pr-head && git ls-files -- 'CLAUDE.md' '*/CLAUDE.md' 'CLAUDE.local.md' '*/CLAUDE.local.md' '.claude/*' '*/.claude/*' '.mcp.json') \
      > "$HIDDEN_LIST" || true
    while IFS= read -r f; do [ -n "$f" ] && rm -f -- "pr-head/$f"; done < "$HIDDEN_LIST"
  else
    gh issue view "$n" -R "$REPO" --json number,title,body,author,labels,comments,createdAt,state > "$CTX/item.json"
  fi
  gh issue list -R "$REPO" --state open --limit 500 --json number,title,labels > "$CTX/open-issues.json"
  gh issue list -R "$REPO" --state closed --limit 300 --json number,title,stateReason > "$CTX/closed-issues.json"
  gh pr list -R "$REPO" --state open --limit 300 --json number,title > "$CTX/open-prs.json"
}

# Drop @mentions so nobody is pinged by text the maintainer didn't write, and cap length.
clean() { sed -E 's/@([A-Za-z0-9][A-Za-z0-9-]*)/\1/g' | head -c 1500; }

cmd_package() {
  local k n triage fix verdict dir files blocked
  k=$(kind); n=$(number)
  mkdir -p "$OUT"
  triage="${TRIAGE_JSON:-}"; fix="${FIX_JSON:-}"
  [ -n "$fix" ] || fix='{}'

  if [ -z "$triage" ] || ! verdict=$(jq -re .verdict <<<"$triage"); then
    echo "ready=false" >> "$GITHUB_OUTPUT"
    summary "### #$n: no verdict" "Triage didn't return a result, so nothing will be posted. Add the \`bot: retry\` label to try again."
    return
  fi
  case "$verdict" in bug_fix|worth_adding|not_planned|duplicate|needs_info) ;;
    *) echo "ready=false" >> "$GITHUB_OUTPUT"; summary "Unknown verdict, nothing to post."; return ;;
  esac

  # The edits, as a patch. Only when Claude says it changed something.
  local patch_state=none patch_note=""
  if [ "$(jq -r '.changed // false' <<<"$fix")" = true ]; then
    dir="."; [ "$k" = pr ] && dir="pr-head"
    if [ "$k" = pr ] && [ -s "$HIDDEN_LIST" ]; then
      while IFS= read -r f; do [ -n "$f" ] && git -C pr-head checkout -q HEAD -- "$f"; done < "$HIDDEN_LIST"
    fi
    git -C "$dir" add -A -- . ':(exclude).claude-pr' ':(exclude).claude' ':(exclude)pr-head'
    files=$(git -C "$dir" diff --cached --name-only)
    # Workflows, dependencies and vendored crates are yours to change, never the bot's.
    blocked=$(grep -E '^(\.github/|Cargo\.(toml|lock)$|vendor/|build\.rs$|flake\.(nix|lock)$)' <<<"$files" || true)
    local changed_lines
    changed_lines=$(git -C "$dir" diff --cached --numstat | awk '{a+=$1; d+=$2} END {print a+d+0}')
    if [ -z "$files" ]; then
      patch_note="Claude said it changed files, but nothing changed."
    elif [ -n "$blocked" ]; then
      patch_state=blocked; patch_note="The fix touched files the bot may not change, so it was dropped: $(tr '\n' ' ' <<<"$blocked")"
    elif [ "$changed_lines" -gt "${AERI_MAX_FIX_LINES:-600}" ]; then
      patch_state=blocked; patch_note="The fix changed $changed_lines lines, over the limit, so it was dropped."
    else
      git -C "$dir" diff --cached --binary > "$OUT/fix.patch"
      patch_state=ready
    fi
  fi

  # The comment, in templates. Claude's text goes inside them; {{FOLLOW_UP}} becomes a
  # line about the pushed fix or the draft pull request when publish knows its number.
  local reply review dup dupref
  reply=$(jq -r '.reply // ""' <<<"$triage" | clean)
  review=$(jq -r '.review_comment // ""' <<<"$fix" | clean)
  dup=$(jq -r '.duplicate_of // empty' <<<"$triage")
  if [ -n "$dup" ]; then dupref="#$dup"; elif [ "$k" = pr ]; then dupref="another pull request"; else dupref="an existing issue"; fi
  {
    if [ "$k" = pr ]; then
      case "$verdict" in
        bug_fix|worth_adding) printf 'Thanks for this!\n\n%s\n' "${review:-$reply}" ;;
        not_planned) printf 'Thanks for putting this together. %s\n' "$reply" ;;
        duplicate) printf 'Thanks! This overlaps with %s. %s\n' "$dupref" "$reply" ;;
        needs_info) printf 'Thanks for this! %s\n' "$reply" ;;
      esac
    else
      case "$verdict" in
        bug_fix) printf 'Thanks for reporting this. %s\n' "$reply" ;;
        worth_adding) printf 'Thanks for the idea. %s\n' "$reply" ;;
        not_planned) printf 'Thanks for the suggestion. %s\n' "$reply" ;;
        duplicate) printf 'Thanks! This looks like the same thing as %s. %s\n' "$dupref" "$reply" ;;
        needs_info) printf 'Thanks for the report. %s\n' "$reply" ;;
      esac
    fi
    printf '{{FOLLOW_UP}}\n'
  } > "$OUT/comment.md"

  local labels
  labels=$(jq -c --arg v "$verdict" --arg k "$k" '
    {bug_fix:"triage: bug fix", worth_adding:"triage: worth adding", not_planned:"triage: not planned",
     duplicate:"triage: duplicate", needs_info:"triage: needs info"} as $m
    | [$m[$v]] + ((.areas // []) | map(select(startswith("area: "))))
    + (if $v == "needs_info" and $k == "pr" then ["status: waiting on author"] else [] end)
    | unique' <<<"$triage")

  jq -n --arg kind "$k" --argjson number "$n" --arg verdict "$verdict" --argjson labels "$labels" \
    --arg dup "$dup" --arg patch "$patch_state" --arg head_sha "${HEAD_SHA:-}" \
    --argjson triage "$triage" --argjson fix "$fix" '
    {kind: $kind, number: $number, verdict: $verdict, labels: $labels,
     duplicate_of: ($dup | if . == "" then null else tonumber end),
     patch: $patch, head_sha: $head_sha,
     commit_title: ($fix.commit_title // ""), commit_body: ($fix.commit_body // ""),
     pr_title: ($fix.pr_title // ""), pr_body: ($fix.pr_body // ""),
     risk: ($fix.risk // null), confidence: $triage.confidence, effort: $triage.effort}' > "$OUT/result.json"

  # What you see on the approval page before you approve.
  local fence='`````'
  summary "### #$n: $verdict ($(jq -r .confidence <<<"$triage") confidence, $(jq -r .effort <<<"$triage") effort)" \
    "Labels: $(jq -r 'join(", ")' <<<"$labels")" "" \
    "**Why:** $(jq -r .reasoning <<<"$triage" | head -c 1500)" ""
  [ "$fix" != '{}' ] && summary "**Notes for you:** $(jq -r '.notes_for_grape // ""' <<<"$fix" | head -c 1500) (risk: $(jq -r '.risk // "n/a"' <<<"$fix"))" ""
  summary "**Comment that will be posted as you:**" "${fence}text" "$(sed 's/^{{FOLLOW_UP}}$/[+ one line about the fix, if one is pushed]/' "$OUT/comment.md")" "$fence" ""
  [ -n "$patch_note" ] && summary "$patch_note" ""
  if [ "$patch_state" = ready ]; then
    summary "**Fix to push** ($( [ "$k" = pr ] && echo "to the contributor's branch" || echo "as a draft pull request from bot/issue-$n")):" \
      "Commit: $(jq -r .commit_title "$OUT/result.json")" "${fence}diff" "$(head -n 400 "$OUT/fix.patch")" "$fence"
  fi
  echo "ready=true" >> "$GITHUB_OUTPUT"
}

git_auth() { printf 'AUTHORIZATION: basic %s' "$(printf 'x-access-token:%s' "$1" | base64 -w0)"; }

# Commit message from Claude's fields, with no trailers it could add.
commit_msg() {
  local res="$1" title
  title=$(jq -r '.commit_title // ""' "$res" | head -n1 | cut -c1-72)
  [ -n "$title" ] || title="Fix #$(jq -r .number "$res")"
  printf '%s\n\n%s\n' "$title" "$(jq -r '.commit_body // ""' "$res" | grep -viE '^(co-authored-by|signed-off-by):' || true)"
}

cmd_publish() {
  local out="$1" res k n verdict
  res="$out/result.json"
  k=$(jq -r .kind "$res"); n=$(jq -r .number "$res"); verdict=$(jq -r .verdict "$res")
  [ "$n" = "$(number)" ] || { echo "The result is for another item." >&2; exit 1; }
  : "${AERI_PAT:?Add AERI_PAT to the secrets of the aeri-publish environment}"
  export GH_TOKEN="$AERI_PAT"

  local login uid name email
  read -r login uid < <(gh api user --jq '"\(.login) \(.id)"')
  name=$(gh api user --jq '.name // .login')
  email="${uid}+${login}@users.noreply.github.com"
  local gitid=(-c "user.name=$name" -c "user.email=$email")

  local follow="" work
  work=$(mktemp -d)
  if [ "$(jq -r .patch "$res")" = ready ]; then
    commit_msg "$res" > "$work/msg"
    if [ "$k" = issue ]; then
      local base branch hdr pr
      base=$(jq -r .repository.default_branch "$EVENT"); branch="bot/issue-$n"
      hdr=$(git_auth "$AERI_PAT")
      git -c "http.extraheader=$hdr" clone -q --depth 1 --branch "$base" "https://github.com/$REPO.git" "$work/repo"
      if git -C "$work/repo" apply --index "$out/fix.patch"; then
        git -C "$work/repo" "${gitid[@]}" commit -q -F "$work/msg"
        git -C "$work/repo" -c "http.extraheader=$hdr" push -q --force origin "HEAD:refs/heads/$branch"
        pr=$(gh api "repos/$REPO/pulls?head=${REPO%%/*}:$branch&state=open" --jq '.[0].number // empty')
        if [ -z "$pr" ]; then
          { jq -r '.pr_body // ""' "$res" | clean; printf '\n\nFixes #%s\n\nNot built yet: the Tests workflow checks it.\n' "$n"; } > "$work/body"
          pr=$(gh api "repos/$REPO/pulls" -f title="$(jq -r '.pr_title // .commit_title // ""' "$res" | head -c 120)" \
            -f head="$branch" -f base="$base" -F draft=true -F body=@"$work/body" --jq .number)
        fi
        follow="A fix is up for review in #$pr."
        gh api "repos/$REPO/issues/$n/labels" -f "labels[]=bot: fixed" >/dev/null
      else
        summary "The fix no longer applies to $base, so no draft pull request was opened."
      fi
    else
      local pull head_repo head_ref sha tok hdr
      pull=$(gh api "repos/$REPO/pulls/$n")
      head_repo=$(jq -r .head.repo.full_name <<<"$pull"); head_ref=$(jq -r .head.ref <<<"$pull"); sha=$(jq -r .head.sha <<<"$pull")
      tok="$AERI_PAT"; [ "$head_repo" = "$REPO" ] || tok="${AERI_FORK_PAT:-}"
      if [ "$sha" != "$(jq -r .head_sha "$res")" ]; then
        summary "The branch changed since the review, so the fix wasn't pushed."
      elif [ "$head_repo" != "$REPO" ] && [ "$(jq -r .maintainer_can_modify <<<"$pull")" != true ]; then
        summary "\"Allow edits by maintainers\" is off on this pull request, so the fix wasn't pushed."
        follow="I have a small fix for this, but I can't push to your branch. Could you turn on \"Allow edits by maintainers\"?"
      elif [ -z "$tok" ]; then
        summary "AERI_FORK_PAT isn't set, so the fix wasn't pushed to the fork."
      else
        hdr=$(git_auth "$tok")
        git -c "http.extraheader=$hdr" clone -q --depth 20 --branch "$head_ref" "https://github.com/$head_repo.git" "$work/repo"
        if [ "$(git -C "$work/repo" rev-parse HEAD)" = "$sha" ] && git -C "$work/repo" apply --index "$out/fix.patch"; then
          git -C "$work/repo" "${gitid[@]}" commit -q -F "$work/msg"
          git -C "$work/repo" -c "http.extraheader=$hdr" push -q origin "HEAD:refs/heads/$head_ref"
          follow="I pushed a small follow-up commit to your branch: $(head -n1 "$work/msg")."
          gh api "repos/$REPO/issues/$n/labels" -f "labels[]=bot: fixed" >/dev/null
        else
          summary "The fix didn't apply to the branch, so it wasn't pushed."
        fi
      fi
    fi
  fi

  # The comment, with the follow-up line in place.
  awk -v f="$follow" '{ if ($0 == "{{FOLLOW_UP}}") { if (f != "") print "\n" f } else print }' \
    "$out/comment.md" > "$work/comment.md"
  gh api "repos/$REPO/issues/$n/comments" -F body=@"$work/comment.md" >/dev/null

  # Labels: only the triage set and the area labels the PR labeler knows.
  local allowed args=()
  allowed=$( { printf '%s\n' "triage: bug fix" "triage: worth adding" "triage: not planned" \
      "triage: duplicate" "triage: needs info" "status: waiting on author"
    grep -oE '^"area: [^"]+"' "$LABELER" | tr -d '"'; } )
  while IFS= read -r l; do
    grep -qxF -- "$l" <<<"$allowed" && args+=(-f "labels[]=$l")
  done < <(jq -r '.labels[]' "$res")
  [ ${#args[@]} -gt 0 ] && gh api "repos/$REPO/issues/$n/labels" "${args[@]}" >/dev/null

  # The run is done, so the labels that asked for it come off.
  for l in "bot: retry" "bot: use opus"; do
    gh api -X DELETE "repos/$REPO/issues/$n/labels/$(jq -rn --arg l "$l" '$l|@uri')" >/dev/null 2>&1 || true
  done

  if [ "$CLOSE_DECLINED" = true ] && [ "$k" = issue ] && { [ "$verdict" = not_planned ] || [ "$verdict" = duplicate ]; }; then
    gh api -X PATCH "repos/$REPO/issues/$n" -f state=closed -f state_reason=not_planned >/dev/null
  fi
  summary "Posted on #$n as $login."
}

case "${1:-}" in
  context) cmd_context ;;
  package) cmd_package ;;
  publish) shift; cmd_publish "$@" ;;
  *) echo "usage: aeri-bot.sh context|package|publish OUT_DIR" >&2; exit 2 ;;
esac
