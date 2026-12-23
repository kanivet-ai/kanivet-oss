"""Assemble raw evidence and a local, searchable report. No server or network."""
from collections import Counter, defaultdict
import csv
import hashlib
from html import escape
import json
from pathlib import Path
import shutil
import sys
from run import ROOT, OUT
from network_reports import verify as verify_network
from badges import verify as verify_badges, interruptions
from remaining import write_remaining

HERE = Path(__file__).resolve().parent
DEST = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT / 'report'
DEST.mkdir(parents=True, exist_ok=True)
read = lambda file: json.loads(file.read_text())
native, electron = [read(OUT/(name+'.json')) for name in ['native', 'electron']]
frames = read(OUT/'pixels.json')
review = read(ROOT/'parity/components/reviews.json')
assert electron['revision'] == review['revision']
routes = {r['name']: r for r in read(HERE/'native.json')}
rr = native['results']
assert len(rr) == sum(2 * len(r['checks']) for r in routes.values())
assert all(r['key'] in routes[r['scope']]['checks'] for r in rr)
assert native['tests'] == read(HERE/'tests.json')
states = Counter(r['status'] for r in rr)
ref = electron['summary']
safety = electron['isolation']
assert not safety['rejectedEffects']
for f in ['native.json','electron.json','pixels.json']:
    shutil.copyfile(OUT/f, DEST/f)
for f in HERE.glob('*.md'):
    shutil.copyfile(f, DEST/f.name)
shutil.copyfile(HERE/'native.json', DEST/'routes.json')
captures = {r['id']: r for r in electron['results'] if r['status'] == 'passed'}
paired_ids = {f['id'] for f in frames}
if len(frames) != len(paired_ids) or paired_ids != {k for k, row in captures.items() if row.get('frame')}:
    raise SystemExit('Each successful Electron screenshot must have exactly one native comparison.')
for side in ('electron', 'native', 'delta'):
    folder = side + '-shots'
    (DEST/folder).mkdir(exist_ok=True)
    for pair in frames:
        assert pair['id'].replace('.','').replace('-','').isalnum()
        f = OUT / folder / (pair['id'] + '.png')
        measured = hashlib.sha256(f.read_bytes()).hexdigest()
        if pair.get('hashes', {}).get(side) != measured:
            raise SystemExit(f'Stale comparison input {f}. Run visual.py again.')
        if side == 'electron':
            action = captures.get(pair['id'], {})
            if action.get('frame') != folder+'/'+f.name or action.get('sha256') != measured:
                raise SystemExit(f'Unmatched reference frame {f}. Refresh both replays.')
        shutil.copyfile(f, DEST/folder/f.name)

def table(file, header, rows):
    with (DEST/file).open('w', newline='') as f:
        csvout = csv.writer(f)
        csvout.writerow(header)
        csvout.writerows(rows)

def actual(r):
    return r.get('alternate',{}).get('key', r['key'])

table('native.csv',['Scene','Route','Width','Preconditions','Key','Hit','Gesture','Expected','Status','Reason'],
      ((r['scene'], r['scope'], r['width'], ' → '.join(routes[r['scope']]['via'] + r.get('alternate',{}).get('via',[])),
        r['key'],actual(r),r.get('gesture',''),r['expected'],r['status'],r.get('reason','')) for r in rr))
passes = defaultdict(set)
for r in rr:
    if r['status']=='passed':
        passes[actual(r)].add(r['scope'])
table('reference.csv',['Electron action','Source','Selector','Shift','Result','Expected','Observed','Candidate Rune key','Rune routes with same key'],
      ((r['id'],r['source'],r['selector'],bool(r.get('shift')),r['status'],r.get('expected'),r.get('observed'),r.get('nativeKey'),
        ', '.join(sorted(passes.get(r.get('nativeKey'),[])))) for r in electron['results']))
# Pair ordered journeys by reviewed action ID, never by a matching label alone.
journeys = native['journeys']
paired = []
expected_ids = [(width,r['scene'],r['id']) for width in (1440,900) for r in electron['results']]
if expected_ids != [(r['width'],r['scene'],r['id']) for r in journeys]:
    raise SystemExit('Reference journeys changed. Recheck the ordered mapping.')
