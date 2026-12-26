#!/usr/bin/env python3
"""Write latest.json, the file Kotha reads to find a new version.

Stops if a build is missing or if Kotha would refuse a download. Tauri itself
only warns when the secret key does not belong to the public key in
tauri.conf.json, and then no copy of Kotha could update any more.
"""

import argparse
import base64
import json
import subprocess
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

CONFIG = Path(__file__).parents[2] / "src-tauri" / "tauri.conf.json"


def files_by_platform(version: str) -> dict[str, str]:
    """The release files, by the names the updater looks for.

    A copy looks for the way it was installed first ("-app", "-nsis", "-msi"),
    then for the plain name.
    """
    mac = "Kotha_aarch64.app.tar.gz"
    windows_exe = f"Kotha_{version}_x64-setup.exe"
    windows_msi = f"Kotha_{version}_x64_en-US.msi"
    return {
        "darwin-aarch64": mac,
        "darwin-aarch64-app": mac,
        "windows-x86_64": windows_exe,
        "windows-x86_64-nsis": windows_exe,
        "windows-x86_64-msi": windows_msi,
    }


def verify(file: Path, signature: str, public_key: str) -> None:
    """Check a file the way Kotha does before it installs it."""
    with tempfile.NamedTemporaryFile("wb", suffix=".minisig") as decoded:
        decoded.write(base64.b64decode(signature))
        decoded.flush()
        result = subprocess.run(
            ["minisign", "-V", "-P", public_key, "-x", decoded.name, "-m", str(file)],
            capture_output=True,
            text=True,
        )
    if result.returncode != 0:
        reason = (result.stderr or result.stdout).strip()
        sys.exit(f"{file.name}: Kotha would refuse this file: {reason}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("assets", type=Path, help="folder with the release files")
    parser.add_argument("--repository", required=True, help="for example RmnFs/kotha")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()

    config = json.loads(CONFIG.read_text())
    version = config["version"]
    # Tauri stores the whole minisign key file as base64. Its last line is the key.
    key_file = base64.b64decode(config["plugins"]["updater"]["pubkey"]).decode()
    if not key_file.strip():
        sys.exit("plugins.updater.pubkey in tauri.conf.json is empty")
    public_key = key_file.strip().splitlines()[-1]

    files = files_by_platform(version)
    names = sorted(set(files.values()))
    missing = [
        name
        for file in names
        for name in (file, f"{file}.sig")
        if not (args.assets / name).is_file()
    ]
    if missing:
        sys.exit(f"Missing from the release: {', '.join(missing)}")

    signatures = {name: (args.assets / f"{name}.sig").read_text() for name in names}
    for name in names:
        verify(args.assets / name, signatures[name], public_key)
        print(f"{name}: signature is right")

    # Links to the tag only work once the release is published.
    address = f"https://github.com/{args.repository}/releases/download/v{version}"
    latest = {
        "version": version,
        "pub_date": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "platforms": {
            platform: {"signature": signatures[name], "url": f"{address}/{name}"}
            for platform, name in files.items()
        },
    }
    args.output.write_text(json.dumps(latest, indent=2) + "\n")
    print(f"Wrote {args.output} for version {version}")


if __name__ == "__main__":
    main()
