"""只读本机匹配、预览和内存导出的对照测试，输出中位耗时与 P95。"""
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


def profile(exe):
    with tempfile.TemporaryDirectory() as temp:
        proc = subprocess.Popen([exe, '--serve'], stdout=subprocess.PIPE,
                                env=dict(os.environ, GLYPHBEND_DATA_DIR=temp))
        try:
            host, token, _ = proc.stdout.readline().decode().strip()[7:].split('/')
            con = http.client.HTTPConnection(host, timeout=30)

            def post(route, args, conn=con):
                conn.request("POST", "/" + token + "/" + route, json.dumps(args).encode(),
                             headers={"Origin": "http://" + host})
                with conn.getresponse() as r:
                    buf = r.read()
                    assert r.status == 200, buf[:200]
                    return buf

            def measure(label, n, op):
                times = []
                for i in range(n):
                    start = time.perf_counter()
                    op(i)
                    times.append((time.perf_counter() - start)*1000)
                print(label, 'median ms', round(statistics.median(times), 2),
                      'P95' if n > 20 else 'max',
                      round(sorted(times)[int(n*.95)], 2), flush=True)

            def sample(i):
                return json.loads(post("sample", {"sample": i}))["id"]

            print(Path(exe).name, flush=True)
            for i, text in [(1, 'FormaABCDEFGHIJKL'), (2, '字塑中文测试字体编辑器真实预览效果')]:
                font = sample(i)
                def preview(j):
                    return post('preview', dict(id=font, text=text, params=dict(width=80+j%30)))
                for j in range(10):
                    preview(j)
                measure('preview '+str(i), 150, preview)
            font = sample(1)
            def match(j):
                r = json.loads(post('match', dict(id=font, params=dict(width=95+j), text='Forma', includeSystem=True)))
                assert r["hits"]
                return r['scanned']
            print('scanned', match(0), flush=True)
            measure('warm match', 5, match)
            if '--quick' in sys.argv:
                return
            font = sample(8)
            def export(weight, fmt='ttf', conn=con):
                data = post("export", dict(id=font, params=dict(weight=weight),
                                            format=fmt, name="GB Profile"), conn)
                assert data[:4] == (b'wOF2' if fmt == 'woff2' else b'\0\1\0\0')
                return len(data)
            print('woff2 bytes', export(0, 'woff2'), flush=True)
            measure('woff2', 3, lambda _: export(0, 'woff2'))
            weights = [-16, 0, 34]
            measure('family serial', 5, lambda _: [export(w) for w in weights])
            with ThreadPoolExecutor(2) as pool:
                def concurrent(w):
                    c = http.client.HTTPConnection(host, timeout=30)
                    try:
                        return export(w, conn=c)
                    finally:
                        c.close()
                measure('family parallel', 5, lambda _: list(pool.map(concurrent, weights)))
        finally:
            proc.terminate()
            proc.wait()


if __name__ == '__main__':
    for exe in [a for a in sys.argv[1:] if a != '--quick'] or ['target/release/GlyphBend.exe']:
        profile(exe)
