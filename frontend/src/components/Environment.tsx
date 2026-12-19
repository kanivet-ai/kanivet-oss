import { create } from 'zustand';

const storageKey = 'kanivet.environments.v1';
export const environments = ['Production', 'Staging', 'Sandbox', 'Development', 'Test'];
function readLabels(): Record<string, string> {
  try {
    const labels = JSON.parse(localStorage.getItem(storageKey) || '{}');
    return Object.fromEntries(
      Object.entries(labels).filter(([, label]) => environments.includes(String(label))),
    ) as Record<string, string>;
  } catch {
    return {};
  }
}

// Display labels only. Always use the actual context ID for operations.
export const useEnvironment = create<{
  labels: Record<string, string>;
  setLabel: (cluster: string, value: string) => void;
}>((set, get) => ({
  labels: readLabels(),
  setLabel(cluster, value) {
    const labels = { ...get().labels, [cluster]: value };
    set({ labels });
    try {
      localStorage.setItem(storageKey, JSON.stringify(labels));
    } catch {
      window.alert('Environment label updated for this session only.');
    }
  },
}));

export function Environment({ cluster }: { cluster: string }) {
  const label = useEnvironment((s) => s.labels[cluster]);
  if (!label || !environments.includes(label)) return null;
  return (
    <strong
      title={cluster}
      style={{
        display: 'inline-block',
        border: '1px solid currentColor',
        borderRadius: 4,
        padding: '1px 5px',
        marginRight: 5,
        fontSize: 11,
        color: label === 'Production' ? 'var(--warning-color, #cb8328)' : 'inherit',
      }}
    >
      {label}
    </strong>
  );
}
