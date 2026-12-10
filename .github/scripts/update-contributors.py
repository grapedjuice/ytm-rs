"""Replace only the README contributor grid using paginated GitHub API rows."""

from html import escape
import json
from pathlib import Path
import sys

START = "<!-- contributors:start -->"
END = "<!-- contributors:end -->"


def avatar_row(contributor):
    login = escape(contributor["login"])
    profile = escape(contributor["html_url"])
    if contributor["type"] == "User":
        avatar = f"https://github.com/{login}.png?size=96"
    else:
        avatar = escape(contributor["avatar_url"])
    return (
        f'  <a href="{profile}"><img src="{avatar}" width="48" height="48" '
        f'alt="{login}" title="{login}" /></a>'
    )


def main():
    contributors = [json.loads(line) for line in sys.stdin if line.strip()]
    if not contributors:
        raise SystemExit("No contributors returned; keeping the existing grid.")
    contributors.sort(key=lambda row: (-row["contributions"], row["login"].casefold()))
    grid = "\n".join(["<p>", *(avatar_row(row) for row in contributors), "</p>"])
    readme = Path("README.md")
    original = readme.read_text(encoding="utf-8")
    if original.count(START) != 1 or original.count(END) != 1 or original.index(START) > original.index(END):
        raise SystemExit("Expected one pair of contributor markers in README.md.")
    before, _, rest = original.partition(START)
    _, _, after = rest.partition(END)
    updated = f"{before}{START}\n{grid}\n{END}{after}"
    if updated != original:
        readme.write_text(updated, encoding="utf-8")


if __name__ == "__main__":
    main()
