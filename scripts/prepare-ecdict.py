"""Build the on-demand English–Chinese word list from the pinned ECDICT CSV."""

import argparse
import csv
import gzip
import hashlib
import re
from pathlib import Path
from tempfile import NamedTemporaryFile


WORD = re.compile("[a-z]+(?:['-][a-z]+)*", re.ASCII)
PHRASE = re.compile(rf"{WORD.pattern}(?: {WORD.pattern})+", re.ASCII)
# Reader terminology absent from the pinned ECDICT release.
EXTRA_PHRASES = {"attention mechanism": ("注意力机制", "")}
ASCII_SPACES = str.maketrans({"\r": " ", "\n": " ", "\t": " "})
UPSTREAM_SHA256 = "d1ecbdf9ee2b920afb6f430ca6b6bb9f559588cf0dff86e04bd255f9390843cc"


def clean(text):
    return text.replace(r"\n", "；").translate(ASCII_SPACES).strip(" ")


def build(source, output, phrases=False):
    if hashlib.sha256(source.read_bytes()).hexdigest() != UPSTREAM_SHA256:
        raise ValueError("Unexpected ECDICT CSV. Use the revision in ECDICT-NOTICE.txt.")
    entries = {}
    with source.open(encoding="utf-8", newline="") as handle:
        rows = csv.DictReader(handle)
        for row in rows:
            word = row["word"].strip(" \t\r\n")
            if not word.isascii():
                continue
            word = word.lower()
            if phrases:
                word = " ".join(word.split())
            if not (PHRASE if phrases else WORD).fullmatch(word) or word in entries:
                continue
            if phrases and len(word) > 128:
                continue
            definition = clean(row["translation"])
            if definition:
                entries[word] = (definition, clean(row["phonetic"]))
    if phrases:
        for word, entry in EXTRA_PHRASES.items():
            entries.setdefault(word, entry)
    plain_hash = hashlib.sha256()
    raw_size = 0
    archive = NamedTemporaryFile(dir=output.parent, delete=False)
    staged = Path(archive.name)
    try:
        with archive, gzip.GzipFile(filename="", fileobj=archive, mode="wb", mtime=0, compresslevel=9) as gz:
            for word in sorted(entries):
                translation, phonetic = entries[word]
                record = f"{word}\t{translation}\t{phonetic}\n".encode("utf-8")
                gz.write(record)
                plain_hash.update(record)
                raw_size += len(record)
        staged.replace(output)
    finally:
        staged.unlink(missing_ok=True)
    print(f"{len(entries):,} entries; TSV {raw_size:,} bytes, SHA-256 {plain_hash.hexdigest()}")
    print(f"Gzip {output.stat().st_size:,} bytes, SHA-256 {hashlib.sha256(output.read_bytes()).hexdigest()}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="Pinned upstream ecdict.csv")
    parser.add_argument("output", type=Path, help="Destination .tsv.gz")
    parser.add_argument("--phrases", action="store_true", help="Build the offline phrase supplement")
    args = parser.parse_args()
    build(args.source, args.output, phrases=args.phrases)
