"""Sample only the requested process tree on macOS."""
import subprocess as sp

def snapshot(parent):
    rows={}
    for line in sp.check_output(['/bin/ps','-axo','pid=,ppid=,rss=,time='],text=True).splitlines():
        p,pp,kb,cpu=line.split()
        seconds=sum(float(n)*60**i for i,n in enumerate(reversed(cpu.split(':'))))
        rows[int(p)]=(int(pp),int(kb),seconds)
    group={parent}
    while True:
        updated=group|{p for p,v in rows.items() if v[0] in group}
        if group==updated:break
        group=updated
    return {p:rows[p][1:] for p in group if p in rows}
