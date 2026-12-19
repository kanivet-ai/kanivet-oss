import useDebounce from '../hooks/useDebounce';
import { getScrollPosition, setScrollPosition } from '../utils/scrollMemory';
import {
  useRef,
  useEffect,
  useState,
  useMemo,
  useCallback,
  useDeferredValue,
} from 'react';
import * as Tabs from '@radix-ui/react-tabs';
import {
  Cross2Icon,
  DrawingPinIcon,
  FileTextIcon,
  DesktopIcon,
  ReaderIcon,
  CheckCircledIcon,
  CrossCircledIcon,
} from '@radix-ui/react-icons';
import CrossplaneIcon from './icons/CrossplaneIcon';
import ResourceTable from './ResourceTable';
import ResourceControlsBar from './common/ResourceControlsBar';
import { BottomTabContent, DetailTabContent } from './ResourceListTabContent';
import DisconnectedOverlay from './DisconnectedOverlay';
import { useStore } from '../store';
import { useShallow } from 'zustand/react/shallow';
import { useRegisteredKeyboard } from '../hooks/useRegisteredKeyboard';
import { useTabManagement } from '../hooks/useTabManagement';
import { useResourceListState } from '../hooks/useResourceListState';
import { useResourceListActions } from '../hooks/useResourceListActions';
import { getColumnValue } from '../utils/resourceColumnValues';
import { printerColumnsFromItems } from '../utils/resourceListColumns';
import { createNavigationHandlers } from '../utils/keyboardShortcuts';
import { getResourceIcon } from '../utils/resourceIcons';
import { getNextSortOrder, getSortIndicator } from '../utils/columnSorting';
import { lazyView } from '../utils/lazyView';
import { itemsTopic } from '../store/realtimeSlice';
import { PAGE_KINDS } from '../store/pageKinds';
import './ResourceList.css';

// Only the common Issues view is warmed on idle. Load other pages and dialogs on demand.
const ClusterDashboard = lazyView(() => import('./ClusterDashboard'));
const ResourceListDialogs = lazyView(() => import('./ResourceListDialogs'), null);
const ClusterSettings = lazyView(() => import('./ClusterSettings'));
const ArgoApplicationsPage = lazyView(() => import('./ArgoApplicationsPage'));
const GitOpsPage = lazyView(() => import('./gitops/GitOpsPage'));
const CNPGPage = lazyView(() => import('./cnpg/CNPGPage'));
const HelmPage = lazyView(() => import('./HelmPage'));
const FinOpsDashboard = lazyView(() => import('./finops/FinOpsDashboard'));
const CertificatesPage = lazyView(() => import('./certs/CertificatesPage'));
const ComparePage = lazyView(() => import('./compare/ComparePage'));
const TopologyPage = lazyView(() => import('./topology/TopologyPage'));
const NetworkPage = lazyView(() => import('./network/NetworkPage'));
const RightsizingDashboard = lazyView(
  () => import('./rightsizing/RightsizingDashboard'),
);
const AccessPage = lazyView(() => import('./access/AccessPage'));
const ChangesFeedPage = lazyView(() => import('./changes/ChangesFeedPage'));
const ImageInspectorPage = lazyView(() => import('./images/ImageInspectorPage'));
const IncidentTimelinePage = lazyView(
  () => import('./incidents/IncidentTimelinePage'),
);
const UpgradeReadinessPage = lazyView(() => import('./upgrade/UpgradeReadinessPage'));
const IssuesPage = lazyView(() => import('./health/IssuesPage'), undefined, { idlePrefetch: true });
const AuditPage = lazyView(() => import('./health/AuditPage'));


// Scroll offset of each list, by cluster and list. Kept out of the store: the
// table reports it on every scroll frame and only a remount reads it. It is
// saved to localStorage (utils/scrollMemory) so a restart restores it.

interface ResourceListProps {
  paneId?: string;
  isFocusedPane?: boolean;
  onRequestPaneClose?: () => void;
}

