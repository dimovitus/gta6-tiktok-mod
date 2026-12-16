#!/usr/bin/env python3
"""Generate a crisp 128x128 8-bit RGBA PNG TikTok app icon using pure Python stdlib."""

import math
import pathlib
import struct
import zlib

SIZE = 128
SS = 4  # 4x4 supersampling


def clamp(v: float, lo: float = 0.0, hi: float = 1.0) -> float:
    return lo if v < lo else hi if v > hi else v


def smoothstep(edge0: float, edge1: float, x: float) -> float:
    t = clamp((x - edge0) / (edge1 - edge0))
    return t * t * (3.0 - 2.0 * t)


def sd_rounded_box(px: float, py: float, cx: float, cy: float, hx: float, hy: float, r: float) -> float:
    dx = abs(px - cx) - (hx - r)
    dy = abs(py - cy) - (hy - r)
    outside = math.hypot(max(dx, 0.0), max(dy, 0.0))
    inside = min(max(dx, dy), 0.0)
    return outside + inside - r


def sd_segment(px: float, py: float, ax: float, ay: float, bx: float, by: float) -> float:
    vx, vy = bx - ax, by - ay
    wx, wy = px - ax, py - ay
    c1 = vx * wx + vy * wy
    if c1 <= 0.0:
        return math.hypot(wx, wy)
    c2 = vx * vx + vy * vy
    if c2 <= c1:
        return math.hypot(px - bx, py - by)
    t = c1 / c2
    return math.hypot(px - (ax + t * vx), py - (ay + t * vy))


def sd_annular_arc(
    px: float,
    py: float,
    cx: float,
    cy: float,
    radius: float,
    half_thick: float,
    ang_start: float,
    ang_end: float,
) -> float:
    """Signed distance to an annular arc in standard atan2 radians (y down)."""
    dx = px - cx
    dy = py - cy
    ang = math.atan2(dy, dx)
    # Normalize angle relative to ang_start in [0, 2*pi)
    span = (ang_end - ang_start) % (2.0 * math.pi)
    rel = (ang - ang_start) % (2.0 * math.pi)
    if rel <= span:
        return abs(math.hypot(dx, dy) - radius) - half_thick
    ex1 = cx + radius * math.cos(ang_start)
    ey1 = cy + radius * math.sin(ang_start)
    ex2 = cx + radius * math.cos(ang_end)
    ey2 = cy + radius * math.sin(ang_end)
    return min(math.hypot(px - ex1, py - ey1), math.hypot(px - ex2, py - ey2)) - half_thick


def sd_tiktok_note(px: float, py: float) -> float:
    """Signed distance to a TikTok musical note centered around (64, 64) in 128x128 space."""
    stem_x = 67.0
    stem_half_w = 5.2
    stem_top = 24.5
    stem_bot = 77.5
    stem_cy = 0.5 * (stem_top + stem_bot)
    stem_hy = 0.5 * (stem_bot - stem_top)
    d_stem = sd_rounded_box(px, py, stem_x, stem_cy, stem_half_w, stem_hy, 1.0)

    # Bottom hook/bowl: 270-degree ring on the left of the stem (0=right joining stem -> 1.35*pi top-left)
    loop_cx = 52.5
    loop_cy = 77.5
    loop_r = 14.5
    loop_half_t = 5.2
    d_loop = sd_annular_arc(
        px,
        py,
        loop_cx,
        loop_cy,
        loop_r,
        loop_half_t,
        ang_start=0.0,
        ang_end=1.35 * math.pi,
    )

    # Top-right flag curving out from the top of the stem (clipped flat at stem_top)
    flag_r = 22.0
    flag_cx = stem_x - stem_half_w + flag_r
    flag_cy = stem_top
    d_flag = max(
        sd_annular_arc(
            px,
            py,
            flag_cx,
            flag_cy,
            flag_r,
            5.0,
            ang_start=0.49 * math.pi,
            ang_end=1.0 * math.pi,
        ),
        stem_top - py,
    )

    return min(d_stem, d_loop, d_flag)


