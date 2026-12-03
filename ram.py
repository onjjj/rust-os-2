"""Чтение и запись общей памяти Rust OS."""

import argparse
import mmap
import struct
from pathlib import Path


parser = argparse.ArgumentParser()
parser.add_argument("mailbox", type=Path)
parser.add_argument("operation", choices=("read", "write"))
parser.add_argument("value", type=int, nargs="?")
args = parser.parse_args()
if args.operation == "write":
    if args.value is None or not 0 <= args.value < 2**64:
        parser.error("write requires an integer from 0 to 18446744073709551615")
elif args.value is not None:
    parser.error("read takes no value")

with args.mailbox.open("r+b") as file, mmap.mmap(file.fileno(), mmap.PAGESIZE) as memory:
    if memory[:8] != b"RUSTMEM1":
        parser.error("not a Rust OS mailbox")
    if args.operation == "read":
        print(struct.unpack_from("<Q", memory, 16)[0])
    else:
        struct.pack_into("<Q", memory, 8, args.value)
