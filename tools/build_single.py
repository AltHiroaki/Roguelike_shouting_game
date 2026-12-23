#!/usr/bin/env python3
"""dist/play を、CPU対戦だけの1つのHTMLファイルにまとめる(配布や試遊用)。

    tools/build_web.sh && python3 tools/build_single.py 出力先.html

外部への通信が禁じられたページの中でも動くように、ゲーム本体も埋め込む。
"""
import base64
import pathlib
import re
import sys

play = pathlib.Path(__file__).resolve().parent.parent / "dist/play"
html = (play / "index.html").read_text(encoding="utf-8")
wasm = base64.b64encode((play / "vector-arena.wasm").read_bytes()).decode()

# 埋め込んだ本体を、通信せずに読み込ませる
EMBED = """<script>
window.ARENA_OFFLINE = true;
window.fetch = async () => new Response(
	Uint8Array.from(atob(document.getElementById("wasm").textContent), (c) => c.charCodeAt(0)),
	{ headers: { "Content-Type": "application/wasm" } });
</script>
"""


def script(m: re.Match) -> str:
    name = m.group(1)
    if "peerjs" in name:
        return ""
    return "<script>\n" + (play / name).read_text(encoding="utf-8").replace("</script", "<\\/script") + "\n</script>"


html = re.sub(r'<script src="([^"?]+)[^"]*"></script>', script, html)
html = re.sub(r'<link rel="stylesheet"[^>]*>', lambda _: f"<style>{(play / 'play.css').read_text(encoding='utf-8')}</style>", html)
html = re.sub(r'\s*<link rel="(manifest|icon|apple-touch-icon)"[^>]*>', "", html)
html = html.replace("<body>", f'<body>\n<script type="text/plain" id="wasm">{wasm}</script>\n{EMBED}', 1)
pathlib.Path(sys.argv[1]).write_text(html, encoding="utf-8")
