#!/usr/bin/env python3
"""End-to-end oracle: compare SCADCraft against the installed OpenSCAD.

For every corpus case the same source file is rendered twice:

* 3D cases -> STL -> compare volume, surface area, bounding box, centroid and
  triangle count. Triangle count is reported, not required to match byte for
  byte (triangulation of coplanar faces may differ); all geometric metrics are
  required to agree within tight tolerances.
* 2D cases -> SVG -> compare filled area (even-odd with holes), total contour
  perimeter, contour count and bounds.
* echo cases -> compare the emitted `ECHO:` lines exactly.

Usage:
    python3 scripts/oracle.py
    python3 scripts/oracle.py --only 19_ --verbose
    python3 scripts/oracle.py --scadcraft target/release/scadcraft
"""

from __future__ import annotations

import argparse
import math
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CORPUS = ROOT / "tests" / "corpus"

# Tolerances (geometry metrics, not bytes):
VOLUME_REL = 3.0e-3      # 0.3 % relative
VOLUME_ABS = 0.03        # or 0.03 cubic units for tiny solids
AREA_REL = 8.0e-3        # 0.8 % relative
BBOX_ABS = 0.03          # 0.03 model units
CENTROID_ABS = 0.05      # 0.05 model units
SVG_AREA_REL = 2.5e-3
SVG_PERIM_REL = 4.0e-3
SVG_BBOX_ABS = 0.03


# ---------------------------------------------------------------------------
# STL and mesh metrics
# ---------------------------------------------------------------------------

def parse_stl(path: Path) -> list[tuple[tuple[float, float, float], ...]]:
    data = path.read_bytes()
    if len(data) >= 84:
        (count,) = struct.unpack_from("<I", data, 80)
        if 84 + 50 * count == len(data):
            tris = []
            for i in range(count):
                vals = struct.unpack_from("<12f", data, 84 + 50 * i)
                tris.append((vals[3:6], vals[6:9], vals[9:12]))
            return tris
    text = data.decode("utf-8", errors="replace")
    nums = re.findall(
        r"vertex\s+([-+]?\d*\.?\d+(?:[eE][-+]?\d+)?)\s+([-+]?\d*\.?\d+(?:[eE][-+]?\d+)?)\s+([-+]?\d*\.?\d+(?:[eE][-+]?\d+)?)",
        text,
    )
    pts = [tuple(float(x) for x in m) for m in nums]
    if len(pts) % 3 != 0:
        raise ValueError(f"ASCII STL has {len(pts)} vertices (not a multiple of 3)")
    return [(pts[i], pts[i + 1], pts[i + 2]) for i in range(0, len(pts), 3)]


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def cross(a, b):
    return (
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    )


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def norm(a):
    return math.sqrt(dot(a, a))


@dataclass
class MeshStats:
    triangles: int
    volume: float
    area: float
    bbox: tuple[tuple[float, float, float], tuple[float, float, float]]
    centroid: tuple[float, float, float]
    degenerate: int


def mesh_metrics(tris) -> MeshStats:
    if not tris:
        raise ValueError("mesh has no triangles")
    lo = [math.inf] * 3
    hi = [-math.inf] * 3
    signed = 0.0
    moment = [0.0, 0.0, 0.0]
    area = 0.0
    degenerate = 0
    for a, b, c in tris:
        for p in (a, b, c):
            for k in range(3):
                lo[k] = min(lo[k], p[k])
                hi[k] = max(hi[k], p[k])
        vol6 = dot(a, cross(b, c))
        signed += vol6
        for k in range(3):
            moment[k] += (a[k] + b[k] + c[k]) * vol6 / 24.0
        ar = 0.5 * norm(cross(sub(b, a), sub(c, a)))
        area += ar
        if ar < 1e-12:
            degenerate += 1
    volume = signed / 6.0
    if abs(volume) > 1e-12:
        centroid = tuple(m / volume for m in moment)
    else:
        pts = [p for t in tris for p in t]
        centroid = tuple(sum(p[k] for p in pts) / len(pts) for k in range(3))
    return MeshStats(
        triangles=len(tris),
        volume=abs(volume),
        area=area,
        bbox=(tuple(lo), tuple(hi)),
        centroid=centroid,
        degenerate=degenerate,
    )


