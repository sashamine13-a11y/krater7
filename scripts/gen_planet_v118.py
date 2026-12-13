#!/usr/bin/env python3
# v1.18.0 часть 2: планета 4096×2048 (стрипами — экономия RAM), облака
# 2048×1024, hull_n + metal_n 2048². Всё float32, планета бесшовна по X.
import numpy as np

OUT = '/home/z/my-project/krater7/assets/textures/'

def vnoise(w, y0, h, fx, fy, seed, H, px=True):
    rng = np.random.default_rng(seed)
    grid = rng.random((fy, fx)).astype(np.float32)
    xs = (np.arange(w) * fx / w).astype(np.float32)
    ys = ((np.arange(h) + y0) * fy / H).astype(np.float32)
    x0 = np.floor(xs).astype(int) % fx
    x1 = (x0 + 1) % fx if px else np.minimum(x0 + 1, fx - 1)
    y0i = np.floor(ys).astype(int).clip(0, fy - 1)
    y1i = np.minimum(y0i + 1, fy - 1)
    sx = xs - np.floor(xs); sx = (sx * sx * (3 - 2 * sx)).astype(np.float32)
    sy = ys - np.floor(ys); sy = (sy * sy * (3 - 2 * sy)).astype(np.float32)
    a = grid[np.ix_(y0i, x0)]; b = grid[np.ix_(y0i, x1)]
    c = grid[np.ix_(y1i, x0)]; d = grid[np.ix_(y1i, x1)]
    return ((a*(1-sx)+b*sx)*(1-sy)[:,None] + (c*(1-sx)+d*sx)*sy[:,None]).astype(np.float32)

def fbm(w, y0, h, seed, octs, fx, fy, H, px=True):
    acc = np.zeros((h, w), np.float32); amp = np.float32(1.0); tot = 0.0
    for o in range(octs):
        acc += vnoise(w, y0, h, fx << o, max(2, fy << o), seed + o * 977, H, px) * amp
        tot += float(amp); amp *= np.float32(0.52)
    return (acc / np.float32(tot)).astype(np.float32)

def save(name, arr):
    (np.clip(arr, 0, 1) * 255).astype(np.uint8).tofile(OUT + name)
    print(name, 'OK', arr.shape[1], 'x', arr.shape[0])

# ---------- планета 4096×2048 стрипами по 384 строк ----------
W, H, STRIP = 4096, 2048, 384
r = np.zeros((H, W), np.float32); g = np.zeros((H, W), np.float32); b = np.zeros((H, W), np.float32)
lat = ((np.arange(H) / (H - 1) - 0.5) * 2.0).astype(np.float32)
w1 = fbm(W, 0, H, 11, 5, 5, 3, H) - np.float32(0.5)
w2 = fbm(W, 0, H, 12, 5, 5, 3, H) - np.float32(0.5)
for y0 in range(0, H, STRIP):
    h = min(STRIP, H - y0)
    base = fbm(W, y0, h, 13, 8, 6, 4, H)
    land = base + np.float32(0.24) * w1[y0:y0+h] + np.float32(0.18) * w2[y0:y0+h]
    lo, hi = float(land.min()), float(land.max())
    land = ((land - lo) / max(hi - lo, 1e-6)).astype(np.float32)
    region = fbm(W, y0, h, 14, 6, 7, 4, H) + np.float32(0.3) * w2[y0:y0+h]
    lat_s = lat[y0:y0+h, None]
    bands = 0.5 + 0.5 * np.sin(lat_s * 16.0 + region * 6.0) * 0.35
    rr = np.zeros((h, W), np.float32); gg = np.zeros((h, W), np.float32); bb = np.zeros((h, W), np.float32)
    low = land < 0.42; mid = (land >= 0.42) & (land < 0.62); high = land >= 0.62
    rr[low] = 0.34 + region[low]*0.10; gg[low] = 0.28 + region[low]*0.08; bb[low] = 0.25 + region[low]*0.06
    rr[mid] = 0.62 + region[mid]*0.14; gg[mid] = 0.42 + region[mid]*0.11; bb[mid] = 0.30 + region[mid]*0.09
    rr[high] = 0.82 + region[high]*0.10; gg[high] = 0.68 + region[high]*0.09; bb[high] = 0.55 + region[high]*0.08
    m = (0.85 + bands*0.30).astype(np.float32)
    rr *= m; gg *= m; bb *= m
    fine = (fbm(W, y0, h, 18, 4, 48, 24, H) - np.float32(0.5)) * np.float32(0.10)
    rr += fine; gg += fine * 0.95; bb += fine * 0.9
    r[y0:y0+h] = rr; g[y0:y0+h] = gg; b[y0:y0+h] = bb
    del base, land, region, bands, rr, gg, bb, fine
# кратеры стрипами
yy2, xx2 = np.mgrid[0:STRIP, 0:W].astype(np.float32)
rng = np.random.default_rng(0x17A)
craters = []
for k in range(140):
    craters.append((rng.uniform(30, H-30), rng.uniform(0, W), rng.uniform(5, 70), rng.uniform(0.25, 0.6), rng.random()))
