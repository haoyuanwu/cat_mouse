"""Package both macOS slices into a universal app, ZIP and optional installer DMG."""
from pathlib import Path
import json
import os
import sys
import subprocess
import plistlib
import struct
import tempfile
import zipfile

root = Path(__file__).resolve().parents[1]
build = root / os.environ.get("CARGO_TARGET_DIR", "target")
arm = build / "aarch64-apple-darwin" / "release" / "mewstep"
x86 = build / "x86_64-apple-darwin" / "release" / "mewstep"
EXE = "Mewstep.app/Contents/MacOS/mewstep"


def fat(parts):
    """Merge thin Mach-O files into a universal binary (big-endian FAT header)."""
    align = 14  # 16 KiB, fits both slices
    size = 8 + 20 * len(parts)
    entries = []
    blobs = []
    for cpu, subtype, data in parts:
        pad = (-(size)) % (1 << align)
        entries.append((cpu, subtype, size + pad, len(data), align))
        blobs.append(b"\0" * pad + data)
        size += pad + len(data)
    out = struct.pack(">II", 0xCAFEBABE, len(parts))
    for cpu, subtype, offset, length, al in entries:
        out += struct.pack(">IIIII", cpu, subtype, offset, length, al)
    return out + b"".join(blobs)


def read_slice(path, cpu):
    payload = path.read_bytes()
    magic, target, subtype, kind = struct.unpack_from("<4I", payload)
    if (magic, target, kind) != (0xFEEDFACF, cpu, 2):
        raise ValueError(f"Unexpected Mach-O header in {path}")
    return cpu, subtype, payload


def verify(archive):
    """Validate the universal headers, load paths and ZIP permissions offline."""
    with zipfile.ZipFile(archive) as z:
        if z.testzip() is not None or (z.getinfo(EXE).external_attr >> 16) & 0o111 != 0o111:
            raise ValueError("Invalid ZIP or missing Unix execute permission")
        info = plistlib.loads(z.read("Mewstep.app/Contents/Info.plist"))
        assert info["CFBundleExecutable"] == "mewstep" and info["LSUIElement"]
        buf = z.read(EXE)
    assert struct.unpack_from(">II", buf) == (0xCAFEBABE, 2)
    seen = set()
    for i in range(2):
        cpu, sub, start, length, align = struct.unpack_from(">5I", buf, 8 + 20 * i)
        assert start % (1 << align) == 0 and start + length <= len(buf)
        image = buf[start:start + length]
        magic, target, subtype, kind, commands, cmdsize = struct.unpack_from("<6I", image)
        assert (target, subtype) == (cpu, sub) and magic == 0xFEEDFACF and kind == 2
        pos = 32
        signed, appkit, version = False, False, None
        for _ in range(commands):
            cmd, size = struct.unpack_from("<II", image, pos)
            assert size >= 8 and pos + size <= 32 + cmdsize
            if cmd == 12:  # LC_LOAD_DYLIB
                lib = image[pos + 24:pos + size].split(b"\0")[0]
                assert lib.startswith((b"/System/Library/", b"/usr/lib/")), lib
                appkit |= b"AppKit.framework" in lib
            elif cmd == 29:  # LC_CODE_SIGNATURE, structural check only
                offset, count = struct.unpack_from("<II", image, pos + 8)
                magic, actual = struct.unpack_from(">II", image, offset)
                signed = (offset + count <= length and magic == 0xFADE0CC0 and 0 < actual <= count)
            elif cmd == 50:
                platform, version = struct.unpack_from("<II", image, pos + 8)
                assert platform == 1
            pos += size
        assert signed and appkit and pos == 32 + cmdsize
        assert version is not None and version <= (12 << 16)
        seen.add(cpu)
    assert seen == {0x0100000C, 0x01000007}
    print("Mac package OK, arm64 + x86_64, AppKit, Mach-O signature records, Unix permissions")


