#!/usr/bin/env bash
# Run only in the write-scoped tag job, after all native tests pass.
set -euo pipefail

tag=$RELEASE_TAG
repo=$GITHUB_REPOSITORY
test "$(git rev-parse --verify "refs/tags/$tag^{commit}")" = "$RELEASE_COMMIT"
git merge-base --is-ancestor "$RELEASE_COMMIT" refs/remotes/origin/main
remote_tag=$(gh api "repos/$repo/git/ref/tags/$tag" --jq '.object.sha')
test "$remote_tag" = "$(git rev-parse --verify "refs/tags/$tag")"

cd dist
sha256sum --check --strict SHA256SUMS
assets=(*.tar.gz *.zip *.vsix SHA256SUMS)

# Distinguish an absent release from an API error. Drafts are visible to this job.
existing=$(gh api --paginate "repos/$repo/releases?per_page=100" |
  jq -sr --arg tag "$tag" '[.[][] | select(.tag_name == $tag)] |
    if length == 0 then "absent" elif length == 1 and .[0].draft then "draft" else "closed" end')
case "$existing" in
  absent)
    gh release create "$tag" --repo "$repo" --verify-tag --target "$RELEASE_COMMIT" \
      --draft --title "Rahul TeX $tag" --notes-file RELEASE_NOTES.md
    ;;
  draft) ;;
  *) echo "A published release or conflicting release already exists for $tag" >&2; exit 1 ;;
esac

# A rerun can complete a partially uploaded draft. Keep its edited notes.
id=$(gh release view "$tag" --repo "$repo" --json databaseId,isDraft \
  --jq 'select(.isDraft) | .databaseId')
test -n "$id"
gh release upload "$tag" --repo "$repo" --clobber "${assets[@]}"

# Require the exact local file set and digests on the still-unpublished release.
expected=$(sha256sum "${assets[@]}" | LC_ALL=C sort)
received=$(gh api "repos/$repo/releases/$id" |
  jq -er --arg tag "$tag" 'select(.draft and .tag_name == $tag) | .assets[] |
    select(.state == "uploaded") | ((.digest | ltrimstr("sha256:")) + "  " + .name)' | LC_ALL=C sort)
if [[ "$received" != "$expected" ]]; then
  echo "The draft assets differ from the tested bundle" >&2
  exit 1
fi
