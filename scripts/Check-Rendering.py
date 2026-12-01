"""One bounded diagnostic launch; no computer use or injected user input."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import time

root = Path(__file__).resolve().parent.parent
version = json.loads((root / "extension/manifest.json").read_text(encoding="utf-8"))["version"]
parser = argparse.ArgumentParser()
parser.add_argument("exe", nargs="?")
parser.add_argument("--theme", choices=["light", "dark"], default="light")
parser.add_argument("--language", choices=["en", "ru", "fr", "de", "es", "it"], default="en")
args = parser.parse_args()
exe = Path(args.exe).resolve() if args.exe else root / f"dist/WebsiteBlocker-v{version}.exe"
fixture = root / ".test-output/rendering-gate"
data = fixture / "data"
data.mkdir(parents=True, exist_ok=True)
report = fixture / "report.json"
(data / "state.json").write_text(json.dumps({
    "schema": 1, "revision": 0,
    "groups": [{"id": 1, "name": "Distractions", "enabled": True,
                "patterns": [{"domain": "example.com", "subdomains": True, "path_prefix": "/"}], "schedules": []}],
    "allowlist": [], "focus": None, "pause_until": 0, "next_break": 0, "startup_updates": False, "language": args.language, "theme": args.theme,
}), encoding="utf-8")
env = os.environ.copy()
env.pop("WEBSITEBLOCKER_CAPTURE", None)
env["WEBSITEBLOCKER_DATA_DIR"] = str(data)
env["WEBSITEBLOCKER_DIAGNOSTICS"] = str(report)
if report.exists():
    report.unlink()
progress = report.with_suffix(".progress.txt")
if progress.exists():
    progress.unlink()
try:
    started = time.monotonic()
    with subprocess.Popen([str(exe)], cwd=root, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as process:
        try:
            subprocess.run([sys.executable, str(root / "scripts/Check-Icons.py"), str(exe),
                            "--pid", str(process.pid), "--output", str(fixture / "icons")],
                           cwd=root, timeout=5, check=True)
            stdout, stderr = process.communicate(timeout=max(1, 22 - (time.monotonic() - started)))
            if process.returncode:
                raise subprocess.CalledProcessError(process.returncode, str(exe), stdout, stderr)
        finally:
            if process.poll() is None:
                process.terminate()
                process.communicate(timeout=3)
except subprocess.TimeoutExpired:
    progress = report.with_suffix(".progress.txt")
    if progress.exists():
        print(progress.read_text(encoding="utf-8"), flush=True)
    raise
result = json.loads(report.read_text(encoding="utf-8"))
assert "CPU" in result["backend"] and "GDI" in result["backend"]
assert result["loaded_graphics_modules"] == ["gdi32.dll"], result["loaded_graphics_modules"]
samples = {sample["state"]: sample for sample in result["samples"]}
assert all(sample["cpu_seconds"] >= 0 for sample in samples.values()), "Process CPU measurement unavailable"
assert samples["minimized_end"]["window_minimized"] is True
assert samples["restored_settled"]["window_minimized"] is False
assert samples["hidden_end"]["window_visible"] is False
assert samples["restored_settled"]["counters"]["presents"] > samples["minimized_end"]["counters"]["presents"], "Restore did not present the retained frame"
print("Finite arrival + connection transition:", samples["restored_settled"]["counters"]["layouts"], "layouts before returning to idle")
launch = samples["settled_start"]["counters"]
if launch.get("splash_frames"):
    assert launch["splash_cleared_ms"] is not None, "Splash did not clear before the settled sample"
    duration = launch["splash_cleared_ms"] - launch["splash_first_ms"]
    print(f"Launch splash: {duration:.1f} ms from first splash presentation to the main window; {launch['splash_frames']} splash frames")
for label, start, end in (
    ("Visible idle", "settled_start", "visible_idle_end"),
    ("Minimized", "visible_idle_end", "minimized_end"),
    ("Restored idle", "restored_settled", "restored_idle_end"),
    ("Hidden", "restored_idle_end", "hidden_end"),
):
    before, after = samples[start], samples[end]
    duration = after["elapsed_seconds"] - before["elapsed_seconds"]
    cpu = 100 * (after["cpu_seconds"] - before["cpu_seconds"]) / duration
    delta = {name: after["counters"][name] - before["counters"][name]
             for name in ("layouts", "rasters", "presents")}
    assert delta["layouts"] == 0 and delta["rasters"] == 0, (label, delta)
    blits = after["counters"]["cached_blits"] - before["counters"]["cached_blits"]
    assert delta["presents"] == blits, (label, delta, blits)
    ignored = after["counters"].get("diagnostic_input_ignored", 0) - before["counters"].get("diagnostic_input_ignored", 0)
    assert cpu < 5, (label, cpu)
    print(f"{label}: {duration:.2f}s; CPU {cpu:.3f}% of one core "
          f"({cpu / result['logical_cores']:.4f}% machine); {delta}; cached OS blits={blits}; ignored external input={ignored}")
print("Backend:", result["backend"])
print("Observed modules:", result["loaded_graphics_modules"])
print("The process exited. OS input, perceptual smoothness and GPU/compositor telemetry are separate checks.")
