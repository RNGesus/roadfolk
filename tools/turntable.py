#!/usr/bin/env python3
"""Launch the cached native turntable packer from any directory."""

import os
from pathlib import Path
import sys

TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
from blood import release

if __name__ == "__main__":
    try:
        binary = release("turntable.main", "turntable")
        os.environ["ROADFOLK_TURNTABLE_TEMPLATE"] = str(TOOLS / "turntable.html")
        os.execv(binary, [binary, *sys.argv[1:]])
    except (OSError, RuntimeError) as error:
        sys.exit(f"turntable: {error}")
