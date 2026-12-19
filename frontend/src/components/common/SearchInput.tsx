import { forwardRef,useId } from 'react';
import './SearchInput.css';

interface SearchInputProps {
  suggestions?:string[];
  value: string;
  onChange: (value: string) => void;
  onClear?: () => void;
  placeholder?: string;
  showResultCount?: boolean;
  resultCount?: number;
  totalCount?: number;
}

const SearchInput = forwardRef<HTMLInputElement, SearchInputProps>(
  (
    {
      value,
      onChange,
      onClear,
      suggestions,
      placeholder = 'Search...',
      showResultCount = false,
      resultCount = 0,
      totalCount = 0,
    },
    ref,
  ) => {
    const list=useId();
    const handleClear = () => {
      onChange('');
      onClear?.();
    };

    return (
      <div className="search-input-container">
        <input
          ref={ref}
          list={suggestions?list:undefined}
          aria-label={placeholder}
          type="text"
          className="search-input"
          placeholder={placeholder}
          value={value}
          onChange={(e) => onChange(e.target.value)}
        />
        {suggestions && <datalist id={list}>{suggestions.map(value=><option key={value} value={value}/>)}</datalist>}
        {value && (
          <button
            className="search-clear"
            onClick={handleClear}
            title="Clear search"
          >
            ✕
          </button>
        )}
        {showResultCount && value && (
          <span className="search-results-count">
            {resultCount} of {totalCount}
          </span>
        )}
      </div>
    );
  },
);

SearchInput.displayName = 'SearchInput';

export default SearchInput;
