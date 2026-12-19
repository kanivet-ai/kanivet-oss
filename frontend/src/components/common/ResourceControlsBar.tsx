import { useRef, ReactNode } from 'react';
import NamespaceSelector from './NamespaceSelector';
import BulkActionsDropdown from './BulkActionsDropdown';
import SearchInput from './SearchInput';
import type { ListSync } from '../../store/types';
import './ResourceControlsBar.css';

interface ResourceControlsBarProps {
  namespaces?: string[];
  selectedNamespaces?: string[];
  onNamespaceChange?: (namespace: string) => void;
  selectedCount?: number;
  isActionsDisabled?: boolean;
  resourceKind?: string;
  onBulkAction?: (action: string) => void;
  onClearSelection?: () => void;
  searchQuery?: string;
  onSearchChange?: (query: string) => void;
  filteredCount?: number;
  totalCount?: number;
  itemCount?: number;
  showNamespaces?: boolean;
  showBulkActions?: boolean;
  showSearch?: boolean;
  onRefresh?: () => void;
  customStatus?: ReactNode;
  // Set while the list is still arriving, so the count is not read as final.
  listSync?: ListSync | null;
}

// The share of a list that has arrived. It stops short of 100: the list is
// only complete when listSync is cleared.
const loadedPercent = ({ loaded, total }: ListSync) =>
  total ? Math.min(99, Math.floor((loaded / total) * 100)) : null;

const ResourceControlsBar = ({
  namespaces = [],
  selectedNamespaces = [],
  onNamespaceChange,
  selectedCount = 0,
  isActionsDisabled = false,
  resourceKind = '',
  onBulkAction,
  onClearSelection,
  searchQuery = '',
  onSearchChange,
  filteredCount = 0,
  totalCount = 0,
  itemCount,
  showNamespaces = true,
  showBulkActions = true,
  showSearch = true,
  onRefresh,
  customStatus,
  listSync,
}: ResourceControlsBarProps) => {
  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const effectiveTotalCount = itemCount ?? totalCount;
  const percent = listSync ? loadedPercent(listSync) : null;

  return (
    <div className="resource-controls">
      {showNamespaces && namespaces.length > 0 ? (
        <NamespaceSelector
          namespaces={namespaces}
          selectedNamespaces={selectedNamespaces}
          onChange={onNamespaceChange!}
        />
      ) : (
        showNamespaces && <div className="namespace-controls-placeholder"></div>
      )}

      <div className="item-count" aria-busy={!!listSync}>
        {effectiveTotalCount} {effectiveTotalCount === 1 ? 'item' : 'items'}
        {listSync && (
          <span className="item-count-loading">
            {' · '}loading{percent === null ? '…' : ` ${percent}%`}
          </span>
        )}
      </div>

      {showBulkActions && (
        <BulkActionsDropdown
          selectedCount={selectedCount}
          isDisabled={isActionsDisabled}
          resourceKind={resourceKind}
          onAction={onBulkAction!}
          onClearSelection={onClearSelection}
        />
      )}

      {customStatus && (
        <div className="custom-status-container">
          {customStatus}
        </div>
      )}

      {showSearch && (
        <div className="search-container">
          <SearchInput
            suggestions={resourceKind.toLowerCase()==='pod'?['reason:CrashLoopBackOff','reason:ImagePullBackOff','previous:OOMKilled','status:Running','node:','restarts:1','namespace:']:undefined}
            placeholder={resourceKind.toLowerCase() === 'pod' ? "Filter pods · reason: or restarts:" : "Filter rows by name or status…"}
            ref={searchInputRef}
            value={searchQuery}
            onChange={onSearchChange!}
            onClear={() => searchInputRef.current?.focus()}
            showResultCount={true}
            resultCount={filteredCount}
            totalCount={effectiveTotalCount}
          />
        </div>
      )}

      {onRefresh && (
        <button
          className="refresh-button"
          onClick={onRefresh}
          title="Refresh"
        >
          ↻
        </button>
      )}
    </div>
  );
};

export default ResourceControlsBar;
