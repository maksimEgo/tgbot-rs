#!/usr/bin/env python3
"""Compare local Hyper and JSON benchmarks. Requires rustup component llvm-tools-preview."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def build(profile, flags=None, target=None):
    cmd = ["cargo", "bench", "--locked", "--features", "hyper,simd", "--no-run",
           "--message-format=json-render-diagnostics", "--profile", profile,
           "--bench", "http", "--bench", "json"]
    env = os.environ.copy()
    if flags:
        env.pop("CARGO_ENCODED_RUSTFLAGS", None)
        env["RUSTFLAGS"] = flags
        cmd += ["--target", target]
    output = subprocess.check_output(cmd, text=True, cwd=ROOT, env=env)
    binaries = {}
    for line in output.splitlines():
        artifact = json.loads(line)
        if artifact.get("executable") and artifact["target"]["kind"] == ["bench"]:
            binaries[artifact["target"]["name"]] = artifact["executable"]
    if set(binaries) != {"http", "json"}:
        raise RuntimeError(f"Unexpected benchmark targets {binaries}")
    return binaries


def run(modes, rounds):
    for i in range(rounds):
        print(f"Round {i+1}", flush=True)
        names = list(modes)
        for name in names[i % len(names):] + names[:i % len(names)]:
            for kind in ("http", "json"):
                print(name, kind, flush=True)
                subprocess.run([modes[name][kind]], check=True, cwd=ROOT,
                               env=dict(os.environ, TG_BENCH_HYPER="1"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--baseline", type=Path, help="Directory containing http and json executables")
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("rounds must be positive")
    info = subprocess.check_output(["rustc", "-vV"], text=True, cwd=ROOT)
    host = next(row.split()[1] for row in info.splitlines() if row.startswith("host:"))
    root = subprocess.check_output(["rustc", "--print", "sysroot"], text=True, cwd=ROOT).strip()
    merge = Path(root) / "lib/rustlib" / host / "bin/llvm-profdata"
    if not merge.is_file():
        parser.error("Install llvm-tools-preview with rustup first")
    modes = {}
    if args.baseline:
        modes["0.2"] = {k: args.baseline.resolve() / k for k in ("http", "json")}
    modes["regular"] = build("bench")
    modes["thin"] = build("thin")
    with tempfile.TemporaryDirectory(prefix="tgbot-pgo-") as tmp:
        raw = Path(tmp) / "raw"
        raw.mkdir()
        train = build("bench", f"-Cprofile-generate={raw}", host)
        for binary in train.values():
            subprocess.run([binary], cwd=ROOT, env=dict(os.environ, TG_BENCH_HYPER="1"),
                           check=True, stdout=subprocess.DEVNULL)
        profile = Path(tmp) / "train.profdata"
        subprocess.run([merge, "merge", "-o", profile, raw], check=True)
        flags = f"-Cprofile-use={profile}"
        modes["pgo"] = build("bench", flags, host)
        modes["combined"] = build("thin", flags, host)
        run(modes, args.rounds)


if __name__ == "__main__":
    main()
