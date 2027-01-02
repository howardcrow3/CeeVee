#!/usr/bin/env python3
"""Print the company names of the S&P 500, one per line, from Wikipedia's public list.

Used by the directory workflow to find employers CeeVee does not know yet.
"""
import json
import re
import urllib.parse
import urllib.request

URL = "https://en.wikipedia.org/w/api.php?" + urllib.parse.urlencode(
    {"action": "parse", "page": "List_of_S&P_500_companies", "prop": "wikitext", "format": "json"}
)
req = urllib.request.Request(URL, headers={"User-Agent": "CeeVee directory refresh"})
text = json.load(urllib.request.urlopen(req, timeout=30))["parse"]["wikitext"]["*"]
for row in text.split("\n|-"):
    cells = [c.strip() for c in row.split("\n|")[1:]]
    if len(cells) < 2:
        continue
    name = re.sub(r"\[\[(?:[^|\]]*\|)?([^\]]*)\]\]", r"\1", cells[1])
    name = re.sub(r"<[^>]+>|\{\{[^}]*\}\}|'''?", "", name).strip()
    if name and name != "Security":
        print(name)
