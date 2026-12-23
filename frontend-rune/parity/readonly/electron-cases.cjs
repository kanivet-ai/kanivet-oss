// Deliberate action list. No automatic clicks from a DOM crawl or negative keyword list.
// selector|visible name resolves exactly one target. The target must also win the hit test.
const plan = [];
function route(scene, scope, source, describe) {
  const actions = [];
  const step = (id, selector, check, nativeKey, extra = {}) =>
    actions.push({ id: scope + '.' + id, selector, check, nativeKey, ...extra });
  describe(step);
  plan.push({ scene, scope, source, actions });
}
const n = (selector, count = 1) => [selector, 'count', count];
const attr = (selector, key, expected) => [selector, key, expected];
const checked = (selector, value) => attr(selector, 'checked', value);
const press = (selector, value) => attr(selector, 'aria-pressed', String(value));
const fold = (selector, value) => attr(selector, 'aria-expanded', String(value));
const txt = (selector, value) => attr(selector, 'text', value);
const exists = (selector) => n(selector);
const gone = (selector) => n(selector, 0);
const on = (selector, value) => attr(selector, 'lv-on', value);
const modal = (name) => '.cluster-selector-modal-tab|' + name;
const cloud = (name) => '.cloud-tab|' + name;
const profile = '.cloud-profile-item input';
const aws = '.cloud-profile-group .cloud-profile-item';
const logs = '.lv-root ';

