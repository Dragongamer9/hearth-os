#!/usr/bin/env python3
"""Hearth Forge's Anime finish: a model the AI made (a painted, sculpted 3D statue) turned into an anime character
that sits beside the character creator's in Hearth Engine's anime look.

    python3 forge_anime.py model.glb model-anime.glb [--faces 60000] [--colours 14] [--ink 2]

1. Its texture's empty space between the painted islands is filled from their edges, so nothing outside an island
   (the white and red specks along seams) is ever sampled.
2. Its colours are flattened: the painter paints light and shade into them, and the anime look shades by itself, so
   each part keeps one clean colour (similar colours found together, the paint's light and dark of one part merged).
3. Ink lines are drawn where one colour meets another (armour plates, trims, the cloak's edge), on the texture.
4. It's made lighter by edge collapse (meshoptimizer, MIT): only points removed, so its UVs stay exact and its seams
   stay closed.

Uses numpy, OpenCV, trimesh and meshoptimizer (all in Hunyuan3D 2's runtime, where Forge runs it).
"""
import argparse
import json
import sys

import cv2
import numpy as np


def coverage(uv, faces, size):
    """Which texels a triangle of the model uses (its UV islands), at the texture's size."""
    h, w = size
    pts = np.empty((len(faces), 3, 2), np.int32)
    pts[..., 0] = np.clip(np.round(uv[faces][..., 0] * (w - 1)), 0, w - 1)
    pts[..., 1] = np.clip(np.round((1.0 - uv[faces][..., 1]) * (h - 1)), 0, h - 1)
    mask = np.zeros((h, w), np.uint8)
    cv2.fillPoly(mask, list(pts), 255)
    # the islands' own edges, a texel out, so a filtered lookup at the edge stays inside the paint
    return cv2.dilate(mask, np.ones((3, 3), np.uint8))


