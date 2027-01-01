"""同一台机器比较本地预览往返，包含序列化与 HTTP，不包含渲染。"""
import json
import statistics
import subprocess
import time
import http.client
from pathlib import Path

server = subprocess.Popen([str(Path("target/release/GlyphBend.exe")), "--serve"], stdout=subprocess.PIPE)
try:
    url = server.stdout.readline().decode().strip()
    host, token, _ = url[7:].split("/")
    direct = http.client.HTTPConnection(host, timeout=6)
    def query(name, data):
        direct.request("POST", "/" + token + "/" + name, body=json.dumps(data).encode(), headers={"Origin":"http://"+host})
        with direct.getresponse() as r:
            return json.load(r)
    for i, text in [(1, "FormaABCDEFGHIJKL"), (2, "字塑中文测试字体编辑器真实预览效果")]:
        face = query("sample", {"sample": i})
        results = []
        for n in range(105):
            start = time.perf_counter()
            response = query("preview", {"id": face["id"], "params": {"width": 90+n%25}, "text": text})
            assert all(response.values())
            if n >= 5:
                results.append((time.perf_counter()-start)*1000)
        q = statistics.quantiles(results, n=100, method="inclusive")
        print(face["name"], "ms P50 / P95 / P99",*[round(q[k-1],2) for k in (50,95,99)])
finally:
    server.terminate()
    server.wait()
