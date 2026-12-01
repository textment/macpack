#!/usr/bin/env python3
"""앱 실행 파일에 들어가는 크레이트(일반 의존성만, macOS)의 이름·버전·라이선스·주소 → assets/licenses.tsv
사용: (저장소 루트에서) python3 crates/app/gen-licenses.py — make app 이 자동으로 실행한다."""
import json, subprocess, os

meta = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--format-version", "1", "--filter-platform", "aarch64-apple-darwin"]))
pkgs = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
root = next(i for i, p in pkgs.items() if p["name"] == "macpack")
seen, todo = set(), [root]
while todo:
    for d in nodes[todo.pop()]["deps"]:
        # build·dev 의존성은 결과물에 들어가지 않으므로 뺀다
        if any(k["kind"] is None for k in d["dep_kinds"]) and d["pkg"] not in seen:
            seen.add(d["pkg"])
            todo.append(d["pkg"])

rows = set()
for i in seen:
    p = pkgs[i]
    if p["source"] is None:  # 이 저장소의 크레이트 (macpack-core)
        continue
    url = p.get("repository") or p.get("homepage") or f"https://crates.io/crates/{p['name']}"
    lic = (p.get("license") or "see repository").replace(" / ", " OR ").replace("/", " OR ")
    rows.add((p["name"], p["version"], lic, url))

out = os.path.join(os.path.dirname(__file__), "assets", "licenses.tsv")
with open(out, "w") as f:
    for r in sorted(rows, key=lambda r: (r[0].lower(), r[1])):
        f.write("\t".join(r) + "\n")
print(f"{out}: {len(rows)}개")
