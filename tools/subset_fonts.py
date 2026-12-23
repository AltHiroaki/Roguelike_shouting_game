#!/usr/bin/env python3
"""画面で使う文字だけを残したフォントを作り、ダウンロード量を減らす。

画面に新しい漢字を足したら実行する(足りない文字があるとテストが失敗する)。
    pip install fonttools
    python3 tools/subset_fonts.py
"""
import pathlib
import subprocess
import tempfile
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
ASSETS = ROOT / "crates/client/assets"
BASE = "https://raw.githubusercontent.com/google/fonts/main/ofl/"
FONTS = {"body.ttf": "mplus1p/MPLUS1p-Bold.ttf", "display.ttf": "chakrapetch/ChakraPetch-Bold.ttf"}

ascii_chars = "".join(map(chr, range(0x20, 0x7F)))
kana = "".join(map(chr, [*range(0x3041, 0x3097), *range(0x30A1, 0x30FD)]))
sources = [*ROOT.glob("crates/client/src/*.rs"), *ROOT.glob("crates/core/src/*.rs")]
used = "".join(p.read_text(encoding="utf-8") for p in sources)
chars = "".join(sorted(c for c in set(ascii_chars + kana + used) if c >= " "))

with tempfile.TemporaryDirectory() as tmp:
    text = pathlib.Path(tmp, "chars.txt")
    text.write_text(chars, encoding="utf-8")
    for name, path in FONTS.items():
        src = pathlib.Path(tmp, name)
        urllib.request.urlretrieve(BASE + path, src)
        out = ASSETS / name
        subprocess.run(
            ["pyftsubset", src, f"--text-file={text}", f"--output-file={out}", "--layout-features=", "--no-hinting"],
            check=True,
        )
        print(name, out.stat().st_size, "bytes")
