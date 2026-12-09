#!/usr/bin/env python3
"""Independent black-box acceptance tests for Wear Reducer. Python 3 stdlib only."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import importlib.util
import json
import math
import os
from pathlib import Path
import random
import subprocess
import tempfile

p = argparse.ArgumentParser()
p.add_argument("--binary", type=Path, required=True)
p.add_argument("--oracle", type=Path, required=True)
a = p.parse_args()
exe=str(a.binary.resolve())
spec = importlib.util.spec_from_file_location("upstream_reducer", a.oracle)
upstream = importlib.util.module_from_spec(spec)
spec.loader.exec_module(upstream)
L = 2**53
rng = random.Random(0x9ABC284)
cases = [
 ("empty", []),
 ("average-double-rounding", [[x,x,"SYS"] for x in (4518604345543430, 7815145856659017, 7563163227281912)]),
 ("negative-skew", [[x,-x,"SYS"] for x in (-4518604345543430,-7815145856659017,-7563163227281912)]),
 ("exact-53-bit-ends", [[L,L,"a"],[-L,-L,"b"],[L-1,-L+1,"c"],[-L+1,L-1,"d"]]),
 ("rolling-integer-sum", [[L,L,"a"],[L,L,"b"],[-L,-L,"c"],[-L+1,-L+1,"d"]]),
 ("ordered-mixed-sum", [[L,L,"a"],[L,L,"b"],[-L,-L,"c"],[-L+1,-L+1,"d"],[0.5,0.5,"e"],[0.0,-0.0,"f"]]),
 ("halfway-decimals", [[13,.03125,"端"],[12,-.03125,"a"],[10,1.00105,"b"],[-1,-1.00105,"b"],[-9,.00005,"🚀"],[-14,-.00005,"b"]]),
 ("negative-zero", [[12,-0.00001,"negative"],[9,-0.0,"negzero"],[-11,0.0,"zero"],[5,5e-324,"subnormal"]]),
 ("ties-out-of-order", [[191,-4,"α"],[92,-4,"β"],[-6,-1,"γ"],[0,-1,"δ"],[-44,1,"ε"]]),
]
for i in range(100):
    n=rng.randrange(1,40)
    rows=[]
    for j in range(n):
        if i%4==0:
            ts=rng.randrange(-L,L+1)
            power=rng.randrange(-L,L+1)
        elif i%4==1:
            ts=rng.choice([-L+1,L-1,L,-L,rng.randrange(-L,L+1)])
            power=rng.randrange(2**52,L+1)*rng.choice([-1,1])
        elif i%4==2:
            ts=rng.randrange(-L,L+1) if j%2==1 else rng.randrange(-L,L+1)/4
            power=rng.choice([0.0,-0.0,0,1.23445,-1.23445,rng.randrange(-L,L+1)])
        else:
            ts=rng.randrange(-500,500)
            power=math.ldexp(rng.randrange(-10000,10001),rng.randrange(-1065,10))
        rows.append([ts,power,f"CH{j%3}"])
    cases.append((f"seeded-{i}",rows))

def numeric_equal(x,y):
    if x!=y:
        return False
    if isinstance(x,float) and isinstance(y,float) and x==0:
        return math.copysign(1,x)==math.copysign(1,y)
    return True

def check(spec):
    name,data,strategy,factor=spec
    expected=upstream.strategy_reducer(data,strategy,factor)
    got=subprocess.run([exe,strategy,str(factor)],input=json.dumps(data),text=True,capture_output=True,timeout=15)
    if got.returncode!=0:
        return f"{name}/{strategy}/{factor}: rc {got.returncode}: {got.stderr[:100]}"
    actual=json.loads(got.stdout)
    if len(actual)!=len(expected):
        return f"{name}/{strategy}/{factor}: {len(actual)} != {len(expected)} output rows"
    for ix,(row_a,row_e) in enumerate(zip(actual,expected)):
        if len(row_a)!=len(row_e) or not all(numeric_equal(x,y) for x,y in zip(row_a,row_e)):
            return f"{name}/{strategy}/{factor}: row {ix}: Rust {row_a!r} vs Python {row_e!r}"
    return None

jobs=[(name,rows,s,k) for name,rows in cases for s in ("min","max","avg") for k in (-7,0,1,2,3,7,19,2**63-1)]
with ThreadPoolExecutor(max_workers=6) as pool:
    failures=[e for e in pool.map(check,jobs) if e]
contract = [
 ("outside positive integer timestamp",f"[[{L+1},0,\"a\"]]",["max","1"]),
 ("outside negative integer timestamp",f"[[{-L-1},0,\"a\"]]",["max","2"]),
 ("outside integer power",f"[[0,{L+1},\"a\"]]",["avg","2"]),
 ("outside float",f"[[0,{L+2}.0,\"a\"]]",["avg","2"]),
 ("truncated JSON","[[1,2",["min","2"]),
 ("wrong row shape", "[[1,2]]", ["max","1"]),
 ("nonstrategy","[]",["unknown","1"]),
 ("nonnumeric factor","[]",["max","3.5"]),
 ("too many args","[]",["max","2","-","extra"]),
 ("over 16 MiB"," "*(16*1024*1024+1),["min","2"]),
]
contract_failures=[]
for label,data,args in contract:
    o=subprocess.run([exe,*args],input=data,text=True,capture_output=True,timeout=15)
    if o.returncode!=2 or o.stdout or "panicked" in o.stderr:
        contract_failures.append(f"{label}: expected clean exit 2, got {o.returncode}, {o.stdout[:80]!r}, {o.stderr[:100]!r}")
if os.name=="posix":
    with tempfile.TemporaryDirectory() as d:
        path=os.fsencode(d)+b"/sample-\xff.json"
        with open(path,"wb") as f:
            f.write(b'[[1,2,"a"]]')
        o=subprocess.run([os.fsencode(exe),b"min",b"1",path],capture_output=True,timeout=15)
        if o.returncode!=0 or not o.stdout or json.loads(o.stdout)!=[[1,2,"a"]]:
            contract_failures.append(f"non-UTF-8 file path: expected valid result, got {o.returncode} ({o.stderr[:180]!r})")
print(f"Oracle parity: {len(jobs)-len(failures)}/{len(jobs)}")
for msg in failures[:15]:
    print("-",msg)
n_contract = len(contract) + (os.name=="posix")
print(f"CLI contract: {n_contract-len(contract_failures)}/{n_contract}")
for msg in contract_failures:
    print("-",msg)
raise SystemExit(bool(failures or contract_failures))