route('picker', 'quick', 'QuickClusterSearch.tsx', (s) => {
  s('one', '.quick-search-input', n('.quick-search-name', 1), 'picker-search', { type: 'demo-west' });
  s('empty', '.quick-search-input', txt('.quick-search-empty', 'No matching clusters'), 'picker-search', { type: '404' });
  s('groups', modal('Manage Groups'), n('.cluster-item', 3), 'picker-tab-1');
  s('available', '.cluster-search-input', txt('.unassigned-count', '1'), 'group-search', { type: 'demo-west' });
  s('none', '.cluster-search-input', txt('.no-unassigned', 'No matching clusters'), 'group-search', { type: '404' });
  s('reset', modal('Quick Find'), n('.quick-search-name', 3), 'picker-tab-0');
});
route('members', 'members', 'ClusterGroup.tsx', (s) => {
  const groups = '.cluster-group';
  s('open', modal('Manage Groups'), n(groups, 2), 'picker-tab-1');
  s('fold', groups + ' .group-header', gone(groups + ' .cluster-item'), 'group-7', {index: 0});
  s('empty', groups + ' .group-header', txt(groups + ' .group-clusters', 'Drag clusters here'), 'group-8', {index: 1});
  s('close', groups + ' .group-header', gone(groups + ' .group-clusters'), 'group-8', {index: 1});
  s('unfold', groups + ' .group-header', n(groups + ' .cluster-item', 2), 'group-7', {index: 0});
  s('alias', groups + ' .cluster-edit-btn', attr('.cluster-name-input', 'value', 'East lab'), 'alias-demo-east', {index: 0, hover: true});
});
// Each draft is the final action in its own window. Never blur, submit, or edit.
route('members', 'rename', 'ClusterGroup.tsx', (s) => {
  s('open', modal('Manage Groups'), n('.cluster-group', 2), 'picker-tab-1');
  s('edit', '.cluster-group .group-edit-btn', attr('.group-name-input', 'value', 'Engineering'), 'rename-7', {index: 0, hover: true});
});
route('pods', 'namespace', 'common/NamespaceSelector.tsx', (s) => {
  const trigger = '.ns-trigger-input', rows = '.ns-options-scroll .ns-option';
  s('open', trigger, n(rows, 5), 'namespace');
  s('search', trigger, n(rows, 1), 'picker-search', { type: 'shop' });
  s('choose', rows, attr(trigger, 'placeholder', 'shop'), 'choice-shop');
  s('reopen', trigger, exists('.ns-option.selected .ns-option-text|shop'), 'namespace');
  s('all', '.ns-option.all', attr(trigger, 'placeholder', 'All namespaces'), 'ns-choice-all');
});
route('pods', 'palette', 'CommandPalette.tsx', (s) => {
  const chips = '.command-palette-filter-chip';
  s('open', '.tab-bar [aria-label="Search"]', exists('.command-palette-input'), 'find');
  s('query', '.command-palette-input', n(chips, 2), 'command-input', { type: '>compare' });
  s('commands', chips + ':last-child', exists(chips + ':last-child.active'), 'command-filter-Commands');
  s('all', chips + ':first-child', exists(chips + ':first-child.active'), 'command-filter-All');
  s('contexts', '.command-palette-context-button', n('.command-palette-context-option', 4), 'command-context');
  s('hide', '.command-palette-context-button', gone('.command-palette-context-dropdown'), 'command-context');
});
route('pods', 'categories', 'CommandPalette.tsx', (s) => {
  const chip = '.command-palette-filter-chip';
  s('open', '.tab-bar [aria-label="Search"]', exists('.command-palette-input'), 'find');
  s('list', '.command-palette-input', n(chip, 3), 'command-input', { type: '>' });
  s('network', chip + ':last-child', n('.command-palette-result', 4), 'command-filter-Network');
  s('all', chip + ':first-child', exists(chip + ':first-child.active'), 'command-filter-All');
});
route('pods', 'indexed', 'CommandPalette.tsx', (s) => {
  const context = '.command-palette-context-option';
  s('open', '.tab-bar [aria-label="Search"]', exists('.command-palette-input'), 'find');
  s('query', '.command-palette-input', n('.command-palette-result-name', 2), 'command-input', { type: 'checkout' });
  s('contexts', '.command-palette-context-button', n(context, 4), 'command-context');
  s('east', 'label' + context + '|demo-east', checked('label' + context + ':has([title="demo-east"]) input', true), 'command-context-0');
  s('reset', 'div' + context, checked('div' + context + ' input', true), 'command-context-all');
  s('hide', '.command-palette-context-button', gone('.command-palette-context-dropdown'), 'command-context');
});
route('pods', 'tabmenu', 'common/TabContextMenu.tsx', (s) => {
  s('open', '.resource-list-tab-wrapper .resource-list-tab', n('.tab-context-menu .context-menu-item', 8),
    'active-list', { activation: 'contextmenu' });
  s('split', '.tab-context-menu .context-menu-item|Split Right', n('.center-pane-split-leaf', 2), 'tab-split-right');
  s('close', '.close-pane-button', n('.center-pane-split-leaf', 1), 'list-1-close-pane');
});
// The category remains clickable while disconnection masks the resource list.
// Check the actual message separately so a usable sidebar cannot hide a missing overlay.
for (const scene of ['offline', 'dropped', 'syncing', 'stale']) {
  route(scene, scene, 'TreeNode.tsx', (s) => {
    s('collapse', '.tree-node-level-0 .tree-node-label|Workloads', gone('.tree-node-label|pods'), 'workloads');
    if (scene === 'stale') {
      s('retry', '.list-freshness-retry', exists('.list-freshness-banner--syncing'), 'retry-list-now');
    }
  });
}
route('picker', 'groups', 'ClusterSelector.tsx', (s) => {
  s('open', modal('Manage Groups'), n('.cluster-item', 3), 'picker-tab-1');
  s('form', 'button.add-group-btn', exists('.new-group-form input'), 'new-group');
  s('cancel', '.new-group-form button.cancel-btn[title="Cancel"]', gone('.new-group-form'), 'cancel-group');
  s('quick', modal('Quick Find'), n('.quick-search-name', 3), 'picker-tab-0');
});
route('picker', 'cloud', 'CloudDiscovery.tsx', (s) => {
  s('open', modal('Cloud Discovery'), n(aws, 2), 'picker-tab-2');
  const expander = '.cloud-profile-group .cloud-expand-btn';
  s('collapse', expander, gone(aws), 'source-config');
  s('expand', expander, n(aws, 2), 'source-config');
  for (const [i, name] of ['east', 'west'].entries()) {
    const sel = aws + ':nth-child(' + (i + 1) + ') input';
    s(name, sel, checked(sel, true), 'source-aws-demo-' + name);
  }
  const all = '.cloud-profile-group-header input';
  s('none', all, n(aws + ' input:checked', 0), 'select-config');
  s('all', all, n(aws + ' input:checked', 2), 'select-config');
  const add = 'button[title="Add an AWS access portal"]';
  s('add-portal', add, exists('select[aria-label="Identity Center region"]'), 'add-portal');
  s('hide-portal', add, gone('select[aria-label="Identity Center region"]'), 'add-portal');
  for (const [tab, key, id] of [
    ['GCP', 'gcp', 'demo-project'],
    ['Azure', 'azure', 'demo-subscription'],
  ]) {
    s(key, cloud(tab), exists('.cloud-tab.active|' + tab), key);
    s(key + '-remove', profile, checked(profile, false), 'source-' + key + '-' + id);
    s(key + '-restore', profile, checked(profile, true), 'source-' + key + '-' + id);
  }
  s('aws', cloud('AWS'), n(aws + ' input:checked', 2), 'aws');
  s('close', '.cluster-selector-modal-close', gone('.cluster-selector-modal'), 'cancel');
});
route('pods', 'accounts', 'CloudAccountsMenu.tsx', (s) => {
  // Radix DropdownMenu.Trigger opens on pointerdown, consuming the click.
  s('open', '.cloud-accounts-trigger', n('.cloud-account-row', 2), 'accounts', { activation: 'pointerdown' });
  s('form', '.cloud-accounts-header button', exists('.cloud-accounts-add input'), 'add-portal');
  s('cancel', '.cloud-accounts-add-actions button|Cancel', gone('.cloud-accounts-add'));
});
route('pods', 'shell', 'TabBar.tsx', (s) => {
  s(
    'show',
    '.tab-bar [aria-label="Show controls"]',
    exists('.tab-bar [aria-label="Hide controls"]'),
    'toggle-controls',
  );
  s(
    'hide',
    '.tab-bar [aria-label="Hide controls"]',
    exists('.tab-bar [aria-label="Show controls"]'),
    'toggle-controls',
  );
  s('search', '.tab-bar [aria-label="Search"]', exists('.command-palette-input'), 'find');
});
route('pods', 'new-tab', 'TabBar.tsx', (s) => {
  s('open', '.tab-add-btn', exists('.cluster-selector-modal'), 'new-tab');
  s('dismiss', '.cluster-selector-modal-close', gone('.cluster-selector-modal'), 'cancel');
});
route('pods', 'shortcuts', 'KeyboardShortcutsEditor.tsx', (s) => {
  s(
    'show',
    '.tab-bar [aria-label="Show controls"]',
    exists('.tab-bar [aria-label="Hide controls"]'),
    'toggle-controls',
  );
  s('open', '.tab-bar [aria-label="Keyboard shortcuts"]', exists('.kse-modal'), 'shortcuts');
  s('search', '.kse-search-input', exists('.kse-search-clear'), null, { type: 'logs' });
  s('clear', '.kse-search-clear', gone('.kse-search-clear'));
  s('edit', '.kse-edit-btn', exists('.kse-edit-input'), 'edit-shortcut-tree.search', { index: 0, hover: true });
  s('cancel', '.kse-cancel-btn', gone('.kse-edit-input'), 'cancel-shortcut');
  s('close', '.kse-close', gone('.kse-modal'));
});
route('pods', 'sections', 'TreeSidebar.tsx', (s) => {
  for (const group of ['Resources', 'Investigate', 'Assurance', 'Cost', 'Integrations']) {
    const sel = '.tree-section-header|' + group;
    const key = 'section-' + (group === 'Investigate' ? 'insights' : group.toLowerCase());
    s(group + '-close', sel, fold(sel, false), key);
    s(group + '-open', sel, fold(sel, true), key);
  }
});
route('pods', 'tree', 'TreeNode.tsx', (s) => {
  for (const [name, key, child] of [
    ['Workloads', 'workloads', 'pods'],
    ['Networking', 'networking', 'services'],
    ['Config', 'config', 'configmaps'],
    ['Storage', 'storage', 'persistentvolumeclaims'],
    ['Access Control', 'rbac', 'clusterroles'],
    ['Cluster', 'cluster', 'nodes'],
  ]) {
    const sel = '.tree-node-level-0 .tree-node-label|' + name;
    const label = '.tree-node-label|' + child;
    const open = key !== 'workloads';
    s(key + (open ? '-open' : '-close'), sel, n(label, +open), key);
    s(key + (open ? '-close' : '-open'), sel, n(label, +!open), key);
  }
});
route('pods', 'network', 'network/NetworkPage.tsx', (s) => {
  const view = (name) => '.net-views [role=tab]|' + name;
  s('open', '.tree-node-label|Network', attr(view('Path check'), 'aria-selected', 'true'), 'Network');
  for (const [id, label] of [['coverage','Policy coverage'], ['traffic','Traffic'], ['forwards','Port forwards'], ['path','Path check']]) {
    const sel = view(label);
    s(id, sel, attr(sel,'aria-selected','true'), 'net-' + id);
    if (id === 'forwards') {
      const option = '.net-picker-option';
      s('create', '.pf-tools button|New forward', exists('.pf-form'), 'pf-new');
      s('find', '.pf-form .net-picker-input', n(option, 1), 'pf-query', {type:'cart'});
      s('service', option, attr('.pf-form .net-picker-value', 'contains', 'cart'), 'pf-target-0', { index: 0, activation: 'pointerdown' });
      s('reopen', '.pf-form .net-picker-value', n(option, 2), 'pf-destination');
      s('pod', option, attr('.pf-form .net-picker-value', 'contains', 'auth'), 'pf-target-1', { index: 1, activation: 'pointerdown' });
      s('clear', '.pf-form .net-picker-clear', gone('.pf-form .net-picker-value'), 'pf-clear');
      s('cancel', '.pf-form button|Cancel', gone('.pf-form'), 'pf-cancel');
    }
  }
});
function reportView(s, tab, body) {
  s('open', '.tree-node-label|Network', exists('.net-checker'), 'Network');
  s('report', '.net-views [role=tab]|' + tab, exists(body), tab === 'Traffic' ? 'net-traffic' : 'net-coverage');
}
route('pods', 'isolation', 'network/CoverageView.tsx', (s) => {
  reportView(s, 'Policy coverage', '.net-coverage');
  const select = (name, label, key) => {
    const button = '.net-coverage .net-filter button|' + label;
    s(name, button, press(button, true), key);
  };
  select('open-only', 'Open 0', 'net-isolation-open');
  select('partial', 'Partly isolated 1', 'net-isolation-partial');
  select('isolated', 'Isolated 0', 'net-isolation-isolated');
  select('all', 'All 1', 'net-workloads');
  s('source', '.net-coverage button|Check path', attr('.net-checker .net-picker-value', 'contains', 'checkout'), 'net-check-from-0');
});
route('pods', 'rates', 'network/TrafficView.tsx', (s) => {
  reportView(s, 'Traffic', '.net-traffic');
  for (const window of ['15m','1h','5m']) {
    const button = '.net-traffic .net-filter button|' + window;
    s(window, button, press(button, true), 'net-' + window);
  }
  s('check', '.net-table--flows .ap-btn|Check path', n('.net-strip-node', 3), 'net-flow-check-0');
});
route('pods', 'net-scope', 'network/NetworkPage.tsx', (s) => {
  reportView(s, 'Policy coverage', '.net-coverage');
  const field = '.net-header-actions select.net-ns-select';
  const ns = (id, value) => s(id, field, [field, 'scope', value], 'net-namespace-' + value, { activation: 'typeahead' });
  ns('platform', 'platform');
  s('traffic', '.net-views [role=tab]|Traffic', txt('.net-traffic .net-empty-text','No traffic in this window.'), 'net-traffic');
  ns('shop', 'shop');
  s('coverage', '.net-views [role=tab]|Policy coverage', exists('.net-coverage .net-table--policies'), 'net-coverage');
  ns('reset', '');
});
route('pods', 'path', 'network/TargetPicker.tsx', (s) => {
  s('open', '.tree-node-label|Network', exists('.net-checker'), 'Network');
  const from = '.net-picker-input[aria-label="From"]', to = '.net-picker-input[aria-label="To"]';
  s('from',from, n('.net-picker-option',1),'net-source',{type:'checkout'});
  s('checkout','.net-picker-option',attr('.net-picker-value','contains','checkout'),'net-target-0',{ index: 0, activation: 'pointerdown' });
  s('to',to,n('.net-picker-option',1),'net-destination',{type:'cart'});
  s('cart','.net-picker-option', n('.net-picker-value',2),'net-target-1',{ index: 0, activation: 'pointerdown' });
  s('check','.net-form button.net-check-btn',n('.net-strip-node',3),'net-check');
  s('review', '.net-verdict-actions button|Live probe', exists('.net-probe-confirm'), 'net-probe');
  s('labels', '.net-probe-confirm input', checked('.net-probe-confirm input', false), 'probe-labels');
  s('cancel', '.ap-dialog-actions button|Cancel', gone('.net-probe-confirm'), 'probe-cancel');
});
route('pods', 'ports', 'network/TargetPicker.tsx', (s) => {
  s('open', '.tree-node-label|Network', exists('.net-checker'), 'Network');
  const from = '.net-picker-input[aria-label="From"]', to = '.net-picker-input[aria-label="To"]';
  const port = '.net-port-input';
  s('from', from, n('.net-picker-option', 1), 'net-source', {type:'auth'});
  s('auth', '.net-picker-option', attr('.net-picker-value', 'contains', 'auth'), 'net-target-0', { index: 0, activation: 'pointerdown' });
  s('to', to, n('.net-picker-option', 1), 'net-destination', {type:'checkout'});
  s('checkout', '.net-picker-option', n('.net-chip', 2), 'net-target-0', { index: 0, activation: 'pointerdown' });
  s('metrics', '.net-chip|9090 metrics', [port, 'scope', '9090'], 'net-port-chip-1');
  s('options', port, n('.ap-combobox-option', 2), 'net-port');
  s('http', '.ap-combobox-option', [port, 'scope', '8080'], 'net-port-option-0', {index: 0});
  s('swap', '.net-swap', attr('.net-picker-value', 'contains', 'checkout'), 'net-swap');
  s('clear-to', '.net-picker-clear[aria-label="Clear to"]', exists(to), 'net-clear-to');
  s('clear-from', '.net-picker-clear[aria-label="Clear from"]', exists(from), 'net-clear-from');
});
route('pods', 'path-draft', 'ai/ChatThread.tsx', (s) => {
  reportView(s, 'Traffic', '.net-traffic');
  s('check', '.net-table--flows .ap-btn|Check path', n('.net-strip-node', 3), 'net-flow-check-0');
  const prompt = 'Explain why traffic from Deployment shop/checkout to Service shop/cart is allowed: which policies decide it and what would change it.';
  s('explain', '.net-verdict-actions .ai-btn|Explain with AI', attr('.ai-composer textarea', 'draft', prompt), 'net-explain');
  s('review', '.ai-composer summary', exists('.ai-composer details[open]'), 'review-context');
  s('remove', '.ai-composer [aria-label^="Remove Path check"]', n('.ai-composer .ai-ctx-x', 1), 'detach-path');
});
route('pods', 'net-pin', 'ResourceList.tsx', (s) => {
  reportView(s, 'Policy coverage', '.net-coverage');
  const pin = 'button[aria-label="Pin preview Network"]';
  s('pin', pin, gone(pin), 'net-pin');
  s('close', 'button[aria-label="Close Network"]', gone('.net-coverage'), 'close-network');
});
for (const [direction, button] of [
  ['vertical', 'Open beside in a vertical split'],
  ['horizontal', 'Split pane horizontally'],
]) {
  route('pods', 'net-' + direction, 'ResourceList.tsx', (s) => {
    s('open', '.tree-node-label|Network', exists('.net-checker'), 'Network');
    s('split', 'button[aria-label="' + button + '"]', n('.center-pane-split-leaf', 2), 'net-split-' + direction[0]);
  });
}
route('pods', 'sorting', 'ResourceTable.tsx', (s) => {
  for (const [index, name] of [
    'Name',
    'Namespace',
    'Containers',
    'Status',
    'Ready',
    'Restarts',
    'Age',
  ].entries()) {
    const sel = '.resource-table th:nth-child(' + (index + 2) + ') .column-header';
    for (const direction of index === 0 ? ['↓', '↑'] : ['↑', '↓']) {
      s(
        name + '-' + (direction === '↓' ? 'desc' : 'asc'),
        sel,
        txt(sel, name.toUpperCase() + ' ' + direction),
        'sort-' + (index + 1),
      );
    }
  }
});
const rowcheck = (i) => '.resource-table tbody tr:nth-child(' + i + ') .checkbox-column input';
route('pods', 'selection', 'ResourceTable.tsx', (s) => {
  const all = '.resource-table thead .checkbox-column input';
  s('all', all, n('.resource-table tbody .checkbox-column input:checked', 13), 'select-all');
  s('clear', all, n('.resource-table tbody .checkbox-column input:checked', 0), 'select-all');
  s('first', rowcheck(1), checked(rowcheck(1), true), 'check-0');
  s('remove', rowcheck(1), checked(rowcheck(1), false), 'check-0');
  const count = (value) => n('.resource-table tbody .checkbox-column input:checked', value);
  s('forward', rowcheck(5), count(5), 'check-4', { shift: true });
  s('outside', rowcheck(7), count(6), 'check-6');
  s('backward', rowcheck(3), count(7), 'check-2', { shift: true });
});
route('pods', 'filter', 'ResourceList.tsx', (s) => {
  const sel = '.resource-controls input.search-input';
  s('checkout', sel, n('.resource-table tbody .checkbox-column input', 2), 'resource-search', {
    type: 'checkout',
  });
  s('clear', '.resource-controls .search-clear', n('.resource-table tbody .checkbox-column input', 13));
});
route('pods', 'compare', 'compare/ComparePage.tsx', (s) => {
  s('first', rowcheck(1), checked(rowcheck(1), true), 'check-0');
  s('second', rowcheck(2), checked(rowcheck(2), true), 'check-1');
  s('menu', '.bulk-actions-button', exists('.bulk-actions-menu .bulk-action-item|Compare'), 'bulk-actions');
  // Never rely on the menu's position: other items mutate resources.
  s('open', '.bulk-actions-menu .bulk-action-item|Compare', n('.compare-picker-name', 2), 'option-3');
  s(
    'swap',
    'button[aria-label="Swap A and B"]',
    attr('.compare-picker-name', 'first', 'shop/cart-747d9755-rfrvk'),
    'swap',
  );
  for (const [name, key] of [
    ['Status', 'includeStatus'],
    ['Metadata', 'includeMetadata'],
    ['Defaults', 'keepDefaults'],
    ['Changes only', 'changes-only'],
    ['Inline', 'inline'],
  ]) {
    const sel = '.compare-toolbar button|' + name;
    const start = name === 'Changes only';
    s(key, sel, press(sel, !start), key);
    s(key + '-reset', sel, press(sel, start), key);
  }
  for (const side of ['A', 'B']) {
    for (const src of ['Last applied', 'Helm', 'Live']) {
      const sel = '[aria-label="Source for ' + side + '"] button|' + src;
      s(
        'source-' + side + '-' + src.split(' ')[0],
        sel,
        press(sel, true),
        'compare-' + (side === 'A' ? 0 : 1) + '-' + (src === 'Last applied' ? 'last-applied' : src.toLowerCase()),
      );
      if (src === 'Helm') {
        const toggle = '.compare-toolbar button|Undeclared';
        s('drift-' + side, toggle, press(toggle, true), 'includeUndeclared');
        s('drift-' + side + '-reset', toggle, press(toggle, false), 'includeUndeclared');
      }
    }
  }
});

