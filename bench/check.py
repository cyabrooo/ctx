#!/usr/bin/env python3
"""Proves again that every task is red before the fix and green after it.   python bench/check.py [test|dev]"""
import sys

from common import load, parallel
from mine import proves


def main():
    tasks = [t for s in sys.argv[1:] or ("test", "dev") for t in load(s)]
    bad = [t["id"] for t, out in zip(tasks, parallel(proves, tasks, 4)) if out is None]
    print(f"{len(tasks) - len(bad)} of {len(tasks)} tasks are red before and green after the fix", *bad)
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
