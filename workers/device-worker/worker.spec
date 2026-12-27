import os
import platform
import sys
from pathlib import Path

root = Path(SPECPATH).parents[1]
assets = root / "mikomai-core" / "assets"

machine = platform.machine().lower()
arch_tag = "arm64" if machine in ("arm64", "aarch64") else "x64"
if sys.platform == "win32":
    worker_name = f"mikomai-device-worker-windows-{arch_tag}"
elif sys.platform == "darwin":
    worker_name = f"mikomai-device-worker-macos-{arch_tag}"
elif sys.platform.startswith("linux"):
    worker_name = f"mikomai-device-worker-linux-{arch_tag}"
else:
    worker_name = f"mikomai-device-worker-{sys.platform}-{arch_tag}"

target_arch = os.environ.get("MIKOMAI_WORKER_TARGET_ARCH") or (
    arch_tag if sys.platform == "darwin" else None
)

a = Analysis(
    [str(Path(SPECPATH) / "worker.py")],
    pathex=[str(assets / "network")],
    datas=[(str(assets / "templates"), "templates")],
    hiddenimports=[
        "netmiko_patches",
        "config_helper",
    ],
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=["nwdiag", "blockdiag", "fontTools", "PIL"],
    noarchive=False,
)
pyz = PYZ(a.pure)
exe = EXE(
    pyz,
    a.scripts,
    a.binaries,
    a.datas,
    [],
    name=worker_name,
    console=True,
    target_arch=target_arch,
    strip=False,
    upx=False,
)
