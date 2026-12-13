#!/usr/bin/env python3
# v1.18.0: апгрейд текстур ×16 по пикселям (пропсы 512→2048, планета 4096×2048)
# + плотность меша рельефа ×2 в terrain.rs (edit_v118.py).
# Все пропс-текстуры бесшовно тайлятся (периодическая решётка по X и Y),
# планета и облака — периодические по X (шов 0).
import numpy as np

OUT = '/home/z/my-project/krater7/assets/textures/'

def vnoise(w, h, fx, fy, seed, px=True, py=True):
    """Value-noise на решётке fx×fy; wrap по X/Y делает текстуру тайлящейся."""
    rng = np.random.default_rng(seed)
    grid = rng.random((fy + 1 if not py else fy, fx + 1 if not px else fx))
    xs = np.arange(w) * fx / w
    ys = np.arange(h) * fy / h
    x0 = np.floor(xs).astype(int) % grid.shape[1]
    x1 = (x0 + 1) % grid.shape[1] if px else np.minimum(x0 + 1, grid.shape[1] - 1)
    y0 = np.floor(ys).astype(int) % grid.shape[0]
    y1 = (y0 + 1) % grid.shape[0] if py else np.minimum(y0 + 1, grid.shape[0] - 1)
    sx = xs - np.floor(xs); sx = sx * sx * (3 - 2 * sx)
    sy = ys - np.floor(ys); sy = sy * sy * (3 - 2 * sy)
    a = grid[np.ix_(y0, x0)]; b = grid[np.ix_(y0, x1)]
    c = grid[np.ix_(y1, x0)]; d = grid[np.ix_(y1, x1)]
    return (a*(1-sx)+b*sx)*(1-sy)[:,None] + (c*(1-sx)+d*sx)*sy[:,None]

def fbm(w, h, seed, octs=6, fx=6, fy=6, px=True, py=True):
    acc = np.zeros((h, w)); amp = 1.0; tot = 0.0
    for o in range(octs):
        acc += vnoise(w, h, fx << o, max(2, fy << o), seed + o * 977, px, py) * amp
        tot += amp; amp *= 0.52
    return acc / tot

def ridge(n):  # 1-|2n-1| — гребни для жил и фольги
    return 1.0 - np.abs(2.0 * n - 1.0)

