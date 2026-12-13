#!/usr/bin/env python3
# v1.18.0: размеры лоадеров ×16 + плотность рельефа ×2 + версия (идемпотентен).
import os
os.chdir('/home/z/my-project/krater7')

def patch(p, old, new, expect=1):
    s = open(p).read()
    n = s.count(old)
    if new in s and n == 0:
        print(f"{p}: already patched")
        return
    assert n >= expect, f"NOT FOUND in {p}: {old[:60]!r} (have {n})"
    open(p, 'w').write(s.replace(old, new))
    print(f"{p}: {old[:40]!r} x{n}")

if open('src/view/props.rs').read().count(', 512, 512)') > 0:
    patch('src/view/props.rs', ', 512, 512)', ', 2048, 2048)')
patch('src/view/terrain.rs', '        512,\n        512,\n    );', '        2048,\n        2048,\n    );', expect=2)
patch('src/view/terrain.rs', 'const N: usize = 1024;', 'const N: usize = 2048;')
patch('src/view/sky.rs', 'planet.bin"), 2048, 1024)', 'planet.bin"), 4096, 2048);')
patch('src/view/sky.rs', 'planet_clouds.bin"),\n        1024,\n        512,', 'planet_clouds.bin"),\n        2048,\n        1024,')
s = open('Cargo.toml').read()
if 'version = "1.17.0"' in s:
    open('Cargo.toml', 'w').write(s.replace('version = "1.17.0"', 'version = "1.18.0"'))
print('V118_PATCH_OK')
