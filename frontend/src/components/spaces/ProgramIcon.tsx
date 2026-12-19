const codex = new URL('./codex.svg', import.meta.url).href;
const claude = new URL('./claude.svg', import.meta.url).href;
import { CodeIcon } from '@radix-ui/react-icons';

export function ProgramIcon({ program }: { program: string }) {
  const logo =
    program === 'codex' ? codex : program === 'claude' ? claude : null;
  return (
    <i className="ks-program" title={program} aria-hidden="true">
      {logo ? (
        <img alt="" draggable={false} src={logo} width={14} height={14} />
      ) : program === 'shell' ? (
        <svg
          viewBox="0 0 16 16"
          width="14"
          height="14"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.4"
          strokeLinecap="round"
          strokeLinejoin="round"
        >
          <path d="M2 3l5 5-5 5m6 0h6" />
        </svg>
      ) : (
        <CodeIcon />
      )}
    </i>
  );
}

export function shortPath(path: string) {
  return path?.replace(/^\/(?:Users|home)\/[^/]+(?=\/|$)/, '~') || '~';
}
