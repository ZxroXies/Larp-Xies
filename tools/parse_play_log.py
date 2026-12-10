import os, re, statistics, collections

p = os.path.join(os.environ["LOCALAPPDATA"], "larp", "nuxi-test", "logs", "play.log")
lines = open(p, encoding="utf-8", errors="replace").read().splitlines()
print("lines", len(lines), "bytes", os.path.getsize(p))

# strip ANSI
ansi = re.compile(r"\x1b\[[0-9;]*m")
lines = [ansi.sub("", l) for l in lines]

med_re = re.compile(r"times between presents over (\d+) frames: shortest ([\d.]+) ms, median ([\d.]+), 95th percentile ([\d.]+), 99th ([\d.]+), longest ([\d.]+)")
fps_re = re.compile(r"(\d+(?:\.\d+)?) fps, (\d+(?:\.\d+)?) ms/frame")
ts_re = re.compile(r"^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)")

rows = []
cur = None
for l in lines:
    m = med_re.search(l)
    if m:
        cur = dict(frames=int(m.group(1)), shortest=float(m.group(2)), median=float(m.group(3)),
                   p95=float(m.group(4)), p99=float(m.group(5)), longest=float(m.group(6)), ts=l[:19])
    m = fps_re.search(l)
    if m and cur:
        cur["fps"] = float(m.group(1)); cur["ms"] = float(m.group(2)); rows.append(cur); cur = None
print("present windows", len(rows))

def report(sel, name):
    if not sel:
        print(name, "none"); return
    fr = [r["frames"] for r in sel]; fps = [r["fps"] for r in sel]
    med = [r["median"] for r in sel]; p99 = [r["p99"] for r in sel]; p95 = [r["p95"] for r in sel]
    print("\n== %s ==" % name)
    print("  span %s -> %s  frames %d  windows %d" % (sel[0]["ts"], sel[-1]["ts"], sum(fr), len(sel)))
    print("  average fps: %.1f" % statistics.mean(fps))
    print("  median fps: %.1f  (median frame %.1f ms)" % (statistics.median(fps), statistics.median(med)))
    print("  median of p95: %.1f ms  median of p99: %.1f ms" % (statistics.median(p95), statistics.median(p99)))
    print("  approx 1%% low (mean p99): %.1f fps" % (1000/statistics.mean(p99)))
    print("  approx 1%% low (worst p99): %.1f fps" % (1000/max(p99)))
    print("  min window avg %.1f fps, max %.1f" % (min(fps), max(fps)))
    print("  windows <15 fps: %d, <20: %d" % (sum(f<15 for f in fps), sum(f<20 for f in fps)))

report(rows, "all")
# native segment: after last FG off
last_off = None
for i, l in enumerate(lines):
    if "DLSS Frame Generation switched on=false" in l:
        last_off = l[:19]
print("last FG off at", last_off)
native = [r for r in rows if last_off and r["ts"] >= last_off]
report(native, "native (after FG off)")

print("\nper-minute native:")
b = collections.OrderedDict()
for r in native:
    b.setdefault(r["ts"][:16], []).append(r)
for k, v in b.items():
    print("  %s  avg %.1f  med-frame %.1f ms  p99 %.1f ms  n=%d" % (k, statistics.mean([x["fps"] for x in v]), statistics.median([x["median"] for x in v]), statistics.median([x["p99"] for x in v]), len(v)))

print("\nworst native windows (by p99):")
for r in sorted(native, key=lambda r: -r["p99"])[:10]:
    print("  %s  %.1f fps  med %.1f  p95 %.1f  p99 %.1f  max %.1f" % (r["ts"], r["fps"], r["median"], r["p95"], r["p99"], r["longest"]))

for pat in ["settings.ini", "upscaler", "frame_generation", "reflection", "streamed memory", "pipeline ", "pipelines", "async"]:
    hits = [l for l in lines if pat.lower() in l.lower()]
    print("\n== %s: %d ==" % (pat, len(hits)))
    for l in hits[:6]:
        print("  " + l[:230])
