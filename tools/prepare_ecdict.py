"""Build the bundled English headword snapshot from an upstream ECDICT CSV."""

import csv
import sys

PHRASES = {
    "by the way", "of course", "as soon as", "in fact", "for example",
    "at least", "at last", "in order to", "on the other hand", "thank you",
    "good morning", "good night", "excuse me", "see you", "a little",
}

with open(sys.argv[1], encoding="utf-8-sig", newline="") as source:
    for row in csv.DictReader(source):
        word = row["word"].strip()
        rank = int(row["frq"] or 0)
        if not (row["tag"] or row["oxford"] == "1" or 0 < rank <= 30000 or word in PHRASES):
            continue
        fields = [word, row["phonetic"], row["exchange"], row["translation"].strip()]
        if fields[0] and fields[3]:
            print("\t".join(" ".join(field.split()) for field in fields))
