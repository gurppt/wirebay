#!/usr/bin/env python3
"""Reproduce the native fixture for the Lab 0.5.1 studio base."""

import argparse
import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "py_proto/wirebay_studio_presets/00_Studio_base.json"
FIXTURE = ROOT / "fixtures/wirebay-lab-base.wirebay.json"
PATCH_PREFIXES = {"RT": "rear-top-", "RB": "rear-bottom-",
                  "FT": "front-top-", "FB": "front-bottom-"}
ROLES = {"in": "Input", "out": "Output", "patch": "Passive"}
CONNECTORS = {"XLR-F": "XLRF", "XLR-M": "XLRM"}
PLUGS = {"TRS": ("Trs", "Inferred"), "TS": ("Ts", "Inferred"),
         "XLRF": ("XlrMale", "Inferred"), "XLRM": ("XlrFemale", "Inferred"),
         "RCA": ("Rca", "Unknown")}

# Three columns; each starts at y=0. IDs and membership come from the Lab.
RACK_COLUMNS = ((0,), (1, 2), (3, 4, 5))
RACK_COLORS = (2, 0, 1, 4, 9, 3)
MODULE_COLORS = {
    "pb1": 2, "pb2": 7, "pb3": 0, "umc": 2, "octo": 3,
    "drawmer": 0, "bss404": 4, "bss504": 4, "alesis": 8, "scv": 9,
    "pre": 5, "microverb": 2, "tl": 9, "tascam": 9,
    "fuzz": 5, "dist": 6, "delay": 4, "reverb": 2, "pedal": 3,
}


def library_key(module):
    alias = module["id"]
    explicit = {
        "pre": "PRE73",
        "microverb": "MICROVERB",
        "daw": "lab-daw-stems",
    }
    if alias in explicit:
        return explicit[alias]
    if module["kind"] == "speaker":
        return "generic-sink-monitor"
    if module["kind"] in {"pedal", "di", "source"}:
        return f"{module['kind']}-{alias}"
    return f"lab-{alias}"


def socket_id(module, port, permanent):
    alias = module["id"]
    key = port["id"]
    if module["kind"] == "patch":
        return PATCH_PREFIXES[key[:2]] + str(int(key[2:]))
    if alias == "xlrpanel":
        return f"{port['face']}-top-{int(key[1:])}"
    if port["face"] == "front" or (
        port["face"] == "both" and f"{alias}:{key}" not in permanent
    ):
        return f"front-{key}"
    return key


def instances_and_ports(studio, permanent):
    instances = []
    endpoints = {}
    connectors = {}
    for unit, module in enumerate(studio["modules"], 1):
        alias = module["id"]
        sockets = []
        local_ids = {}
        for port in module["ports"]:
            key = socket_id(module, port, permanent)
            connector = CONNECTORS.get(port["type"], port["type"])
            role = ROLES[port["direction"]]
            local_ids[port["id"]] = key
            address = f"{alias}:{port['id']}"
            endpoints[address] = {"unit": unit, "socket": key}
            connectors[address] = connector
            sockets.append(dict(id=key, label=port["label"], connector=connector,
                                role=role, group=role))

        relations = []
        kind = "Hardware"
        if module["kind"] == "patch":
            kind = {"Patchbay": {"pairs": 24}}
        elif alias == "xlrpanel":
            kind = {"Patchbay": {"pairs": 8, "wiring": "xlr_feedthrough"}}
        elif module["kind"] not in {"di", "panel"}:
            routes = [(a, b) for a, b in module["routes"]]
            if alias == "octo":
                assert studio["ad_da"] is True
                routes.extend(("ADIN", f"OUT{i:02}") for i in range(1, 9))
            for a, b in routes:
                # The Mackie main/phones outputs are Lab's shared buses.
                mix = alias in {"mackie", "mini"} and b in {"MAIN01", "MAIN02", "PHONES"}
                relations.append({
                    "from": local_ids[a], "to": local_ids[b],
                    "behavior": "Mix" if mix else "Through", "enabled": True,
                })

        if kind != "Hardware":
            # Native validation requires Rear Top, Rear Bottom, Front Top, Front Bottom.
            sockets.sort(key=lambda sock: (
                sock["id"].startswith("front-"), "-bottom-" in sock["id"],
                int(sock["id"].rsplit("-", 1)[1]),
            ))
        instances.append([unit, dict(alias=alias, name=module["name"], kind=kind,
                                     library_key=library_key(module),
                                     definition=dict(name=module["name"],
                                                     panel_units=module["u"],
                                                     sockets=sockets,
                                                     relations=relations))])
    return instances, endpoints, connectors


