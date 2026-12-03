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

# --- a note that annotates a PDF (pdf.xnote) ---
def pdf_bytes():
    """A two-page PDF built by hand: page 1 (300 x 400 pt) has a black square at PDF (50,250)-(150,350)
    (top-left area once y is flipped) and a line of Helvetica text; page 2 (300 x 400 pt) is red."""
    objs = []
    def add(s): objs.append(s); return len(objs)
    c1 = b"0 0 0 rg 50 250 100 100 re f BT /F1 24 Tf 60 100 Td (Hello PDF) Tj ET"
    c2 = b"1 0 0 rg 0 0 300 400 re f"
    font = add(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    s1 = add(b"<< /Length %d >>\nstream\n" % len(c1) + c1 + b"\nendstream")
    s2 = add(b"<< /Length %d >>\nstream\n" % len(c2) + c2 + b"\nendstream")
    pages_id = len(objs) + 3
    p1 = add(b"<< /Type /Page /Parent %d 0 R /MediaBox [0 0 300 400] /Contents %d 0 R /Resources << /Font << /F1 %d 0 R >> >> >>" % (pages_id, s1, font))
    p2 = add(b"<< /Type /Page /Parent %d 0 R /MediaBox [0 0 300 400] /Contents %d 0 R >>" % (pages_id, s2))
    assert add(b"<< /Type /Pages /Kids [%d 0 R %d 0 R] /Count 2 >>" % (p1, p2)) == pages_id
    cat = add(b"<< /Type /Catalog /Pages %d 0 R >>" % pages_id)
    out = bytearray(b"%PDF-1.4\n")
    offs = []
    for i, o in enumerate(objs, 1):
        offs.append(len(out))
        out += b"%d 0 obj\n" % i + o + b"\nendobj\n"
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objs) + 1)
    for o in offs:
        out += b"%010d 00000 n \n" % o
    out += b"trailer\n<< /Size %d /Root %d 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objs) + 1, cat, xref)
    return bytes(out)

PW, PH = 300 * 150 / 72, 400 * 150 / 72   # 625 x 833.33 content px
pdfnote = {"format": "xnote", "version": 1, "writer": 67, "dpi": 150, "has_pdf": True, "bookmarks": [],
           "margins": {"left": 0.1},
           "pages": [
               {"width": PW, "height": PH, "pdf_page": 0,
                "items": [stroke([[100, 100, 0.5], [300, 200, 0.5]], [0, 0, 255, 255])]},
               {"width": PW, "height": PH + 100, "pdf_page": 1, "pdf_turn": 1,
                "margins": {"right": 0.5, "left": 0}, "rooms": [{"at": 200, "size": 100}], "items": []},
               {"width": PW, "height": PH, "pdf_page": None, "items": []}]}
with open("source.pdf", "wb") as f:
    f.write(pdf_bytes())
write("pdf.xnote", pdfnote, [("assets/source.pdf", pdf_bytes(), zipfile.ZIP_STORED)])
print("pdf fixtures written")
