"""Validate the archived Routing 06 experiments on a compiled temporary copy."""

from collections import Counter
import itertools
import json
from pathlib import Path
import statistics
import sys


MOTIONS = (
    ("pb02", 2, 18, 55),
    ("mackie", 0, -20, 42),
    ("pb01", 1, 15, -25),
    ("drawmer", 3, -85, -15),
)
DIRECTIONS = ((1, 0), (0, 1), (-1, 0), (0, -1))


def enters(a, b, rect):
    left, top, right, bottom = rect
    x, y = a
    end_x, end_y = b
    if x == end_x:
        return left < x < right and max(min(y, end_y), top) < min(max(y, end_y), bottom)
    return top < y < bottom and max(min(x, end_x), left) < min(max(x, end_x), right)


def validate(rectangles, links, paths):
    counts = Counter()
    if len(paths) != len(links):
        counts["route_count"] = abs(len(paths) - len(links))
    for (_, first, last), path in zip(links, paths):
        if len(path) < 2:
            counts["missing"] += 1
            continue
        if tuple(path[0]) != tuple(first[:2]) or tuple(path[-1]) != tuple(last[:2]):
            counts["endpoints"] += 1
        for anchor, next_point in ((first, path[1]), (last, path[-2])):
            dx, dy = DIRECTIONS[anchor[2]]
            x, y = next_point[0] - anchor[0], next_point[1] - anchor[1]
            if x * dy != y * dx or x * dx + y * dy < 3:
                counts["stub"] += 1
        intrusion = False
        for a, b in itertools.pairwise(path):
            if a == b:
                counts["zero"] += 1
            elif a[0] != b[0] and a[1] != b[1]:
                counts["diagonal"] += 1
            elif any(enters(a, b, rect) for rect in rectangles):
                intrusion = True
        if intrusion:
            counts["intrusions"] += 1
    return dict(counts)


def validate_rust(root):
    results = {}
    for name, *_ in MOTIONS:
        frames = json.loads((root / f"{name}-rust.json").read_text())
        checks = [Counter() for _ in frames[0]["wirebay"]]
        for frame in frames:
            for check, variant in zip(checks, frame["wirebay"]):
                check.update(validate(frame["blocks"], frame["links"], variant["points"]))
        results[name] = [dict(check) for check in checks]
    return results


def validate_cpp(root):
    sys.path.insert(0, str(root / "spacing"))
    from experiment import M, route

    results = {}
    for name, mover, dx, dy in MOTIONS:
        previous = [[[] for _ in M.cables] for _ in range(3)]
        frames = []
        for i in range(13):
            modules, _, links = M.scene(mover, round(dx * i / 12), round(dy * i / 12))
            blocks = [rect for _, rect, _ in modules]
            routes = []
            for j, exe in enumerate(("baseline", "baseline", "spaced")):
                paths, elapsed = route(modules, links, previous[j], exe)
                if j != 0:
                    previous[j] = paths
                checks = validate(blocks, links, paths)
                routes.append({"points": paths, "ms": elapsed, "checks": checks})
            frames.append({"blocks": blocks, "links": links, "routes": routes})
        (root / f"{name}-checked.json").write_text(json.dumps(frames))
        results[name] = []
        for records in zip(*(frame["routes"] for frame in frames)):
            checks = Counter()
            for record in records:
                checks.update(record["checks"])
            results[name].append({
                "median_ms": round(statistics.median(r["ms"] for r in records), 2),
                "checks": dict(checks),
            })
    return results


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3) or (len(sys.argv) == 3 and sys.argv[2] != "--rust"):
        raise SystemExit("Usage: python3 tools/routing06_check.py <copie compilée> [--rust]")
    root = Path(sys.argv[1]).resolve()
    results = validate_rust(root) if len(sys.argv) == 3 else validate_cpp(root)
    print(json.dumps(results, indent=2))