def fill_outside(img, mask):
    """Empty space filled from the islands' edges (push-pull: averaged down to where there's paint, spread back up)."""
    levels = []
    cur, m = img.astype(np.float32), (mask > 0).astype(np.float32)
    while min(cur.shape[:2]) > 4:
        levels.append((cur, m))
        s = cv2.resize(cur * m[..., None], (cur.shape[1] // 2, cur.shape[0] // 2), interpolation=cv2.INTER_AREA)
        sm = cv2.resize(m, (m.shape[1] // 2, m.shape[0] // 2), interpolation=cv2.INTER_AREA)
        cur = s / np.maximum(sm[..., None], 1e-6)
        m = (sm > 0).astype(np.float32)
    for big, bm in reversed(levels):
        up = cv2.resize(cur, (big.shape[1], big.shape[0]), interpolation=cv2.INTER_LINEAR)
        cur = big * bm[..., None] + up * (1 - bm[..., None])
    return np.clip(cur, 0, 255).astype(np.uint8)


def flatten(img, mask, colours, seed=7):
    """Each part one clean colour: the painting smoothed, its colours grouped (lightness counts for less than hue, so
    a part's painted light and shade fall together), every texel given its group's colour; tiny specks join their
    neighbours. Returns the flat picture and the group of each texel."""
    smooth = img
    for _ in range(2):
        smooth = cv2.bilateralFilter(smooth, 9, 30, 7)
    lab = cv2.cvtColor(smooth, cv2.COLOR_RGB2LAB).astype(np.float32)
    weight = np.array([0.4, 2.0, 2.0], np.float32)
    inside = mask > 0
    pick = lab[inside]
    rng = np.random.default_rng(seed)
    sample = pick[rng.choice(len(pick), size=min(len(pick), 200_000), replace=False)] * weight
    crit = (cv2.TERM_CRITERIA_EPS + cv2.TERM_CRITERIA_MAX_ITER, 40, 0.5)
    cv2.setRNGSeed(seed)
    _, _, centres = cv2.kmeans(sample, colours, None, crit, 3, cv2.KMEANS_PP_CENTERS)
    # every texel to its nearest group, in chunks
    flat_lab = (lab * weight).reshape(-1, 3)
    labels = np.empty(len(flat_lab), np.int32)
    for i in range(0, len(flat_lab), 1 << 20):
        d = ((flat_lab[i:i + (1 << 20), None, :] - centres[None]) ** 2).sum(-1)
        labels[i:i + (1 << 20)] = d.argmin(1)
    labels = labels.reshape(lab.shape[:2]).astype(np.uint8)
    # specks join their neighbours (a mode filter, as a median of the group numbers sorted by lightness)
    order = np.argsort(centres[:, 0])
    rank = np.empty_like(order)
    rank[order] = np.arange(len(order))
    # (sizes grow with the texture: a 4K painting's specks are four times the texels of a 1K one's)
    k = max(5, int(max(img.shape[:2]) / 400) | 1)
    ranked = cv2.medianBlur(cv2.medianBlur(rank[labels].astype(np.uint8), k), k + 2)
    labels = order[ranked].astype(np.uint8)
    # a group's colour: its texels' median in the painting, lit tone (its brighter half), so shade isn't kept
    out = np.zeros_like(img)
    table = np.zeros((colours, 3), np.float32)
    for g in range(colours):
        sel = (labels == g) & inside
        if not sel.any():
            continue
        px = lab[sel]
        lit = px[px[:, 0] >= np.median(px[:, 0])]
        c = np.median(lit, axis=0)
        # anime colour: a little richer than the paint (its a and b pushed out from grey)
        c[1:] = 128 + (c[1:] - 128) * 1.2
        c = np.clip(c, 0, 255)
        out[labels == g] = cv2.cvtColor(np.uint8([[c]]), cv2.COLOR_LAB2RGB)[0, 0]
        table[g] = c
    return out, labels, table


def ink(img, labels, mask, width, table=None, tone=0.28, apart=22.0):
    """Ink where one colour meets a clearly different one (two shades of the same red get no line between them, so
    hair isn't striped), and not along an island's own edge, which is a seam, not a line."""
    if width <= 0:
        return img
    if table is None:
        far = np.ones((256, 256), bool)
    else:
        lab = table.copy()
        lab[:, 0] *= 100.0 / 255.0  # OpenCV's 8-bit L to 0..100, so the gap reads as a colour difference
        lab[:, 1:] -= 128.0
        far = np.zeros((256, 256), bool)
        n = len(table)
        far[:n, :n] = np.sqrt(((lab[:, None] - lab[None]) ** 2).sum(-1)) > apart
    edge = np.zeros(labels.shape, bool)
    edge[:, 1:] |= far[labels[:, 1:], labels[:, :-1]]
    edge[1:, :] |= far[labels[1:, :], labels[:-1, :]]
    inner = cv2.erode(mask, np.ones((2 * width + 3, 2 * width + 3), np.uint8)) > 0
    lines = cv2.dilate((edge & inner).astype(np.uint8), np.ones((width, width), np.uint8)) > 0
    out = img.copy()
    out[lines] = (out[lines].astype(np.float32) * tone).astype(np.uint8)
    return out


def lighter(vertices, faces, target):
    """About `target` triangles by edge collapse; only points removed, so UVs stay exact."""
    try:
        import meshoptimizer as mo
    except ImportError:  # the finish still works, just without making it lighter
        return faces
    if len(faces) <= target:
        return faces
    idx = faces.astype(np.uint32).reshape(-1)
    v = np.ascontiguousarray(vertices, np.float32)
    dst = np.zeros_like(idx)
    n = mo.simplify(dst, idx, v, target_index_count=target * 3, target_error=0.02)
    return dst[:n].astype(np.int64).reshape(-1, 3)


def drop_stand(m, log):
    """The flat slab the AI often stands a figure on (loose, thin, wide pieces at its feet) taken away. Pieces are
    found by which points their triangles share (a sparse graph: light even on a million triangles)."""
    from scipy.sparse import coo_matrix
    from scipy.sparse.csgraph import connected_components
    f = np.asarray(m.faces)
    v = np.asarray(m.vertices)
    n = len(v)
    a = np.concatenate([f[:, 0], f[:, 1]])
    b = np.concatenate([f[:, 1], f[:, 2]])
    count, comp = connected_components(coo_matrix((np.ones(len(a), np.uint8), (a, b)), shape=(n, n)), directed=False)
    if count < 2:
        return m
    lo, hi = v.min(0), v.max(0)
    height = hi[1] - lo[1]
    plo = np.full((count, 3), np.inf)
    phi = np.full((count, 3), -np.inf)
    np.minimum.at(plo, comp, v)
    np.maximum.at(phi, comp, v)
    thin = (phi[:, 1] - plo[:, 1]) < 0.04 * height
    at_feet = (plo[:, 1] - lo[1]) < 0.03 * height
    wide = np.maximum(phi[:, 0] - plo[:, 0], phi[:, 2] - plo[:, 2]) > 0.3 * height
    gone = thin & at_feet & wide
    if not gone.any():
        return m
    keep = ~gone[comp[f[:, 0]]]
    if not keep.any():
        return m
    log('the stand under it taken away')
    out = m.copy()
    out.update_faces(keep)
    out.remove_unreferenced_vertices()
    return out


def finish(src, dst, faces=60000, colours=20, width=2, log=print):
    import trimesh
    from PIL import Image
    scene = trimesh.load(src, force='scene')
    meshes = scene.dump()
    if len(meshes) != 1 or not hasattr(meshes[0].visual, 'uv') or meshes[0].visual.uv is None:
        raise SystemExit('the Anime finish needs one painted mesh (with its texture): this model has %d parts' % len(meshes))
    m = drop_stand(meshes[0], log)
    mat = m.visual.material
    tex = getattr(mat, 'baseColorTexture', None) or getattr(mat, 'image', None)
    if tex is None:
        raise SystemExit('the model has no painted texture to finish')
    img = np.asarray(tex.convert('RGB'))
    uv = np.asarray(m.visual.uv, np.float64)
    log('islands and seams')
    mask = coverage(uv, np.asarray(m.faces), img.shape[:2])
    img = fill_outside(img, mask)
    log('flat colours (%d)' % colours)
    flat, labels, table = flatten(img, mask, colours)
    flat = fill_outside(flat, mask)
    log('ink lines')
    flat = ink(flat, labels, mask, max(width, int(width * max(flat.shape[:2]) / 2048)), table)
    flat = fill_outside(flat, cv2.erode(mask, np.ones((3, 3), np.uint8)))
    log('lighter (%d → about %d triangles)' % (len(m.faces), faces))
    f = lighter(np.asarray(m.vertices), np.asarray(m.faces), faces)
    used = np.unique(f)
    remap = np.full(len(m.vertices), -1, np.int64)
    remap[used] = np.arange(len(used))
    out = trimesh.Trimesh(vertices=np.asarray(m.vertices)[used], faces=remap[f], process=False)
    out.visual = trimesh.visual.TextureVisuals(uv=uv[used], material=trimesh.visual.material.PBRMaterial(
        baseColorTexture=Image.fromarray(flat), metallicFactor=0.0, roughnessFactor=0.9, name='Anime'))
    out.export(dst)
    return {'triangles': int(len(f)), 'colours': colours, 'from': int(len(m.faces))}


def main(argv):
    p = argparse.ArgumentParser(description='Hearth Forge Anime finish')
    p.add_argument('src')
    p.add_argument('dst')
    p.add_argument('--faces', type=int, default=60000)
    p.add_argument('--colours', type=int, default=20)
    p.add_argument('--ink', type=int, default=2)
    a = p.parse_args(argv)
    print(json.dumps(finish(a.src, a.dst, a.faces, a.colours, a.ink, log=lambda s: print(s, file=sys.stderr))))


if __name__ == '__main__':
    main(sys.argv[1:])
