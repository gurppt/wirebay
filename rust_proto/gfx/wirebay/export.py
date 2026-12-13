#!/usr/bin/env python3
"""Export an edited Aseprite atlas PNG + named .aseprite slices for Rust.

Export `wirebay.png` from the Aseprite source first, then run this script.
No destructive edits to the artist's .aseprite source or PNG.
"""
import json
import struct
from pathlib import Path
from PIL import Image

HERE = Path(__file__).parent
def u16(data, at): return struct.unpack_from("<H", data, at)[0]
def u32(data, at): return struct.unpack_from("<I", data, at)[0]

def slices(data):
    assert u16(data, 4) == 0xa5e0 and (u16(data, 8), u16(data, 10)) == (512, 512)
    parts = {}
    offset = 128
    for _ in range(u16(data, 6)):
        end = offset + u32(data, offset)
        assert u16(data, offset+4) == 0xf1fa
        count = u32(data, offset+12) or u16(data, offset+6)
        pos = offset + 16
        for _ in range(count):
            stop = pos + u32(data, pos)
            if u16(data, pos+4) == 0x2022:
                body = pos+6
                keys, flags = u32(data, body), u32(data, body+4)
                name_size = u16(data, body+12)
                name = data[body+14:body+14+name_size].decode("utf-8")
                key = body+14+name_size
                if keys != 1 or name in parts: raise ValueError(f"duplicate/animated slice: {name}")
                frame, x, y, w, h = struct.unpack_from("<IiiII", data, key)
                if frame != 0 or x < 0 or y < 0 or x+w>512 or y+h>512:
                    raise ValueError(f"slice out of atlas: {name}")
                key+=20
                info=dict(x=x,y=y)
                if flags&1:
                    cx, cy, cw, ch = struct.unpack_from("<iiII", data, key);key+=16
                    if min(cx,cy,cw,ch,w-cx-cw,h-cy-ch)<=0: raise ValueError(f"bad nine slice: {name}")
                    info.update(w1=cx,w2=cw,w3=w-cx-cw,h1=cy,h2=ch,h3=h-cy-ch)
                else: info.update(w=w,h=h)
                if flags&2:
                    info["pivot_x"],info["pivot_y"]=struct.unpack_from("<ii", data, key)
                parts[name]=info
            pos=stop
        assert pos==end
        offset=end
    return parts

def main():
    parts=slices((HERE/"wirebay.aseprite").read_bytes())
    # Fail before touching either generated file if any ID required by the
    # current renderer is missing.
    required=set(json.loads((HERE/"wirebay.json").read_text()))
    if not required<=parts.keys(): raise ValueError(f"missing named slices: {required-parts.keys()}")
    img=Image.open(HERE/"wirebay.png").convert("RGBA")
    if img.size!=(512,512): raise ValueError("atlas PNG must remain 512x512")
    (HERE/"wirebay.rgba").write_bytes(img.tobytes())
    (HERE/"wirebay.json").write_text(json.dumps(parts,indent=2)+"\n")
    print("Exported",len(parts),"named slices, 512x512 RGBA")

if __name__=="__main__":main()