# ---------------------------------------------------------------------------
# SVG / 2D metrics
# ---------------------------------------------------------------------------

def signed_area(poly):
    s = 0.0
    n = len(poly)
    for i in range(n):
        x1, y1 = poly[i]
        x2, y2 = poly[(i + 1) % n]
        s += x1 * y2 - x2 * y1
    return s * 0.5


def point_in_poly(pt, poly):
    x, y = pt
    inside = False
    n = len(poly)
    j = n - 1
    for i in range(n):
        xi, yi = poly[i]
        xj, yj = poly[j]
        if ((yi > y) != (yj > y)) and (x < (xj - xi) * (y - yi) / (yj - yi) + xi):
            inside = not inside
        j = i
    return inside


def parse_svg_paths(path: Path):
    text = path.read_text(encoding="utf-8", errors="replace")
    contours = []
    for d in re.findall(r'\bd="([^"]*)"', text, flags=re.S):
        tokens = re.findall(r"[MmLlHhVvZz]|[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?", d)
        i = 0
        cur = None
        start = None
        pts = []
        cmd = None
        while i < len(tokens):
            tok = tokens[i]
            if re.match(r"[A-Za-z]", tok):
                cmd = tok
                i += 1
                if cmd in "Zz":
                    if pts:
                        contours.append(pts)
                    pts = []
                    cur = start
                    continue
            if cmd not in ("M", "m", "L", "l", "H", "h", "V", "v"):
                raise ValueError(f"unsupported SVG path command {cmd!r}")
            if cmd in ("H", "h", "V", "v"):
                v = float(tokens[i])
                i += 1
                if cmd == "H":
                    cur = (v, cur[1])
                elif cmd == "h":
                    cur = (cur[0] + v, cur[1])
                elif cmd == "V":
                    cur = (cur[0], v)
                else:
                    cur = (cur[0], cur[1] + v)
                pts.append(cur)
                continue
            x = float(tokens[i]); y = float(tokens[i + 1]); i += 2
            if cmd in ("m", "l"):
                if cur is None:
                    cur = (x, y)
                else:
                    cur = (cur[0] + x, cur[1] + y)
            else:
                cur = (x, y)
            if cmd in ("M",):
                if pts:
                    contours.append(pts)
                    pts = []
                start = cur
                pts.append(cur)
                cmd = "L"
            elif cmd in ("m",):
                if pts:
                    contours.append(pts)
                    pts = []
                start = cur
                pts.append(cur)
                cmd = "l"
            else:
                pts.append(cur)
        if pts:
            contours.append(pts)
    cleaned = []
    for c in contours:
        if len(c) > 1 and c[0] == c[-1]:
            c = c[:-1]
        if len(c) >= 3:
            cleaned.append(c)
    return cleaned


def svg_metrics(path: Path):
    contours = parse_svg_paths(path)
    if not contours:
        raise ValueError("SVG contains no closed contours")
    areas = [abs(signed_area(c)) for c in contours]
    filled = 0.0
    perimeter = 0.0
    for i, c in enumerate(contours):
        depth = 0
        rep = c[0]
        for j, other in enumerate(contours):
            if i == j:
                continue
            if areas[j] > areas[i] + 1e-9 and point_in_poly(rep, other):
                depth += 1
        filled += areas[i] if depth % 2 == 0 else -areas[i]
        for k in range(len(c)):
            x1, y1 = c[k]
            x2, y2 = c[(k + 1) % len(c)]
            perimeter += math.hypot(x2 - x1, y2 - y1)
    xs = [p[0] for c in contours for p in c]
    ys = [p[1] for c in contours for p in c]
    return {
        "contours": len(contours),
        "area": filled,
        "perimeter": perimeter,
        "bbox": ((min(xs), min(ys)), (max(xs), max(ys))),
    }


# ---------------------------------------------------------------------------
# Runner
# ---------------------------------------------------------------------------

def run(cmd, cwd=None, timeout=180):
    try:
        return subprocess.run(
            cmd, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=timeout
        )
    except subprocess.TimeoutExpired as e:
        return subprocess.CompletedProcess(cmd, 124, e.stdout or "", (e.stderr or "") + "\nTIMEOUT")


