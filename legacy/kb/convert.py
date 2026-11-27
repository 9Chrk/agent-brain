"""Conversion de fichiers en texte, sans LLM et sans dépendance externe (outils macOS)."""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import tempfile
from typing import Dict, List

TEXTUTIL_EXT = {".docx", ".doc", ".rtf", ".rtfd", ".odt", ".html", ".htm", ".webarchive", ".wordml"}
PLAIN_EXT = {".md", ".txt", ".csv", ".tex", ".json", ".py", ".js", ".ts", ".sh", ".gs", ".yaml", ".yml", ".eml"}

SWIFT_PDF = """
import Foundation
import PDFKit
let manifestPath = CommandLine.arguments[1]
let outDir = CommandLine.arguments[2]
let maxPages = Int(CommandLine.arguments[3]) ?? 400
if let data = try? Data(contentsOf: URL(fileURLWithPath: manifestPath)),
   let dict = try? JSONSerialization.jsonObject(with: data) as? [String: String] {
    for (idx, path) in dict {
        if let doc = PDFDocument(url: URL(fileURLWithPath: path)) {
            var out = ""
            for i in 0..<min(doc.pageCount, maxPages) {
                if let page = doc.page(at: i), let txt = page.string {
                    out += "\\n--- Page \\(i + 1) ---\\n" + txt
                }
            }
            try? out.write(to: URL(fileURLWithPath: outDir).appendingPathComponent("\\(idx).txt"), atomically: true, encoding: .utf8)
        }
    }
}
"""


def pdfs_to_text(paths: List[str], max_pages: int = 400) -> Dict[str, str]:
    """Extraction PDF par lot via PDFKit (un seul lancement de swift pour tous les fichiers)."""
    if not paths or not shutil.which("swift"):
        return {}
    out_dir = tempfile.mkdtemp(prefix="kb_pdf_")
    try:
        mapping = {str(i): p for i, p in enumerate(paths)}
        manifest = os.path.join(out_dir, "manifest.json")
        with open(manifest, "w", encoding="utf-8") as f:
            json.dump(mapping, f)
        subprocess.run(["swift", "-", manifest, out_dir, str(max_pages)], input=SWIFT_PDF, text=True,
                       capture_output=True, timeout=1800)
        res = {}
        for idx, p in mapping.items():
            t = os.path.join(out_dir, f"{idx}.txt")
            if os.path.exists(t):
                res[p] = open(t, encoding="utf-8", errors="ignore").read().strip()
        return res
    finally:
        shutil.rmtree(out_dir, ignore_errors=True)


def to_text(path: str) -> str:
    ext = os.path.splitext(path)[1].lower()
    if ext in PLAIN_EXT:
        return open(path, encoding="utf-8", errors="ignore").read()
    if ext == ".pdf":
        return pdfs_to_text([path]).get(path, "")
    if ext in TEXTUTIL_EXT and shutil.which("textutil"):
        r = subprocess.run(["textutil", "-convert", "txt", "-stdout", path], capture_output=True, text=True, timeout=120)
        return r.stdout
    return ""
