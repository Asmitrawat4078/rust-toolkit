"""Deterministic comparison to Google's pinned Python reducer. No third-party Python dependencies."""
import argparse
import importlib.util
import json
from pathlib import Path
import random
import subprocess

PIN = "a884eb14e491f12d3d1651aec50ef6f36b5b94bc"
URL = f"https://raw.githubusercontent.com/googleinterns/power-data-graphing-intern-2020/{PIN}/backend/downsample.py"
arg = argparse.ArgumentParser()
arg.add_argument("--binary", type=Path, required=True)
arg.add_argument("--oracle", type=Path, required=True,
                 help="Path to a reviewed copy of the pinned upstream downsample.py")
a = arg.parse_args()
spec = importlib.util.spec_from_file_location("wear_python_reference", a.oracle)
upstream = importlib.util.module_from_spec(spec)
spec.loader.exec_module(upstream)
binary = str(a.binary.resolve())
fixtures = [
    [],
    [[0, 1, "s"], [100, 5, "s"], [200, 5, "s"], [300, -2, "s"], [400, 9, "s"]],
    [[-5, 0.00005, "x"], [-1, -0.00005, "y"], [12, 0.00015, "z"]],
    [[0, 1.23445, "x"], [1, 1.23445, "y"], [3, 1.23455, "z"], [4, 1.23455, "z"]],
    [[1573149236256988, 100, "SYS"], [1573149236257088, 300, "CPU"],
     [1573149236257188, 300, "SYS"], [1573149236257288, 5, "CPU"]],
]
rng = random.Random(20261208)
for i in range(20):
    rows = []
    for j in range(rng.randint(1, 50)):
        ts = 1573149236256988 + j * 271 if i % 2 else j * 131 - 1110
        value = rng.choice([0, 3, -2, rng.randrange(-60000, 60000) / 100000])
        rows.append([ts, value, rng.choice(["a", "b", "c"])])
    fixtures.append(rows)
count = 0
for data in fixtures:
    for factor in [-3, 0, 1, 2, 3, 8, 100]:
        for strat in ["min", "max", "avg"]:
            expected = upstream.strategy_reducer(data, strat, factor)
            actual = subprocess.run([binary, strat, str(factor)], input=json.dumps(data),
                                    text=True, check=True, capture_output=True)
            assert json.loads(actual.stdout) == expected, (data, strat, factor, actual.stdout, expected)
            count += 1
try:
    upstream.strategy_reducer([], "bogus", 2)
except TypeError:
    bad = subprocess.run([binary, "bogus", "2"], input="[]", text=True, capture_output=True)
    assert bad.returncode == 2 and not bad.stdout
    count += 1
else:
    raise AssertionError("upstream no longer rejects invalid strategies")
print(f"{count} Python/Rust parity cases passed")
