"""Delegate icon & TV banner generation to the unified HKM brand generator."""
import runpy
from pathlib import Path

if __name__ == "__main__":
    target = Path(__file__).resolve().parent.parent.parent / "scripts" / "make_hkm_icon.py"
    runpy.run_path(str(target), run_name="__main__")