const ResourceList = ({ paneId, isFocusedPane, onRequestPaneClose }: ResourceListProps) => {
  const {
    selectItem,
    loadDetails,
    openDetailTab,
    currentTab,
    recordNavigation,
    setFocusArea,
    reloadListItems,
    getCurrentTabState,
    updateCurrentTabState,
    updateResourceListTab,
    startRealtime,
    getDefaultColumns,
    closeResourceListTab,
    reorderResourceListTabs,
    moveDetailTab,
    closeDetailTab,
    setActiveDetailTab,
    setActiveResourceListTab,
    bottomTabs,
    closeBottomTab,
    moveBottomTab,
    setActiveBottomTab,
    pinResourceListTab,
    pinDetailTab,
    toasts,
    removeToast,
  } = useStore(useShallow((s) => ({ selectItem: s.selectItem, loadDetails: s.loadDetails, openDetailTab: s.openDetailTab, currentTab: s.currentTab, recordNavigation: s.recordNavigation, setFocusArea: s.setFocusArea, reloadListItems: s.reloadListItems, getCurrentTabState: s.getCurrentTabState, updateCurrentTabState: s.updateCurrentTabState, updateResourceListTab: s.updateResourceListTab, startRealtime: s.startRealtime, getDefaultColumns: s.getDefaultColumns, closeResourceListTab: s.closeResourceListTab, reorderResourceListTabs: s.reorderResourceListTabs, moveDetailTab: s.moveDetailTab, closeDetailTab: s.closeDetailTab, setActiveDetailTab: s.setActiveDetailTab, setActiveResourceListTab: s.setActiveResourceListTab, bottomTabs: s.bottomTabs, closeBottomTab: s.closeBottomTab, moveBottomTab: s.moveBottomTab, setActiveBottomTab: s.setActiveBottomTab, pinResourceListTab: s.pinResourceListTab, pinDetailTab: s.pinDetailTab, toasts: s.toasts, removeToast: s.removeToast })));

  const state = useResourceListState({ paneId });
  const {
    tabState,
    allCenterTabs,
    activeTabId,
    activeTab,
    setLocalActiveTab,
    activateTabDelayed,
    listItems,
    selectedItem,
    selectedNode,
    focusArea,
    namespaces,
    selectedNamespaces,
    selectedResources,
    setSelectedResources,
    setSelectedResourcesByTab,
    activeTabIdRef,
    rolloutStatuses,
    sortBy,
    sortOrder,
    namespaceFilteredItems,
    getFilteredItems,
    handleNamespaceChange,
  } = state;

  const currentLoadingRequestRef = useRef<string | null>(null);
  const currentAbortControllerRef = useRef<AbortController | null>(null);
  const tabsListRef = useRef<HTMLDivElement>(null);
  const [dropInsertIndex, setDropInsertIndex] = useState<number | null>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const lastSelectedKeyRef = useRef<string | null>(null);
  const lastTabIdRef = useRef<string | null>(null);
  const lastNodeIdRef = useRef<string | null>(null);
  const filteredItemsRef = useRef<any[]>([]);
  const pollingIntervalRef = useRef<NodeJS.Timeout | null>(null);

  const [showDeleteConfirm, setShowDeleteConfirm] = useState(false);
  const [showRemoveFinalizersConfirm, setShowRemoveFinalizersConfirm] = useState(false);
  const [actionMenu, setActionMenu] = useState<{ item: any; x: number; y: number } | null>(null);
  const [restartingItems, setRestartingItems] = useState<Set<string>>(new Set());
  // The filter above the list comes back after a restart: it starts from the
  // saved one and writes changes back (debounced) for the snapshot.
  const [searchQuery, setSearchQuery] = useState(
    () => useStore.getState().getCurrentTabState()?.listFilter || '',
  );
  const debouncedListFilter = useDebounce(searchQuery, 500);
  useEffect(() => {
    const saved = useStore.getState().getCurrentTabState()?.listFilter || '';
    if (saved !== debouncedListFilter) {
      useStore.getState().updateCurrentTabState({ listFilter: debouncedListFilter });
    }
  }, [debouncedListFilter]);
  const navigationReveal = activeTab && 'navigationReveal' in activeTab ? activeTab.navigationReveal : undefined;
  useEffect(() => {
    if (navigationReveal) setSearchQuery('');
  }, [navigationReveal]);
  const [scaleDialog, setScaleDialog] = useState<{ item: any; currentReplicas: number } | null>(null);
  const [isScaling, setIsScaling] = useState(false);
  const [taintDialog, setTaintDialog] = useState<{ item: any } | null>(null);
  const [isTainting, setIsTainting] = useState(false);
  const [drainDialog, setDrainDialog] = useState<{ item: any } | null>(null);
  const [drainOptions, setDrainOptions] = useState({ ignoreDaemonsets: true, deleteEmptyDir: false, gracePeriod: 30 });
  const [isDraining, setIsDraining] = useState(false);
  const [drainResults, setDrainResults] = useState<any>(null);
  const isKeyboardNavigationRef = useRef(false);

  // One key function per resource type, so a kept-alive table gets the same
  // function back when its tab is shown again and can skip its per-row work.
  const resourceKeyFnsRef = useRef(new Map<string, (item: any) => string>());
  const resourceKeyPrefix = `${selectedNode?.data?.group || '_'}/${selectedNode?.data?.version || 'v1'}/${selectedNode?.data?.kind || ''}/`;
  if (!resourceKeyFnsRef.current.has(resourceKeyPrefix)) {
    resourceKeyFnsRef.current.set(resourceKeyPrefix, (item: any) => `${resourceKeyPrefix}${item.namespace || '_'}/${item.name}`);
  }
  const getResourceKey = resourceKeyFnsRef.current.get(resourceKeyPrefix)!;

  const actions = useResourceListActions({
    selectedNode,
    listItems,
    selectedResources,
    setSelectedResources,
    getResourceKey,
    setRestartingItems,
    setScaleDialog,
    setShowDeleteConfirm,
    setShowRemoveFinalizersConfirm,
    setDrainDialog,
    setTaintDialog,
    setActionMenu,
    scaleDialog,
    setIsScaling,
    taintDialog,
    setIsTainting,
    drainDialog,
    drainOptions,
    setIsDraining,
    setDrainResults,
  });

  const {
    tabContextMenu,
    setTabContextMenu,
    handleTabContextMenu,
    handleTabContextAction,
    handleSplitPane,
  } = useTabManagement(paneId, allCenterTabs, closeDetailTab, closeResourceListTab, closeBottomTab);

  // The list unmounts on every cluster tab switch. An in-flight detail request
  // is left to finish: aborting it stranded the detail pane on its list-row
  // placeholder, and loadDetails only applies an answer to the cluster and
  // resource it was asked for.
  useEffect(() => {
    return () => {
      currentLoadingRequestRef.current = null;
      currentAbortControllerRef.current = null;
    };
  }, []);

  const checkAndClosePaneIfEmpty = useCallback(() => {
    if (!paneId || paneId === 'root') return;
    setTimeout(() => {
      const updatedTabState = getCurrentTabState();
      if (!updatedTabState) return;
      const resourceListTabsInPane = (updatedTabState.resourceListTabs || []).filter((t) => t.paneId === paneId).length;
      const detailTabsInPane = (updatedTabState.detailTabs || []).filter((t) => t.location === 'center' && t.paneId === paneId).length;
      const bottomTabsInPane = bottomTabs.filter((t) => t.location === 'center' && t.paneId === paneId).length;
      if (resourceListTabsInPane + detailTabsInPane + bottomTabsInPane === 0 && onRequestPaneClose) {
        onRequestPaneClose();
      }
    }, 50);
  }, [paneId, getCurrentTabState, bottomTabs, onRequestPaneClose]);

  const createEnhancedItemFromListData = (item: any, resource: any) => {
    return {
      kind: resource.kind || selectedNode?.data?.name || 'Resource',
      apiVersion: resource.group ? `${resource.group}/${resource.version}` : resource.version,
      metadata: {
        name: item.name,
        namespace: item.namespace,
        creationTimestamp: item.creationTimestamp,
        labels: item.labels || {},
        annotations: item.annotations || {},
        uid: item.uid,
        resourceVersion: item.resourceVersion,
        ownerReferences: item.ownerReferences || [],
        ...(item.metadata || {}),
      },
      status: {
        phase: item.phase || item.status,
        conditions: item.conditions || [],
        ...(item.readyReplicas !== undefined && { readyReplicas: item.readyReplicas }),
        ...(item.replicas !== undefined && { replicas: item.replicas }),
        ...(item.containerStatuses && { containerStatuses: item.containerStatuses }),
        ...(item.initContainerStatuses && { initContainerStatuses: item.initContainerStatuses }),
        ...(item.restarts !== undefined && !item.containerStatuses && { containerStatuses: [{ restartCount: item.restarts }] }),
        ...(item.nodeName && { nodeName: item.nodeName }),
        ...(item.status && typeof item.status === 'object' ? item.status : {}),
      },
      spec: {
        ...(item.replicas !== undefined && { replicas: item.replicas }),
        ...(item.nodeName && { nodeName: item.nodeName }),
        ...(item.serviceAccountName && { serviceAccountName: item.serviceAccountName }),
        ...(item.priorityClassName && { priorityClassName: item.priorityClassName }),
        ...(item.containers && { containers: item.containers }),
        ...(item.spec && typeof item.spec === 'object' ? item.spec : {}),
      },
      ...(item.type && { type: item.type }),
      ...(item.clusterIP && { clusterIP: item.clusterIP }),
      ...(item.ports && { ports: item.ports }),
      ...(item.selector && { selector: item.selector }),
      ...(item.images && { images: item.images }),
      ...(item.qosClass && { qosClass: item.qosClass }),
      ...Object.fromEntries(Object.entries(item).filter(([key]) => !['metadata', 'status', 'spec'].includes(key))),
    };
  };

  const handleItemSelect = (item: any, fromKeyboard: boolean = false) => {
    const resource = activeTab?.resource || selectedNode?.data;
    if (item && resource) void recordNavigation('item', `${item.namespace || ''}/${item.name}`, resource, item).catch(console.error);
    isKeyboardNavigationRef.current = fromKeyboard;
    selectItem(item);
    if (activeTab) {
      updateResourceListTab(activeTab.id, { selectedItem: item });
    }

    const tabStateNow = getCurrentTabState();
    if (tabStateNow?.activeDetailTab && tabStateNow.detailTabs.length > 0 && item && (item.name || item.metadata?.name)) {
      const resource = activeTab?.resource || selectedNode?.data;
      if (resource && currentTab) {
        const activeDetailTabId = tabStateNow.activeDetailTab;
        const activeDetailTabData = tabStateNow.detailTabs.find((dt) => dt.id === activeDetailTabId);

        if (activeDetailTabData) {
          const enhancedItem = createEnhancedItemFromListData(item, resource);
          currentLoadingRequestRef.current = null;
          if (currentAbortControllerRef.current) {
            currentAbortControllerRef.current.abort();
          }

          useStore.setState((s) => ({
            activeTabs: s.activeTabs.map((t) =>
              t.id === currentTab
                ? {
                  ...t,
                  state: {
                    ...t.state,
                    detailData: enhancedItem,
                    detailTabs: t.state.detailTabs.map((dt) =>
                      dt.id === activeDetailTabId ? { ...dt, item: enhancedItem } : dt
                    ),
                  },
                }
                : t
            ),
          }));

          const requestId = `${item.name}-${item.namespace || 'default'}-${Date.now()}`;
          currentLoadingRequestRef.current = requestId;
          const abortController = new AbortController();
          currentAbortControllerRef.current = abortController;

          loadDetails(currentTab, resource, item, abortController.signal)
            .then(() => {
              if (currentLoadingRequestRef.current !== requestId) {
                console.log(`Ignoring stale response for ${item.name}`);
              }
            })
            .catch((error) => {
              if (currentLoadingRequestRef.current === requestId) {
                currentLoadingRequestRef.current = null;
                currentAbortControllerRef.current = null;
              }
              if (error.name !== 'AbortError') {
                console.error('Failed to load details:', error);
              }
            });
        }
      }
    }
  };

  // The rows get one function for the life of the list, so a list render does
  // not re-render every row; it always calls the latest handleItemOpen.
  const handleItemOpenRef = useRef<
    (item: any, isPinned?: boolean) => Promise<void>
  >(async () => {});
  const onItemOpen = useCallback(
    (item: any, isPinned?: boolean) =>
      handleItemOpenRef.current(item, isPinned),
    [],
  );

  const handleItemOpen = async (item: any, isPinned: boolean = false) => {
    const resource = activeTab?.resource || selectedNode?.data;
    if (resource && currentTab) {
      const enhancedItem = createEnhancedItemFromListData(item, resource);
      currentLoadingRequestRef.current = null;
      if (currentAbortControllerRef.current) {
        currentAbortControllerRef.current.abort();
      }

      selectItem(item);
      if (activeTab) {
        updateResourceListTab(activeTab.id, { selectedItem: item });
      }
      openDetailTab(resource, enhancedItem, currentTab, isPinned);
      void recordNavigation('item', `${item.namespace || ''}/${item.name}`, resource, item).catch(console.error);

      const requestId = `${item.name}-${item.namespace || 'default'}-${Date.now()}`;
      currentLoadingRequestRef.current = requestId;
      const abortController = new AbortController();
      currentAbortControllerRef.current = abortController;

      try {
        // loadDetails puts the answer into the detail tab of the cluster it
        // was asked for. Copying the detail of the cluster on screen now
        // into that tab put another cluster's object there after a switch.
        await loadDetails(currentTab, resource, item, abortController.signal);
      } catch (error: any) {
        if (currentLoadingRequestRef.current === requestId) {
          currentLoadingRequestRef.current = null;
          currentAbortControllerRef.current = null;
        }
        const isCancel = error?.name === 'AbortError' || error?.name === 'CanceledError' || error?.code === 'ERR_CANCELED' || error?.message === 'canceled';
        if (!isCancel) {
          console.error('Failed to load details in handleItemOpen:', error);
        }
      }
    }
  };
  handleItemOpenRef.current = handleItemOpen;

  useEffect(() => {
    const openScale = (e: any) => {
      const name = e?.detail?.name;
      const namespace = e?.detail?.namespace;
      const target = listItems.find((i: any) => i.name === name && i.namespace === namespace);
      if (target) {
        const currentReplicas = target.replicas ?? target.spec?.replicas ?? 1;
        setScaleDialog({ item: target, currentReplicas });
        setFocusArea('list');
      }
    };
    window.addEventListener('resourcelist:openScaleDialog', openScale as EventListener);
    return () => window.removeEventListener('resourcelist:openScaleDialog', openScale as EventListener);
  }, [listItems, setFocusArea]);

  useEffect(() => {
    const currentTabIdNow = activeTab?.id || null;
    const currentNodeId = selectedNode?.id || null;
    if (lastTabIdRef.current !== currentTabIdNow || lastNodeIdRef.current !== currentNodeId) {
      lastSelectedKeyRef.current = null;
      if (lastNodeIdRef.current !== currentNodeId) {
        setSelectedResources(new Set());
      }
      lastTabIdRef.current = currentTabIdNow;
      lastNodeIdRef.current = currentNodeId;
    }
  }, [activeTab?.id, selectedNode?.id, setSelectedResources]);

  useEffect(() => {
    if (pollingIntervalRef.current) {
      clearInterval(pollingIntervalRef.current);
      pollingIntervalRef.current = null;
    }
    if (selectedNode && selectedNode.type === 'resource' && currentTab) {
      startRealtime();
    }
  }, [selectedNode, currentTab, startRealtime]);

  // The search box updates on the keystroke; the list follows in a render
  // React can interrupt when the next keystroke arrives.
  const deferredSearchQuery = useDeferredValue(searchQuery);
  const filteredItems = useMemo(
    () => getFilteredItems(deferredSearchQuery),
    [getFilteredItems, deferredSearchQuery],
  );
  filteredItemsRef.current = filteredItems;

  useEffect(() => {
    lastSelectedKeyRef.current = null;
  }, [sortBy, sortOrder]);

  const handleCheckboxChange = useCallback((item: any, event?: React.MouseEvent) => {
    const key = getResourceKey(item);
    const items = filteredItemsRef.current;
    const itemIndex = items.findIndex((i: any) => getResourceKey(i) === key);
    if (itemIndex === -1) return;
    const tabId = activeTabIdRef.current;

    setSelectedResourcesByTab((prev) => {
      const currentSelected = prev[tabId] || new Set<string>();
      if (event?.shiftKey && lastSelectedKeyRef.current) {
        const lastIndex = items.findIndex((i: any) => getResourceKey(i) === lastSelectedKeyRef.current);
        if (lastIndex === -1) {
          lastSelectedKeyRef.current = key;
          const newSelected = new Set(currentSelected);
          newSelected.add(key);
          return { ...prev, [tabId]: newSelected };
        }
        const start = Math.min(lastIndex, itemIndex);
        const end = Math.max(lastIndex, itemIndex);
        const newSelected = new Set(currentSelected);
        for (let i = start; i <= end; i++) {
          const rangeItem = items[i];
          if (rangeItem) newSelected.add(getResourceKey(rangeItem));
        }
        lastSelectedKeyRef.current = key;
        return { ...prev, [tabId]: newSelected };
      } else {
        const newSelected = new Set(currentSelected);
        if (newSelected.has(key)) {
          newSelected.delete(key);
        } else {
          newSelected.add(key);
        }
        lastSelectedKeyRef.current = key;
        return { ...prev, [tabId]: newSelected };
      }
    });
  }, [getResourceKey, activeTabIdRef, setSelectedResourcesByTab]);

  const handleSelectAll = useCallback(() => {
    const tabId = activeTabIdRef.current;
    setSelectedResourcesByTab((prev) => {
      const currentSelected = prev[tabId] || new Set<string>();
      if (currentSelected.size === filteredItems.length) {
        return { ...prev, [tabId]: new Set() };
      } else {
        const allKeys = new Set<string>(filteredItems.map((item: any) => getResourceKey(item)));
        return { ...prev, [tabId]: allKeys };
      }
    });
  }, [filteredItems, getResourceKey, activeTabIdRef, setSelectedResourcesByTab]);

  const handleClearSelection = useCallback(() => {
    setSelectedResources(new Set());
    lastSelectedKeyRef.current = null;
  }, [setSelectedResources]);

  const navHandlers = createNavigationHandlers(
    focusArea,
    filteredItems,
    selectedItem,
    handleItemSelect,
    getResourceKey,
  );

  useRegisteredKeyboard({
    ...Object.fromEntries(
      Object.entries(navHandlers).map(([key, handler]) => [
        key,
        { category: 'list' as const, description: `Navigate list (${key})`, handler },
      ])
    ),
    enter: {
      category: 'list',
      description: 'Open resource details',
      handler: async () => {
        if (focusArea !== 'list') return;
        if (selectedItem) await handleItemOpen(selectedItem);
      },
    },
    h: {
      category: 'list',
      description: 'Back to tree',
      handler: () => {
        if (focusArea === 'list') setFocusArea('tree');
      },
    },
    l: {
      category: 'list',
      description: 'Open details',
      handler: async () => {
        if (focusArea === 'list' && selectedItem) await handleItemOpen(selectedItem);
      },
    },
    escape: {
      category: 'list',
      description: 'Clear search / back to tree',
      handler: () => {
        if (document.querySelector('.command-palette-overlay, .ap-overlay, [role=dialog]')) return;
        if (searchQuery) {
          setSearchQuery('');
          searchInputRef.current?.blur();
        } else if (focusArea === 'list') {
          setFocusArea('tree');
        }
      },
    },
    '/': {
      category: 'list',
      description: 'Focus search',
      handler: (e) => {
        if (focusArea === 'list') {
          e.preventDefault();
          searchInputRef.current?.focus();
        }
      },
    },
    r: {
      category: 'list',
      description: 'Reload list',
      handler: async () => {
        if (focusArea === 'list') await reloadListItems();
      },
    },
  }, `resourceList-${paneId}`);

  const getColumnsForResourceKind = useCallback((kind: string): string[] => {
    if (!kind) return ['NAME', 'STATUS', 'AGE'];
    const isNamespaced = !!selectedNode?.data?.namespaced;
    return getDefaultColumns(kind, isNamespaced, printerColumnsFromItems(listItems));
  }, [getDefaultColumns, selectedNode?.data?.namespaced, listItems]);

  const resourceKindForColumns =
    activeTab?.resource?.kind ||
    selectedNode?.data?.kind ||
    listItems[0]?.kind ||
    'pods';
  // Columns are recomputed for every new list but rarely change; the same
  // columns keep the same array, so rows do not re-render for them.
  const columnSignature = useMemo(
    () => getColumnsForResourceKind(resourceKindForColumns).join('\u0000'),
    [resourceKindForColumns, getColumnsForResourceKind],
  );
  const displayColumns = useMemo(
    () => columnSignature.split('\u0000'),
    [columnSignature],
  );

  // Keyed by the resource, not the tree node id: a restored node is rebuilt
  // from the resource alone.
  const scrollListKey =
    selectedNode?.type === 'resource' && selectedNode.data?.name
      ? `${selectedNode.data.group || ''}/${selectedNode.data.version}/${selectedNode.data.name}`
      : selectedNode?.id || 'none';
  const scrollPositionKey = `${currentTab}-${scrollListKey}`;
  const scrollPosition = getScrollPosition(scrollPositionKey);
  const handleScrollChange = useCallback(
    (position: number) => {
      setScrollPosition(scrollPositionKey, position);
    },
    [scrollPositionKey],
  );

  const handleSort = useCallback((column: string) => {
    const columnKey = column.toLowerCase();
    const newSortOrder = getNextSortOrder(column, sortBy, sortOrder);
    updateCurrentTabState({ sortBy: columnKey, sortOrder: newSortOrder });
    if (activeTab) {
      updateResourceListTab(activeTab.id, { sortBy: columnKey, sortOrder: newSortOrder });
    }
  }, [sortBy, sortOrder, updateCurrentTabState, activeTab, updateResourceListTab]);

  const getColumnValueMemoized = useCallback(
    (item: any, column: string) => getColumnValue(item, column, selectedNode, rolloutStatuses, handleNamespaceChange, currentTab ?? undefined),
    [selectedNode, rolloutStatuses, handleNamespaceChange, currentTab]
  );

  const getSortIndicatorMemoized = useCallback(
    (column: string) => getSortIndicator(column, sortBy, sortOrder),
    [sortBy, sortOrder]
  );

  // Loading, received and failed are kept for the list on screen (the tree
  // selection) in the cluster tab's state, and for every list by topic. A
  // split pane showing another list reads its own, not the focused one's.
  const listTopic =
    currentTab && selectedNode?.type === 'resource' && selectedNode.data?.version && selectedNode.data?.name
      ? itemsTopic(currentTab, selectedNode.data)
      : null;
  const tabNode = tabState?.selectedNode;
  const shownTopic =
    currentTab && tabNode?.type === 'resource' && tabNode.data ? itemsTopic(currentTab, tabNode.data) : null;
  const ownsTabState = !listTopic || shownTopic === listTopic;
  const listHealth = useStore((s) => (listTopic ? s.topicHealth?.[listTopic] : undefined));
  const listIsLoading = ownsTabState ? !!tabState?.isLoadingListItems : !listHealth?.live && !listHealth?.failing;
  const listHasReceived = ownsTabState ? !!tabState?.hasReceivedInitialListData : !!listHealth?.live;
  const listLoadError = (ownsTabState ? tabState?.loadError : listHealth?.failing?.error) ?? null;
  const releaseRealtimeTopics = useStore((s) => s.releaseRealtimeTopics);
  const retryList = useCallback(() => {
    if (ownsTabState || !listTopic) {
      void reloadListItems();
      return;
    }
    // A pane's own list: subscribed again from scratch, the focused one is
    // left as it is.
    releaseRealtimeTopics((t) => t === listTopic);
    startRealtime(true);
  }, [ownsTabState, listTopic, reloadListItems, releaseRealtimeTopics, startRealtime]);

  const isDisconnected = useStore(
    (s) =>
      s.getOverallState() !== 'connected' ||
      !!(currentTab && s.clusterErrors[currentTab]),
  );

  const renderResourceList = () => {
    return (
      <div className={`resource-list-content ${isDisconnected ? 'disconnected' : ''}`} style={{ position: 'relative' }}>
        <DisconnectedOverlay cluster={currentTab || undefined} lastUpdate={tabState?.hasReceivedInitialListData ? Date.now() : undefined} />
        {toasts.length > 0 && (
          <div className="resource-list-toasts">
            {toasts.map((toast) => (
              <div key={toast.id} className={`resource-list-toast resource-list-toast-${toast.type}`}>
                <div className="resource-list-toast-icon">
                  {toast.type === 'success' && <CheckCircledIcon width={14} height={14} />}
                  {toast.type === 'error' && <CrossCircledIcon width={14} height={14} />}
                </div>
                <span className="resource-list-toast-message">{toast.message}</span>
                <button className="resource-list-toast-close" onClick={() => removeToast(toast.id)}>
                  <Cross2Icon width={10} height={10} />
                </button>
              </div>
            ))}
          </div>
        )}
        {selectedNode && (
          <ResourceControlsBar
            namespaces={namespaces}
            selectedNamespaces={selectedNamespaces}
            onNamespaceChange={handleNamespaceChange}
            selectedCount={selectedResources.size}
            isActionsDisabled={false}
            resourceKind={selectedNode?.data?.kind}
            onBulkAction={actions.handleBulkAction}
            onClearSelection={handleClearSelection}
            searchQuery={searchQuery}
            onSearchChange={setSearchQuery}
            filteredCount={filteredItems.length}
            totalCount={namespaceFilteredItems.length}
            listSync={isFocusedPane === false ? null : tabState?.listSync}
          />
        )}
        <ResourceTable filterText={deferredSearchQuery}
          key={activeTabId}
          listItems={filteredItems}
          selectedItem={selectedItem}
          navigationReveal={navigationReveal}
          selectedResources={selectedResources}
          displayColumns={displayColumns}
          onItemOpen={onItemOpen}
          onCheckboxChange={handleCheckboxChange}
          onSelectAll={handleSelectAll}
          onSort={handleSort}
          getColumnValue={getColumnValueMemoized}
          isKeyboardNavigationRef={isKeyboardNavigationRef}
          getSortIndicator={getSortIndicatorMemoized}
          getResourceKey={getResourceKey}
          selectedNode={selectedNode}
          onActionClick={actions.handleActionClick}
          restartingItems={restartingItems}
          resourceKind={resourceKindForColumns}
          isLoading={listIsLoading}
          hasReceivedData={listHasReceived}
          rolloutStatuses={rolloutStatuses}
          handleNamespaceChange={handleNamespaceChange}
          loadError={listLoadError}
          lastSyncAt={listHealth?.lastSyncAt}
          cluster={currentTab}
          onRetry={retryList}
          scrollPosition={scrollPosition}
          onScrollChange={handleScrollChange}
          totalBeforeNamespaceFilter={listItems.length}
          hasNamespaceFilter={selectedNamespaces && selectedNamespaces.length > 0}
          onClearNamespaceFilter={() => handleNamespaceChange('all')}
        />
      </div>
    );
  };

  const openClusterDashboards = useStore(useShallow((s) =>
    s.activeTabs.filter((tab) => (tab.state?.resourceListTabs || []).some((rlt: any) => rlt.resource?.kind === 'ClusterDashboard')).map((tab) => tab.id)
  ));

  const isDashboardActiveTab = activeTab?.resource?.kind === 'ClusterDashboard';

  const keptListsRef = useRef(new Map<string, React.ReactNode>());
  for (const id of [...keptListsRef.current.keys()]) {
    if (!allCenterTabs.some((t) => t.id === id)) keptListsRef.current.delete(id);
  }

  return (
    <div
      className={`resource-list ${focusArea === 'list' ? 'focused' : ''}`}
      onClick={() => setFocusArea('list')}
      onDragOver={(e) => {
        const isTabDrag = e.dataTransfer.types.includes('tab-type');
        const isSamePane = e.dataTransfer.types.includes(`source-pane-id:${paneId || 'root'}`);
        if (isTabDrag && !isSamePane) {
          e.preventDefault();
          e.dataTransfer.dropEffect = 'move';
          if (!e.currentTarget.classList.contains('drag-over')) {
            e.currentTarget.classList.add('drag-over');
          }
        }
      }}
      onDragLeave={(e) => {
        const rect = e.currentTarget.getBoundingClientRect();
        if (e.clientX < rect.left || e.clientX >= rect.right || e.clientY < rect.top || e.clientY >= rect.bottom) {
          e.currentTarget.classList.remove('drag-over');
        }
      }}
      onDrop={async (e) => {
        if (!e.dataTransfer.types.includes('tab-type')) return;
        e.preventDefault();
        e.currentTarget.classList.remove('drag-over');

        const tabType = e.dataTransfer.getData('tab-type');
        const tabId = e.dataTransfer.getData('tab-id');
        const sourcePane = e.dataTransfer.getData('source-pane');
        const sourcePaneId = e.dataTransfer.getData('source-pane-id') || 'root';

        if (tabType === 'detail' && sourcePane === 'detail' && tabId) {
          e.stopPropagation();
          moveDetailTab(tabId, 'center', paneId || 'root');
          setLocalActiveTab(tabId);
        } else if (tabType === 'bottom' && sourcePane === 'bottom' && tabId) {
          e.stopPropagation();
          moveBottomTab(tabId, 'center', paneId || 'root');
          activateTabDelayed(tabId);
        } else if (tabType === 'resource-list' && tabId) {
          const moveToPane = (paneId as string) || 'root';
          try {
            useStore.getState().moveResourceListTabToPane(tabId, moveToPane);
          } catch { }
          setLocalActiveTab(tabId);
          if (sourcePaneId !== moveToPane) {
            setTimeout(() => {
              window.dispatchEvent(new CustomEvent('centerPane:requestClose', { detail: { paneId: sourcePaneId } }));
            }, 0);
          }
        }
      }}
    >
      <Tabs.Root
        value={activeTabId || ''}
        onValueChange={(tabId) => {
          setLocalActiveTab(tabId);
          setActiveResourceListTab(tabId);
          if (paneId) {
            try {
              useStore.getState().setActiveResourceListTabForPane(paneId, tabId);
            } catch { }
          }
          const tab = allCenterTabs.find((t) => t.id === tabId);
          if (tab && 'items' in tab) {
            const node = useStore.getState().getCurrentTabState()?.selectedNode;
            void recordNavigation(node?.type || 'resource', node?.id || '', tab.resource, tab.selectedItem).catch(console.error);
          }
          if (!paneId && tab && 'item' in tab) {
            setActiveDetailTab(tabId);
          } else if (!paneId && tab && 'type' in tab && (tab.type === 'logs' || tab.type === 'shell' || tab.type === 'edit')) {
            setActiveBottomTab(tabId);
          }
        }}
        className="resource-list-tabs-root"
      >
        <div className="resource-list-tabs-header">
          <Tabs.List
            ref={tabsListRef}
            className="resource-list-tabs-list"
            onDragOver={(e) => {
              const isTab = e.dataTransfer.types.includes('tab-type');
              if (!isTab) return;
              e.preventDefault();
              e.dataTransfer.dropEffect = 'move';
              const isSamePane = e.dataTransfer.types.includes(`source-pane-id:${paneId || 'root'}`);
              if (isSamePane && tabsListRef.current) {
                const tabElements = tabsListRef.current.querySelectorAll('.resource-list-tab-wrapper');
                const mouseX = e.clientX;
                let insertIdx = tabElements.length;
                for (let i = 0; i < tabElements.length; i++) {
                  const rect = tabElements[i].getBoundingClientRect();
                  const midPoint = rect.left + rect.width / 2;
                  if (mouseX < midPoint) {
                    insertIdx = i;
                    break;
                  }
                }
                setDropInsertIndex(insertIdx);
              }
            }}
            onDragLeave={(e) => {
              const rect = e.currentTarget.getBoundingClientRect();
              if (e.clientX < rect.left || e.clientX >= rect.right || e.clientY < rect.top || e.clientY >= rect.bottom) {
                setDropInsertIndex(null);
              }
            }}
            onDrop={async (e) => {
              if (!e.dataTransfer.types.includes('tab-type')) return;
              e.preventDefault();
              const isSamePane = e.dataTransfer.types.includes(`source-pane-id:${paneId || 'root'}`);
              const tabType = e.dataTransfer.getData('tab-type');
              const tabId = e.dataTransfer.getData('tab-id');
              const sourcePane = e.dataTransfer.getData('source-pane');
              const fromIndex = parseInt(e.dataTransfer.getData('tab-index'));

              if (isSamePane && tabType === 'resource-list' && dropInsertIndex !== null) {
                e.stopPropagation();
                const toIndex = fromIndex < dropInsertIndex ? dropInsertIndex - 1 : dropInsertIndex;
                if (fromIndex !== toIndex) {
                  reorderResourceListTabs(fromIndex, toIndex);
                }
                setDropInsertIndex(null);
              } else if (tabType === 'detail' && sourcePane === 'detail' && tabId) {
                moveDetailTab(tabId, 'center', paneId || 'root');
                setLocalActiveTab(tabId);
              } else if (tabType === 'bottom' && sourcePane === 'bottom' && tabId) {
                moveBottomTab(tabId, 'center', paneId || 'root');
                activateTabDelayed(tabId);
              }
              setDropInsertIndex(null);
            }}
          >
            {allCenterTabs.map((tab, index) => {
              const isDetailTabType = 'item' in tab;
              const isResourceListTabType = 'items' in tab;
              const isBottomTabType = 'type' in tab && (tab.type === 'logs' || tab.type === 'deployment-logs' || tab.type === 'shell' || tab.type === 'edit' || tab.type === 'trace');

              return (
                <div
                  key={tab.id}
                  className={`resource-list-tab-wrapper ${isDetailTabType ? 'detail-tab-in-center' : ''} ${isBottomTabType ? 'bottom-tab-in-center' : ''}`}
                  draggable
                  onDragStart={(e) => {
                    const sourcePaneId = (paneId as string) || 'root';
                    e.dataTransfer.effectAllowed = 'move';
                    e.dataTransfer.setData('tab-index', index.toString());
                    e.dataTransfer.setData('tab-id', tab.id);
                    e.dataTransfer.setData('tab-type', isDetailTabType ? 'detail' : isBottomTabType ? 'bottom' : 'resource-list');
                    e.dataTransfer.setData('source-pane', 'center');
                    e.dataTransfer.setData('source-pane-id', sourcePaneId);
                    e.dataTransfer.setData(`source-pane-id:${sourcePaneId}`, '');
                    e.currentTarget.classList.add('dragging');
                  }}
                  onDragEnd={(e) => {
                    e.currentTarget.classList.remove('dragging');
                    setDropInsertIndex(null);
                  }}
                >
                  {dropInsertIndex === index && <div className="tab-drop-indicator" />}
                  <Tabs.Trigger
                    value={tab.id}
                    className="resource-list-tab"
                    onDoubleClick={() => {
                      if ('isPinned' in tab && !tab.isPinned) {
                        if (isResourceListTabType) {
                          pinResourceListTab(tab.id);
                        } else if (isDetailTabType) {
                          pinDetailTab(tab.id);
                        }
                      }
                    }}
                    onContextMenu={(e) => handleTabContextMenu(e, tab, isDetailTabType, isBottomTabType, isResourceListTabType)}
                  >
                    <span className="tab-icon">
                      {isBottomTabType ? (
                        tab.type === 'logs' ? <ReaderIcon /> :
                          tab.type === 'shell' ? <DesktopIcon /> :
                            tab.type === 'edit' ? <FileTextIcon /> :
                              tab.type === 'trace' ? <CrossplaneIcon width={14} height={14} /> : null
                      ) : (
                        getResourceIcon(isDetailTabType ? tab.item?.kind : tab.resource?.kind || 'Unknown')
                      )}
                    </span>
                    <span
                      className="tab-title"
                      style={{
                        fontStyle: 'isPinned' in tab && !tab.isPinned ? 'italic' : 'normal',
                        fontWeight: isFocusedPane && activeTabId === tab.id ? 550 : 'normal',
                      }}
                    >
                      {('customTitle' in tab ? tab.customTitle : null) || tab.title}
                    </span>
                  </Tabs.Trigger>
                  {'isPinned' in tab && !tab.isPinned && activeTabId === tab.id && (
                    <button
                      className="tab-pin"
                      type="button"
                      aria-label={'Pin preview ' + tab.title}
                      title="Pin this tab to keep it open when you select another resource"
                      onClick={() => isResourceListTabType ? pinResourceListTab(tab.id) : pinDetailTab(tab.id)}
                    >
                      <DrawingPinIcon aria-hidden="true" />
                    </button>
                  )}
                  <button
                    aria-label={'Close '+tab.title}
                    className="tab-close"
                    onClick={(e) => {
                      e.stopPropagation();
                      if (isDetailTabType) {
                        closeDetailTab(tab.id);
                      } else if (isBottomTabType) {
                        closeBottomTab(tab.id);
                      } else {
                        closeResourceListTab(tab.id);
                      }
                      checkAndClosePaneIfEmpty();
                    }}
                    title="Close tab"
                  >
                    <Cross2Icon />
                  </button>
                </div>
              );
            })}
            {dropInsertIndex === allCenterTabs.length && <div className="tab-drop-indicator tab-drop-indicator-end" />}
          </Tabs.List>
          <div className="tabs-list-actions">
            <button
              className="split-button"
              onClick={() => window.dispatchEvent(new CustomEvent('centerPane:split', { detail: { paneId: paneId || 'root', direction: 'vertical' } }))}
              title="Split Vertical (⌘\)"
              aria-label="Open beside in a vertical split"
            >
              <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5">
                <rect x="1" y="1" width="6" height="14" />
                <rect x="9" y="1" width="6" height="14" />
              </svg>
            </button>
            <button
              className="split-button"
              onClick={() => window.dispatchEvent(new CustomEvent('centerPane:split', { detail: { paneId: paneId || 'root', direction: 'horizontal' } }))}
              title="Split Horizontal (⌘⇧\)"
              aria-label="Split pane horizontally"
            >
              <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5">
                <rect x="1" y="1" width="14" height="6" />
                <rect x="1" y="9" width="14" height="6" />
              </svg>
            </button>
            {paneId && paneId !== 'root' && onRequestPaneClose && (
              <button
                className="split-button close-pane-button"
                onClick={onRequestPaneClose}
                title="Close Pane"
                aria-label="Close pane"
              >
                <Cross2Icon />
              </button>
            )}
          </div>
        </div>
        {allCenterTabs.length === 0 ? (
          <div
            className="resource-list-tab-content"
            style={{ flex: 1, display: 'flex', alignItems: 'center', justifyContent: 'center', color: 'var(--text2)' }}
            onDragOver={(e) => {
              if (e.dataTransfer.types.includes('tab-type')) {
                e.preventDefault();
                e.dataTransfer.dropEffect = 'move';
              }
            }}
            onDrop={async (e) => {
              if (!e.dataTransfer.types.includes('tab-type')) return;
              e.preventDefault();
              const tabId = e.dataTransfer.getData('tab-id');
              const tabType = e.dataTransfer.getData('tab-type');
              const sourcePane = e.dataTransfer.getData('source-pane');

              if (tabType === 'detail' && sourcePane === 'detail' && tabId) {
                e.stopPropagation();
                moveDetailTab(tabId, 'center', paneId || 'root');
                activateTabDelayed(tabId);
              } else if (tabType === 'bottom' && sourcePane === 'bottom' && tabId) {
                e.stopPropagation();
                moveBottomTab(tabId, 'center', paneId || 'root');
                activateTabDelayed(tabId);
              }
            }}
          >
            <div style={{ textAlign: 'center' }}>
              <div style={{ marginBottom: '8px' }}>No tabs open in this pane</div>
              <div style={{ fontSize: '12px', marginBottom: '4px' }}>Select a resource from the sidebar to open a tab</div>
              <div style={{ fontSize: '12px', color: 'var(--text3)' }}>Or drag tabs here from other panes</div>
            </div>
          </div>
        ) : (
          <div className="resource-list-tab-panels">
          {allCenterTabs.map((tab) => {
            const isDetailTabType = 'item' in tab;
            const isBottomTabType = 'type' in tab && (tab.type === 'logs' || tab.type === 'deployment-logs' || tab.type === 'shell' || tab.type === 'edit' || tab.type === 'trace');
            const isActive = activeTabId === tab.id;
            const isListTab = !isDetailTabType && !isBottomTabType && !PAGE_KINDS.has(tab.resource?.kind);

            // A list tab keeps its table mounted while hidden. Its last rendered
            // element is reused as is, so React skips it entirely and switching
            // back shows the existing rows instead of rebuilding the table.
            let listContent: React.ReactNode = null;
            if (isListTab) {
              if (isActive) {
                listContent = renderResourceList();
                keptListsRef.current.set(tab.id, listContent);
              } else {
                listContent = keptListsRef.current.get(tab.id) ?? null;
              }
            }

            return (
              <Tabs.Content
                key={tab.id}
                value={tab.id}
                className={`resource-list-tab-content${isListTab && listContent !== null ? ' kept-alive' : ''}`}
                forceMount={isListTab && listContent !== null ? true : undefined}
              >
                {isDetailTabType ? (
                  <DetailTabContent tab={tab} />
                ) : isBottomTabType ? (
                  <BottomTabContent tab={tab} />
                ) : (
                  <div style={{ display: isActive || isListTab ? 'flex' : 'none', flexDirection: 'column', height: '100%', minHeight: 0, overflow: 'hidden' }}>
                    {tab.resource?.kind === 'ClusterDashboard' ? (
                      null
                    ) : tab.resource?.kind === 'ClusterSettings' ? (
                      <ClusterSettings key={`cluster-settings-${tab.id}`} cluster={tab.cluster || currentTab || ''} />
                    ) : tab.resource?.kind === 'FinOpsDashboard' ? (
                      <FinOpsDashboard key={`finops-dashboard-${tab.id}`} cluster={tab.cluster || currentTab || ''} />
                    ) : tab.resource?.kind === 'CertificatesDashboard' ? (
                      <CertificatesPage key={`certificates-dashboard-${tab.id}`} cluster={tab.cluster || currentTab || ''} />
                    ) : tab.resource?.kind === 'RightsizingDashboard' ? (
                      <RightsizingDashboard key={`rightsizing-dashboard-${tab.id}`} cluster={tab.cluster || currentTab || ''} />
                    ) : tab.resource?.kind === 'TopologyView' ? (
                      <TopologyPage key={`topology-${tab.id}`} cluster={tab.cluster || currentTab || ''} />
                    ) : tab.resource?.kind === 'NetworkPage' ? (
                      <NetworkPage key={`network-page-${tab.id}`} cluster={tab.cluster || currentTab || ''} />
                    ) : tab.resource?.kind === 'HelmReleases' ? (
                      <HelmPage key={`helm-page-${tab.id}`} cluster={currentTab || ''} />
                    ) : tab.resource?.kind === 'IncidentTimeline' ? (
                      <IncidentTimelinePage key={`incident-timeline-${tab.id}`} cluster={tab.cluster || currentTab || ''} />
                    ) : tab.resource?.kind === 'ResourceCompare' ? (
                      <ComparePage key={`resource-compare-${tab.id}`} cluster={tab.cluster || currentTab || ''} />
                    ) : tab.resource?.kind === 'UpgradeReadiness' ? (
                      <UpgradeReadinessPage key={`upgrade-readiness-${tab.id}`} cluster={tab.cluster || currentTab || ''} />
                    ) : tab.resource?.kind === 'AccessExplorer' ? (
                      <AccessPage key={`access-${tab.id}`} cluster={tab.cluster || currentTab || ''} />
                    ) : tab.resource?.kind === 'HealthIssues' ? (
                      <IssuesPage key={`health-issues-${tab.id}`} cluster={tab.cluster || currentTab || ''} />
                    ) : tab.resource?.kind === 'HealthAudit' ? (
                      <AuditPage key={`health-audit-${tab.id}`} cluster={tab.cluster || currentTab || ''} />
                    ) : tab.resource?.kind === 'ChangesFeed' ? (
                      <ChangesFeedPage key={`changes-feed-${tab.id}`} cluster={tab.cluster || currentTab || ''} />
                    ) : tab.resource?.kind === 'ImageInspector' ? (
                      <ImageInspectorPage key={`image-${tab.id}`} cluster={tab.cluster || currentTab || ''} target={tab.resource?.image} />
                    ) : tab.resource?.kind === 'ArgoApplicationsOverview' ? (
                      <ArgoApplicationsPage key={`argo-apps-${tab.id}`} cluster={currentTab || ''} />
                    ) : tab.resource?.kind === 'GitOpsOverview' ? (
                      <GitOpsPage key={`gitops-${tab.id}`} cluster={currentTab || ''} />
                    ) : tab.resource?.kind === 'CNPGOverview' ? (
                      <CNPGPage key={`cnpg-${tab.id}`} cluster={currentTab || ''} />
                    ) : (
                      listContent
                    )}
                  </div>
                )}
              </Tabs.Content>
            );
          })}
          </div>
        )}
      </Tabs.Root>

      {openClusterDashboards.map(cluster => (
        <div
          key={`persistent-dashboard-${cluster}`}
          className="persistent-dashboard-layer"
          style={{
            display: currentTab === cluster && isDashboardActiveTab ? 'flex' : 'none',
            flexDirection: 'column',
            position: 'absolute',
            top: 38,
            left: 0,
            right: 0,
            bottom: 0,
            zIndex: 10,
            backgroundColor: 'var(--content)',
            overflow: 'auto',
          }}
        >
          <ClusterDashboard cluster={cluster} />
        </div>
      ))}

      {(showDeleteConfirm || showRemoveFinalizersConfirm || scaleDialog || taintDialog ||
        drainDialog || drainResults || actionMenu || tabContextMenu) && (
        <ResourceListDialogs
          showDeleteConfirm={showDeleteConfirm}
          setShowDeleteConfirm={setShowDeleteConfirm}
          selectedResourcesCount={selectedResources.size}
          onConfirmDelete={actions.confirmDelete}
          showRemoveFinalizersConfirm={showRemoveFinalizersConfirm}
          setShowRemoveFinalizersConfirm={setShowRemoveFinalizersConfirm}
          onConfirmRemoveFinalizers={actions.confirmRemoveFinalizers}
          scaleDialog={scaleDialog}
          setScaleDialog={setScaleDialog}
          isScaling={isScaling}
          onConfirmScale={actions.confirmScale}
          taintDialog={taintDialog}
          setTaintDialog={setTaintDialog}
          isTainting={isTainting}
          onConfirmTaint={actions.confirmTaint}
          drainDialog={drainDialog}
          setDrainDialog={setDrainDialog}
          drainOptions={drainOptions}
          setDrainOptions={setDrainOptions}
          isDraining={isDraining}
          onConfirmDrain={actions.confirmDrain}
          drainResults={drainResults}
          setDrainResults={setDrainResults}
          actionMenu={actionMenu}
          setActionMenu={setActionMenu}
          selectedNode={selectedNode}
          onActionSelect={actions.handleActionSelect}
          tabContextMenu={tabContextMenu}
          setTabContextMenu={setTabContextMenu}
          onTabContextAction={handleTabContextAction}
          onSplitPane={handleSplitPane}
        />
      )}
    </div>
  );
};

export default ResourceList;
