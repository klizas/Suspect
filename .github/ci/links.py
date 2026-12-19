"""Check repository-local links without sending any content to external sites."""
from pathlib import Path
from urllib.parse import unquote, urlsplit, parse_qs
import re
import subprocess
import sys
import xml.etree.ElementTree as ET

tracked = set(subprocess.check_output(["git", "ls-files", "-z"]).decode().split("\0")) - {""}
root = Path.cwd().resolve()
repository = "https://github.com/DKSus17/Suspect/"
bad = []
count = 0


def check(source, link):
    if link.startswith(repository):
        tail = link[len(repository):]
        if tail.startswith("issues/new?template="):
            link = "/.github/ISSUE_TEMPLATE/" + parse_qs(urlsplit(tail).query)["template"][0]
        elif tail.startswith("actions/workflows/"):
            link = "/.github/workflows/" + tail.split("/")[2]
        else:
            return
    url = urlsplit(link)
    if url.scheme or url.netloc:
        return
    global count
    count += 1
    raw = unquote(url.path)
    dest = root / raw[1:] if raw.startswith("/") else source.parent / raw if raw else source
    resolved = dest.resolve()
    name = resolved.relative_to(root).as_posix() if resolved.is_relative_to(root) else None
    if name not in tracked:
        if not (name and resolved.is_dir() and any(p.startswith(name + "/") for p in tracked)):
            bad.append(f"{source}: missing target {link}")
        return
    if url.fragment and name.endswith(".md"):
        headings = re.findall(r"^#+ +(.+)$", resolved.read_text(encoding="utf-8"), re.M)
        anchors = {re.sub(r"[^\w -]", "", h.lower()).replace(" ", "-") for h in headings}
        if unquote(url.fragment) not in anchors:
            bad.append(f"{source}: missing heading {link}")


for name in sorted(tracked):
    if name.startswith("docs/") and name.endswith(".svg"):
        ET.parse(name)
    if not name.endswith(".md") or ("/" in name and not name.startswith(("docs/", "launcher/linux/"))):
        continue
    page = Path(name)
    text = re.sub(r"^```.*?^```", "", page.read_text(encoding="utf-8"), flags=re.M | re.S)
    for match in re.finditer(r'\]\(([^)\s]+)\)|(?:src|href)="([^"]+)"', text):
        check(page, match[1] or match[2])
print(f"Checked {count} local references. Found {len(bad)} errors.")
if bad:
    sys.exit("\n".join(bad))

