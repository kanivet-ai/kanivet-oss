"""Exercise the actual title-bar shortcut and text-input routing in Rune."""
import json
import os
import subprocess
from pathlib import Path

output=Path('target/actions/keyboard')
output.mkdir(parents=True,exist_ok=True)
binary=os.environ.get('KANIVET_NATIVE_BIN','target/release/kanivet-workspace')

def key(t,name,**mods):
    return dict(t=t,type='key',name=name,**mods)

def run(name,steps):
    script=output/(name+'.json')
    script.write_text(json.dumps(steps))
    tree=output/(name+'-tree.json')
    subprocess.run([binary,'--scene','logs-dark','--size','1440x900','--script',script,
                    '--at',str(steps[-1]['t']+.65),'--tree',tree,'--snap',output/(name+'.png')],
                   env={**os.environ,'RUNE_CPU_FIRST':'only','KANIVET_WORKSPACE_DEMO':'1'},
                   capture_output=True,check=True)
    elements=json.loads(tree.read_text())['elements']
    return {e['key']:e for e in elements if e.get('key')}

find=[key(.2,'f',cmd=True),dict(t=.55,type='type',text='connection'),key(2.2,'Enter')]
palette=[key(.2,'k',cmd=True),dict(t=.55,type='type',text='checkout'),key(2.1,'Down'),key(2.6,'Enter')]
for name,steps in [('next',find),('previous',find+[key(2.6,'Enter',shift=True)]),
                   ('escape',find+[key(2.6,'Escape')]),('palette',palette)]:
    result=run(name,steps)
    if name=='palette':
        assert 'command-palette' not in result and result['detail-tab']['label'].startswith('checkout-worker'), name
    else:
        expected={'next':'2/2','previous':'1/2','escape':None}[name]
        observed=result.get('match-position',{}).get('text')
        assert 'dock' in result and observed==expected, (name,observed)
    print(name,'passed')