def sobel_normal(hmap, strength=2.0):
    gy, gx = np.gradient(hmap.astype(np.float32))
    n = np.stack([-gx * strength, -gy * strength, np.ones_like(gx)], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    return n * 0.5 + 0.5

def save(name, arr):
    (np.clip(arr, 0, 1) * 255).astype(np.uint8).tofile(OUT + name)
    print(name, 'OK', arr.shape[1], 'x', arr.shape[0])

S = 2048
yy, xx = np.mgrid[0:S, 0:S].astype(np.float32)
u = xx / S; v = yy / S

# ============ 1. ГРУНТ: detail (цвет) + depth (высота параллакса) ============
base = fbm(S, S, 31, 7, 8, 8)
warp = fbm(S, S, 32, 5, 6, 6) - 0.5
r = 0.52 + 0.24 * base + 0.10 * warp
g = 0.46 + 0.20 * base + 0.08 * warp
b = 0.40 + 0.16 * base + 0.06 * warp
# камешки: мелкая гребёнка
peb = ridge(fbm(S, S, 33, 3, 90, 90))
r += peb * 0.10; g += peb * 0.09; b += peb * 0.08
# микрократеры реголита
rng = np.random.default_rng(0x118)
for k in range(70):
    cx, cy, cr = rng.uniform(0, S), rng.uniform(0, S), rng.uniform(6, 40)
    dx = np.minimum(np.abs(xx - cx), S - np.abs(xx - cx))
    dy = np.minimum(np.abs(yy - cy), S - np.abs(yy - cy))
    d = np.sqrt(dx*dx + dy*dy) / cr
    inside = d < 1.0
    shade = np.clip(1 - d, 0, 1)
    r -= inside * shade * 0.10; g -= inside * shade * 0.09; b -= inside * shade * 0.08
    rim = np.exp(-((d - 1.0)**2) / 0.02) * 0.12
    r += rim; g += rim * 0.95; b += rim * 0.9
# зерно
grain = vnoise(S, S, 700, 700, 34)
r += (grain - 0.5) * 0.06; g += (grain - 0.5) * 0.055; b += (grain - 0.5) * 0.05
save('ground_detail.bin', np.stack([r, g, b, np.ones((S, S))], -1))

# depth: высота для параллакса — кратеры-чашки, камешки, рябь
dep = 0.5 + 0.18 * fbm(S, S, 35, 5, 7, 7) + peb * 0.16
rip = 0.06 * np.sin((v * 40.0) * np.pi + fbm(S, S, 36, 4, 5, 5) * 9.0)
dep += rip
rng = np.random.default_rng(0x119)
for k in range(70):
    cx, cy, cr = rng.uniform(0, S), rng.uniform(0, S), rng.uniform(6, 40)
    dx = np.minimum(np.abs(xx - cx), S - np.abs(xx - cx))
    dy = np.minimum(np.abs(yy - cy), S - np.abs(yy - cy))
    d = np.sqrt(dx*dx + dy*dy) / cr
    dep -= np.clip(1 - d, 0, 1) * 0.30 * (d < 1.0)
    dep += np.exp(-((d - 1.0)**2) / 0.02) * 0.16
save('ground_depth.bin', np.stack([dep, dep, dep, np.ones((S, S))], -1))

# ============ 2. КАМЕНЬ rock + rock_n ============
rb = fbm(S, S, 41, 7, 7, 7)
rw = fbm(S, S, 42, 5, 5, 5) - 0.5
r = 0.44 + 0.22 * rb + 0.10 * rw
g = 0.41 + 0.19 * rb + 0.09 * rw
b = 0.37 + 0.16 * rb + 0.08 * rw
vein = ridge(fbm(S, S, 43, 5, 6, 6)) ** 3.0
r += vein * 0.10; g += vein * 0.095; b += vein * 0.09
rk_h = 0.5 + 0.3 * rb + vein * 0.2 + peb * 0.12
rng = np.random.default_rng(0x11A)
for k in range(50):
    cx, cy, cr = rng.uniform(0, S), rng.uniform(0, S), rng.uniform(8, 55)
    dx = np.minimum(np.abs(xx - cx), S - np.abs(xx - cx))
    dy = np.minimum(np.abs(yy - cy), S - np.abs(yy - cy))
    d = np.sqrt(dx*dx + dy*dy) / cr
    m = d < 1.0
    sh = np.clip(1 - d, 0, 1)
    r -= m * sh * 0.12; g -= m * sh * 0.11; b -= m * sh * 0.10
    rk_h -= m * sh * 0.30
    rk_h += np.exp(-((d - 1.0)**2) / 0.015) * 0.18
    rim = np.exp(-((d - 1.0)**2) / 0.015) * 0.10
    r += rim; g += rim * 0.95; b += rim * 0.9
save('rock.bin', np.stack([r, g, b, np.ones((S, S))], -1))
save('rock_n.bin', sobel_normal(rk_h, 2.4))

# ============ 3. ОБШИВКА hull + roughness ============
PX, PY = 8, 8  # пластин по тайлу
gx2 = (u * PX) % 1.0; gy2 = (v * PY) % 1.0
plate = vnoise(S, S, PX, PY, 44)
border = np.minimum(np.minimum(gx2, 1 - gx2), np.minimum(gy2, 1 - gy2))
seam = (border < 0.045).astype(np.float32)
riv = ((gx2 < 0.10) | (gx2 > 0.90)) & ((gy2 < 0.10) | (gy2 > 0.90))
riv_d = ((gx2 - 0.5)**2 + (gy2 - 0.5)**2) < 0.004
hw = fbm(S, S, 45, 6, 9, 9)
r = 0.56 + 0.16 * hw + 0.08 * plate
g = 0.57 + 0.16 * hw + 0.08 * plate
b = 0.60 + 0.15 * hw + 0.08 * plate
r -= seam * 0.30; g -= seam * 0.30; b -= seam * 0.28
r[riv] += 0.12; g[riv] += 0.12; b[riv] += 0.13
r[riv_d] += 0.16; g[riv_d] += 0.16; b[riv_d] += 0.18
# потёртости-царапки: высокочастотные штрихи
scr = ridge(fbm(S, S, 46, 4, 60, 14)) ** 4.0
r += scr * 0.14; g += scr * 0.14; b += scr * 0.15
# грязевые потёки вниз
grime = fbm(S, S, 47, 5, 3, 12) * (v ** 1.5)
r -= grime * 0.14; g -= grime * 0.12; b -= grime * 0.10
save('hull.bin', np.stack([r, g, b, np.ones((S, S))], -1))
# roughness: швы матовые (высоко), центры панелей 0.45, клёпка блестит, царапки блестят
rough = 0.45 + 0.10 * hw
rough += seam * 0.40
rough[riv] -= 0.15
rough -= scr * 0.18
rough -= grime * 0.10
save('hull_rough.bin', np.stack([rough, rough, rough, np.ones((S, S))], -1))

# ============ 4. ПАД: кольца, перекрестие, шевроны, копоть ============
cx2 = u - 0.5; cy2 = v - 0.5
d2 = np.sqrt(cx2**2 + cy2**2)
pad_r = 0.52 + 0.10 * hw
r = 0.40 + 0.08 * hw; g = 0.40 + 0.08 * hw; b = 0.42 + 0.08 * hw
ring1 = np.exp(-((d2 - 0.38)**2) / 0.0008)
ring2 = np.exp(-((d2 - 0.20)**2) / 0.0004)
cross = ((np.abs(cx2) < 0.006) | (np.abs(cy2) < 0.006)) & (d2 < 0.40)
hz = ((np.abs(cx2 + cy2) % 0.10) < 0.05) & (d2 > 0.42) & (d2 < 0.48)
paint = (ring1 + ring2 * 0.8 + cross * 0.9 + hz * 0.8).clip(0, 1)
r = r * (1 - paint) + 0.82 * paint; g = g * (1 - paint) + 0.60 * paint; b = b * (1 - paint) + 0.25 * paint
scorch = np.clip(1 - d2 * 2.4, 0, 1) * fbm(S, S, 48, 6, 6, 6)
r -= scorch * 0.24; g -= scorch * 0.22; b -= scorch * 0.20
# колеи: дуги
for rr_, ph in [(0.30, 0.0), (0.30, 0.7), (0.33, 1.9)]:
    th = np.arctan2(cy2, cx2) + np.pi
    arc = np.exp(-((d2 - rr_)**2) / 0.0002) * ((np.sin(th * 2 + ph) > 0.6)).astype(np.float32)
    r -= arc * 0.10; g -= arc * 0.10; b -= arc * 0.10
save('pad.bin', np.stack([r, g, b, np.ones((S, S))], -1))

# ============ 5. КУПОЛ dome_panels + normal ============
wedge = np.abs(((np.arctan2(cy2, cx2) + np.pi) / (2 * np.pi) * 16.0) % 1.0 - 0.5)
belt = np.abs((v * 4.0) % 1.0 - 0.5)
wb = (np.abs(v - 0.5) < 0.06).astype(np.float32)  # полоса остекления
dp = fbm(S, S, 49, 6, 10, 10)
r = 0.60 + 0.10 * dp + 0.05 * (1 - wedge)
g = 0.62 + 0.10 * dp + 0.05 * (1 - wedge)
b = 0.65 + 0.10 * dp + 0.05 * (1 - wedge)
seamw = (wedge > 0.47).astype(np.float32) + (belt > 0.46).astype(np.float32)
r -= seamw * 0.20; g -= seamw * 0.20; b -= seamw * 0.20
r = r * (1 - wb) + 0.16 * wb; g = g * (1 - wb) + 0.22 * wb; b = b * (1 - wb) + 0.30 * wb
streak = fbm(S, S, 50, 4, 3, 14) * (v ** 2)
r -= streak * 0.08; g -= streak * 0.07; b -= streak * 0.06
dh = (0.5 + 0.5 * np.cos((np.arctan2(cy2, cx2)) * 16.0)) * 0.5 + (1 - belt * 2) * 0.25
save('dome_panels.bin', np.stack([r, g, b, np.ones((S, S))], -1))
save('dome_panels_n.bin', sobel_normal(dh, 1.6))

# ============ 6. СОЛНЕЧНАЯ solar + normal ============
cxs = (u * 8.0) % 1.0 - 0.5; cys = (v * 6.0) % 1.0 - 0.5
cellb = (np.abs(cxs) > 0.47) | (np.abs(cys) > 0.47)
bus = (np.abs(cxs) < 0.012) | (np.abs(cys) < 0.012)
cellv = vnoise(S, S, 8, 6, 51)
bl = 0.10 + 0.16 * cellv
r = bl * 0.45; g = bl * 0.85; b = bl * 2.6 + 0.05
r[cellb] = 0.10; g[cellb] = 0.10; b[cellb] = 0.12
r[bus] = 0.75; g[bus] = 0.78; b[bus] = 0.80
# трещины: ломаные
rng = np.random.default_rng(0x11B)
crack = np.zeros((S, S))
for k in range(24):
    px2, py2 = rng.uniform(0, S), rng.uniform(0, S)
    aa = rng.uniform(0, 6.28)
    for t2 in range(rng.integers(30, 80)):
        px2 += np.cos(aa) * 14; py2 += np.sin(aa) * 14
        aa += rng.uniform(-0.5, 0.5)
        ix, iy = int(px2) % S, int(py2) % S
        crack[iy, ix] = 1.0
r += crack * 0.5; g += crack * 0.55; b += crack * 0.6
dust = fbm(S, S, 52, 6, 5, 5)
r += dust * 0.06; g += dust * 0.07; b += dust * 0.05
sh = 1.0 - cellb.astype(np.float32) * 0.6 + bus.astype(np.float32) * 0.4
save('solar.bin', np.stack([r, g, b, np.ones((S, S))], -1))
save('solar_n.bin', sobel_normal(sh, 1.2))

# ============ 7. ФОЛЬГА foil — смятая ============
w1 = fbm(S, S, 53, 5, 5, 5) - 0.5
w2 = fbm(S, S, 54, 5, 5, 5) - 0.5
fac = fbm(S, S, 55, 6, 7, 7, ) + 0.5 * w1 + 0.4 * w2
facets = np.digitize(fac, np.linspace(0.15, 0.85, 7)) / 6.0
fl = 0.45 + 0.35 * facets
crease = ridge(fac) ** 6.0
r = fl * 1.00 + crease * 0.35
g = fl * 0.98 + crease * 0.33
b = fl * 0.92 + crease * 0.30
save('foil.bin', np.stack([r, g, b, np.ones((S, S))], -1))

# ============ 8. ШЕВРОНЫ warning ============
stripe = ((np.abs((u + v) * 10.0) % 2.0) < 1.0).astype(np.float32)
wr = fbm(S, S, 56, 5, 8, 8)
r = np.where(stripe > 0.5, 0.85 + 0.1 * wr, 0.12 + 0.05 * wr)
g = np.where(stripe > 0.5, 0.62 + 0.08 * wr, 0.12 + 0.05 * wr)
b = np.where(stripe > 0.5, 0.10 + 0.04 * wr, 0.13 + 0.05 * wr)
wear = ridge(fbm(S, S, 57, 4, 50, 20)) ** 5.0
r += wear * 0.10; g += wear * 0.10; b += wear * 0.10
save('warning.bin', np.stack([r, g, b, np.ones((S, S))], -1))

# ============ 9. ТКАНЬ fabric — плетение ============
weave = (np.sin(u * np.pi * 160.0) * np.sin(v * np.pi * 160.0)) * 0.5 + 0.5
fb = fbm(S, S, 58, 6, 6, 6)
r = 0.42 + 0.14 * fb + 0.08 * weave
g = 0.38 + 0.12 * fb + 0.08 * weave
b = 0.33 + 0.10 * fb + 0.07 * weave
patch = (fbm(S, S, 59, 4, 3, 3) > 0.62).astype(np.float32)
r += patch * 0.08; g += patch * 0.07; b += patch * 0.06
tear = ridge(fbm(S, S, 60, 3, 8, 40)) ** 7.0
r -= tear * 0.22; g -= tear * 0.20; b -= tear * 0.18
save('fabric.bin', np.stack([r, g, b, np.ones((S, S))], -1))

# ============ 10. ЖИЛЫ КРЕМНИЯ silicon_veins ============
sv_w = fbm(S, S, 61, 6, 6, 6) + 0.3 * (fbm(S, S, 62, 5, 5, 5) - 0.5)
vr = ridge(sv_w) ** 5.0
r = 0.10 + 0.06 * fbm(S, S, 63, 6, 8, 8)
g = 0.11 + 0.06 * fbm(S, S, 64, 6, 8, 8)
b = 0.13 + 0.06 * fbm(S, S, 65, 6, 8, 8)
glow = np.clip(vr * 1.8 - 0.35, 0, 1)
r += glow * 0.65; g += glow * 0.85; b += glow * 0.70
save('silicon_veins.bin', np.stack([r, g, b, np.ones((S, S))], -1))

# ============ 11. РЖАВЧИНА rust ============
rw2 = fbm(S, S, 66, 6, 5, 5) + 0.4 * (fbm(S, S, 67, 5, 8, 8) - 0.5)
corr = np.clip((rw2 - 0.52) * 4.0, 0, 1)
r = 0.52 + 0.12 * hw
g = 0.53 + 0.12 * hw
b = 0.55 + 0.12 * hw
r += corr * 0.28; g -= corr * 0.10; b -= corr * 0.26
drip = (fbm(S, S, 68, 4, 3, 18) * (v ** 1.2)) * corr
r -= drip * 0.10; g -= drip * 0.14; b -= drip * 0.16
save('rust.bin', np.stack([r, g, b, np.ones((S, S))], -1))

print('MAIN_DONE')
