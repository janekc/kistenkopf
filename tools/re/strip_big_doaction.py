"""Replace any DoAction larger than a threshold (inside sprites) with an empty one.

The 4.6 MB XSI model-data script in sprite 755 stalls FFDec's AS1/2
deobfuscator. Everything else, including bytes following class DoInitActions
(the obfuscator jumps out of tag bounds into them), is copied verbatim.

usage: python3 -I strip_big_doaction.py in.swf out.swf [threshold_bytes]
"""
import struct
import sys
import zlib

src, dst = sys.argv[1], sys.argv[2]
limit = int(sys.argv[3]) if len(sys.argv) > 3 else 200000
raw = open(src, "rb").read()
assert raw[:3] == b"CWS"
ver = raw[3]
body = zlib.decompress(raw[8:])
nbits = body[0] >> 3
rect_bytes = (5 + 4 * nbits + 7) // 8


def emit(code, data):
    return struct.pack("<HI", (code << 6) | 0x3F, len(data)) + data


def rebuild(buf, pos, end, depth):
    out = bytearray()
    while pos < end:
        hstart = pos
        hdr = struct.unpack_from("<H", buf, pos)[0]
        code, ln = hdr >> 6, hdr & 0x3F
        pos += 2
        if ln == 0x3F:
            ln = struct.unpack_from("<I", buf, pos)[0]
            pos += 4
        data = buf[pos:pos + ln]
        if code == 12 and depth > 0 and ln > limit:
            out += emit(12, b"\x00")
            print("stripped DoAction of", ln, "bytes at depth", depth)
        elif code == 39 and any_big(buf, pos + 4, pos + ln):
            out += emit(39, data[:4] + rebuild(buf, pos + 4, pos + ln, depth + 1))
        else:
            out += buf[hstart:pos + ln]
        pos += ln
        if code == 0:
            break
    return bytes(out)


def any_big(buf, pos, end):
    while pos < end:
        hdr = struct.unpack_from("<H", buf, pos)[0]
        code, ln = hdr >> 6, hdr & 0x3F
        pos += 2
        if ln == 0x3F:
            ln = struct.unpack_from("<I", buf, pos)[0]
            pos += 4
        if code == 12 and ln > limit:
            return True
        pos += ln
        if code == 0:
            break
    return False


new = body[: rect_bytes + 4] + rebuild(body, rect_bytes + 4, len(body), 0)
out = b"CWS" + bytes([ver]) + struct.pack("<I", 8 + len(new)) + zlib.compress(new, 9)
open(dst, "wb").write(out)
print("in", len(body), "out", len(new))