def rack_frames(studio, instances):
    modules = studio["modules"]
    racks = [[unit for unit, module in enumerate(modules, 1) if module["rack"] == rack]
             for rack in range(len(studio["racks"]))]
    frames = {}
    for column, rack_ids in enumerate(RACK_COLUMNS):
        x, y = column * 784, 0
        for rack in rack_ids:
            order = racks[rack]
            # Match the native shelf extents to leave clearance between racks.
            used, shelf_height, height = 0, 0, 48
            for unit in order:
                module = modules[unit - 1]
                span = module["width_slots"]
                if module["kind"] == "patch":
                    panel_height = 138
                elif module["id"] == "xlrpanel":
                    panel_height = 76
                else:
                    width = span * (720 + 12) / 12 - 12
                    columns = max(1, int((width - 16) // 48))
                    sockets = instances[unit - 1][1]["definition"]["sockets"]
                    front = sum(port["id"].startswith("front-") for port in sockets)
                    count = max(front, len(sockets) - front)
                    rows = max(1, (count + columns - 1) // columns)
                    panel_height = max(32 + 42 * rows, module["u"] * 42)
                if used + span > 12:
                    height += shelf_height + 12
                    used, shelf_height = 0, 0
                used += span
                shelf_height = max(shelf_height, panel_height)
            frames[rack + 1] = {
                "folded": False, "name": studio["racks"][rack],
                "members": order, "color": RACK_COLORS[rack], "locked": False,
                "rack": {"origin": [x, y], "order": order},
            }
            y += max(height + shelf_height, 100) + 40
    return sorted(frames.items())


def build():
    studio = json.loads(SOURCE.read_text(encoding="utf-8"))
    assert len(studio["modules"]) == 33 and len(studio["racks"]) == 6
    assert not studio["active"] and not studio["phantom"]
    permanent = {cable[key] for cable in studio["cables"] for key in ("a", "b")}
    assert len(studio["cables"]) == 125 and len(permanent) == 250
    instances, ends, connectors = instances_and_ports(studio, permanent)
    assert len(ends) == 489

    cables = []
    for number, cable in enumerate(studio["cables"], 1):
        assert cable["length"] == 1.0 and cable["slack"] == 45
        cord = dict(group="Lab — permanent", length_mm=None, origin="Demo",
                    color=None, insert_y=None)
        for side in ("a", "b"):
            address = cable[side]
            end = ends[address]
            assert not end["socket"].startswith("front-"), address
            cord[side] = end
            plug, evidence = PLUGS.get(connectors[address], ("Unknown", "Unknown"))
            cord[f"plug_{side}"] = {"plug": plug, "evidence": evidence}
        cables.append([number, cord])

    modes = []
    for address, mode in studio["modes"].items():
        end = ends[address]
        pair = int(end["socket"].removeprefix("rear-top-"))
        modes.append([[end["unit"], pair],
                      {"TH": "Thru", "HN": "HalfNormal", "N": "Normal"}[mode]])
    assert len(modes) == 72

    frames = rack_frames(studio, instances)
    positions = [([unit, {"position": frame["rack"]["origin"], "horizontal": True,
                          "color": MODULE_COLORS.get(studio["modules"][unit - 1]["id"], frame["color"])}])
                 for _, frame in frames for unit in frame["members"]]
    pairs = sorted({tuple(sorted((cable["a"]["unit"], cable["b"]["unit"]))) for _, cable in cables
                    if not cable["a"]["socket"].startswith("front-")
                    and not cable["b"]["socket"].startswith("front-")})
    return dict(schema_version=11, instances=instances, cables=cables,
                normal_modes=sorted(modes), labels=[], stock=[], last_instance=len(instances),
                last_patchbay=3, last_cable=len(cables), sources=[], tests=[],
                layout={"face": "Rear", "split": None, "frames": frames,
                        "rear": sorted(positions), "open_relations": [list(pair) for pair in pairs]})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compare without rewriting")
    args = parser.parse_args()
    data = (json.dumps(build(), ensure_ascii=False, indent=2) + "\n").encode("utf-8")
    if args.check:
        if FIXTURE.read_bytes() != data:
            parser.exit(1, f"{FIXTURE.relative_to(ROOT)} diffère de la conversion du Lab.\n")
    else:
        FIXTURE.write_bytes(data)


if __name__ == "__main__":
    main()