badges = verify_badges(electron['results'], journeys, read(ROOT/'parity/fixture.json'))
failures = interruptions(electron['results'], journeys)
network = verify_network(electron['results'], journeys)
table('network.csv', ['Step', 'Rune width', 'View', 'Namespace', 'Electron report', 'Rune report'], network)
table('list-states.csv', ['Step', 'Rune width', 'Title', 'Description', 'Status banner', 'Rows retained', 'Header'], failures)
table('badges.csv', ['Step', 'Rune width', 'Visible Pods', 'Number of badges', 'Matched resource counts'], badges)
for left,right in zip(electron['results']*2, journeys, strict=True):
    if (left.get('activation') == 'contextmenu') != right['key'].startswith('secondary+'):
        raise SystemExit('Secondary button mismatch for ' + left['id'])
    if bool(left.get('shift')) != right['key'].startswith('shift+'):
        raise SystemExit('Shift modifier mismatch for ' + left['id'])
    paired.append((right['width'],left['id'],left['scene'],left['selector'],left['prop'],
                   left['expected'],left['observed'],left['status'],' → '.join(right['actions']),
                   right['before'],right['expected'],right['observed'],right['status']))
table('journeys.csv',['Rune width','Step','Scene','Electron selector','Reference measure','Reference expected',
                      'Reference observed','Reference result','Rune actions','Rune before','Rune assertion',
                      'Rune observed','Rune result'],paired)
table_rows = ''.join(
    '<tr>' + ''.join('<td>'+escape(str(v))+'</td>' for v in (r[0],r[1],str(r[4])+' · '+str(r[6]),r[8],r[10],r[12])) + '</tr>'
    for r in paired)
sequence_ok = sum(r[-1]=='passed' and r[7]=='passed' for r in paired)
# Classify inventory only. These labels never authorize test execution.
def classify(key):
    if key in {'pf-submit', 'confirm'} or (key and key.startswith(('restart-forward-', 'open-forward-'))):
        return 'Excluded external effect'
    if not key:
        return 'No stable key'
    if key in passes:
        return 'Verified in at least one route'
    if any(actual(r)==key and r['status']=='preserved' for r in rr):
        return 'Verified focus only'
    # A disabled blank Send button does not cover the enabled operation.
    if key == 'send-chat' and key in enabled_keys:
        return 'Excluded external effect'
    if any(actual(r)==key and r['status']=='disabled' for r in rr):
        return 'Verified disabled'
    if key not in enabled_keys:
        return 'Only mounted disabled'
    if any(actual(r)==key and r['status']=='observed' for r in rr):
        return 'Click only'
    # The member controls call PUT cluster-groups/order, DELETE cluster-aliases
    # or the assignment endpoint directly. Only inspect the controls and drafts.
    if key.startswith(('unassign-', 'reset-alias-')) or (
        key.partition('-')[0] in ('up','down') and key.partition('-')[2].isdigit()
    ):
        return 'Excluded settings, edit or operation'
    if key in {'system','light','dark','reset-layout'}:
        return 'Excluded settings, edit or operation'
    if key.startswith(('pin-', 'context-toggle-', 'mcp-', 'argo-bulk-', 'argo-sync', 'argo-hard-', 'argo-refresh',
                       'argo-rollback', 'gitops-reconcile', 'gitops-suspend', 'pg-backup',
                       'pg-promote', 'pg-restart', 'helm-rollback', 'helm-uninstall', 'helm-edit',
                       'save', 'delete', 'reconcile', 'toggle-theme', 'yaml-replace', 'yaml-save',
                       'space-recovery','space-pin-','space-keep-','space-save-title', 'apply-', 'compare-apply', 'accept-shortcut-confirm', 'reset-shortcut-', 'start-forward', 'switch-forward-', 'remove-forward-')):
        return 'Excluded settings, edit or operation'
    if (key.startswith(('copy', 'send-', 'login-', 'space-agents','discover','reload-groups',
                        'attach-','terminal','new-space','shell','report-bug','explain-diff','container-image-'))
            or 'copy' in key or key.endswith('-login')):
        return 'Excluded external effect'
    return 'Needs review'

enabled_keys = {x['key'] for x in native['inventory'] if not x['disabled']}
inventory = defaultdict(set)
for x in native['inventory']:
    inventory[(x['key'] or '', x['label'] or '', x['role'],x['disabled'])].add(x['scope'])
rows = sorted((classify(k), k, label, role, disabled, ' '.join(sorted(scopes)))
              for (k,label,role,disabled),scopes in inventory.items())
table('inventory.csv',['Disposition by key','Key','Label','Role','Disabled','Mounted in routes'],rows)
todo = {k for label,k,*_ in rows if label=='Needs review'}
excluded = {k for label,k,*_ in rows if label.startswith('Excluded')}
unkeyed = sum(not k for _,k,*_ in rows)
mounted_keys = {k for _,k,*_ in rows if k}
verified_mounted = {k for label,k,*_ in rows if label == 'Verified in at least one route'}
other_hits = set(passes) - mounted_keys
table('reference-inventory.csv',['Route','Scene','Key','Label','Role','Disabled'],
      ((x['scope'],x['scene'],b.get('key'),b['label'],b['kind'],b.get('disabled'))
       for x in electron['inventory'] for b in x['buttons']))
