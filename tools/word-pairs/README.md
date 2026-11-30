# word-pairs

Counts how often each dictionary word occurs and which word follows which in a Bangla text corpus.
The counts become the bundled word-pair table for features 1 (rank by the previous word) and 4
(next-word suggestions) in `docs/smart-typing-plan.md`. Runs once on a build machine; nothing here is
shipped, and the keyboard never goes online.

## Corpus (decided 2026-11-30)

| Source | What | Licence | Size |
|---|---|---|---|
| FineWeb-2 `ben_Beng` (`HuggingFaceFW/fineweb-2`, `data/ben_Beng/train/*.parquet`) | web text | ODC-By 1.0 (plus Common Crawl's terms of use) | 24 GB, 5 files |
| IndicCorp v2 `bn` (`ai4bharat/IndicCorpV2`, `data/bn.txt`) | mostly news | CC0 | 16 GB |

Kept outside the repository (`C:\Users\aimas\nukta-corpus`, downloaded by its `download.sh`, which
resumes where it stopped).

## Run

```sh
cargo build --release
WORDS=$(ls -d ~/.cargo/registry/src/*/upodesh-0.4.0)/data/source-words.txt
CORPUS=/c/Users/aimas/nukta-corpus
{ cat $CORPUS/indiccorp-bn.txt; python -I parquet_text.py $CORPUS/fineweb2-ben-*.parquet; } \
  | ./target/release/word-pairs "$WORDS" out 5
```

`out/words.tsv` is word and count; `out/pairs.tsv` is word, next word and count (5 or more), most
frequent first.

What counts:
- Only words in the dictionary (upodesh's `source-words.txt`). Names, typos, English, digits and
  anything else the dictionary lacks are skipped, so the table can't hold a phone number or most
  personal names.
- A pair is two such words with only spaces between, as the keyboard learns pairs; punctuation or a
  skipped word in between breaks it.
- Spellings are made the dictionary's: য়/ড়/ঢ় precomposed, ZWJ and ZWNJ dropped.
- Rare pairs are dropped from memory as needed (the run reports by how much a count can be short).

Still to do before shipping: a blocklist of offensive words, and packing the counts into the small
file the engine reads (with features 1 and 4).
