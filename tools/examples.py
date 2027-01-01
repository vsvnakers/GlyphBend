"""从内置开放字体生成能直接打开、校验和复现的示例工程。"""
from pathlib import Path
import hashlib
import json

root = Path(__file__).resolve().parents[1]
dest = root / 'examples'
dest.mkdir(exist_ok=True)
examples = [
    ('InkMotion', 'ZCOOL KuaiLe', 'zcoolkuaile', '字塑之美',
     dict(width=92, slant=6, tracking=32, round=12)),
    ('Editorial', 'Fraunces', 'fraunces', 'Forma',
     dict(width=94, slant=-4, axes={'wght': 680, 'opsz': 80, 'SOFT': 42}, tracking=10)),
    ('MonoGrid', 'JetBrains Mono', 'jetbrainsmono', 'let n = 42;',
     dict(width=96, axes={'wght': 560}, tracking=20)),
]
for name, family, folder, text, settings in examples:
    raw = (root / 'samples' / folder / 'sample.ttf').read_bytes()
    doc = dict(version=1, name='GB '+name, source=dict(id=hashlib.sha256(raw).hexdigest(),
               index=0,filename=family+'.ttf',name=family),
               reference=None,params=settings,text=text,choice=text[0],zoom=1,scene=0,dark=name=='MonoGrid')
    (dest / (name+'.gbend')).write_text(json.dumps(doc,ensure_ascii=False,indent=2)+'\n',
                                      encoding='utf8',newline='\n')