def rel_err(a, b):
    return abs(a - b) / max(abs(b), 1e-12)


def compare_3d(openscad: str, scadcraft: str, src: Path, tmp: Path, verbose: bool):
    oc_stl = tmp / "oc.stl"
    our_stl = tmp / "our.stl"
    r_oc = run([openscad, "-o", str(oc_stl), str(src)], cwd=str(src.parent))
    if r_oc.returncode != 0 or not oc_stl.exists():
        raise AssertionError(f"OpenSCAD failed ({r_oc.returncode}): {r_oc.stderr.strip()[:400]}")
    r_our = run([scadcraft, "-q", "-o", str(our_stl), str(src)], cwd=str(src.parent))
    if r_our.returncode != 0 or not our_stl.exists():
        raise AssertionError(f"SCADCraft failed ({r_our.returncode}): {r_our.stderr.strip()[:400]}")
    a = mesh_metrics(parse_stl(oc_stl))
    b = mesh_metrics(parse_stl(our_stl))
    errs = []
    dv = abs(a.volume - b.volume)
    if dv > max(VOLUME_ABS, VOLUME_REL * abs(a.volume)):
        errs.append(f"volume {b.volume:.4f} vs {a.volume:.4f} (Δ={dv:.4f}, {100*dv/max(a.volume,1e-12):.2f}%)")
    da = rel_err(b.area, a.area)
    if da > AREA_REL:
        errs.append(f"area {b.area:.4f} vs {a.area:.4f} ({100*da:.2f}%)")
    for k, name in enumerate("xyz"):
        d0 = abs(a.bbox[0][k] - b.bbox[0][k])
        d1 = abs(a.bbox[1][k] - b.bbox[1][k])
        if max(d0, d1) > BBOX_ABS:
            errs.append(f"bbox {name}: ours [{b.bbox[0][k]:.4f},{b.bbox[1][k]:.4f}] vs [{a.bbox[0][k]:.4f},{a.bbox[1][k]:.4f}]")
        dc = abs(a.centroid[k] - b.centroid[k])
        if dc > CENTROID_ABS:
            errs.append(f"centroid {name}: ours {b.centroid[k]:.4f} vs {a.centroid[k]:.4f}")
    if errs:
        raise AssertionError("; ".join(errs))
    return (
        f"vol={a.volume:.3f} Δvol={100*dv/max(a.volume,1e-12):.3f}% tris={b.triangles}/{a.triangles}"
        + (" (tri counts differ, metrics match)" if a.triangles != b.triangles else "")
    )


def compare_2d(openscad: str, scadcraft: str, src: Path, tmp: Path, verbose: bool):
    oc_svg = tmp / "oc.svg"
    our_svg = tmp / "our.svg"
    r_oc = run([openscad, "-o", str(oc_svg), str(src)], cwd=str(src.parent))
    if r_oc.returncode != 0 or not oc_svg.exists():
        raise AssertionError(f"OpenSCAD failed ({r_oc.returncode}): {r_oc.stderr.strip()[:400]}")
    r_our = run([scadcraft, "-q", "-o", str(our_svg), str(src)], cwd=str(src.parent))
    if r_our.returncode != 0 or not our_svg.exists():
        raise AssertionError(f"SCADCraft failed ({r_our.returncode}): {r_our.stderr.strip()[:400]}")
    a = svg_metrics(oc_svg)
    b = svg_metrics(our_svg)
    errs = []
    if a["contours"] != b["contours"]:
        errs.append(f"contours {b['contours']} vs {a['contours']}")
    darea = abs(a["area"] - b["area"])
    if darea > max(0.02, SVG_AREA_REL * abs(a["area"])):
        errs.append(f"filled area {b['area']:.4f} vs {a['area']:.4f} ({100*darea/max(a['area'],1e-12):.2f}%)")
    dper = rel_err(b["perimeter"], a["perimeter"])
    if dper > SVG_PERIM_REL:
        errs.append(f"perimeter {b['perimeter']:.4f} vs {a['perimeter']:.4f} ({100*dper:.2f}%)")
    for k, name in enumerate("xy"):
        for edge in (0, 1):
            d = abs(a["bbox"][edge][k] - b["bbox"][edge][k])
            if d > SVG_BBOX_ABS:
                errs.append(f"bbox {name}[{edge}] ours {b['bbox'][edge][k]:.4f} vs {a['bbox'][edge][k]:.4f}")
    if errs:
        raise AssertionError("; ".join(errs))
    return f"area={a['area']:.3f} Δarea={100*darea/max(a['area'],1e-12):.3f}% contours={b['contours']}"


