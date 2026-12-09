"""Writes the `text` column of parquet files (FineWeb-2) to stdout, one document after another.

    python -I parquet_text.py file.parquet [more.parquet ...] | word-pairs ...

Needs pyarrow (pip install pyarrow).
"""

import sys

import pyarrow.parquet as pq


def main(paths):
    out = sys.stdout.buffer
    for path in paths:
        for batch in pq.ParquetFile(path).iter_batches(batch_size=2048, columns=["text"]):
            for text in batch.column(0).to_pylist():
                if text:
                    out.write(text.encode("utf-8"))
                    out.write(b"\n")
        print(f"{path} done", file=sys.stderr)


if __name__ == "__main__":
    main(sys.argv[1:])
