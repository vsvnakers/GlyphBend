"""本地构建可选转换器，保留 FontTools 许可和上游声明。"""
from pathlib import Path
import importlib.metadata as meta
import zipfile
import fontTools

root = Path(__file__).resolve().parent.parent
path = root / "target" / "codec.pyz"
path.parent.mkdir(exist_ok=True)
package = Path(fontTools.__file__).parent
license_dir = Path(meta.distribution("fonttools")._path) / "licenses"
with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as z:
    z.write(root/"tools"/"bridge.py","__main__.py")
    for py in sorted(package.rglob("*.py")):
        z.write(py,py.relative_to(package.parent))
    for lic in license_dir.glob("LICENSE*"):
        z.write(lic,lic.name)
    assert "LICENSE" in z.namelist()
print(path, fontTools.__version__)
