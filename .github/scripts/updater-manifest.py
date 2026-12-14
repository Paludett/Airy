"""Generate the Tauri updater manifest from the signed release assets."""

import json
import os
from pathlib import Path
from urllib.parse import quote

ASSETS = {
    "windows-x86_64-msi": ".msi",
    "windows-x86_64-nsis": ".exe",
    "linux-x86_64-appimage": ".AppImage",
    "linux-x86_64-deb": ".deb",
    "darwin-aarch64-app": ".app.tar.gz",
}


def main():
    tag = os.environ["GITHUB_REF_NAME"]
    repo = os.environ["GITHUB_REPOSITORY"]
    base = f"https://github.com/{repo}/releases/download/{quote(tag, safe='')}"
    out = Path("out")
    platforms = {}
    for platform, suffix in ASSETS.items():
        signatures = [f for f in out.glob(f"*{suffix}.sig") if f.name.lower().startswith("airy")]
        if len(signatures) != 1:
            raise SystemExit(f"{platform}: esperada uma assinatura, encontradas {len(signatures)}")
        signature = signatures[0]
        asset = signature.with_suffix("")
        content = signature.read_text(encoding="utf-8").strip()
        if not asset.is_file() or not content:
            raise SystemExit(f"{platform}: artefato ou assinatura ausente")
        platforms[platform] = {
            "signature": content,
            "url": f"{base}/{quote(asset.name, safe='')}",
        }
    manifest = {"version": tag.removeprefix("v"), "platforms": platforms}
    (out / "latest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