route('detail', 'baseline', 'compare/CompareActions.tsx', (s) => {
  s('open', 'button[title="More actions"]', exists('.header-overflow-menu:not([hidden])'), 'more');
  s('choose', '.header-overflow-menu button[aria-label="Compare"]', exists('.ap-menu-item|Compare with…'), 'compare-resource');
  s('other', '.ap-menu-item|Compare with…', n('.compare-picker-placeholder'), 'compare-with');
});

route('detail', 'inspector', 'detailView/shared/PropertyGroup.tsx', (s) => {
  for (const [title, key, opened] of [
    ['Labels', 'labels', false],
    ['Metadata', 'metadata', true],
    ['Metrics', 'inspect-group-metrics', true],
    ['Permissions', 'inspect-group-permissions', false],
    ['Containers', 'inspect-group-containers', true],
    ['Network', 'inspect-group-network', false],
    ['Specification', 'inspect-group-specification', true],
  ]) {
    const sel = '.property-group-trigger|' + title;
    s(title + '-toggle', sel, fold(sel, !opened), key);
    s(title + '-reset', sel, fold(sel, opened), key);
  }
  for (const name of ['History', 'Overview']) {
    const sel = '.chg-inspector-switch button|' + name;
    s(name, sel, attr(sel, 'aria-selected', 'true'), name === 'History' ? 'history' : 'overview-mode');
    if (name === 'History') {
      for (const title of ['Revisions', 'Edits', 'Events', 'All']) {
        const tab = '[aria-label="History filter"] button|' + title;
        s('timeline-' + title, tab, attr(tab, 'aria-selected', 'true'), 'history-filter-' + title.toLowerCase());
      }
    }
  }
  s('more', 'button[title="More actions"]', exists('.header-overflow-menu:not([hidden])'), 'more');
  s('hide', 'button[title="More actions"]', gone('.header-overflow-menu:not([hidden])'), 'more');
});
// Each menu item opens a draft with autoSend disabled. Never click Send.
for (const [what, title, prompt] of [
  ['explain', 'Explain this YAML', 'Explain the YAML of Pod shop/checkout-api-756bc8fc45-qw6vz section by section, in plain language, and point out anything unusual or risky.'],
  ['optimize', 'Optimize resources', 'Review the CPU and memory requests/limits of Pod shop/checkout-api-756bc8fc45-qw6vz against its actual usage and recommend better values.'],
  ['fix', 'Fix with AI', 'Fix what is wrong with Pod shop/checkout-api-756bc8fc45-qw6vz.'],
]) {
  route('detail', 'draft-' + what, 'ai/InspectorAI.tsx', (s) => {
    s('open', 'button[title="More actions"]', exists('.header-overflow-menu:not([hidden])'), 'more');
    const expect = what === 'fix' ? txt('.ai-fix-text', prompt) : attr('.ai-composer textarea', 'draft', prompt);
    s('prompt', '.header-overflow-menu .ai-menu-item|' + title, expect, 'draft-' + what);
    if (what === 'fix') {
      s('review', '.ai-fix summary', exists('.ai-fix details[open]'), 'fix-review');
      s('hide', '.ai-fix summary', gone('.ai-fix details[open]'), 'fix-review');
      const ask = '.ai-fix [role=tab]|Propose cluster change';
      const code = '.ai-fix [role=tab]|Prepare code change';
      s('ask', ask, attr(ask, 'data-active', 'true'), 'fix-proposal');
      s('code', code, attr(code, 'data-active', 'true'), 'fix-code');
      s('cancel', '.ai-fix-actions button|Cancel', gone('.ai-fix'), 'fix-cancel');
    }
  });
}
route('detail', 'chat', 'ai/ChatPanel.tsx', (s) => {
  s('open', '.ai-investigate-action', exists('.ai-chat-panel .ai-composer'), 'ask');
  s('review', '.ai-composer summary', exists('.ai-composer details[open]'), 'review-context');
  s('hide', '.ai-composer summary', gone('.ai-composer details[open]'), 'review-context');
  s('detach', '.ai-composer [aria-label^="Remove Pod"]', n('.ai-composer .ai-ctx-x', 1), 'detach');
  s(
    'history',
    '.ai-chat-panel button[aria-label="Past chats"]',
    attr('.ai-chat-panel', 'contains', 'No chats yet.'),
    'history-chats',
  );
  s('close', '.ai-chat-panel button[aria-label="Close AI chat"]', gone('.ai-chat-panel'));
});
route('detail', 'topology', 'topology/TopologyView.tsx', (s) => {
  s('open', 'button[aria-label="Show topology"]', n('.topo-node-name', 3), 'topology');
  const map = 'button[aria-label="Minimap"]';
  s('map', map, press(map, true), 'minimap');
  s('hide-map', map, press(map, false), 'minimap');
  const filter = 'button[aria-label="Filter"]';
  s('filters', filter, exists('.topo-filter-pop'), 'graph-filter');
  s('close', filter, gone('.topo-filter-pop'), 'graph-filter');
});
route('detail', 'dock', 'BottomDock.tsx', (s) => {
  s('logs', 'button[aria-label="View logs"]', n('.lv-text', 8), 'logs');
  s('close', '.bottom-dock button.dock-close-all', gone('.bottom-dock'), 'close-dock');
});
for (const [key, label] of [
  ['vertical', 'Open beside in a vertical split'],
  ['horizontal', 'Split pane horizontally'],
]) {
  route('pods', 'pane-' + key, 'ResourceList.tsx', (s) => {
    s('open', 'button[aria-label="' + label + '"]', n('.center-pane-split-leaf', 2), 'split-' + key[0]);
    s('close', '.close-pane-button', n('.center-pane-split-leaf', 1), 'close-pane');
    s('guard', '.close-pane-button', ['.center-pane-split-leaf', 'preserve-tab', true], 'close-pane');
    s('again', 'button[aria-label="' + label + '"]', n('.close-pane-button', 2), 'split-' + key[0]);
    s('original', '.resource-list-tabs-header:has(.resource-list-tabs-list:not(:empty)) .close-pane-button', n('.center-pane-split-leaf', 1), 'close-pane');
  });
}
route('logs', 'logs', 'logs/LogViewer.tsx', (s) => {
  for (const [key, lines] of [
    ['Error', 1],
    ['Warn', 2],
    ['Info', 5],
    ['Debug', 0],
  ]) {
    const sel = '.lv-chip-' + key.toLowerCase();
    s(key, sel, n('.lv-text', lines), key);
    s(key + '-reset', sel, n('.lv-text', 8), key);
  }
  for (const [key, title] of [
    ['previous', 'Logs from the previous'],
    ['timestamps', 'Timestamps'],
    ['wrap', 'Wrap lines'],
  ]) {
    const sel = logs + 'button[title^="' + title + '"]';
    s(key, sel, on(sel, true), key);
    s(key + '-reset', sel, on(sel, false), key);
  }
  const pause = logs + 'button[title^="Pause"]',
    resume = logs + 'button[title="Resume"]';
  s('pause', pause, exists(resume), 'pause');
  s('resume', resume, exists(pause), 'pause');
  s('search', '.lv-search input', txt('.lv-search-count', '2'), 'log-search', { type: 'connection' });
  s('next', logs + 'button[title^="Next match"]', txt('.lv-search-count', '2/2'), 'next-match');
  s('next-again', logs + 'button[title^="Next match"]', txt('.lv-search-count', '1/2'), 'next-match');
  s('back', logs + 'button[title^="Previous match"]', txt('.lv-search-count', '2/2'), 'previous-match');
  for (const [key, label] of [
    ['case', 'Match case'],
    ['regex', 'Regular expression'],
    ['only', 'Show only matching lines'],
  ]) {
    const sel = logs + 'button[title="' + label + '"]';
    s(key, sel, key === 'only' ? n('.lv-text', 2) : on(sel, true), key);
    s(key + '-reset', sel, key === 'only' ? n('.lv-text', 8) : on(sel, false), key);
  }
  const follow = logs + 'button[title="Follow latest"]';
  s('follow', follow, on(follow, true), 'follow');
  s('clear', logs + 'button[title="Clear (Esc)"]', gone('.lv-search-count'), 'clear-log-search');
});
route('logs', 'review', 'logs/LogViewer.tsx', (s) => {
  for (const [key, label] of [
    ['review', 'Review selection with AI'],
    ['review-spaces', 'Review in Spaces'],
  ]) {
    const warning = '.lv-root [role="alert"]';
    s(
      key,
      logs + 'button|' + label,
      attr(warning, 'contains', 'Select lines in this log before preparing a draft.'),
      key,
      { emptySelection: true },
    );
    s(key + '-dismiss', warning + ' button|Dismiss', gone(warning), 'dismiss-log-review');
  }
});
// Components responsible for targets outside a route's default source.
const sources = {
  'network/NetworkPage.tsx': ['isolation.report', 'rates.report', 'path-draft.report', 'net-pin.report'],
  'network/TrafficView.tsx': ['path-draft.check'],
  'ai/AIButton.tsx': ['path-draft.explain'],
  'TreeNode.tsx': ['isolation.open', 'rates.open', 'net-scope.open', 'network.open', 'path.open', 'ports.open', 'path-draft.open', 'net-pin.open', 'net-vertical.open', 'net-horizontal.open'],
  'ListFreshnessBanner.tsx': ['stale.retry'],
  'network/PortForwards.tsx': ['network.create', 'network.cancel'],
  'network/TargetPicker.tsx': ['network.find', 'network.service', 'network.reopen', 'network.pod', 'network.clear'],
  'network/PathChecker.tsx': ['path.check', 'path.review', 'path.labels', 'ports.metrics', 'ports.swap'],
  'common/Combobox.tsx': ['ports.options','ports.http'],
  'common/Dialog.tsx': ['path.cancel'],
  'ClusterItem.tsx': ['members.alias'],
  'ClusterSelectorModal.tsx': ['members.open', 'rename.open', 'quick.groups', 'quick.reset', 'groups.open', 'groups.quick', 'cloud.open', 'cloud.close', 'new-tab.dismiss'],
  'ClusterSelector.tsx': ['quick.available', 'quick.none'],
  'GroupForm.tsx': ['groups.cancel'],
  'ResourceList.tsx': ['tabmenu.open', 'tabmenu.close'],
  'TabBar.tsx': ['indexed.open', 'categories.open', 'palette.open', 'shortcuts.show', 'shortcuts.open'],
  'common/ResourceControlsBar.tsx': ['filter.checkout', 'filter.clear'],
  'ResourceTable.tsx': ['compare.first', 'compare.second'],
  'compare/CompareResourcePicker.tsx': plan.flatMap((r) => r.actions.map((a) => a.id)).filter((id) => id.startsWith('compare.source-')),
  'common/BulkActionsDropdown.tsx': ['compare.menu', 'compare.open'],
  'changes/ResourceHistory.tsx': ['inspector.timeline-Revisions', 'inspector.timeline-Edits', 'inspector.timeline-Events', 'inspector.timeline-All'],
  'changes/InspectorViewSwitch.tsx': ['inspector.History', 'inspector.Overview'],
  'detailView/HeaderOverflow.tsx': ['baseline.open', 'inspector.more', 'inspector.hide', 'draft-explain.open', 'draft-optimize.open', 'draft-fix.open'],
  'common/TabContent.tsx': ['dock.logs', 'topology.open'],
  'ai/FixChooser.tsx': ['draft-fix.review', 'draft-fix.hide', 'draft-fix.ask', 'draft-fix.code', 'draft-fix.cancel'],
  'ai/ChatThread.tsx': ['chat.review', 'chat.hide', 'chat.detach'],
};
for (const route of plan)
  for (const action of route.actions) {
    action.source = Object.keys(sources).find((file) => sources[file].includes(action.id)) || route.source;
  }
module.exports = plan;
