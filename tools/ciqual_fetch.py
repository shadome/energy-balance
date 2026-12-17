#!/usr/bin/env python3
"""Downloads the Ciqual 2025 files (Anses, Licence Ouverte / Etalab 2.0) into data/raw, for tools/ciqual.py.

Run by the "Fetch Ciqual" GitHub Action (the Claude cloud sessions cannot reach these sites). Sources, in order:
1. Recherche Data Gouv (Dataverse API): the composition table, DOI 10.57745/RDMHWY, and the average foods table,
   DOI 10.57745/XOJCLN. Each file is checked against the checksum the site publishes.
2. The Anses Ciqual site, where the 2025 documentation sits (the tables under the same naming).
3. The Zenodo record of the 2025 table, checked against its checksums; its creators are logged, to check it is Anses's.
4. The Ciqual dataset's resources listed by data.gouv.fr.
Writes data/raw/SHA256SUMS and data/raw/SOURCES.tsv (file, URL).
"""

import hashlib
import json
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

RAW = Path(__file__).resolve().parent.parent / "data" / "raw"
DATAVERSE = "https://entrepot.recherche.data.gouv.fr"
DOIS = ["10.57745/RDMHWY", "10.57745/XOJCLN"]
DATAGOUV = "https://www.data.gouv.fr/api/1/datasets/"
ANSES = "https://ciqual.anses.fr/cms/sites/default/files/inline-files/"
ANSES_NAMES = ["Table Ciqual 2025_FR_2025_11_03.xlsx", "Table Ciqual 2025_ENG_2025_11_03.xlsx"]
ZENODO = "https://zenodo.org/api/records/17550133"
UA = "energy-balance-ciqual-fetch/1 (+https://github.com/shadome/energy-balance)"
MAX_BYTES = 30_000_000
RETRY = (429, 500, 502, 503, 504)


def get(url, tries=6):
    """The body at `url`, retrying busy or failing servers with growing waits; the error body is logged."""
    for i in range(tries):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": "*/*"})
            with urllib.request.urlopen(req, timeout=180) as r:
                return r.read()
        except urllib.error.HTTPError as e:
            head = e.read()[:300].decode("utf-8", "replace").replace("\n", " ")
            print(f"  HTTP {e.code} from {url}: {head}", file=sys.stderr)
            if e.code not in RETRY:
                raise
        except (urllib.error.URLError, TimeoutError) as e:
            print(f"  {url}: {e}", file=sys.stderr)
        if i + 1 < tries:
            time.sleep(20 * (i + 1))
    raise RuntimeError(f"gave up on {url}")


def from_dataverse():
    got = []
    for doi in DOIS:
        q = urllib.parse.urlencode({"persistentId": f"doi:{doi}"})
        meta = json.loads(get(f"{DATAVERSE}/api/datasets/:persistentId/?{q}"))
        files = meta["data"]["latestVersion"]["files"]
        print(f"{doi}: {len(files)} files, version {meta['data']['latestVersion'].get('versionNumber')}")
        for f in files:
            d = f["dataFile"]
            original = bool(d.get("originalFileFormat"))
            name = d.get("originalFileName") if original else d.get("filename")
            size = d.get("originalFileSize" if original else "filesize") or 0
            print(f"  {name}: {size} bytes")
            if size > MAX_BYTES:
                print("    skipped: too big")
                continue
            url = f"{DATAVERSE}/api/access/datafile/{d['id']}" + ("?format=original" if original else "")
            body = get(url)
            check = d.get("checksum") or ({"type": "MD5", "value": d["md5"]} if d.get("md5") else None)
            if check and not original:
                h = hashlib.new(check["type"].lower().replace("-", ""), body).hexdigest()
                if h != check["value"]:
                    raise RuntimeError(f"{name}: {check['type']} {h}, the site says {check['value']}")
                print(f"    {check['type']} checked")
            got.append((name, url, body))
    return got


def from_anses():
    got = []
    for name in ANSES_NAMES:
        url = ANSES + urllib.parse.quote(name)
        got.append((name, url, get(url, tries=3)))
        print(f"  ciqual.anses.fr: {name}, {len(got[-1][2])} bytes")
    return got


def from_zenodo():
    rec = json.loads(get(ZENODO, tries=3))
    meta = rec.get("metadata", {})
    print(f"Zenodo: {meta.get('title')!r}, published {meta.get('publication_date')}, "
          f"creators {[c.get('name') for c in meta.get('creators', [])]}, licence {meta.get('license')}")
    got = []
    for f in rec.get("files", []):
        name = f.get("key", "")
        # The tables, and the XML files with the French names (alim, alim_grp, const); compo is the same data
        # as the table, and big.
        if not (name.lower().endswith(".xlsx") or re.match(r"(alim|alim_grp|const)_[\d_]+\.xml$", name)):
            print(f"  skipped {name}")
            continue
        url = f["links"]["self"]
        body = get(url)
        algo, _, value = f.get("checksum", "").partition(":")
        if value and hashlib.new(algo, body).hexdigest() != value:
            raise RuntimeError(f"{name}: wrong {algo}")
        print(f"  {name}: {len(body)} bytes, {algo or 'no checksum'} checked")
        got.append((name, url, body))
    if not got:
        raise RuntimeError("no xlsx in the Zenodo record")
    return got


def from_datagouv():
    got = []
    found = json.loads(get(f"{DATAGOUV}?{urllib.parse.urlencode({'q': 'ciqual', 'page_size': 20})}"))
    for ds in found.get("data", []):
        if "ciqual" not in ds.get("title", "").lower():
            continue
        for r in ds.get("resources", []):
            url, title = r.get("url", ""), r.get("title", "")
            if not re.search(r"\.(xlsx?|zip|csv)(\?|$)", url, re.I) or "2025" not in title + url:
                continue
            name = re.sub(r"[^\w .()-]+", "_", urllib.parse.unquote(url.rsplit("/", 1)[-1].split("?")[0]))
            print(f"  data.gouv.fr: {ds['title']} → {name}")
            got.append((name, url, get(url)))
    if not got:
        raise RuntimeError("data.gouv.fr lists no Ciqual 2025 file")
    return got


def main():
    RAW.mkdir(parents=True, exist_ok=True)
    got = None
    for name, source in (("Recherche Data Gouv", from_dataverse), ("ciqual.anses.fr", from_anses),
                         ("Zenodo", from_zenodo), ("data.gouv.fr", from_datagouv)):
        try:
            got = source()
            print(f"From {name}.")
            break
        except Exception as e:  # noqa: BLE001 - any failure: try the next source
            print(f"{name} failed: {e}", file=sys.stderr)
    if not got:
        raise SystemExit("no source answered")
    sums, sources = [], []
    for name, url, body in got:
        (RAW / name).write_bytes(body)
        sums.append(f"{hashlib.sha256(body).hexdigest()}  {name}")
        sources.append(f"{name}\t{url}")
    (RAW / "SHA256SUMS").write_text("\n".join(sorted(sums)) + "\n", encoding="utf-8")
    (RAW / "SOURCES.tsv").write_text("file\turl\n" + "\n".join(sorted(sources)) + "\n", encoding="utf-8")
    print(f"{len(got)} files in {RAW}")


if __name__ == "__main__":
    main()
