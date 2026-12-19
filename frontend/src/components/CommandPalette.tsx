import { core, openSpaces } from './spaces/bridge';
import { IMAGE_REF_KIND, imagePaletteResults, imageRefFromQuery } from './images/imagePalette';
import { openImageTab } from './images/openImageTab';
import React, { useState, useEffect, useRef, useCallback, useMemo } from 'react';
import { openUpgradeReadiness } from './upgrade/openUpgradeReadiness';
import { ACCESS_COMMANDS, runAccessCommand } from './access/accessCommands';
import { integrationCommands, runIntegrationCommand } from './integrations/paletteCommands';
import { AI_PALETTE_COMMANDS, runAIPaletteCommand } from './ai/aiPalette';
import { PaletteAskRow, paletteAskPosition, runPaletteAsk } from './ai/PaletteAsk';
import { parseClusterName } from '../utils/clusterUtils';
import './CommandPalette.css';
import api from '../services/api';
import { search as searchResources } from '../services/api/search';
import { useStore } from '../store';
import { useShallow } from 'zustand/react/shallow';
import { openCompare } from './compare/compareLauncher';
import { runChangesCommand } from './changes/commands';
import type { RecentResource, SearchResult } from '../types/search';
import logger from '../utils/logger';
import { getResourceIcon } from '../utils/resourceIcons';
import { pageResources } from '../store/navigationTargets';
import { createLatestRequest } from '../utils/latestRequest';
import {
  dedupeByIdentity,
  dedupeSearchResults,
  describeKindDefinition,
  describeSearchResource,
  findTreeResourceNode,
  resourceIdentity,
  resourceListNode,
} from '../utils/searchResults';
import { staleResultLabel } from '../utils/searchFreshness';
import { openTopology, TOPOLOGY_KINDS } from './topology/topologyNav';

/** "> show topology for <term>": search, then open the pick in the topology view. */
const TOPOLOGY_PREFIX = /^>\s*show\s+topology\s+for\s*/i;
import { HEALTH_COMMANDS } from './health/healthCommands';
import { reachCommandResult, runNetworkCommand, NETWORK_COMMANDS } from './network/networkCommands';

interface CommandPaletteProps {
  isOpen: boolean;
  onClose: () => void;
}

/** The name the cluster tab shows (alias, or the parsed EKS/GKE/AKS name). */
const getShortClusterName = (cluster: string): string =>
  parseClusterName(cluster, useStore.getState().clusterAliases?.[cluster], useStore.getState().clusterProviders?.[cluster]).displayName || cluster;

/**
 * One row the arrow keys can land on, in the order the rows are painted.
 * Results are grouped by category on screen, so the flat `results` array is
 * not a valid keyboard order — walking it made the highlight jump between
 * sections.
 */
type NavItem =
  | { kind: 'recent'; recent: RecentResource }
  | { kind: 'result'; result: SearchResult }
  | { kind: 'ask' };

const CATEGORY_ORDER = [
  'Workloads',
  'Networking',
  'Configuration',
  'Storage',
  'Security',
  'Autoscaling',
  'Policy',
  'Cluster',
  'Other',
];

/** Pointer travel (px) before mouse hover is allowed to move the selection again. */
const POINTER_WAKE_DISTANCE = 4;

