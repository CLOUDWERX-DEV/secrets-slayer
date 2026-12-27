#!/usr/bin/env python3
"""Holds the Rust build next to the Blood one: speed, memory, size and what's left in memory.

    scripts/bench.py RUST_SLAYER BLOOD_SLAYER [ROUNDS]

It only reads your logs (scan, and hunt with --dry-run) and prints counts, never values. The two take turns, so a busy
computer is unfair to both. Prints JSON at the end, for the charts.
"""
import gzip, json, os, statistics, subprocess, sys, time

NOWHERE = b"there-is-no-such-secret-anywhere-1\n"


def run(exe, args, text=b"", env=None):
    r, w = os.pipe()
    began = time.perf_counter()
    p = subprocess.Popen([exe, *args], stdin=subprocess.PIPE, stdout=w, stderr=subprocess.DEVNULL, env=env)
    os.close(w)
    p.stdin.write(text)
    p.stdin.close()
    out = open(r, "rb").read()
    _, _, use = os.wait4(p.pid, 0)
    p.returncode = 0
    return {"wall": time.perf_counter() - began, "cpu": use.ru_utime + use.ru_stime, "mb": use.ru_maxrss / 1024}, out


def main():
    exes = {"rust": sys.argv[1], "blood": sys.argv[2]}
    rounds = int(sys.argv[3]) if len(sys.argv) > 3 else 7
    result = {}
    jobs = {
        "scan": (["scan", "--json", "--least", "maybe"], b"", rounds),
        "hunt": (["hunt", "--stdin", "--dry-run"], NOWHERE, rounds),
        "start": (["--version"], b"", 60),
    }
    for job, (args, text, n) in jobs.items():
        seen = {k: [] for k in exes}
        for k, exe in exes.items():
            run(exe, args, text)  # once for the page cache
        for _ in range(n):
            for k, exe in exes.items():
                use, out = run(exe, args, text)
                seen[k].append(use)
                if job == "scan":
                    j = json.loads(out)
                    found = {"files": j["files"], "bytes": j["bytes"], "findings": len(j["findings"]), "copies": sum(f["copies"] for f in j["findings"])}
                    result.setdefault("found", {})[k] = found
        result[job] = {k: {m: round(statistics.median(u[m] for u in v), 4) for m in ("wall", "cpu", "mb")} for k, v in seen.items()}
        a, b = result[job]["rust"], result[job]["blood"]
        print(f"{job:6} rust {a['wall'] * 1000:8.1f} ms {a['cpu']:6.1f} s cpu {a['mb']:5.0f} MB | blood {b['wall'] * 1000:8.1f} ms {b['cpu']:6.1f} s cpu {b['mb']:5.0f} MB | blood is {a['wall'] / b['wall']:.2f}x as fast")
    result["size"] = {k: os.path.getsize(e) for k, e in exes.items()}
    result["gzip"] = {k: len(gzip.compress(open(e, "rb").read(), 9)) for k, e in exes.items()}
    print("size  ", result["size"], "gzipped", result["gzip"])
    print(json.dumps(result))


main()