def compare_echo(openscad: str, scadcraft: str, src: Path, tmp: Path, verbose: bool):
    oc_echo = tmp / "oc.echo"
    r_oc = run([openscad, "-o", str(oc_echo), str(src)], cwd=str(src.parent))
    if r_oc.returncode != 0:
        raise AssertionError(f"OpenSCAD failed ({r_oc.returncode}): {r_oc.stderr.strip()[:400]}")
    expected = [l for l in oc_echo.read_text(encoding="utf-8", errors="replace").splitlines() if l.startswith("ECHO:")]
    r_our = run([scadcraft, "--check", str(src)], cwd=str(src.parent))
    if r_our.returncode != 0:
        raise AssertionError(f"SCADCraft failed ({r_our.returncode}): {r_our.stderr.strip()[:400]}")
    got = [l for l in r_our.stdout.splitlines() if l.startswith("ECHO:")]
    if expected != got:
        errs = []
        for i in range(max(len(expected), len(got))):
            e = expected[i] if i < len(expected) else "<missing>"
            g = got[i] if i < len(got) else "<missing>"
            if e != g:
                errs.append(f"line {i+1}: ours {g!r} vs OpenSCAD {e!r}")
        raise AssertionError("; ".join(errs[:4]))
    return f"{len(got)} ECHO lines identical"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--openscad", default=shutil.which("openscad") or "openscad")
    ap.add_argument("--scadcraft", default=None)
    ap.add_argument("--only", default="", help="only cases whose relative path contains this text")
    ap.add_argument("--kind", choices=["3d", "2d", "echo", "all"], default="all")
    ap.add_argument("--verbose", "-v", action="store_true")
    args = ap.parse_args()

    scadcraft = args.scadcraft
    if not scadcraft:
        for candidate in ("target/release/scadcraft", "target/debug/scadcraft"):
            if (ROOT / candidate).exists():
                scadcraft = str(ROOT / candidate)
                break
    if not scadcraft or not Path(scadcraft).exists():
        print("error: SCADCraft binary not found; build it with `cargo build --release -p scadcraft-cli`", file=sys.stderr)
        return 2
    if not shutil.which(args.openscad) and not Path(args.openscad).exists():
        print(f"error: OpenSCAD binary not found: {args.openscad}", file=sys.stderr)
        return 2

    kinds = ["3d", "2d", "echo"] if args.kind == "all" else [args.kind]
    compare = {"3d": compare_3d, "2d": compare_2d, "echo": compare_echo}

    passed = 0
    failed = 0
    t0 = time.time()
    failures = []
    for kind in kinds:
        files = sorted((CORPUS / kind).glob("*.scad"))
        if not files:
            continue
        print(f"\n== {kind.upper()} ==")
        for src in files:
            rel = f"{kind}/{src.name}"
            if args.only and args.only not in rel:
                continue
            with tempfile.TemporaryDirectory(prefix="scadcraft-oracle-") as td:
                try:
                    detail = compare[kind](args.openscad, scadcraft, src, Path(td), args.verbose)
                    passed += 1
                    if args.verbose:
                        print(f"  PASS  {rel}  ({detail})")
                    else:
                        print(f"  PASS  {rel}")
                except Exception as e:  # noqa: BLE001 - report every corpus failure
                    failed += 1
                    failures.append((rel, str(e)))
                    print(f"  FAIL  {rel}  {e}")

    dt = time.time() - t0
    print(f"\n{passed} passed, {failed} failed in {dt:.1f}s")
    if failures:
        print("\nFailures:")
        for rel, err in failures:
            print(f"  - {rel}: {err}")
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