for y0 in range(0, H, STRIP):
    h = min(STRIP, H - y0)
    xx_s = xx2[:h]; yy_s = yy2[:h]
    rr = r[y0:y0+h]; gg = g[y0:y0+h]; bb = b[y0:y0+h]
    for (cy3, cx3, cr3, rimamp, roll) in craters:
        dx3 = xx_s - cx3; dx3 = np.minimum(np.abs(dx3), W - np.abs(dx3))
        dy3 = yy_s - (cy3 - y0)
        d3 = np.sqrt(dx3*dx3 + dy3*dy3) / cr3
        if d3.min() > 4.5:
            continue
        inside = d3 < 1.0
        shade = np.clip(1.0 - d3, 0, 1)
        rr -= np.where(inside, shade*np.float32(0.16), 0)
        gg -= np.where(inside, shade*np.float32(0.14), 0)
        bb -= np.where(inside, shade*np.float32(0.12), 0)
        rim = (np.exp(-((d3 - 1.0)**2) / np.float32(0.012)) * rimamp).astype(np.float32)
        rr += rim; gg += rim*0.9; bb += rim*0.8
        if cr3 > 20 and roll < 0.6:
            for ray in range(int(rng.integers(3, 7))):
                ra = rng.uniform(0, 2*np.pi)
                for t3 in np.linspace(1.1, rng.uniform(2.2, 4.0), 40):
                    px3 = int((cx3 + np.cos(ra)*cr3*t3) % W)
                    py3 = int(cy3 + np.sin(ra)*cr3*t3)
                    if y0 <= py3 < y0 + h:
                        fall = np.float32((1 - (t3-1.1)/3.0) * 0.10)
                        rr[py3-y0, px3] += fall; gg[py3-y0, px3] += fall*0.9; bb[py3-y0, px3] += fall*0.8
    r[y0:y0+h] = rr; g[y0:y0+h] = gg; b[y0:y0+h] = bb
# шапки стрипами
for y0 in range(0, H, STRIP):
    h = min(STRIP, H - y0)
    lat_s = lat[y0:y0+h, None]
    en = fbm(W, y0, h, 15, 5, 10, 6, H)
    es = fbm(W, y0, h, 16, 5, 10, 6, H)
    edge_n = 0.80 + (en - 0.5) * 0.10
    edge_s = 0.88 + (es - 0.5) * 0.08
    cap = np.maximum(np.clip((lat_s - edge_n) / 0.06, 0, 1), np.clip((-lat_s - edge_s) / 0.05, 0, 1)).astype(np.float32)
    ice = (0.93 + 0.07 * vnoise(W, y0, h, 400, 200, 17, H)).astype(np.float32)
    r[y0:y0+h] = r[y0:y0+h]*(1-cap) + ice*cap*0.97
    g[y0:y0+h] = g[y0:y0+h]*(1-cap) + ice*cap*0.97
    b[y0:y0+h] = b[y0:y0+h]*(1-cap) + ice*cap*1.0
save('planet.bin', np.stack([r, g, b, np.ones((H, W), np.float32)], -1))
del r, g, b

# ---------- облака 2048×1024 ----------
cw, ch = 2048, 1024
cloud = fbm(cw, 0, ch, 21, 6, 6, 4, ch)
streak = fbm(cw, 0, ch, 22, 5, 10, 8, ch)
lat_c = ((np.arange(ch) / (ch - 1) - 0.5) * 2.0).astype(np.float32)
band = 0.5 + 0.5*np.sin(((np.arange(ch)/(ch-1) - 0.5)*2*np.pi*2.0)[:, None].astype(np.float32) + streak*np.float32(6.0))
alpha = np.clip((cloud*0.6 + streak*0.4 - 0.48) * 2.6, 0, 1)
alpha *= band * 0.9
alpha[lat_c > 0.86, :] *= 0.2; alpha[lat_c < -0.86, :] *= 0.2
save('planet_clouds.bin', np.stack([np.ones((ch,cw), np.float32), np.ones((ch,cw), np.float32), np.ones((ch,cw), np.float32), np.clip(alpha*0.85, 0, 1)], -1))

# ---------- hull_n 2048²: рельеф швов/клёпки ----------
S = 2048
u = (np.arange(S, dtype=np.float32)[None, :] / S)
v = ((np.arange(S, dtype=np.float32)[:, None]) / S)
gx2 = (u * 8) % 1.0; gy2 = (v * 8) % 1.0
border = np.minimum(np.minimum(gx2, 1-gx2), np.minimum(gy2, 1-gy2))
seam = (border < 0.045).astype(np.float32)
riv = (((gx2 < 0.10) | (gx2 > 0.90)) & ((gy2 < 0.10) | (gy2 > 0.90))).astype(np.float32)
hh = 0.5 + seam * 0.4 + riv * 0.5 + (fbm(S, 0, S, 45, 6, 9, 9, S) - 0.5) * 0.2
gy, gxx = np.gradient(hh)
n = np.stack([-gxx*2.2, -gy*2.2, np.ones_like(gxx)], -1).astype(np.float32)
n /= np.linalg.norm(n, axis=-1, keepdims=True)
rgba = np.concatenate([(n*0.5+0.5), np.ones((S,S,1), np.float32)], -1)
save('hull_n.bin', rgba)

# ---------- metal_n 2048²: матовый металл ----------
mn = fbm(S, 0, S, 75, 7, 12, 4, S)
gy, gxx = np.gradient(mn)
n = np.stack([-gxx*1.2, -gy*1.2, np.ones_like(gxx)], -1).astype(np.float32)
n /= np.linalg.norm(n, axis=-1, keepdims=True)
rgba = np.concatenate([(n*0.5+0.5), np.ones((S,S,1), np.float32)], -1)
save('metal_n.bin', rgba)
print('PLANET_DONE')
