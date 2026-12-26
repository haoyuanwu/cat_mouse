"""Bundle a no-server offline animation studio. No npm, fetch requests, or external assets."""
from base64 import b64encode
from pathlib import Path
import os
import subprocess

root = Path(__file__).resolve().parents[1]
web = root / "web"
target = "wasm32-unknown-unknown"
subprocess.run(["cargo", "build", "--locked", "--target", target, "--lib", "--profile", "web"], cwd=root, check=True)
wasm = root / os.environ.get("CARGO_TARGET_DIR", "target") / target / "web" / "mewstep_core.wasm"
html = (web/"index.html").read_text(encoding="utf8")
for token, value in {
    "__WASM__": b64encode(wasm.read_bytes()).decode(),
    "__ICON__": b64encode((root/"assets/tray.png").read_bytes()).decode(),
    "__STYLE__": (web/"style.css").read_text(encoding="utf8"),
    "__JS__": (web/"app.js").read_text(encoding="utf8")
}.items():
    assert token in html
    html = html.replace(token, value)
(root / "dist").mkdir(exist_ok=True)
for dest in [web/"standalone.html", root/"dist"/"Mewstep.html"]:
    dest.write_text(html, encoding="utf8", newline="\n")
    print(dest.name, dest.stat().st_size)