const CommandPalette: React.FC<CommandPaletteProps> = ({ isOpen, onClose }) => {
  const [query, setQuery] = useState('');
  const [results, setResults] = useState<SearchResult[]>([]);
  const [loading, setLoading] = useState(false);
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [recentSearches, setRecentSearches] = useState<RecentResource[]>([]);
  const [showRecent, setShowRecent] = useState(true);
  // Filters
  const [clusters, setClusters] = useState<string[]>([]);
  const [selectedClusters, setSelectedClusters] = useState<string[]>([]);
  const [isContextOpen, setIsContextOpen] = useState(false);
  const [categoryFilter, setCategoryFilter] = useState<string>('All');
  const [openActionFor, setOpenActionFor] = useState<string | null>(null);
  const [clusterMode, setClusterMode] = useState(false);
  // The user clicked the inspector resource suggestion on the Ask AI row.
  const [askAddSuggested, setAskAddSuggested] = useState(false);
  const commandList = [
    {
      id: 'switch-cluster',
      name: 'switch cluster',
      description: 'Quickly change the active cluster',
      category: 'Commands',
    },
    {
      id: 'open-certificates',
      name: 'certificates',
      description: 'Open TLS certificates and expiry for the current cluster',
      category: 'Commands',
    },
    {
      id: 'compare-resources',
      name: 'compare resources',
      description: 'Diff two resources, a resource across clusters, or drift from last-applied/Helm',
      category: 'Commands',
    },
    {
      id: 'upgrade-readiness',
      name: 'upgrade readiness',
      description: 'Check deprecated APIs and node skew before a Kubernetes upgrade',
      category: 'Commands',
    },
    ...ACCESS_COMMANDS,
    {
      id: 'show-topology',
      name: 'show topology for…',
      description: 'Pick a resource and see how it connects',
      category: 'Commands',
    },
    {
      id: 'namespace-topology',
      name: 'topology',
      description: 'Open the namespace topology graph',
      category: 'Commands',
    },
    ...HEALTH_COMMANDS,
    ...NETWORK_COMMANDS,
    {
      id: 'open-changes',
      name: 'open changes feed',
      description: 'Recent rollouts, Helm upgrades and GitOps syncs in the cluster',
      category: 'Commands',
    },
    {
      id: 'show-history',
      name: 'show resource history',
      description: 'Open the History view of the resource in the inspector',
      category: 'Commands',
    },
    ...integrationCommands,
    {
      id: 'inspect-image',
      name: 'inspect image…',
      description: 'Open a container image: config, layers and files',
      category: 'Commands',
    },
    ...(core ? [{ id: 'open-spaces', name: 'Open Spaces', description: 'Herdr agents and terminals', category: 'Commands' }] : []),
    ...AI_PALETTE_COMMANDS,
  ];
  const topologyModeRef = useRef(false);

  const inputRef = useRef<HTMLInputElement>(null);
  const searchTimeoutRef = useRef<NodeJS.Timeout | null>(null);
  // Only the latest search may fill the results, and "Searching..." shows
  // while it is pending: a cancelled search clears it too.
  const [searchRequest] = useState(() => createLatestRequest(setLoading));
  const resultsRef = useRef<HTMLDivElement>(null);
  // While the keyboard drives the selection, a row sliding under a resting
  // cursor must not steal it. Hover takes over again once the pointer moves.
  const [pointerNav, setPointerNav] = useState(true);
  const pointerNavRef = useRef(true);
  const pointerRestRef = useRef<{ x: number; y: number } | null>(null);

  const {
    currentTab,
    recordNavigation,
  } = useStore(useShallow((s) => ({ currentTab: s.currentTab, recordNavigation: s.recordNavigation })));

  // Focus input when opened
  useEffect(() => {
    if (isOpen && inputRef.current) {
      inputRef.current.focus();
      loadRecentSearches();
      // Initialize filters
      if (currentTab) setSelectedClusters([currentTab]);
      // Load cluster list for dropdown
      const known = useStore.getState().clusters;
      if (known.length > 0) setClusters(known);
      api
        .getClusters()
        .then((list) => setClusters(list.map((c) => c.name)))
        .catch(() => {
          console.error('Failed to load clusters');
        });
    } else {
      // Reset state when closed
      if (searchTimeoutRef.current) {
        clearTimeout(searchTimeoutRef.current);
        searchTimeoutRef.current = null;
      }
      searchRequest.cancel();
      setQuery('');
      topologyModeRef.current = false;
      setResults([]);
      setSelectedIndex(0);
      setShowRecent(true);
      setCategoryFilter('All');
      setIsContextOpen(false);
    }
  }, [isOpen, currentTab]);

  const primeClusterSwitch = useCallback(async () => {
    searchRequest.cancel();
    setClusterMode(true);
    setQuery('> switch cluster ');
    setShowRecent(false);
    const known = useStore.getState().clusters;
    if (known.length > 0) {
      setResults(known.map((name) => ({ resource: { id: `cluster:${name}`, name, kind: 'Cluster', cluster: name } })) as any);
      setSelectedIndex(0);
    }
    try {
      const list = await api.getClusters();
      const fakeResults: any[] = list.map((c) => ({
        resource: { id: `cluster:${c.name}`, name: c.name, kind: 'Cluster', cluster: c.name },
      }));
      setResults(fakeResults as any);
      setSelectedIndex(0);
    } catch {
      // Ignore error - history is not critical
    }
  }, [searchRequest]);

  // Cluster switch mode: listen for hint event and prefill prompt
  useEffect(() => {
    const handler = () => {
      if (!isOpen) return;
      primeClusterSwitch();
    };
    window.addEventListener('commandPalette:clusterSwitch', handler);
    return () =>
      window.removeEventListener('commandPalette:clusterSwitch', handler);
  }, [isOpen, primeClusterSwitch]);

  // Close actions menu on outside click
  useEffect(() => {
    const onDocClick = (e: MouseEvent) => {
      const target = e.target as HTMLElement;
      if (!target || typeof target.closest !== 'function') return;
      const isMenu = target.closest('[data-action-menu]');
      const isTrigger = target.closest('[data-action-trigger]');
      if (!isMenu && !isTrigger) setOpenActionFor(null);
    };
    window.addEventListener('mousedown', onDocClick);
    return () => window.removeEventListener('mousedown', onDocClick);
  }, []);

  // Load recent searches
  const loadRecentSearches = async () => {
    try {
      const recent = await api.getRecentSearches(5);
      // Entries saved by earlier releases may name the same object under two
      // spellings of its kind; show each object once.
      setRecentSearches(dedupeByIdentity(recent, resourceIdentity));
    } catch (error) {
      logger.error('Failed to load recent searches', error);
    }
  };

  // Perform search
  const performSearch = useCallback(
    async (searchQuery: string, overrideClusters?: string[]) => {
      if (!searchQuery.trim()) {
        searchRequest.cancel();
        setResults([]);
        setShowRecent(true);
        return;
      }

      const request = searchRequest.start();
      setShowRecent(false);

      try {
        const effectiveClusters = overrideClusters ?? selectedClusters;
        const useClusters =
          effectiveClusters && effectiveClusters.length > 0
            ? effectiveClusters
            : undefined;
        const searchResults = dedupeSearchResults(
          await searchResources(
            searchQuery,
            {
              clusters: useClusters,
              limit: 50,
            },
            request.signal,
          ),
        );
        if (!request.isCurrent()) return;

        // Prioritize current tab cluster when showing All clusters
        let ordered = searchResults;
        if (!useClusters && currentTab) {
          ordered = [...searchResults].sort((a, b) => {
            const aPri = a.resource.cluster === currentTab ? 0 : 1;
            const bPri = b.resource.cluster === currentTab ? 0 : 1;
            if (aPri !== bPri) return aPri - bPri;
            return a.resource.kind.localeCompare(b.resource.kind);
          });
        }
        // Metrics are supplemental to the objects they measure.
        const supplemental = (r: SearchResult) => /^(Pod|Node)Metrics$/i.test(r.resource.kind);
        setResults([...ordered.filter(r=>!supplemental(r)), ...ordered.filter(supplemental)]);
        setSelectedIndex(0);
      } catch (error) {
        if (!request.isCurrent()) return;
        logger.error('Search failed', error);
        setResults([]);
      } finally {
        request.finish();
      }
    },
    [currentTab, selectedClusters, searchRequest],
  );

  // Handle input change with debouncing
  const handleInputChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const value = e.target.value;
    setQuery(value);

    // Command parsing: "> switch cluster ..."
    const trimmed = value.trimStart();
    const cmdPrefix = /^>\s*switch\s+cluster\s*/i;
    if (cmdPrefix.test(trimmed)) {
      setClusterMode(true);
      const term = trimmed.replace(cmdPrefix, '').toLowerCase();
      const list = clusters.length ? clusters : selectedClusters; // ensure some array
      const filtered = (clusters.length ? clusters : list)
        .filter((c) => c.toLowerCase().includes(term))
        .map((c) => ({
          resource: {
            id: `cluster:${c}`,
            name: c,
            kind: 'Cluster',
            cluster: c,
          },
        }));
      setResults(filtered as any);
      setSelectedIndex(0);
      setShowRecent(false);
      setLoading(false);
      // Do not trigger backend search in command mode
      if (searchTimeoutRef.current) clearTimeout(searchTimeoutRef.current);
      searchRequest.cancel();
      return;
    }

    if (TOPOLOGY_PREFIX.test(trimmed)) {
      setClusterMode(false);
      topologyModeRef.current = true;
      const term = trimmed.replace(TOPOLOGY_PREFIX, '');
      if (searchTimeoutRef.current) clearTimeout(searchTimeoutRef.current);
      if (term.trim().length >= 2) {
        searchTimeoutRef.current = setTimeout(() => performSearch(term), 100);
      } else {
        searchRequest.cancel();
        setResults([]);
        setShowRecent(false);
        setLoading(false);
      }
      return;
    }
    topologyModeRef.current = false;

    // "can X reach Y?" checks a network path.
    const reach = reachCommandResult(trimmed);
    if (reach) {
      setResults([reach] as any);
      setSelectedIndex(0);
      setShowRecent(false);
      setLoading(false);
      if (searchTimeoutRef.current) clearTimeout(searchTimeoutRef.current);
      searchRequest.cancel();
      return;
    }

    // "> inspect image <ref>": offer the typed reference.
    const imageRef = imageRefFromQuery(trimmed);
    if (imageRef !== null) {
      setResults(imagePaletteResults(imageRef, currentTab) as any);
      setSelectedIndex(0);
      setShowRecent(false);
      setLoading(false);
      if (searchTimeoutRef.current) clearTimeout(searchTimeoutRef.current);
      searchRequest.cancel();
      return;
    }

    // Generic commands list: "> <term>"
    const anyCmdPrefix = /^>\s*/;
    if (anyCmdPrefix.test(trimmed)) {
      setClusterMode(false);
      const term = trimmed.replace(anyCmdPrefix, '').toLowerCase();
      const filtered = commandList
        .filter((c) => c.name.toLowerCase().includes(term))
        .map((c) => ({
          resource: {
            id: `cmd:${c.id}`,
            name: c.name,
            kind: 'Command',
            cluster: '',
            category: c.category,
          },
        }));
      setResults(filtered as any);
      setSelectedIndex(0);
      setShowRecent(false);
      setLoading(false);
      if (searchTimeoutRef.current) clearTimeout(searchTimeoutRef.current);
      searchRequest.cancel();
      return;
    }

    setClusterMode(false);

    // Clear previous timeout
    if (searchTimeoutRef.current) {
      clearTimeout(searchTimeoutRef.current);
    }
    // Debounce content search (require at least 2 characters)
    if (value.trim().length >= 2) {
      searchTimeoutRef.current = setTimeout(() => {
        performSearch(value);
      }, 100);
    } else {
      searchRequest.cancel();
      setResults([]);
      setShowRecent(true);
      setLoading(false);
    }
  };

  // Separate kind definition results from regular resource results
  const kindDefinitionResults = useMemo(
    () => results.filter((r) => r.resource.kind === 'KindDefinition'),
    [results],
  );
  const resourceResults = useMemo(
    () => results.filter((r) => r.resource.kind !== 'KindDefinition'),
    [results],
  );

  // Apply category filter, then group by category in the painted order
  const groupedResults = useMemo(() => {
    const display =
      categoryFilter === 'All'
        ? resourceResults
        : resourceResults.filter((r) => r.resource.category === categoryFilter);
    return display.reduce<Record<string, SearchResult[]>>((acc, result) => {
      const groupKey = result.resource.category || 'Other';
      (acc[groupKey] ||= []).push(result);
      return acc;
    }, {});
  }, [resourceResults, categoryFilter]);

  const sortedCategories = useMemo(
    () =>
      Object.keys(groupedResults).sort((a, b) => {
        const aIndex = CATEGORY_ORDER.indexOf(a);
        const bIndex = CATEGORY_ORDER.indexOf(b);
        return (aIndex === -1 ? 999 : aIndex) - (bIndex === -1 ? 999 : bIndex);
      }),
    [groupedResults],
  );

  const availableCategories = useMemo(
    () =>
      Array.from(new Set(resourceResults.map((r) => r.resource.category || 'Other'))).sort(
        (a, b) => CATEGORY_ORDER.indexOf(a) - CATEGORY_ORDER.indexOf(b),
      ),
    [resourceResults],
  );

  // The rows in the exact order they are rendered: Recent while idle,
  // otherwise kinds first and then each category section.
  // "Ask AI: <question>" leads when the input reads like a question; the
  // "can X reach Y" network intent stays first when it matches.
  const askPos = paletteAskPosition(query, results as any[], clusterMode);
  const navItems = useMemo<NavItem[]>(() => {
    if (showRecent && askPos === null) return recentSearches.map((recent) => ({ kind: 'recent', recent }));
    const ordered: NavItem[] = kindDefinitionResults.map((result) => ({ kind: 'result', result }));
    for (const category of sortedCategories) {
      for (const result of groupedResults[category]) ordered.push({ kind: 'result', result });
    }
    if (askPos === 'first') ordered.unshift({ kind: 'ask' });
    else if (askPos === 'last') ordered.push({ kind: 'ask' });
    else if (askPos === 'after') {
      // Compact row after the first group: the kinds, else the first category.
      const firstGroup = kindDefinitionResults.length > 0 ? kindDefinitionResults.length : sortedCategories.length > 0 ? groupedResults[sortedCategories[0]].length : 0;
      ordered.splice(firstGroup, 0, { kind: 'ask' });
    }
    return ordered;
  }, [showRecent, recentSearches, kindDefinitionResults, sortedCategories, groupedResults, askPos]);
  const askNavIndex = navItems.findIndex((item) => item.kind === 'ask');
  const askRow = (compact: boolean) => (
    <PaletteAskRow
      query={query}
      navIndex={askNavIndex}
      selected={selectedIndex === askNavIndex}
      compact={compact}
      addSuggested={askAddSuggested}
      onToggleSuggested={setAskAddSuggested}
      onHover={handleRowMouseEnter}
      onPick={() => activateNavItem({ kind: 'ask' })}
    />
  );
  const askAfterKinds = askPos === 'after' && kindDefinitionResults.length > 0;
  const askAfterFirstCategory = askPos === 'after' && kindDefinitionResults.length === 0 && sortedCategories.length > 0;

  const navIndexByResult = useMemo(() => {
    const map = new Map<SearchResult, number>();
    navItems.forEach((item, index) => {
      if (item.kind === 'result') map.set(item.result, index);
    });
    return map;
  }, [navItems]);

  // Keep the highlight on a real row when the list shrinks or is re-filtered.
  useEffect(() => {
    setSelectedIndex((prev) => Math.min(prev, Math.max(navItems.length - 1, 0)));
  }, [navItems.length]);

  useEffect(() => {
    setSelectedIndex(0);
  }, [categoryFilter]);

  // Scroll after the highlight has actually moved (the previous version
  // queried `.selected` before React re-rendered, so it followed the old row).
  useEffect(() => {
    const row = resultsRef.current?.querySelector<HTMLElement>(`[data-nav-index="${selectedIndex}"]`);
    row?.scrollIntoView({ block: 'nearest' });
  }, [selectedIndex, navItems]);

  const setKeyboardNav = () => {
    pointerNavRef.current = false;
    pointerRestRef.current = null;
    setPointerNav(false);
  };

  const handleRowMouseEnter = (index: number) => {
    if (pointerNavRef.current) setSelectedIndex(index);
  };

  const handleResultsMouseMove = (e: React.MouseEvent) => {
    if (pointerNavRef.current) return;
    const rest = pointerRestRef.current;
    if (!rest) {
      pointerRestRef.current = { x: e.clientX, y: e.clientY };
      return;
    }
    if (Math.abs(e.clientX - rest.x) < POINTER_WAKE_DISTANCE && Math.abs(e.clientY - rest.y) < POINTER_WAKE_DISTANCE) return;
    pointerNavRef.current = true;
    pointerRestRef.current = null;
    setPointerNav(true);
    // The cursor is already resting inside a row, so no mouseenter will fire
    // for it — pick it up here.
    const row = (e.target as HTMLElement).closest<HTMLElement>('[data-nav-index]');
    const index = row ? Number(row.dataset.navIndex) : NaN;
    if (Number.isInteger(index)) setSelectedIndex(index);
  };

  const activateNavItem = (item: NavItem) => {
    if (item.kind === 'ask') {
      onClose();
      runPaletteAsk(query, currentTab, askAddSuggested);
      return;
    }
    if (item.kind === 'recent') {
      handleRecentResourceSelect(item.recent);
      return;
    }
    const sel = item.result as any;
    if (sel?.resource?.kind === 'Cluster' && sel?.resource?.name) {
      const { openTab, setCurrentTab } = useStore.getState();
      openTab(sel.resource.name);
      setCurrentTab(sel.resource.name);
      onClose();
      return;
    }
    if (sel?.resource?.kind === 'Command') {
      const id = String(sel.resource.id || '').replace(/^cmd:/, '');
      if (id === 'switch-cluster') {
        primeClusterSwitch();
        return;
      }
      if (id === 'open-certificates') {
        if (currentTab) void useStore.getState().openResourceListTab(pageResources.certificates, currentTab);
        onClose();
        return;
      }
      if (id === 'compare-resources') {
        onClose();
        openCompare();
        return;
      }
      if (id === 'upgrade-readiness') {
        onClose();
        void openUpgradeReadiness(currentTab);
        return;
      }
      if (runAccessCommand(id, currentTab)) {
        onClose();
        return;
      }
      if (id === 'show-topology') {
        topologyModeRef.current = true;
        setQuery('> show topology for ');
        setResults([]);
        inputRef.current?.focus();
        return;
      }
      if (id === 'namespace-topology' && currentTab) {
        onClose();
        void openTopology(currentTab, {});
        return;
      }
      const healthCmd = HEALTH_COMMANDS.find((c) => c.id === id);
      if (healthCmd) {
        healthCmd.run(currentTab);
        onClose();
        return;
      }
      const net = runNetworkCommand(id, sel.resource, currentTab);
      if (net === 'prime') {
        setQuery('can ');
        setResults([]);
        inputRef.current?.focus();
        return;
      }
      if (net === 'done') {
        onClose();
        return;
      }
      if (id === 'open-changes' || id === 'show-history') {
        onClose();
        runChangesCommand(id);
        return;
      }
      if (runIntegrationCommand(id)) {
        onClose();
        return;
      }
      if (id === 'inspect-image') {
        handleInputChange({ target: { value: '> inspect image ' } } as React.ChangeEvent<HTMLInputElement>);
        inputRef.current?.focus();
        return;
      }
      if (id === 'open-spaces') {
        onClose();
        openSpaces();
        return;
      }
      if (runAIPaletteCommand(id, currentTab)) {
        onClose();
        return;
      }
    }
    if (sel?.resource?.kind === IMAGE_REF_KIND) {
      if (sel.resource.name && currentTab) openImageTab(sel.resource.name, currentTab);
      onClose();
      return;
    }
    handleResultSelect(item.result);
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    switch (e.key) {
      case 'ArrowDown':
        e.preventDefault();
        setKeyboardNav();
        setSelectedIndex((prev) => Math.min(prev + 1, Math.max(navItems.length - 1, 0)));
        break;

      case 'ArrowUp':
        e.preventDefault();
        setKeyboardNav();
        setSelectedIndex((prev) => Math.max(prev - 1, 0));
        break;

      case 'Home':
      case 'End': {
        if (navItems.length === 0) break;
        e.preventDefault();
        setKeyboardNav();
        setSelectedIndex(e.key === 'Home' ? 0 : navItems.length - 1);
        break;
      }

      case 'Tab': {
        // Tab always asks the AI about the typed text.
        if (!query.trim() || query.trim().startsWith('>')) break;
        e.preventDefault();
        onClose();
        runPaletteAsk(query, currentTab, askAddSuggested);
        break;
      }

      case 'Enter': {
        e.preventDefault();
        if ((e.metaKey || e.ctrlKey) && query.trim()) {
          // ⌘Enter forces Ask AI on any text.
          onClose();
          runPaletteAsk(query.replace(/^>\s*/, ''), currentTab, askAddSuggested);
          break;
        }
        const item = navItems[selectedIndex];
        if (item) activateNavItem(item);
        break;
      }

      case 'Escape':
        e.stopPropagation();
        e.preventDefault();
        onClose();
        break;
    }
  };

  // Context dropdown logic
  const toggleContext = () => setIsContextOpen((prev) => !prev);
  const isClusterSelected = (c: string) => selectedClusters.includes(c);
  const handleClusterToggle = async (c: string) => {
    let next: string[];
    if (isClusterSelected(c)) {
      next = selectedClusters.filter((x) => x !== c);
    } else {
      next = [...selectedClusters, c];
    }
    setSelectedClusters(next);
    if (query.trim()) {
      await performSearch(query, next);
    }
  };
  const handleAllClusters = async () => {
    setSelectedClusters([]);
    if (query.trim()) {
      await performSearch(query, []);
    }
  };

  // Category tab click
  const handleCategoryTabClick = (category: string) => {
    setCategoryFilter(category);
  };

  // Handle kind definition selection
  const handleKindSelect = async (result: SearchResult) => {
    const { resource } = result;
    const targetCluster = resource.cluster;
    const target = describeKindDefinition(resource);

    onClose();

    const { setCurrentTab, openTab, updateCurrentTabState } =
      useStore.getState();
    if (targetCluster !== currentTab) {
      openTab(targetCluster);
      setCurrentTab(targetCluster);
      await new Promise((resolve) => setTimeout(resolve, 100));
    }

    const {
      loadTreeData,
      getCurrentTabState,
      expandNode,
      openResourceListTab,
      selectNode,
      loadListItems,
      recordNavigation,
      setFocusArea,
    } = useStore.getState();

    await loadTreeData(targetCluster);
    await new Promise((resolve) => setTimeout(resolve, 50));

    const cur = getCurrentTabState();
    if (
      cur?.selectedNamespace !== 'all' &&
      cur?.selectedNamespace !== undefined
    ) {
      updateCurrentTabState({
        selectedNamespace: 'all',
        selectedNamespaces: [],
      });
      await new Promise((resolve) => setTimeout(resolve, 50));
    }

    const { categoryId } = target;
    await expandNode(targetCluster, categoryId, 'category', { categoryId });
    await new Promise((resolve) => setTimeout(resolve, 50));

    // Prefer the node the tree built from discovery: it carries the exact
    // kind, scope and version. Fall back to one shaped from the result.
    const treeData = getCurrentTabState()?.treeData || [];
    const node =
      findTreeResourceNode(treeData, target.group, target.version, target.resourceName, { anyVersion: true }) ||
      resourceListNode(target);

    // Open the list exactly the way a sidebar click does.
    selectNode(node);
    setFocusArea('list');
    await openResourceListTab(node.data, targetCluster, true, undefined);
    await loadListItems(targetCluster, node.data);
    await recordNavigation('resource', node.id, node.data);

    logger.info('Selected kind definition', {
      kind: target.kind,
      cluster: targetCluster,
    });
  };

  // Handle result selection
  const handleResultSelect = async (result: SearchResult) => {
    const { resource } = result;
    if (resource.kind === 'Command' && resource.id === 'cmd:compare-resources') {
      onClose();
      openCompare();
      return;
    }

    if (resource.kind === IMAGE_REF_KIND || (resource.kind === 'Command' && resource.id === 'cmd:inspect-image')) {
      return activateNavItem({ kind: 'result', result } as NavItem);
    }

    // Handle kind definitions differently
    if (resource.kind === 'KindDefinition') {
      return handleKindSelect(result);
    }

    if (topologyModeRef.current) {
      const t = describeSearchResource(resource);
      onClose();
      void openTopology(t.cluster, { focus: { group: t.group, version: t.version, kind: t.kind, namespace: t.namespace, name: t.name } });
      return;
    }

    // Resolve the plural resource name and the Kind up front. Documents
    // indexed by earlier releases carry the plural in `kind`, which used to
    // produce a "Deployments" tab whose realtime subscription never matched.
    const target = describeSearchResource(resource);

    // Save clicked resource to history with both spellings normalised, so the
    // same object never shows up twice in Recent.
    api.saveSearchHistory({
      name: target.name,
      kind: target.kind,
      namespace: target.namespace,
      cluster: target.cluster,
      apiVersion: target.apiVersion,
      category: resource.category,
      resource: target.resourceName,
    });

    onClose();

    const { setCurrentTab, openTab, updateCurrentTabState } =
      useStore.getState();
    if (target.cluster !== currentTab) {
      openTab(target.cluster);
      setCurrentTab(target.cluster);
      await new Promise((resolve) => setTimeout(resolve, 100));
    }

    const {
      loadTreeData,
      getCurrentTabState,
      expandNode,
      toggleNodeExpansion,
    } = useStore.getState();

    await loadTreeData(target.cluster);
    await new Promise((resolve) => setTimeout(resolve, 50));

    const cur = getCurrentTabState();
    if (
      target.namespace &&
      cur?.selectedNamespace !== 'all' &&
      cur?.selectedNamespace !== undefined
    ) {
      updateCurrentTabState({
        selectedNamespace: 'all',
        selectedNamespaces: [],
      });
      await new Promise((resolve) => setTimeout(resolve, 50));
    }

    const { categoryId, group, version, resourceName } = target;

    await expandNode(target.cluster, categoryId, 'category', { categoryId });
    await new Promise((resolve) => setTimeout(resolve, 50));

    if (categoryId === 'crossplane' || categoryId === 'custom') {
      const apiVersionNodeId = `${categoryId}-${group || 'core'}-${version}`;
      if (!getCurrentTabState()?.expandedNodes.has(apiVersionNodeId)) {
        toggleNodeExpansion(apiVersionNodeId);
        await new Promise((resolve) => setTimeout(resolve, 30));
      }
    }

    // Prefer the node the tree built from discovery, so the tab, its title
    // and its realtime subscription use the cluster's own spelling of the
    // type; otherwise shape one exactly like the sidebar would.
    const treeData = getCurrentTabState()?.treeData || [];
    const node =
      findTreeResourceNode(treeData, group, version, resourceName, { anyVersion: true }) ||
      resourceListNode(target);
    const nodeData = node.data;

    const item = { name: target.name, namespace: target.namespace };
    await useStore.getState().restoreNavigationState({ type: 'item', path: node.id, resource: nodeData, item });
    await recordNavigation('item', node.id, nodeData, item);

    logger.info('Selected search result', {
      resource: target.name,
      kind: target.kind,
    });
  };

  // Handle recent resource selection
  const handleRecentResourceSelect = (resource: RecentResource) => {
    const [group, version] = (resource.apiVersion || 'v1').includes('/')
      ? (resource.apiVersion || '').split('/')
      : ['', resource.apiVersion || 'v1'];
    const searchResult: SearchResult = {
      resource: {
        id: `${resource.cluster}/${resource.kind}/${resource.namespace || ''}/${resource.name}`,
        name: resource.name,
        kind: resource.kind,
        resource: resource.resource,
        namespace: resource.namespace || '',
        cluster: resource.cluster,
        apiVersion: resource.apiVersion || 'v1',
        category: resource.category || '',
        group: group,
        version: version,
        createdAt: '',
        updatedAt: '',
      },
      score: 1,
      matches: [],
    };
    handleResultSelect(searchResult);
  };

  if (!isOpen) return null;

  return (
    <div className="command-palette-overlay" onClick={onClose}>
      <div className="command-palette" onClick={(e) => e.stopPropagation()}>
        <div className="command-palette-header">
          <input
            ref={inputRef}
            type="text"
            className="command-palette-input"
            placeholder="Find anything by name, kind or label…"
            value={query}
            onChange={handleInputChange}
            onKeyDown={handleKeyDown}
            autoComplete="off"
            spellCheck={false}
          />
          {loading && (
            <div className="command-palette-loading">Searching...</div>
          )}
        </div>

        {/* Filters Section */}
        {results.length > 0 && (
          <div className="command-palette-filters">
            <div className="command-palette-filters-row">
              <span className="command-palette-filters-label">Type</span>
              <div className="command-palette-filter-group">
                <button
                  className={`command-palette-filter-chip ${
                    categoryFilter === 'All' ? 'active' : ''
                  }`}
                  onClick={() => handleCategoryTabClick('All')}
                >
                  All
                  <span className="count">{resourceResults.length}</span>
                </button>
                {availableCategories.map((cat) => {
                  const count = resourceResults.filter(
                    (r) => r.resource.category === cat,
                  ).length;
                  return (
                    <button
                      key={cat}
                      className={`command-palette-filter-chip ${
                        categoryFilter === cat ? 'active' : ''
                      }`}
                      onClick={() => handleCategoryTabClick(cat)}
                    >
                      {cat}
                      <span className="count">{count}</span>
                    </button>
                  );
                })}
              </div>
            </div>
            <div className="command-palette-filters-row">
              <span className="command-palette-filters-label">Context</span>
              <div className="command-palette-context-filter">
                <button
                  className={`command-palette-context-button ${
                    isContextOpen ? 'open' : ''
                  }`}
                  onClick={toggleContext}
                >
                  <span>
                    {selectedClusters.length === 0
                      ? 'All clusters'
                      : selectedClusters.length === 1
                        ? getShortClusterName(selectedClusters[0])
                        : `${selectedClusters.length} clusters`}
                  </span>
                  <span>{isContextOpen ? '▲' : '▼'}</span>
                </button>
                {isContextOpen && (
                  <div className="command-palette-context-dropdown">
                    <div
                      className="command-palette-context-option"
                      onClick={handleAllClusters}
                    >
                      <input
                        type="checkbox"
                        readOnly
                        checked={selectedClusters.length === 0}
                      />
                      <span>All clusters</span>
                    </div>
                    <div className="command-palette-context-sep" />
                    {clusters.map((c) => (
                      <label
                        key={c}
                        className="command-palette-context-option"
                        onClick={(e) => {
                          e.stopPropagation();
                          handleClusterToggle(c);
                        }}
                      >
                        <input
                          type="checkbox"
                          readOnly
                          checked={isClusterSelected(c)}
                        />
                        <span className="command-palette-context-name" title={c}>
                          {getShortClusterName(c)}
                        </span>
                      </label>
                    ))}
                  </div>
                )}
              </div>
            </div>
          </div>
        )}

        <div
          className={`command-palette-results${pointerNav ? '' : ' keyboard-nav'}`}
          ref={resultsRef}
          onMouseMove={handleResultsMouseMove}
        >
          {showRecent && askPos === null && recentSearches.length > 0 && (
            <div className="command-palette-section">
              <div className="command-palette-section-header">
                Recent
              </div>
              {recentSearches.map((resource, index) => (
                <div
                  key={index}
                  className={`command-palette-recent-item ${index === selectedIndex ? 'selected' : ''}`}
                  data-nav-index={index}
                  onMouseEnter={() => handleRowMouseEnter(index)}
                  onClick={() => handleRecentResourceSelect(resource)}
                >
                  <span className="command-palette-icon">{getResourceIcon(resource.kind)}</span>
                  <div className="command-palette-result-content">
                    <div className="command-palette-result-name">{resource.name}</div>
                    <div className="command-palette-result-meta">
                      <span className="command-palette-kind">{resource.kind}</span>
                      {resource.namespace && (
                        <>
                          <span className="command-palette-separator">•</span>
                          <span className="command-palette-namespace">{resource.namespace}</span>
                        </>
                      )}
                      <span className="command-palette-separator">•</span>
                      <span className="command-palette-cluster">{getShortClusterName(resource.cluster)}</span>
                    </div>
                  </div>
                </div>
              ))}
            </div>
          )}

          {askPos === 'first' && askRow(false)}

          {!showRecent && results.length === 0 && !loading && query && askPos === null && (
            <div className="command-palette-no-results">
              No results found for &quot;{query}&quot;
            </div>
          )}

          {!showRecent && results.length > 0 && (
            <>
              {/* Show kind definitions first if any */}
              {kindDefinitionResults.length > 0 && (
                <div className="command-palette-section command-palette-kinds-section">
                  <div className="command-palette-section-header">
                    Resource Kinds
                  </div>
                  {kindDefinitionResults.map((result: SearchResult) => {
                    const navIndex = navIndexByResult.get(result) ?? -1;
                    const isSelected = navIndex === selectedIndex;
                    const resource = result.resource;
                    const actualKind = resource.name; // The actual kind name is stored in name field

                    return (
                      <div
                        key={resource.id}
                        className={`command-palette-result ${
                          isSelected ? 'selected' : ''
                        }`}
                        data-nav-index={navIndex}
                        onMouseEnter={() => handleRowMouseEnter(navIndex)}
                        onClick={() => handleResultSelect(result)}
                      >
                        <span className="command-palette-icon">
                          {getResourceIcon(actualKind)}
                        </span>
                        <div className="command-palette-result-content">
                          <div className="command-palette-result-name">
                            {actualKind}
                          </div>
                        </div>
                        <div className="command-palette-result-right">
                          <span className="command-palette-api-version">
                            {resource.group ? `${resource.group}/${resource.version}` : resource.version}
                          </span>
                          <span className="command-palette-cluster">
                            {getShortClusterName(resource.cluster)}
                          </span>
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}

              {/* Show regular resource results */}
              {askAfterKinds && askRow(true)}
              {sortedCategories.map((category, categoryIndex) => (
                <React.Fragment key={category}>
                {categoryIndex === 1 && askAfterFirstCategory && askRow(true)}
                <div className="command-palette-section">
                  <div className="command-palette-section-header">
                    {category}
                  </div>
                  {groupedResults[category].map((result: SearchResult) => {
                    const navIndex = navIndexByResult.get(result) ?? -1;
                    const isSelected = navIndex === selectedIndex;

                    const resource = result.resource;
                    const staleLabel = staleResultLabel(result);
                    // Quick actions are keyed by plural resource name, which
                    // covers documents that carry either spelling of the kind.
                    const kind = describeSearchResource(resource).resourceName;

                    const hasActions =
                      kind === 'pods' ||
                      kind === 'services' ||
                      kind === 'deployments' ||
                      kind === 'statefulsets' ||
                      kind === 'daemonsets' ||
                      kind === 'jobs' ||
                      kind === 'replicasets' ||
                      kind === 'configmaps' ||
                      kind === 'secrets';

                    const handleQuickAction = async (action: string) => {
                      // Navigate to resource first to reuse existing action handlers
                      await handleResultSelect(result);
                      const {
                        getCurrentTabState,
                        restartResource,
                        deleteResources,
                        loadDetails,
                        updateCurrentTabState,
                      } = useStore.getState();
                      const state = getCurrentTabState();
                      const selectedNode = state?.selectedNode;
                      const currentTabId = useStore.getState().currentTab;
                      if (!selectedNode || !currentTabId) return;

                      try {
                        if (action === 'logs' && kind === 'pods') {
                          // Ensure details loaded and switch to logs tab
                          const item = {
                            name: resource.name,
                            namespace: resource.namespace,
                          };
                          await loadDetails(
                            currentTabId,
                            selectedNode.data,
                            item,
                          );
                          updateCurrentTabState({
                            isDetailsPanelCollapsed: false,
                          });
                          const evt = new CustomEvent('detail:setActiveTab', {
                            detail: 'logs',
                          });
                          window.dispatchEvent(evt);
                          return;
                        }
                        if (action === 'exec' && kind === 'pods') {
                          // Open shell tab (similar approach to logs)
                          const item = {
                            name: resource.name,
                            namespace: resource.namespace,
                          };
                          await loadDetails(
                            currentTabId,
                            selectedNode.data,
                            item,
                          );
                          updateCurrentTabState({
                            isDetailsPanelCollapsed: false,
                          });
                          const evt = new CustomEvent('detail:setActiveTab', {
                            detail: 'shell',
                          });
                          window.dispatchEvent(evt);
                          return;
                        }
                        if (
                          action === 'restart' &&
                          (kind === 'deployments' ||
                            kind === 'statefulsets' ||
                            kind === 'daemonsets' ||
                            kind === 'replicasets')
                        ) {
                          await restartResource(
                            currentTabId,
                            selectedNode.data,
                            {
                              name: resource.name,
                              namespace: resource.namespace,
                            },
                          );
                          return;
                        }
                        if (
                          action === 'scale' &&
                          (kind === 'deployments' ||
                            kind === 'statefulsets' ||
                            kind === 'daemonsets' ||
                            kind === 'replicasets')
                        ) {
                          // Dispatch custom event for ResourceList to open scale dialog
                          const evt = new CustomEvent(
                            'resourcelist:openScaleDialog',
                            {
                              detail: {
                                name: resource.name,
                                namespace: resource.namespace,
                              },
                            },
                          );
                          window.dispatchEvent(evt);
                          return;
                        }
                        if (action === 'edit') {
                          // Focus details and switch to edit tab
                          const item = {
                            name: resource.name,
                            namespace: resource.namespace,
                          };
                          await loadDetails(
                            currentTabId,
                            selectedNode.data,
                            item,
                          );
                          updateCurrentTabState({
                            isDetailsPanelCollapsed: false,
                          });
                          const evt = new CustomEvent('detail:setActiveTab', {
                            detail: 'edit',
                          });
                          window.dispatchEvent(evt);
                          return;
                        }
                        if (action === 'delete') {
                          await deleteResources(
                            currentTabId,
                            selectedNode.data,
                            [
                              {
                                name: resource.name,
                                namespace: resource.namespace,
                              },
                            ],
                          );
                          return;
                        }
                      } catch (e) {
                        console.error('Quick action failed', e);
                      }
                    };

                    return (
                      <div
                        key={resource.id}
                        className={`command-palette-result ${
                          isSelected ? 'selected' : ''
                        }`}
                        data-nav-index={navIndex}
                        onMouseEnter={() => handleRowMouseEnter(navIndex)}
                      >
                        <span className="command-palette-icon">
                          {getResourceIcon(resource.kind)}
                        </span>
                        <div
                          className="command-palette-result-content"
                          onClick={() => handleResultSelect(result)}
                        >
                          <div className="command-palette-result-name">
                            {resource.name}
                          </div>
                          <div className="command-palette-result-meta">
                            <span className="command-palette-kind">
                              {resource.kind}
                            </span>
                            {resource.namespace && (
                              <>
                                <span className="command-palette-separator">
                                  •
                                </span>
                                <span className="command-palette-namespace">
                                  {resource.namespace}
                                </span>
                              </>
                            )}
                            <span className="command-palette-separator">•</span>
                            <span className="command-palette-cluster">
                              {getShortClusterName(resource.cluster)}
                            </span>
                            {staleLabel && (
                              <>
                                <span className="command-palette-separator">
                                  •
                                </span>
                                <span
                                  className="command-palette-stale"
                                  title={staleLabel.title}
                                >
                                  {staleLabel.text}
                                </span>
                              </>
                            )}

                          </div>
                          {result.matches && result.matches.length > 0 && (
                            <div className="command-palette-result-matches">
                              {result.matches
                                .slice(0, 3)
                                .map((match: any, idx: number) => (
                                  <span
                                    key={idx}
                                    className="command-palette-match"
                                  >
                                    {match.field}:{' '}
                                    {match.value.length > 30
                                      ? match.value.substring(0, 30) + '...'
                                      : match.value}
                                  </span>
                                ))}
                            </div>
                          )}
                        </div>
                        {hasActions && (
                          <>
                            <button
                              className="actions-trigger"
                              data-action-trigger
                              aria-label="Actions"
                              onClick={(e) => {
                                e.stopPropagation();
                                setOpenActionFor(
                                  openActionFor === resource.id
                                    ? null
                                    : resource.id,
                                );
                              }}
                            >
                              ⋯
                            </button>
                            {openActionFor === resource.id && (
                              <div className="actions-menu" data-action-menu>
                                {TOPOLOGY_KINDS.has(describeSearchResource(resource).kind) && (
                                  <div
                                    className="actions-menu-item"
                                    onClick={(e) => {
                                      e.stopPropagation();
                                      setOpenActionFor(null);
                                      const t = describeSearchResource(resource);
                                      onClose();
                                      void openTopology(t.cluster, { focus: { group: t.group, version: t.version, kind: t.kind, namespace: t.namespace, name: t.name } });
                                    }}
                                  >
                                    Topology
                                  </div>
                                )}
                                {kind === 'pods' && (
                                  <>
                                    <div
                                      className="actions-menu-item"
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        setOpenActionFor(null);
                                        handleQuickAction('logs');
                                      }}
                                    >
                                      Logs
                                    </div>
                                    <div
                                      className="actions-menu-item"
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        setOpenActionFor(null);
                                        handleQuickAction('exec');
                                      }}
                                    >
                                      Exec
                                    </div>
                                    <div
                                      className="actions-menu-item destructive"
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        setOpenActionFor(null);
                                        handleQuickAction('delete');
                                      }}
                                    >
                                      Delete
                                    </div>
                                  </>
                                )}
                                {(kind === 'deployments' ||
                                  kind === 'statefulsets' ||
                                  kind === 'daemonsets' ||
                                  kind === 'replicasets') && (
                                  <>
                                    <div
                                      className="actions-menu-item"
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        setOpenActionFor(null);
                                        handleQuickAction('restart');
                                      }}
                                    >
                                      Restart
                                    </div>
                                    <div
                                      className="actions-menu-item"
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        setOpenActionFor(null);
                                        handleQuickAction('scale');
                                      }}
                                    >
                                      Scale
                                    </div>
                                    <div
                                      className="actions-menu-item"
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        setOpenActionFor(null);
                                        handleQuickAction('edit');
                                      }}
                                    >
                                      Edit
                                    </div>
                                    <div
                                      className="actions-menu-item destructive"
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        setOpenActionFor(null);
                                        handleQuickAction('delete');
                                      }}
                                    >
                                      Delete
                                    </div>
                                  </>
                                )}
                                {(kind === 'configmaps' ||
                                  kind === 'secrets' ||
                                  kind === 'services' ||
                                  kind === 'jobs') && (
                                  <div
                                    className="actions-menu-item destructive"
                                    onClick={(e) => {
                                      e.stopPropagation();
                                      setOpenActionFor(null);
                                      handleQuickAction('delete');
                                    }}
                                  >
                                    Delete
                                  </div>
                                )}
                              </div>
                            )}
                          </>
                        )}
                        {/* Hide hint to avoid overlap with actions */}
                      </div>
                    );
                  })}
                </div>
                {categoryIndex === 0 && sortedCategories.length === 1 && askAfterFirstCategory && askRow(true)}
                </React.Fragment>
              ))}
            </>
          )}
          {(askPos === 'last' || (askPos === 'after' && !askAfterKinds && !askAfterFirstCategory)) && askRow(askPos === 'after')}
        </div>

        <div className="command-palette-footer">
          <div className="command-palette-help">
            <span>↑↓ Navigate</span>
            <span>↵ Select</span>
            <span>⇥ Ask AI</span>
            <span>esc Close</span>
          </div>
        </div>
      </div>
    </div>
  );
};

export default CommandPalette;
