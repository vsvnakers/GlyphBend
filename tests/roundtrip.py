"""跨实现复读与进程内字体注册。仅使用仓库内的 OFL 开源样本。"""
from pathlib import Path
import ctypes
import hashlib
import tempfile
import subprocess
import json
import os
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

exe = Path(os.getenv('GB_EXE','target/release/GlyphBend.exe')).resolve()
def run(*args, ok=True):
    p = subprocess.run([exe,*args], capture_output=True)
    assert (p.returncode == 0) == ok, (args, p.stderr.decode("utf-8","replace"))
    return p.stdout

def register(data):
    if os.name != "nt":
        return
    gdi = ctypes.windll.gdi32
    add = gdi.AddFontMemResourceEx
    add.argtypes = [ctypes.c_void_p,ctypes.c_uint,ctypes.c_void_p,ctypes.POINTER(ctypes.c_uint)]
    add.restype = ctypes.c_void_p
    remove = gdi.RemoveFontMemResourceEx
    remove.argtypes = [ctypes.c_void_p]
    count = ctypes.c_uint()
    handle = add(data,len(data),None,ctypes.byref(count))
    assert handle and count.value
    assert remove(handle)

with tempfile.TemporaryDirectory() as d:
    temp=Path(d)
    for source in sorted(Path("samples").glob("*/sample.ttf")):
        before=hashlib.sha256(source.read_bytes()).hexdigest()
        original=TTFont(source)
        name="GB Trial "+source.parent.name
        sample="字塑" if "字" in map(chr,original.getBestCmap()) else "Aa"
        info=json.loads(run("inspect",source))
        assert info["id"]==before
        params={"width":95,"slant":6,"round":10,"weight":4,"tracking":18}
        project=temp/"trial.gbend"
        project.write_text(json.dumps({"version":1,"name":name,"source":info,"params":params}),encoding="utf8")
        preview=json.loads(run("preview",source,project,sample))
        for fmt in ("ttf","woff","vf.ttf","otf","woff2"):
            out=temp/(name+"."+fmt)
            run("export",source,project,out)
            data=out.read_bytes()
            check=json.loads(run("inspect",out))
            assert check["name"]==name and check["count"]==info["count"]
            if fmt in ("ttf","otf"):
                register(data)
            if fmt=="woff2":
                assert data[:4]==b"wOF2"
                continue
            font=TTFont(out,checkChecksums=2)
            assert set(original.getBestCmap())==set(font.getBestCmap())
            for ch,g in preview.items():
                if g:
                    assert font["hmtx"][font.getBestCmap()[ord(ch)]][0]==g["advance"]
            if fmt=="vf.ttf":
                ids=font.getBestCmap()
                advances=[instantiateVariableFont(font,{"wdth":v})["hmtx"][ids[ord(sample[0])]][0] for v in (75,100,125)]
                assert advances[0]<advances[1]<advances[2]
            if fmt=="ttf":
                run("export",source,project,out,ok=False)
                assert out.read_bytes()==data
            font.close()
        assert hashlib.sha256(source.read_bytes()).hexdigest()==before
        print(source.parent.name,info["count"],"PASS",flush=True)
