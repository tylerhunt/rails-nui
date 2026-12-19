# Prints one version's section of CHANGELOG.md as release notes, joining
# hard-wrapped lines because GitHub renders single newlines as line breaks.
#
# Usage: awk -v version=X.Y.Z -f .github/release-notes.awk CHANGELOG.md

function flush() {
  if (paragraph != "") print paragraph
  paragraph = ""
}

index($0, "## [" version "]") == 1 { found = 1; next }
found && /^## \[/ { exit }
!found || /^\[.*\]: / { next }

/^[ \t]*$/ || /^#/ { flush(); print; next }
/^[ \t]*([-*]|[0-9]+\.) / { flush(); paragraph = $0; next }
paragraph != "" { sub(/^[ \t]+/, ""); paragraph = paragraph " " $0; next }
{ paragraph = $0 }

END { flush() }
