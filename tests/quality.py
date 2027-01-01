"""以 FontTools 独立核对静态家族、PairPos 及可变字体实例。"""
import io
import os
import http.client
import json
import subprocess
import tempfile
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

def gap(font, key):
    if "GPOS" not in font:
        return 0
    a, b = [font.getBestCmap().get(ord(c)) for c in key]
    if not a or not b:
        return 0
    t = font['GPOS'].table
    value = 0
    ids = {i for r in t.FeatureList.FeatureRecord if r.FeatureTag=='kern' for i in r.Feature.LookupListIndex}
    for i in sorted(ids):
        for sub in t.LookupList.Lookup[i].SubTable:
            sub = getattr(sub, 'ExtSubTable', sub)
            if type(sub).__name__ != 'PairPos' or a not in sub.Coverage.glyphs:
                continue
            if sub.Format==1:
                rec=next((r for r in sub.PairSet[sub.Coverage.glyphs.index(a)].PairValueRecord if r.SecondGlyph==b),None)
                if not rec:
                    continue
            else:
                rec=sub.Class1Record[sub.ClassDef1.classDefs.get(a,0)].Class2Record[sub.ClassDef2.classDefs.get(b,0)]
            value+=getattr(rec.Value1,'XAdvance',0)
            break
    return value

with tempfile.TemporaryDirectory() as tmp:
    app=subprocess.Popen([os.getenv("GB_EXE","target/release/GlyphBend.exe"),"--serve"],stdout=subprocess.PIPE,
                         env=dict(os.environ,GLYPHBEND_DATA_DIR=tmp))
    try:
        host,token,_=app.stdout.readline().decode().strip()[7:].split('/')
        def send(op,**kw):
            c=http.client.HTTPConnection(host,timeout=30)
            try:
                c.request("POST","/"+token+"/"+op,json.dumps(kw).encode(),headers={"Origin":"http://"+host})
                r=c.getresponse()
                data=r.read()
                assert r.status==200, data[:160].decode()
                return data if op in ('raw','export') else json.loads(data)
            finally:
                c.close()
        def output(**kw):
            return TTFont(io.BytesIO(send("export",name="GB Quality",**kw)),checkChecksums=2)
        for i in range(9):
            f=send('sample',sample=i)
            src=TTFont(io.BytesIO(send('raw',sample=i)))
            args=dict(id=f['id'],params={})
            if i==1:
                ids=set()
                for style,weight,n in [('Light',-16,300),('Regular',0,400),('Bold',34,700)]:
                    out=output(id=f['id'],params={'weight':weight},style=style)
                    assert out['name'].getDebugName(16)=='GB Quality' and out['name'].getDebugName(17)==style
                    assert out['OS/2'].usWeightClass==n and bool(out['head'].macStyle&1)==(n==700)
                    ids.add(out['name'].getDebugName(6))
                assert len(ids)==3
                for fmt in ['ttf','woff','otf','variable']:
                    assert gap(output(**args,format=fmt),'AV')==-113
                    assert gap(output(id=f['id'],params={'width':80,'pairs':{'AV':-27}},format=fmt),'AV')==-27
                assert len(send('preview',**args,text='ABCDEFGH'+''.join(chr(0x4e00+j) for j in range(512))))==520
            cases=[{}]
            if 'fvar' in src:
                axes={a.axisTag:a.maxValue for a in src['fvar'].axes if a.axisTag in ('wght','wdth')}
                if axes: cases.append(axes)
            count=0
            for axes in cases:
                base=instantiateVariableFont(src,axes) if axes else src
                args['params']={'axes':axes}
                dst=output(**args)
                text='AVATAR To Wa Yo Te VA LT oo fi PA Ta Ty AT aa Ro'
                screen=send('spacing',**args,text=text)
                for a,b in zip(text,text[1:]):
                    k=a+b
                    expected=gap(base,k)
                    actual=gap(dst,k)
                    assert abs(expected-actual)<=1 and actual==screen.get(k,0),(f['name'],axes,k,expected,actual,screen.get(k))
                    count+=1
            print(f['name'],count,'PASS',flush=True)
    finally:
        app.terminate()
        app.wait()
