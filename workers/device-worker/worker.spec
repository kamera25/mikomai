import sys
from pathlib import Path
from PyInstaller.utils.hooks import collect_entry_point, collect_submodules, copy_metadata
drawer_data, drawer_imports = collect_entry_point("blockdiag_imagedrawers")
plugin_data, plugin_imports = collect_entry_point("blockdiag_plugins")
node_data, node_imports = collect_entry_point("blockdiag_noderenderer")
root = Path(SPECPATH).parents[1]
assets = root / "mikomai-core" / "assets"
is_windows = sys.platform == "win32"
worker_name = "mikomai-device-worker-windows-x64" if is_windows else "mikomai-device-worker-macos-arm64"
target_arch = None if is_windows else "arm64"
a = Analysis([str(Path(SPECPATH) / "worker.py")], pathex=[str(assets / "network")],
    datas=[(str(assets / "templates"), "templates"), (str(assets / "fonts"), "fonts")] + drawer_data + plugin_data + node_data + copy_metadata("nwdiag", recursive=True),
    hiddenimports=["netmiko_patches", "config_helper", "nwdiag_wrapper", "nwdiag", "blockdiag", "fontTools.subset"] + drawer_imports + plugin_imports + node_imports + collect_submodules("fontTools.ttLib.tables"),
    hookspath=[], hooksconfig={}, runtime_hooks=[], excludes=[], noarchive=False)
pyz = PYZ(a.pure)
exe = EXE(pyz, a.scripts, a.binaries, a.datas, [], name=worker_name,
    console=True, target_arch=target_arch, strip=False, upx=False)
