"""可选的字体格式转换程序。标准输入与输出只传递字体字节。"""
import ctypes
import io
import os
import sys
from pathlib import Path
from types import SimpleNamespace

LIMIT = 96 * 1024 * 1024

def brotli_module():
    try:
        import brotli
        return brotli
    except ImportError:
        pass
    base = Path(os.environ.get("ProgramFiles", "C:/Program Files")) / "Git/mingw64/bin"
    enc = ctypes.CDLL(str(base / "libbrotlienc.dll")).BrotliEncoderCompress
    dec = ctypes.CDLL(str(base / "libbrotlidec.dll")).BrotliDecoderDecompress
    size = ctypes.c_size_t
    ptr = ctypes.c_void_p
    dec.argtypes = [size, ptr, ctypes.POINTER(size), ptr]
    enc.argtypes = [ctypes.c_int] * 3 + dec.argtypes
    def convert(data, mode=None):
        length = size(LIMIT if mode is None else min(LIMIT, len(data) * 2 + 4096))
        out = ctypes.create_string_buffer(length.value)
        args = len(data), data, ctypes.byref(length), out
        result = dec(*args) if mode is None else enc(5, 22, mode, *args)
        if result != 1:
            raise ValueError("Brotli conversion failed or exceeded limit")
        return out[:length.value]
    return SimpleNamespace(compress=convert, decompress=convert, MODE_FONT=2, MODE_TEXT=1)

def convert(mode, data):
    if mode in ("decode", "woff2"):
        sys.modules["brotli"] = brotli_module()
    from fontTools.ttLib import TTFont
    if len(data)>LIMIT:
        raise ValueError("Input too large")
    if mode == "decode":
        if not data.startswith(b"wOF2") or int.from_bytes(data[16:20], "big") > LIMIT:
            raise ValueError("Invalid WOFF2 size")
    font = TTFont(io.BytesIO(data), recalcTimestamp=False, recalcBBoxes=False)
    font.flavor = "woff2" if mode == "woff2" else None
    if mode == "woff2":
        from fontTools.ttLib.woff2 import WOFF2FlavorData
        font.flavorData = WOFF2FlavorData(transformedTables=set())
    target = io.BytesIO()
    font.save(target)
    out = target.getvalue()
    if len(out)>LIMIT:
        raise ValueError("Output too large")
    check = TTFont(io.BytesIO(out))
    if len(check.getGlyphOrder()) != len(font.getGlyphOrder()):
        raise ValueError("Glyph count mismatch")
    return out

if __name__ == "__main__":
    sys.stdout.buffer.write(convert(sys.argv[1], sys.stdin.buffer.read(LIMIT + 1)))
