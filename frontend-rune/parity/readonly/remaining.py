"""Group unpaired Electron files by area without counting indirect coverage."""
import csv
import re
from collections import Counter, defaultdict
from html import escape
from pathlib import Path
from string import Template

PLAN = [
    ('Clusters, groups and cloud accounts','Use two fixture contexts with duplicate resource names and distinct counts. Check Quick Find, group expansion, list navigation, Escape and stale results after switching. Keep authentication, saving and import out of this run.'),
    ('Workspace, sidebar and tables','Open two isolated fixture tabs. Split, switch the resource kind and close one pane. Check the surviving tab, focus, selected kind and every visible count. Repeat at compact width and with an in-memory restore.'),
    ('Inspectors, history, YAML and logs','Use fixture data to compare read-only detail rows, links, empty states, history, find and dismissal. Protect the current selection on return. Do not start a shell or open a real file.'),
    ('Network, topology and access','Use synthetic targets and recorded authorization states. Check selection, keyboard traversal, sorting and returning to the same selection. Do not submit a probe or open a port.'),
    ('Spaces and AI','Use prerecorded sessions and model replies. Verify filtering, navigation and review dismissal. Do not invoke tools, create a worktree, send a prompt or approve a proposal.'),
    ('Health, delivery and cost','Use fixed reports, filters and drilldowns. Check empty, warning and error states. Skip exports, resource changes, scans and reconciliation.'),
    ('Shared controls and platform','Use a fresh offline profile. Check focus order, clipping, cancellation and closed-state recovery at both sizes. Leave all preferences, external links, updates and destructive controls untouched.'),
]


def group(file):
    path = file.removeprefix('components/')
    if re.search(r'^(cloud/|(?:Quick)?Cluster|GroupForm|(?:AWS|Azure|GCP)Icon|ConnectionStatus|DisconnectedOverlay)', path):
        return 0
    if re.search(r'^(App\.|Layout|Resource(?:Cell|Row|List|Selector)|CommandPalette|ListFreshness|ScrollContainer|Terminal|common/(?:NamespaceSelector|Tab|Resource|Terminal)|utils/(?:columnFormatters|nodeColumns|resourceColumnValues))', path):
        return 1
    if re.search(r'^(?:detailView/|changes/|incidents/|metrics/|Container|Node|Pod|Workload|DeploymentLogs|OwnerLink|Resource(?:Link|Detail)|DetailView|YamlEditor|APIResourceDefinitionView|Environment|ServiceAccountLink)', path):
        return 2
    if re.search(r'^(?:access/|network/|topology/|certs/|ServicePorts)', path):
        return 3
    if re.search(r'^(?:ai/|spaces/)', path):
        return 4
    if re.search(r'^(?:health/|gitops/|rightsizing/|finops/|upgrade/|cnpg/|images/|integrations/|Argo|Helm|Crossplane)', path):
        return 5
    return 6


def link(url, label):
    if not url.startswith('https://github.com/kanivet-ai/kanivet-oss/blob/'):
        raise ValueError(f'Unexpected audit link {url}')
    return f'<a rel="noreferrer" target="_blank" href="{escape(url)}">{escape(label)}</a>'


def describe(row, controls):
    name = row['Electron source']
    label = escape(name.removeprefix('components/'))
    native = row['Related native links'].splitlines()
    links = [link(row['Electron link'], 'Electron source')]
    links.extend(link(url, url.split('/')[-1]) for url in native)
    state = escape(row['Review'])
    detail = [
        f'<details data-group="{group(name)}" data-review="{state}" data-count="{len(controls)}">',
        f'<summary><span>{label}</span><small>{state} · {len(controls)} sites</small></summary>',
        f'<p>{escape(row["Finding"])}</p><p>{" · ".join(links)}</p>',
    ]
    if controls:
        detail.append('<section><table><thead><tr><th>Line</th><th>Component</th>'
                      '<th>Element / label</th><th>Handlers</th></tr></thead><tbody>')
        for c in controls:
            cells = [link(c['Electron link'], c['Line']), escape(c['Owner']),
                     escape(c['Element'] + ' ' + c['Label or expression']), escape(c['Handlers'])]
            detail.append('<tr><td>' + '</td><td>'.join(cells) + '</td></tr>')
        detail.append('</tbody></table></section>')
    else:
        detail.append('<p>Check composition and interactions supplied by children or hooks.</p>')
    return ''.join(detail) + '</details>'


def write_remaining(dest, review):
    def read(name):
        with (dest / name).open(newline='') as stream:
            return list(csv.DictReader(stream))

    files = read('source/files.csv')
    sites = defaultdict(list)
    for item in read('source/controls.csv'):
        sites[item['Electron source']].append(item)
    evidence = {r['Electron source']: r for r in read('file-evidence.csv')}
    if set(evidence) != {f['Electron source'] for f in files}:
        raise ValueError('File evidence and component audit disagree')
    pending = []
    counts = Counter()
    for f in files:
        name = f['Electron source']
        if f['Review'] != evidence[name]['Review'] or int(f['Interaction candidates']) != len(sites[name]):
            raise ValueError('Inconsistent inventory for ' + name)
        if f['Review'] != 'Support' and not int(evidence[name]['Assigned steps']):
            pending.append(f)
            counts[group(name)] += 1
    pending.sort(key=lambda f: (group(f['Electron source']), f['Review'] != 'Unverified',
                                -int(f['Interaction candidates']), f['Electron source']))
    with (dest / 'remaining.csv').open('w', newline='') as stream:
        writer = csv.writer(stream)
        writer.writerow(['Area', 'Electron source', 'Review', 'Candidate sites', 'Named renderers',
                         'Proposed offline checks for area', 'File review', 'Electron link', 'Related native links'])
        for f in pending:
            name = f['Electron source']
            title, note = PLAN[group(name)]
            writer.writerow([title, name, f['Review'], len(sites[name]), f['Named renderers'], note,
                             f['Finding'], f['Electron link'], f['Related native links']])
    layout = Template(Path(__file__).with_name('remaining.template.html').read_text())
    assignments = [int(f['Assigned steps']) for f in evidence.values()]
    html = layout.substitute(
        electron=review['revision'][:7], native=review['nativeRevision'][:7],
        steps=sum(assignments), covered=sum(bool(n) for n in assignments), remaining=len(pending),
        support=sum(f['Review'] == 'Support' for f in files),
        areas=''.join(f'<option value="{i}">{escape(t)} ({counts[i]})</option>' for i, (t, _) in enumerate(PLAN)),
        notes=''.join(f'<aside id="a{i}"><b>{escape(t)}</b> {escape(n)}</aside>' for i, (t, n) in enumerate(PLAN)),
        details=''.join(describe(f, sites[f['Electron source']]) for f in pending),
    )
    (dest / 'remaining.html').write_text(html)