def render() -> bytes:
    raw = bytearray()
    inv_ss2 = 1.0 / (SS * SS)

    for y in range(SIZE):
        raw.append(0)  # PNG filter type 0 (None)
        for x in range(SIZE):
            acc_r = 0.0
            acc_g = 0.0
            acc_b = 0.0
            acc_a = 0.0

            for sy in range(SS):
                py = y + (sy + 0.5) / SS
                for sx in range(SS):
                    px = x + (sx + 0.5) / SS

                    # Rounded squircle icon card
                    d_bg = sd_rounded_box(px, py, 63.5, 63.5, 58.0, 58.0, 24.0)
                    bg_alpha = 1.0 - smoothstep(-0.7, 0.7, d_bg)
                    if bg_alpha <= 0.0:
                        continue

                    # Base dark background (#0B0B10) with subtle inner rim highlight
                    r, g, b = 11.0, 11.0, 16.0
                    rim = smoothstep(-3.0, -1.0, d_bg) * (1.0 - smoothstep(-1.0, 0.5, d_bg))
                    r += rim * 26.0
                    g += rim * 26.0
                    b += rim * 34.0

                    # TikTok 3-layer RGB glitch note: Cyan (-4.2, -3.2), Red (+4.2, +3.2), White (0, 0)
                    d_cyan = sd_tiktok_note(px + 4.2, py + 3.2)
                    d_red = sd_tiktok_note(px - 4.2, py - 3.2)
                    d_white = sd_tiktok_note(px, py)

                    a_cyan = 1.0 - smoothstep(-0.7, 0.7, d_cyan)
                    a_red = 1.0 - smoothstep(-0.7, 0.7, d_red)
                    a_white = 1.0 - smoothstep(-0.7, 0.7, d_white)

                    # Blend Cyan (#25F4EE)
                    if a_cyan > 0.0:
                        r = r * (1.0 - a_cyan) + 37.0 * a_cyan
                        g = g * (1.0 - a_cyan) + 244.0 * a_cyan
                        b = b * (1.0 - a_cyan) + 238.0 * a_cyan

                    # Blend Red/Magenta (#FE2C55)
                    if a_red > 0.0:
                        r = r * (1.0 - a_red) + 254.0 * a_red
                        g = g * (1.0 - a_red) + 44.0 * a_red
                        b = b * (1.0 - a_red) + 85.0 * a_red

                    # Overlap of Cyan + Red or core note becomes crisp White (#FFFFFF)
                    core = max(a_white, a_cyan * a_red)
                    if core > 0.0:
                        r = r * (1.0 - core) + 255.0 * core
                        g = g * (1.0 - core) + 255.0 * core
                        b = b * (1.0 - core) + 255.0 * core

                    acc_r += r * bg_alpha
                    acc_g += g * bg_alpha
                    acc_b += b * bg_alpha
                    acc_a += bg_alpha

            a = acc_a * inv_ss2
            if a > 1e-6:
                out_r = int(round(clamp(acc_r / acc_a, 0.0, 255.0)))
                out_g = int(round(clamp(acc_g / acc_a, 0.0, 255.0)))
                out_b = int(round(clamp(acc_b / acc_a, 0.0, 255.0)))
                out_a = int(round(clamp(a * 255.0, 0.0, 255.0)))
            else:
                out_r = out_g = out_b = out_a = 0

            raw.extend((out_r, out_g, out_b, out_a))

    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    ihdr = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)
    idat = zlib.compress(bytes(raw), level=9)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", idat) + chunk(b"IEND", b"")


def main() -> None:
    root = pathlib.Path(__file__).resolve().parent.parent
    assets_icon = root / "assets" / "icon.png"
    assets_icon.parent.mkdir(parents=True, exist_ok=True)
    png_bytes = render()
    assets_icon.write_bytes(png_bytes)
    print(f"Wrote {assets_icon} ({len(png_bytes)} bytes)")


if __name__ == "__main__":
    main()
