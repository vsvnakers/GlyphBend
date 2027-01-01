"""在临时数据目录中检验跨进程缓存、独立取消、拟合、导出时间与内存。"""
import ctypes
import http.client
import json
import os
import statistics
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from contextlib import contextmanager


@contextmanager
def service(exe,folder):
    proc = subprocess.Popen([exe,'--serve'],stdout=subprocess.PIPE,env=dict(os.environ,GLYPHBEND_DATA_DIR=folder))
    try:
        host,token,_=proc.stdout.readline().decode().strip()[7:].split('/')
        def post(route, **kw):
            con=http.client.HTTPConnection(host,timeout=40)
            try:
                con.request('POST','/'+token+'/'+route,json.dumps(kw).encode(),headers={'Origin':'http://'+host})
                with con.getresponse() as r:
                    data=r.read()
                    if r.status!=200:
                        if route=='export' and '取消' in data.decode():
                            return None
                        raise ValueError(data.decode()[:140])
                    return data if route=='export' else json.loads(data)
            finally:
                con.close()
        yield proc,post
    finally:
        proc.terminate()
        proc.wait()


def peak(proc):
    if os.name!='nt':
        return 0
    class Stats(ctypes.Structure):
        _fields_=[('size',ctypes.c_uint32),('faults',ctypes.c_uint32),('peak',ctypes.c_size_t),('other',ctypes.c_size_t*7)]
    st=Stats()
    assert ctypes.windll.psapi.GetProcessMemoryInfo(ctypes.c_void_p(int(proc._handle)),ctypes.byref(st),ctypes.sizeof(st))
    return round(st.peak/1048576,2)


def check(exe,full):
    print(Path(exe).name,flush=True)
    with tempfile.TemporaryDirectory() as tmp:
        with service(exe,tmp) as (proc,post):
            font=post('sample',sample=8)['id']
            elapsed=[]
            args=dict(id=font,params=dict(weight=8,width=94),format='ttf',name='GB Workflow')
            for i in range(6):
                t=time.perf_counter()
                result=post('export',**args)
                assert result[:4]==b'\0\1\0\0'
                if i:elapsed.append((time.perf_counter()-t)*1000)
            print('CJK TTF median ms',round(statistics.median(elapsed),2),'bytes',len(result),'peak MiB',peak(proc),flush=True)
            if not full:
                return
            with ThreadPoolExecutor(2) as pool:
                one=pool.submit(post,'export',**args,job='one')
                two=pool.submit(post,'export',**args,job='two')
                for _ in range(80):
                    value=post('progress',job='one')
                    if value is not None:
                        break
                    time.sleep(.002)
                assert value is not None
                post('cancel',job='one')
                assert one.result() is None and two.result()==result
                print('independent cancellation PASS',flush=True)
            for i,j,text in [(1,3,'Forma AVATAR'),(4,5,'const value = 123;'),(2,8,'字塑之美天地山水中文')]:
                src=post('sample',sample=i)
                ref=post('sample',sample=j)
                t=time.perf_counter()
                r=post('fit',id=src['id'],refId=ref['id'],text=text,params={})
                assert r['after']<r['before'] and r['shared']>=3
                print(i,j,r['count'],'fit error',round(r['before'],4),round(r['after'],4),'ms',round((time.perf_counter()-t)*1000,2),r['values'],flush=True)
        for i in range(2):
            with service(exe,tmp) as (_,post):
                src=post('sample',sample=1)
                t=time.perf_counter()
                r=post('match',id=src['id'],params={},includeSystem=True,text='Forma')
                print('fresh process',i,'fonts',r['scanned'],'ms',round((time.perf_counter()-t)*1000,2),flush=True)
                hits=[h['key'] for h in r['hits']]
                if not i:
                    original=hits
                else:
                    assert original==hits
                    assert Path(tmp,'features-v2.json').exists()
                    post('workspace',op='clearIndex')
                    assert not Path(tmp,'features-v2.json').exists()

if __name__=='__main__':
    exes=sys.argv[1:] or ['target/release/GlyphBend.exe']
    for i,exe in enumerate(exes):
        check(exe,i==len(exes)-1)
