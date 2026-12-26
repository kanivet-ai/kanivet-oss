"""Measure advances for corresponding single-line labels. Keep raw pixel diffs separate."""
from pathlib import Path
import json
import statistics

base = Path("target/parity")
report = json.loads((base/"report.json").read_text())
measures = []
unpaired = []
for scene in report["results"]:
    name = scene["name"]
    width = scene["width"]/scene["scale"]
    height = scene["height"]/scene["scale"]
    def elements(build):
        return json.loads((base/build/(name+".json")).read_text())["elements"]
    native = elements("native")
    used = set()
    for ref in elements("reference"):
        label = ref["text"]
        x, y, w, h = ref["rect"]
        rw = ref.get("textWidth")
        # Range widths exclude padding, unlike element widths. Hidden and wrapped
        # DOM text has no reliable single-line advance.
        if (not rw or len(label)<3 or not h or not w or x<0 or y<0
                or x+w>width+0.5 or y+h>height+0.5 or rw>w+0.5):
            continue
        candidates = []
        for i, n in enumerate(native):
            if (i in used or n.get("text") != label or not n.get("textSize")
                    or not n.get("opacity",1)):
                continue
            nx, ny, nw, nh = n["rect"]
            dy = abs(ny+nh/2-y-h/2)
            dx = max(0, nx-x-w, x-nx-nw)
            if dx <= 12 and dy <= 10:
                candidates.append((dy+dx+abs(nx-x)*0.01,i))
        if not candidates:
            unpaired.append(dict(scene=name,label=label,x=x,y=y))
            continue
        _, i = min(candidates)
        used.add(i)
        n = native[i]
        nw = n["textSize"][0]
        measures.append(dict(scene=name,label=label,reference=round(rw,3),native=nw,
                             delta=round(abs(nw/rw-1)*100,3), clipped=nw>n["rect"][2]+0.5))
if not measures:
    raise RuntimeError("No matching text measurements")
errors = sorted(x["delta"] for x in measures)
summary = dict(paired=len(errors),unpaired=len(unpaired),
               medianError=round(statistics.median(errors),3),p95Error=errors[int(.95*(len(errors)-1))],
               within5=sum(x <= 5 for x in errors), possibleClipping=sum(m["clipped"] for m in measures))
print("Single-line text widths", summary)
(base/"typography.json").write_text(json.dumps(dict(summary=summary,measurements=measures,
                                                   unmatched=unpaired),indent=2)+"\n")