print('Transition counts', states, 'routes',len(routes),'distinct verified keys',len(passes),'unreviewed',sorted(todo))
print('Reference',ref, 'frames',len(frames))

unresolved = [r for r in rr if r['status'] not in ('passed','disabled','preserved')]
samples = ''.join(
    f'<tr><td>{escape(r["scope"])}</td><td>{escape(r["key"])}</td><td>{r["width"]}</td>'
    f'<td>{escape(r["status"])}</td><td>{escape(r.get("reason", "") or ("No assertion" if r["expected"]=="?" else r["expected"]))}</td></tr>'
    for r in unresolved)
pairs = sorted(frames,key=lambda f:-f['over8']/f['pixels'])
buttons = ''.join(f'<option value="{f["id"]}">{f["id"]} · {f["over8"] / f["pixels"]:.2%} over 8</option>' for f in pairs)
pixel_rows = ''.join(f'<tr><td>{f["id"]}</td><td>{f["changed"]/f["pixels"]:.3%}</td><td>{f["over8"]/f["pixels"]:.3%}</td></tr>' for f in pairs)
regions = {r['id']: r.get('regions', []) for r in pairs}
before = [r for r in pairs if r.get("baseline")]
trend = ""
if before:
    rows_before = []
    for r in before:
        b = r['baseline']
        rows_before.append((r['id'], b['over8'], r['over8'], r['over8']-b['over8'],
                            b['regions'][0]['over8'], r['regions'][0]['over8'], b['native'], r['hashes']['native']))
    table('before-after.csv',['Frame','Previous above 8','Current above 8','Change in pixels',
                            'Previous worst tile','Current worst tile','Previous SHA-256','Current SHA-256'],rows_before)
    improved = sum(x[3] < 0 for x in rows_before)
    regressed = sum(x[3] > 0 for x in rows_before)
    lines = ''.join(f'<tr><td><button type="button" data-frame="{name}">{name}</button></td>'
                    f'<td>{old/5184000:.3%}</td><td>{new/5184000:.3%}</td><td>{change:+,}</td>'
                    f'<td>{tile_old/14400:.2%}</td><td>{tile_new/14400:.2%}</td></tr>'
                    for name,old,new,change,tile_old,tile_new,*_ in sorted(rows_before,key=lambda t:-abs(t[3])) if change)
    trend = f"""<h2>Changes since the previous build</h2>
<p>Both builds were measured against the same Electron image for each of {len(before)} shared screens.
{improved} improved, {regressed} got worse and {len(before)-improved-regressed} had the same count.
{len(pairs)-len(before)} screens are new. A negative change means fewer pixels differed by more than eight levels.
The worst 120 × 120 tile may move between builds. Select a screen to inspect it. <a href="before-after.csv">All comparisons</a></p>
<section><table><thead><tr><th>Changed screen</th><th>Previous</th><th>Current</th><th>Pixel change</th>
<th>Previous worst tile</th><th>Current worst tile</th></tr></thead><tbody>{lines}</tbody></table></section>"""
table('regions.csv', ['Frame','Rank','Left pixel','Top pixel','Over 8 of 14400 pixels'],
      ((name,rank,r['x'],r['y'],r['over8']) for name,rs in regions.items() for rank,r in enumerate(rs,1)))
review_counts = Counter(v['state'] for v in review['files'].values())
assert all(x['id'].replace('.','').replace('-','').isalnum() for x in frames)
components = sorted((row['state'],file,row['finding']) for file,row in review['files'].items())
missing = ''.join(f'<tr><td>{escape(name)}</td><td>{escape(note)}</td></tr>' for state,name,note in components if state=='Missing')
table('components.csv',['Status','Electron file','Outstanding review'],components)
table('pixels.csv',['Frame','Total pixels','Changed pixels','Max channel difference above eight'],
      ((x['id'],x['pixels'],x['changed'],x['over8']) for x in pairs))
