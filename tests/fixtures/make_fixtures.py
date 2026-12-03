#!/usr/bin/env python3
"""Writes the test fixtures. Run from this folder: python3 make_fixtures.py"""
import json, struct, zipfile, zlib

def png(w, h, rgb=(255, 0, 0)):
    raw = b"".join(b"\x00" + bytes(rgb) * w for _ in range(h))
    def chunk(t, d): return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))

A4 = [1240.1574803149608, 1753.9370078740158]

def stroke(pts, rgba, tool="pen", **extra):
    s = {"kind": "stroke", "tool": tool,
         "config": {"base_width": 3, "pressure_enabled": True, "pressure_min_factor": 0.35,
                    "direction_strength": 0, "rgba": rgba},
         "samples": pts}
    s.update(extra); return s

def write(path, manifest, extra_entries=()):
    with zipfile.ZipFile(path, "w") as z:
        for name, data, method in extra_entries:
            z.writestr(zipfile.ZipInfo(name), data, compress_type=method)
        z.writestr(zipfile.ZipInfo("manifest.json"), json.dumps(manifest), compress_type=zipfile.ZIP_DEFLATED)

basic_items = [
    stroke([[10, 10, 0.5], [20, 15, 0.6], [30, 30, 0.7]], [255, 0, 0, 255]),
    stroke([[100, 200, 0.5], [300, 220, 0.5]], [0, 0, 0, 255]),
    {"kind": "text", "pos": [100, 100], "width": 300, "text": "Hello", "rgba": [30, 30, 30, 255], "point_size": 13, "font_face": "sans"},
    {"kind": "shape", "shape": "rectangle", "start": [50, 400], "end": [250, 500],
     "stroke_rgba": [0, 120, 212, 255], "stroke_width": 3, "fill_rgba": None},
    {"kind": "image", "asset": "assets/image-000.png", "rect": [400, 400, 40, 60], "src_w": 2, "src_h": 3},
]
basic = {"format": "xnote", "version": 1, "writer": 67, "created": "2026-11-14T09:30:00Z", "dpi": 150,
         "has_pdf": False, "bookmarks": [],
         "pages": [{"width": A4[0], "height": A4[1], "pdf_page": None, "items": basic_items}]}
write("basic.xnote", basic, [("assets/image-000.png", png(2, 3), zipfile.ZIP_STORED)])

preserve = {"format": "xnote", "version": 1, "writer": 67, "dpi": 150, "has_pdf": False, "bookmarks": [{"page": 1, "label": "Two"}],
            "future_top_level": {"keep": [1, 2, 3]},
            "pages": [
                {"width": A4[0], "height": A4[1], "pdf_page": None, "items": [
                    stroke([[1, 2, 0.5], [3, 4, 0.5]], [0, 0, 0, 255], future_key="keep me"),
                    {"kind": "hologram", "beam": [1, 2, 3]}]},
                {"width": A4[0], "height": A4[1], "pdf_page": None, "items": [],
                 "style": {"pattern": "grid", "spacing": 48}}]}
flow = b'<?xml version="1.0" encoding="UTF-8"?>\n<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0"/>\n'
write("preserve.xnote", preserve, [("assets/unknown-thing.bin", b"\x00\x01\x02", zipfile.ZIP_STORED),
                                   ("flow.xml", flow, zipfile.ZIP_DEFLATED)])

notnote = dict(basic, format="something-else")
write("not-a-note.xnote", notnote)
print("fixtures written")
