"""Replay the same inputs through the native host and compare observable results."""
import json
import os
from pathlib import Path
import subprocess

base = Path("target/actions")
src = base / "native"
src.mkdir(parents=True, exist_ok=True)
cases = json.loads(Path("parity/action-set.json").read_text())
fixture = json.loads(Path("parity/fixture.json").read_text())
names = {pod[0] for pod in fixture["pods"]}


def run(key, test):
    t = 0.25
    script = []
    for step in test["steps"]:
        script.append(dict(t=round(t, 2), type="click", key=step[0]))
        t += 0.2
        if len(step) > 2:
            script.append(dict(t=round(t, 2), type="type", text=step[2]))
            t += len(step[2]) * 0.1 + 0.45
    path = src / (key + "-actions.json")
    path.write_text(json.dumps(script))
    cmd = [os.environ.get("KANIVET_NATIVE_BIN", "target/release/kanivet-workspace"),
           "--scene", test["scene"]+"-dark", "--script", path,
           "--at", str(round(t+0.9, 2)), "--size", "1440x900", "--scale", "2",
           "--tree", src/(key+".json"), "--snap", src/(key+".png")]
    result = subprocess.run(cmd, capture_output=True, env={
        **os.environ, "RUNE_CPU_FIRST": "only", "KANIVET_WORKSPACE_DEMO": "1"})
    if result.returncode:
        print(result.stderr.decode()[-530:])
        result.check_returncode()


def compare(key, test):
    reference = json.loads((base/"reference"/(key+".json")).read_text())
    ref = reference["elements"]
    tree = json.loads((src/(key+".json")).read_text())["elements"]
    by_key = {e["key"]: e for e in tree if e.get("key")}
    def text(k):
        return by_key.get(k, {}).get("text", "")
    def electron(k):
        return next((e["text"] for e in ref if e["key"].strip() == k), "")
    expected = {}
    actual = {}
    for step in test["steps"]:
        if len(step)>2:
            expected["query"] = "" if key=="clear" else step[2]
            actual["query"] = text(step[0])
            assert (step[2] in reference["inputs"]) == (key!="clear"), key
    if test["scene"] == "pods":
        expected["count"] = electron("search-results-count")
        actual["count"] = text("resource-count")
        expected["total"] = electron("item-count")
        actual["total"] = next((e.get("text") for e in tree if e.get("text","").endswith(" items")), None)
        expected["rows"] = [e["text"] for e in ref if e["key"]=="cell-content" and e["text"] in names]
        actual["rows"] = [k.split("/")[-1] for k in by_key if k.startswith("res-")]
        assert expected["count"] and expected["total"], key
    elif key=="search":
        expected["palette"] = any(e["key"]=="command-palette" for e in ref)
        actual["palette"] = "command-palette" in by_key
        expected["input"] = any(e["key"]=="command-palette-input" for e in ref)
        actual["input"] = by_key.get("command-input",{}).get("focused",False)
        assert expected["input"] and expected["palette"], key
    elif key=="controls":
        expected["buttons"] = [e["label"] for e in ref if e["tag"]=="BUTTON" and
                               0<e["rect"][1]<32 and 1250<e["rect"][0]<1440]
        buttons = ("create-resource","shortcuts","toggle-theme","report-bug","appearance")
        actual["buttons"] = [by_key[k].get("label") for k in buttons if k in by_key]
        expected["inspector"] = next(e["rect"] for e in ref if e["key"].startswith("detail-view "))
        actual["inspector"] = by_key.get("inspector",{}).get("rect")
        assert len(expected["buttons"])==5
    else:
        expected.update(count=electron("lv-status-lines"), matches=electron("lv-status-matches") or
                        electron("lv-status-invalid"), position=electron("lv-search-count"),
                        lines=reference["logLines"], copied=reference["copied"], download=reference["download"])
        lines = [e["text"] for e in tree if e.get("text","").startswith(("WARN  ","INFO  ","ERROR  ","DEBUG  "))]
        actual.update(count=text("log-row-count"), matches=text("log-hit-count"), position=text("match-position"),
                      lines=lines, **json.loads((src/(key+"-export.json")).read_text()))
        assert expected["count"], key
    return dict(case=key, expected=expected, observed=actual, passed=expected==actual)


if __name__=="__main__":
    results = []
    for key, test in cases.items():
        if os.environ.get("RECHECK_ONLY") != "1":
            run(key, test)
        result = compare(key, test)
        results.append(result)
        print(key, "PASS" if result["passed"] else "FAIL", flush=True)
        for field, value in result["expected"].items():
            if result["observed"].get(field) != value:
                print(field, repr(value)[:150], repr(result["observed"].get(field))[:150], flush=True)
    (base/"results.json").write_text(json.dumps(results, indent=2)+"\n")
    if not all(r["passed"] for r in results):
        raise SystemExit(1)