links = ' · '.join(f'<a href="{f.name}">{escape(f.stem)}</a>' for f in sorted(HERE.glob('*.md')))
ids = sorted(todo)
source = ROOT/'target/component-audit/source'
source_link = ''
file_evidence = ''
if (source/'summary.json').is_file():
    summary = read(source/'summary.json')
    if (summary['reference'], summary['native']) == (review['revision'], review['nativeRevision']):
        (DEST/'source').mkdir(exist_ok=True)
        for name in ['index.html','summary.json','components.csv','files.csv','controls.csv','observations.csv']:
            shutil.copyfile(source/name, DEST/'source'/name)
        source_link = (' <a href="source/index.html">Search the source inventory</a> · '
                       + str(sum(summary['owners'].values())) + ' named components · '
                       + str(summary['owners'].get('Missing', 0)) + ' missing · '
                       + str(summary['owners'].get('Partial', 0)) + ' partial · '
                       + str(summary['owners'].get('Unverified', 0)) + ' unverified · '
                       + str(summary['owners'].get('Support', 0)) + ' support · '
                       + format(summary['candidates'], ',') + ' potential interaction sites. '
                       + 'These are source counts. Several sites can render the same button.')
        # A reviewed owner in the action manifest is a file association.
        # Never spread a click to every renderer or handler in that file.
        with (source/'files.csv').open(newline='') as stream:
            files = {r['Electron source']: r for r in csv.DictReader(stream)}
        by_file = defaultdict(list)
        replay = {(r['id'], r['width']): r for r in journeys}
        for action in electron['results']:
            file = 'components/' + action['source']
            if file not in files:
                raise SystemExit('Unknown source for ' + action['id'] + ' — ' + file)
            by_file[file].append(action)
        evidence, sections = [], []
        for file in sorted(files, key=lambda name: (-len(by_file.get(name, [])), name)):
            row, actions = files[file], by_file.get(file, [])
            status, next_check = row['Review'], row['Next check']
            checks, successful, images = [], 0, 0
            for action in actions:
                step = action['id']
                desktop, compact = (replay[step, width] for width in (1440, 900))
                success = all(r['status'] == 'passed' for r in [action, desktop, compact])
                successful += int(success)
                title = escape(step)
                if step in paired_ids:
                    title = f'<button type="button" data-frame="{title}">{title}</button>'
                    images += 1
                cells = [action.get('label', ''), action['status'], desktop['status'], compact['status']]
                checks.append('<tr><td>' + title + '</td>' +
                              ''.join('<td>' + escape(str(v)) + '</td>' for v in cells) + '</tr>')
            evidence.append((file, status, row['Interaction candidates'], len(actions), successful,
                             images, ' '.join(x['id'] for x in actions), next_check))
            category = 'paired' if actions else 'support' if status == 'Support' else 'gap'
            body = ('<section><table><thead><tr><th>Step</th><th>Control</th><th>Electron</th>'
                    '<th>Rune 1440</th><th>Rune 900</th></tr></thead><tbody>' +
                    ''.join(checks) + '</tbody></table></section>') if actions else ''
            sections.append(f'<details data-group="{category}"><summary>{escape(file)} '
                            f'<small> · {escape(status)} · {successful}/{len(actions)} paired · {images} captures</small></summary>'
                            f'<p>{escape(row["Finding"])}</p>{body}' +
                            (f'<p><strong>Next check</strong> &nbsp; {escape(next_check)}</p>' if next_check else '') +
                            '</details>')
        table('file-evidence.csv', ['Electron source','Review','Candidate sites','Assigned steps',
              'Steps passed on both widths and Electron','Captures','Action IDs','Next check'], evidence)
        write_remaining(DEST, review)
        file_evidence = f"""
<h2 id="by-file">Evidence by component file</h2>
<p><a href="remaining.html">Remaining paired checks by area and handler</a> · <a href="remaining.csv">Download the checklist</a></p>
<p>Paired steps are assigned to {len(by_file)} of {len(files)} source files. A step counts once when Electron and both Rune layouts pass. Other files may have native tests or appear in screenshots. A passing step does not verify every control in a file. <a href="file-evidence.csv">Download the table</a></p>
<div class="spot-row"><input id="file-query" type="search" aria-label="Find a source file or action" placeholder="Find a file or action">
<select id="file-group" aria-label="Filter by replay coverage"><option value="">All files</option><option value="paired">Paired steps</option><option value="gap">Needs paired steps</option><option value="support">Support files</option></select>
<output id="file-count" aria-live="polite"></output></div>
<div id="files">{''.join(sections)}</div>
""" + """<script>
const search = document.querySelector('#file-query'), group = document.querySelector('#file-group');
function filterFiles() {
 let count = 0;
 const query = search.value.toLowerCase().trim();
 for (const row of document.querySelectorAll('#files details')) {
   row.hidden = (group.value && row.dataset.group !== group.value) || !row.textContent.toLowerCase().includes(query);
   if (!row.hidden) count++;
 }
 document.querySelector('#file-count').textContent = count + (count === 1 ? ' file' : ' files');
}
search.oninput = group.onchange = filterFiles;
filterFiles();
</script>"""
html = f"""<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Kanivet • Desktop transition review</title>
<style>
*{{box-sizing:border-box}}body{{margin:0 auto;max-width:1220px;padding:38px 4vw 100px;color:#192c33;background:#f6f7f4;font:16px/1.53 -apple-system,BlinkMacSystemFont,Arial,sans-serif}}h1,h2,h3{{letter-spacing:-.03em;line-height:1.13}}h1{{font-size:clamp(34px,4vw,54px);max-width:850px;margin:16px 0}}h2{{margin:34px 0 14px;padding-top:22px;border-top:1px solid #c9d6d3;font-size:26px}}a{{color:#075b74;text-underline-offset:3px}}small,.muted{{color:#49656f}}strong{{font-weight:620}}p{{max-width:85ch}}.eyebrow{{font-size:12px;letter-spacing:1.6px;color:#116861;font-weight:bold}}.stats,.photos{{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,225px),1fr));gap:14px}}.stats div{{background:white;border:1px solid #d5dfdc;border-radius:10px;padding:14px}}.stats b{{display:block;font-weight:600;font-size:32px;line-height:1.4}}section{{overflow-x:auto}}table{{border-collapse:collapse;width:100%;font-size:14px}}td,th{{text-align:left;padding:8px 11px;border-bottom:1px solid #d8e0de}}th{{font-size:13px;font-weight:600;background:#e8efec}}select{{font:inherit;background:white;color:inherit;padding:8px;border:1px solid #aebebd;border-radius:6px;max-width:100%}}img{{display:block;width:100%;margin:7px 0;border-radius:6px}}.photos{{margin-top:16px}}li{{margin:7px 0}}summary{{cursor:pointer;font-weight:600}}code{{font-size:13px}}
.swipe{{position:relative;overflow:hidden;border:1px solid #d2dcd8;border-radius:10px;aspect-ratio:8/5;background:#101923}}.swipe img{{display:block;width:100%;height:100%;position:absolute;inset:0}}.swipe #front{{clip-path:inset(0 50% 0 0)}}.swipe #divider{{position:absolute;left:50%;height:100%;width:2px;background:#fcba74}}.drag{{display:flex;gap:14px;align-items:center;margin:14px 0}}.drag input{{flex:1;accent-color:#147264}}.mask img{{display:block;width:100%;height:auto;border-radius:10px}}.mask summary{{cursor:pointer;font-weight:600}}.swipe img,.mask img{{max-width:none}}
.swipe{{cursor:crosshair;touch-action:pan-y}}.lens{{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:10px;font-size:13px;font-weight:600}}.lens div div{{margin-top:5px;width:100%;aspect-ratio:1;border:1px solid #879aa1;border-radius:6px;image-rendering:pixelated;background-size:2400% 1500%;background-repeat:no-repeat}}.spot-row{{display:flex;align-items:center;gap:12px;flex-wrap:wrap;margin:15px 0}}.spot-row select{{width:auto;max-width:100%;margin:0}}#position{{font-variant-numeric:tabular-nums;font-size:13px}}
#file-query{{padding:8px;font:inherit;border:1px solid #aebebd;border-radius:6px;max-width:100%}}
#files{{max-height:440px;overflow:auto;background:white;border-radius:10px;border:1px solid #d5dfdc}}
#files details{{padding:10px 14px;overflow-wrap:anywhere;border-bottom:1px solid #d5dfdc}}#files details[open]{{background:#f0f7f5}}
#files button{{font:inherit;color:#075b74;cursor:pointer;background:none;border:0;text-decoration:underline;padding:0;text-align:left}}
</style>
<div class="eyebrow">KANIVET / NATIVE DESKTOP &nbsp; • &nbsp; OFFLINE REVIEW</div>
<h1>What changed when we clicked</h1>
<p>Electron <code>{electron['revision'][:10]}</code> and Rune <code>{review['nativeRevision'][:10]}</code> on macOS. This preview still has functional and visual differences. No live Kubernetes API, cloud provider or terminal session was needed.</p>
<div class="stats">
<div>Rune transitions<b>{states['passed']:,}</b><small>{len(routes)} routes · two layouts</small></div>
<div>Electron checks<b>{ref['passed']} / {ref['planned']}</b><small>{ref['journeys']} journeys · {ref['distinctTargets']} targets</small></div>
<div>Synthetic tests<b>{len(native['tests'])}</b><small>Includes restore, scope and stale responses</small></div>
<div>Exact image matches<b>{sum(r['changed']==0 for r in frames)} / {len(frames)}</b><small>Unmasked full windows at 2×</small></div>
</div>
<h2>How to read the counts</h2>
<p>Rune replayed {len(rr)//2} cases at 1440 × 900 in dark mode and 900 × 560 in light mode. {len(passes)} distinct keys passed in at least one route. The starting views contain {len(mounted_keys)} distinct keys. Of those, {len(verified_mounted)} have a verified transition. An additional {len(other_hits)} successful keys appear outside the starting inventory. Fixtures, widths and repeated rows contribute separate checks. Keys can repeat on different screens. Each transition starts from a fresh workspace, uses actual pointer events and verifies the state change.</p>
<p>Electron replayed {ref['confirmedClicks']} clicks, {ref['confirmedPointerDownOnly']} pointer-down activations, {ref['confirmedSecondary']} context menus and {ref['confirmedTypeahead']} keyboard selections at 1440 × 900. Its isolated renderer blocked {safety['blockedReads']} reads, {safety['blockedContextSync']} MCP context updates and {safety['blockedStatusQueries']} batch health requests before transport. Rune ran without networking or subprocesses. No production or lab cluster was contacted.</p>
<p>The independent button suites have different scopes. The continuous replay pairs the same tasks across both clients. Each captured reference frame has a corresponding Rune screenshot. Many individual steps have state assertions only. Neither covers every workflow, platform or data source.</p>
<h2>Continuous journeys</h2>
<p>Rune replayed {ref['journeys']} reference journeys twice, once in each layout. Each starts from fresh synthetic data. Later steps inherit state from every earlier step in that journey. Both clients passed their own assertions on {sequence_ok} of {len(paired)} paired rows. The compact run reuses the 1440-pixel Electron reference. These checks are separate from the independent button count.</p>
<p>The comparison uses the same tasks and input strings. Controls and measurements can differ. Both use History and Overview inside the inspector. Shift-click is recorded with the key in Rune and the modifier flag in Electron. Rune uses an outside click to close topology filters and an extra menu step for the narrow minimap. <a href="journeys.csv">Compare both assertions and observed values</a></p>
<p>The Network comparison matched {len(network)} report states across both layouts. It checks isolation filters, policies, traffic windows, values and Path check handoffs. Namespace changes use keyboard selection in Electron and a menu click in Rune. Path results come from a local snapshot. <a href="network.csv">Compare both reports</a></p>
<details><summary>Inspect all paired steps</summary><div style="overflow:auto;max-height:560px">
<table style="min-width:880px;overflow-wrap:anywhere"><thead><tr><th>Width</th><th>Step</th><th>Electron observation</th><th>Rune actions</th><th>Rune check</th><th>Result</th></tr></thead><tbody>{table_rows}</tbody></table>
</div></details>
{file_evidence}
{trend}
<h2>Corrections and follow-up</h2>
<ol>
<li><strong>Port forwards.</strong> Search for <code>network.reopen</code> in the file view to inspect the open destination menu. Compare <code>network.service</code> to check that the form keeps its height after reopening the Service with port 80. The comparison covers selecting and clearing a destination. Tests use synthetic registry rows. A real port listener, address launch and clipboard remain untested.</li>
<li><strong>Pane controls.</strong> Split, close, try to close the remaining pane, then split again and close the original side. Both orientations have a five-step journey. Click a captured step under ResourceList.tsx to inspect the controls and sidebar.</li>
<li><strong>Compare.</strong> The inspector chooser opens an empty second reference or the same object in another available fixture context. Test the live availability of Last applied and Helm in a disposable lab. Paired captures include drift on both sides, Inline and the empty selector.</li>
<li><strong>Changes.</strong> The offline cases cover five ranges, four filters, pausing and opening resource history. Check localization, real service timing, focus order and list scrolling with long groups.</li>
<li><strong>Spaces.</strong> Search across soft-wrapped terminal text and local image previews use synthetic data. Test remote sessions, reconnection, worktrees, image protocols and large repositories separately.</li>
<li><strong>Sidebar and history.</strong> The initial replay found 25 wrong destinations. All six default categories now resolve their resource rows to lists. An in-memory receiver checks watch and detail requests, including autoscaling/v2, scoped namespaces and cluster-wide reads. Check real discovery, retries, load metrics and counts in a disposable lab.</li>
<li><strong>Inspectors.</strong> Role and binding links, direct table selection, permission paths and rule filtering now have dedicated checks. Compare independent Access page flows, permission errors, linked Events and narrow layouts.</li>
<li><strong>Controls.</strong> Check the revised Containers sort, compact Helm and Argo headers, shortcut filtering, Back and Forward, and the empty graph reset. Edit a shortcut and cancel capture. The replay verifies shortcut conflicts without saving and Shift-click ranges in both directions. Check context menus and tab moves under a live watch.</li>
<li><strong>Terminal.</strong> Search, match navigation, highlights and keyboard controls run against synthetic output. Review soft wrapping, regex differences, text selection, tabs, splits and sustained throughput.</li>
<li><strong>Reconnect.</strong> The sign-in prompt and disabled contexts have synthetic tests. Real login, disabling and watch release still need a disposable lab. No credential helper ran.</li>
<li><strong>Inspector drafts.</strong> Fix opens a chooser. Cancel returns to an unseeded message, or to the previous diagnosis. Offline tests exercise draft editing, reset, independent comparison cards, Secret masking and stale replies. Proposal submission, dry-run, approval, rejection and recovery still require work.</li>
<li><strong>Network.</strong> Compare the path checker and its verdict for checkout to cart. Check scope, protocol, policy drilldown, traffic handoff, named ports, swaps, pinning and both split directions. Review or detach a path attachment without sending it. The probe review, label toggle and cancellation are local. No active probe or tunnel ran.</li>
<li><strong>Workflows.</strong> Test the cost, sizing, certificate, upgrade and health views against synthetic data. Review Markdown, suggestions and repository diffs. The tests cover selected in-memory results, including grouped topology search, viewing renamed files and navigating multiple patch hunks. Live account access and persistence remain outside the audit.</li>
<li><strong>Desktop recovery.</strong> The additional isolated tests cover failed-pane recovery, node action dialogs, code review, diagnosis navigation, local client setup review and terminal splits. These tests run against in-memory state and disconnected channels.</li>
<li><strong>Visual follow-up.</strong> Review the largest differences first. The Pod More menu now has five secondary actions. The menu no longer duplicates actions from the inspector. Closing it suppresses the tooltip until the pointer leaves the trigger. Check attachment previews, the fix chooser, composer spacing and Compare.</li>
</ol>
<p><strong>Source review</strong> · {len(components)} Electron files · {' · '.join(f'{v} {escape(k.lower())}' for k,v in sorted(review_counts.items()))}. <a href="components.csv">Open the component backlog</a>.{source_link}</p>
<details {'' if review_counts['Missing'] else 'hidden'}><summary>Show the {review_counts['Missing']} files with missing workflows</summary><table><thead><tr><th>Electron source</th><th>Outstanding work</th></tr></thead><tbody>{missing}</tbody></table></details>
<p>Partial files can also contain missing controls. The component report tracks each named renderer separately. No entire application workflow has been certified from these counts.</p>
<h2>Sidebar counts and namespace selection</h2>
<p>All {len(badges)} paired states matched the fixture and each other at the two Rune widths. They include {sum(r[3] for r in badges)} count badges across repeated views. The resource list changes from 13 Pods to 9 in shop and returns to 13. The sidebar stays at 13 for Pods and 7 for deployments. A known zero for secrets stays distinct from a missing count. <a href="badges.csv">Inspect counts by step</a></p>
<h2>Disconnected and stale lists</h2>
<p>Both clients showed the same title, message and 13 cached rows across {len(failures)} paired states. These cover service loss, a dropped stream, syncing, a failed watch and Retry now. On retry the header changes to 0 items, all 13 cached rows stay visible and the syncing notice appears after the quiet period. No live reconnect was attempted. <a href="list-states.csv">Inspect matched messages</a></p>
<h2>Pointer replay results</h2>
<p>{states['failed']} failed · {states['preexisting']} already true · {states['blocked']} blocked · {states['preserved']} focus checks with preserved content · {states['observed']} clicks without a verified transition · {states['disabled']} disabled-state checks without clicks.</p>
<section {'hidden' if not unresolved else ''}><table><thead><tr><th>Route</th><th>Control</th><th>Width</th><th>Result</th><th>Expected or reason</th></tr></thead><tbody>{samples}</tbody></table></section>
<p>{len(excluded)} distinct keys were excluded for writes or external effects. {unkeyed} inventory entries lacked a stable key. {len(ids)} other stable keys still need review in these mounted views. The <a href="inventory.csv">inventory by label and key</a> includes controls behind dialogs, disabled controls and unkeyed elements. It does not cover every screen. No save, submission, credential operation, clipboard action, export, terminal input or live mutation was authorized by this audit.</p>
<p class="muted">{escape(' · '.join(ids))}</p>
<h2>Visual comparison</h2>
<p>Select a state and drag the slider to compare the same location in both applications. Open either image to inspect its original pixels. Percentages measure the share of the entire window that changed. The second measure counts pixels where the largest channel difference exceeds 8 on a 0 to 255 scale. Neither measure is a percentage of functional parity.</p>
<select aria-label="Screen to compare" id="state">{buttons}</select>
<div class="drag"><b>Electron</b><input aria-label="Electron and Rune split position" type="range" id="split" min="0" max="100" step="0.1" value="50"><b>Rune</b></div>
<div class="swipe"><img id="back" alt="Rune comparison"><img id="front" alt="Electron comparison"><span id="divider"></span></div>
<h3>Inspect a 120 × 120 pixel region</h3>
<p>Choose one of the three most changed regions, or click the large image to inspect any spot. Coordinates start at the upper left of the original PNG. The rankings use a fixed grid of 360 regions and the same threshold as the full image. <a href="regions.csv">Download the ranked regions</a></p>
<div class="spot-row"><select id="spot" aria-label="Region to inspect"></select><output id="position" aria-live="polite"></output></div>
<div class="lens"><div>Electron<div id="lens-el"></div></div><div>Rune<div id="lens-ru"></div></div><div>Difference<div id="lens-delta"></div></div></div>
<details class="mask"><summary>Show changed pixels</summary><p>Coral marks differences above eight levels in at least one channel. Blue-gray marks smaller changes. Identical pixels are dark. Open the map for the original resolution.</p>
<a id="delta"><img alt="Pixel difference map"></a></details>
<div class="photos">
<div>Electron<a id="el"><img alt="Electron screenshot"></a></div>
<div>Rune<a id="ru"><img alt="Rune screenshot"></a></div></div>
<details><summary>All image measurements</summary><table><tr><th>Frame</th><th>Any difference</th><th>Difference above 8</th></tr>{pixel_rows}</table></details>
<h2>Evidence</h2>
<p>Tables &nbsp; <a href="native.csv">Rune</a> · <a href="reference.csv">Electron</a> · <a href="reference-inventory.csv">Electron inventory</a> · <a href="pixels.csv">Screenshots</a></p>
<p>Raw results &nbsp; <a href="native.json">Rune events</a> · <a href="routes.json">Action list</a> · <a href="electron.json">Electron events</a> · <a href="pixels.json">Image measurements</a></p>
<p>Review notes &nbsp; {links}</p>
<script>
const dropdown = document.getElementById('state');
function show() {{
 for (const [id, prefix] of [['el','electron'], ['ru','native'], ['delta','delta']]) {{
  const a = document.getElementById(id);
  a.href = a.firstElementChild.src = prefix + '-shots/' + dropdown.value + '.png';
 }}
}}
const split=document.getElementById('split');
split.oninput = () => {{
 document.getElementById('front').style.clipPath='inset(0 '+(100-Number(split.value))+'% 0 0)';
 document.getElementById('divider').style.left=split.value+'%';
}};
const regions = {json.dumps(regions)};
const spot=document.getElementById('spot');
const preview=document.querySelector('.swipe');
function inspectAt(x,y) {{
 x=Math.max(0,Math.min(2760,Math.round(x)));
 y=Math.max(0,Math.min(1680,Math.round(y)));
 document.getElementById('position').textContent='x '+x+' – '+(x+119)+'   ·   y '+y+' – '+(y+119);
 for (const id of ['el','ru','delta']) {{
  const lens=document.getElementById('lens-'+id);
  lens.style.backgroundImage='url("'+document.getElementById(id).getAttribute('href')+'")';
  lens.style.backgroundPosition=(100*x/2760)+'% '+(100*y/1680)+'%';
 }}
}}
spot.onchange=()=>{{
 const r=regions[dropdown.value][Number(spot.value)];
 if(r) inspectAt(r.x,r.y);
}};
preview.onclick=e=>{{
 const b=preview.getBoundingClientRect();
 spot.selectedIndex=-1;
 inspectAt((e.clientX-b.left)/b.width*2880-60,(e.clientY-b.top)/b.height*1800-60);
}};
function update() {{
 show();
 const ranked=regions[dropdown.value];
 spot.replaceChildren(...ranked.map((r,i)=>new Option('Region '+(i+1)+' · '+(100*r.over8/14400).toFixed(1)+'% over 8',i)));
 if(ranked.length)spot.onchange();else inspectAt(1380,840);
 document.getElementById('front').src=document.getElementById('el').href;
 document.getElementById('back').src=document.getElementById('ru').href;
}}
dropdown.onchange=update; update(); split.oninput();
for(const button of document.querySelectorAll('button[data-frame]')) {{
 button.onclick = () => {{
   dropdown.value = button.dataset.frame;
   update();
   dropdown.focus();
   dropdown.scrollIntoView({{block:'start'}});
 }};
}}
</script></html>"""
(DEST/'index.html').write_text(html)
