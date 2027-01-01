"""生成 Windows 发行包。只读取仓库中的开放字体样本，不收集本机字体。"""
from pathlib import Path
import argparse
import json
import hashlib
import os
import shutil
import subprocess
import tomllib
import zipfile

root = Path(__file__).resolve().parents[1]
os.chdir(root)
version = tomllib.loads((root / 'Cargo.toml').read_text('utf8'))['package']['version']
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--dev', action='store_true', help='单独打包本地开发版，保留正式版文件')
dev = parser.parse_args().dev
label = 'dev' if dev else f'v{version}'
out = root / 'out' / label / 'GlyphBend'
out.mkdir(parents=True, exist_ok=True)
app=out/'GlyphBend.exe'
shutil.copy2('target/release/GlyphBend.exe',app)
if subprocess.check_output([app, '--version']).decode().strip() != f'GlyphBend {version}':
    raise RuntimeError('程序与 Cargo.toml 版本不一致，请重新构建')
licenses = out/'licenses'
licenses.mkdir(exist_ok=True)
for file in Path('samples').glob('*/OFL.txt'):
    shutil.copy2(file, licenses / (file.parent.name + '-OFL.txt'))
if Path("target/codec.pyz").exists():
    with zipfile.ZipFile('target/codec.pyz') as z:
        for name in ('LICENSE','LICENSE.external'):
            (licenses / ('FontTools-'+name+'.txt')).write_bytes(z.read(name))

metadata = json.loads(subprocess.check_output(['cargo','metadata','--format-version=1','--locked','--offline','--filter-platform','x86_64-pc-windows-msvc']))
notices = []
for package in metadata['packages']:
    if package['name']=='glyphbend':
        continue
    p = Path(package['manifest_path']).parent
    notices.append('{} {}    {}    {}'.format(package['name'],package['version'],package['license'],package.get('repository') or ''))
    for item in sorted(p.glob('*')):
        if item.is_file() and item.name.lower().startswith(('license','copying','notice')):
            notices.extend((item.name, item.read_text(encoding='utf8',errors='replace')))
(licenses/'Rust.txt').write_text('\n\n'.join(notices),encoding='utf8')

(out/'examples').mkdir(exist_ok=True)
(out/'fonts').mkdir(exist_ok=True)
for name, family in [('InkMotion','zcoolkuaile'),('Editorial','fraunces'),('MonoGrid','jetbrainsmono')]:
    project = Path('examples') / (name+'.gbend')
    shutil.copy2(project,out/'examples'/project.name)
    source = Path('samples')/family/'sample.ttf'
    output = out/'fonts'/('GB-'+name+'.ttf')
    # 使用全新临时路径并在成功复读后替换本工具的旧输出。
    import tempfile
    with tempfile.TemporaryDirectory(dir=out) as directory:
        tmp=Path(directory)/output.name
        subprocess.run([app,'export',source,project,tmp],check=True)
        check=json.loads(subprocess.check_output([app,'inspect',tmp]))
        assert check['name']==json.loads(project.read_text('utf8'))['name']
        tmp.replace(output)
    shutil.copy2(Path('samples')/family/'OFL.txt',out/'fonts'/('GB-'+name+'-OFL.txt'))

(out/'使用说明.txt').write_text(f"""GlyphBend 字塑  |  Windows x64  ·  {label}

1. 解压后双击 GlyphBend.exe。使用本机 Edge 或 Chrome 的独立窗口，无需登录。
2. 将 examples 文件夹中的 .gbend 工程拖入窗口。InkMotion 为中文，Editorial 为英文标题，MonoGrid 为等宽代码。
3. 在画布下方输入自己的文字。拖动右侧滑块，双击参数恢复默认。按 C 比较原稿，按 G 切换辅助线。
4. 双击下方字形卡片进入节点编辑。左侧“找相似”按当前样本搜索本机字体。右上角问号可查看快捷键。
5. Ctrl+S 保存工程，Ctrl+O 打开，Ctrl+E 导出。保存工程时选择路径，若改用下载请在确认文件存在后点击确认。字体导出到浏览器下载目录。请保留导入的原始字体。
6. fonts 中有三个由示例工程导出的 TTF 示例和各自的 OFL 许可，可直接双击预览，不必安装。
7. 核心功能离线运行。扩展 WOFF2 需 Python 3 和 Brotli。发行包内置 FontTools。关闭窗口后服务在闲置约四分钟后退出。
8. 首次加载停滞时，程序会尝试备用窗口。也可刷新或重新打开。可在当前目录 PowerShell 运行 .\\GlyphBend.exe --serve | Out-Host 并用 Edge 打开显示的本机链接。
9. 最近工程可找回本地草稿。记录存放在 %LOCALAPPDATA%\\GlyphBend，可从列表移除。顶部设置可切换深色和编辑快捷键。
10. 拖入 2 至 4 款字体可并排对比。导出预检仅覆盖样本文字，仍需用实际排版复核。
11. 在找相似中选择“用作参考”，点击“智能匹配参考”。查看当前、建议和参考的对比，确认后应用，Ctrl+Z 撤销。
12. 点击字体库旁的星标保存分组和标签。画布上方的感叹号标红疑似问题，场景试排可查看网页、海报、手机和代码效果。
13. Ctrl+Shift+O 可以保存快照和恢复历史版本。收藏与匹配索引保存在本机，设置中可清除索引。
14. 设置中可选 Windows 原生窗口，下次启动生效。需要本机 WebView2 运行时和控件，初始化失败时回到浏览器。

此版本适合横排展示字体。高级连字、复杂排版、提示指令、原有可变轴和竖排信息不会保留。笔画和轮廓变换需人工检查。
选择本机或商业字体时请先确认许可。不要将不允许再分发的原始字体或变体对外分享。
""",encoding='utf-8-sig')
outzip=out.parent/f'GlyphBend-{label}-Windows-x64.zip'
with zipfile.ZipFile(outzip,'w',zipfile.ZIP_DEFLATED) as z:
    for f in sorted(out.rglob('*')):
        if f.is_file() and (f==app or f.name=='使用说明.txt' or f.relative_to(out).parts[0] in ('examples','fonts','licenses')):
            z.write(f,f.relative_to(out.parent))
with zipfile.ZipFile(outzip) as z:
    assert z.testzip() is None
    assert z.read('GlyphBend/GlyphBend.exe')==app.read_bytes()
digest = hashlib.sha256(outzip.read_bytes()).hexdigest()
outzip.with_suffix('.zip.sha256').write_text(f'{digest}  {outzip.name}\n', encoding='ascii', newline='\n')
print(outzip, outzip.stat().st_size, digest)