def make_dmg(app):
    """The optional dmgbuild tool is only used on the packaging machine."""
    import dmgbuild

    destination = app.parent / "Mewstep-mac.dmg"
    with tempfile.TemporaryDirectory(dir=app.parent) as folder:
        background = Path(folder) / "installer.tiff"
        image = Path(folder) / destination.name
        subprocess.run(["xcrun", "swift", root / "tools/dmg_background.swift", background], check=True)
        dmgbuild.build_dmg(str(image), "Mewstep", settings={
            "format": "UDZO",
            "files": [str(app)],
            "symlinks": {"Applications": "/Applications"},
            "icon": str(root / "assets/mewstep.icns"),
            "background": str(background),
            "window_rect": ((160, 160), (600, 320)),
            "icon_size": 112,
            "text_size": 14,
            "icon_locations": {app.name: (148, 187), "Applications": (452, 187)},
        }, lookForHiDPI=False)
        subprocess.run(["hdiutil", "verify", "-quiet", image], check=True)
        if "--verify" in sys.argv:
            # Check the mounted copy too. Finder attributes added during image
            # creation can invalidate an otherwise correctly signed app.
            mount = Path(folder) / "mounted"
            mount.mkdir()
            subprocess.run(["hdiutil", "attach", "-readonly", "-nobrowse", "-noautoopen",
                            "-mountpoint", mount, "-quiet", image], check=True)
            try:
                if os.readlink(mount / "Applications") != "/Applications":
                    raise ValueError("Invalid Applications link")
                subprocess.run(["codesign", "--verify", "--strict", "--all-architectures",
                                mount / app.name], check=True)
            finally:
                subprocess.run(["hdiutil", "detach", "-quiet", mount], check=True)
        image.replace(destination)
    print(destination.name, destination.stat().st_size)


def main():
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=root
    ))
    version = next(p["version"] for p in metadata["packages"] if p["name"] == "mewstep")
    binary = fat([read_slice(arm, 0x0100000C), read_slice(x86, 0x01000007)])

    app = root / "dist" / "Mewstep.app"
    macos = app / "Contents" / "MacOS"
    res = app / "Contents" / "Resources"
    macos.mkdir(parents=True, exist_ok=True)
    res.mkdir(parents=True, exist_ok=True)
    exe = macos / "mewstep"
    exe.write_bytes(binary)
    exe.chmod(0o755)
    (res / "mewstep.icns").write_bytes((root / "assets" / "mewstep.icns").read_bytes())
    (app / "Contents" / "PkgInfo").write_bytes(b"APPL????")
    info = {
        "CFBundleDevelopmentRegion": "zh_CN",
        "CFBundleDisplayName": "爪爪跟班",
        "CFBundleExecutable": "mewstep",
        "CFBundleIconFile": "mewstep.icns",
        "CFBundleIdentifier": "app.mewstep.desktop",
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleName": "Mewstep",
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": "3",
        "LSMinimumSystemVersion": "12.0",
        "LSUIElement": True,
        "NSHighResolutionCapable": True,
        "NSHumanReadableCopyright": "爪爪跟班 · Mewstep",
    }
    with (app / "Contents" / "Info.plist").open("wb") as f:
        plistlib.dump(info, f)

    if sys.platform == "darwin":
        subprocess.run(["codesign", "--force", "--sign", "-", "--timestamp=none", app], check=True)
        if "--verify" in sys.argv:
            subprocess.run(["codesign", "--verify", "--strict", "--all-architectures", app], check=True)
    archive = root / "dist" / "Mewstep-mac.zip"
    tmp = archive.with_suffix(".zip.tmp")
    with zipfile.ZipFile(tmp, "w", zipfile.ZIP_DEFLATED) as z:
        for path in sorted(app.rglob("*")):
            if not path.is_file() or path.name == ".DS_Store":
                continue
            entry = zipfile.ZipInfo.from_file(path, path.relative_to(app.parent).as_posix())
            entry.create_system = 3
            entry.external_attr = (0o100755 if path == exe else 0o100644) << 16
            z.writestr(entry, path.read_bytes(), compress_type=zipfile.ZIP_DEFLATED)
    if "--verify" in sys.argv:
        verify(tmp)
    tmp.replace(archive)
    print("universal bytes:", len(binary))
    print(archive.name, archive.stat().st_size)
    if "--dmg" in sys.argv:
        make_dmg(app)


if __name__ == "__main__":
    main()
