import { useState } from 'react';
import {
  ExternalLinkIcon,
  PlayIcon,
  StopIcon,
  ReloadIcon,
  TrashIcon,
  Pencil1Icon,
  PlusIcon,
  ArrowRightIcon,
} from '@radix-ui/react-icons';
import { getErrorMessage } from '../../utils/errorMessage';
import type { Target, NetRef } from '../../types/network';
import type { PortForward } from '../../services/api/types';
import {
  useForwards,
  createForward,
  changeForward,
  localAddress,
  openForward,
} from './forwardStore';
import TargetPicker from './TargetPicker';
import ClipboardCopy from '../common/ClipboardCopy';
import './PortForwards.css';

export function PortForwards({
  cluster,
  targets,
  targetsError,
  reloadTargets,
}: {
  cluster: string;
  targets: Target[];
  targetsError: string | null;
  reloadTargets: () => void;
}) {
  const { rows, loaded, error } = useForwards(cluster);
  const [query, search] = useState('');
  const [ns, filter] = useState('');
  const [editing, edit] = useState('');
  const [target, pick] = useState<NetRef | null>(null);
  const [remote, setRemote] = useState('');
  const [local, setLocal] = useState('');
  const [failure, fail] = useState('');
  const [pending, setPending] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const active = rows.filter((r) => r.active);
  const namespaces = [...new Set(rows.map((r) => r.namespace))].sort();
  const selected = namespaces.includes(ns) ? ns : '';
  const visible = rows.filter(
    (r) =>
      (!selected || r.namespace === selected) &&
      [
        r.name,
        r.namespace,
        r.kind,
        r.podName,
        r.localPort,
        r.remotePort,
        r.port,
      ]
        .join(' ')
        .toLowerCase()
        .includes(query.trim().toLowerCase()),
  );
  const current = rows.find((r) => r.id === editing);
  const choices = targets.filter(
    (t) => t.ref.kind === 'Pod' || t.ref.kind === 'Service',
  );
  function configure(row?: PortForward) {
    if (!row) reloadTargets();
    edit(row?.id || 'new');
    setRemote(row ? String(row.port) : '');
    setLocal(row ? String(row.localPort) : '');
    pick(null);
    fail('');
    setConfirm(false);
  }
  async function run(action: () => Promise<unknown>) {
    setPending(true);
    fail('');
    try {
      await action();
      edit('');
      setConfirm(false);
    } catch (e) {
      fail(getErrorMessage(e, 'Could not update port forwarding'));
    } finally {
      setPending(false);
    }
  }
  function submit() {
    if (current)
      return run(() => changeForward(current, 'start', Number(local)));
    if (
      !target?.namespace ||
      !target.name ||
      (target.kind !== 'Pod' && target.kind !== 'Service')
    )
      return;
    const dest = {
      cluster,
      kind: target.kind as 'Service' | 'Pod',
      namespace: target.namespace,
      name: target.name,
      port: Number(remote),
    };
    return run(async () => {
      await createForward(dest, Number(local));
      filter('');
      search('');
    });
  }
  return (
    <div className="pf-panel">
      <div className="pf-tools">
        <input
          type="search"
          className="ap-input"
          aria-label="Filter forwards"
          placeholder="Filter by name or port"
          value={query}
          onChange={(e) => search(e.target.value)}
        />
        <select
          className="ap-select"
          aria-label="Filter by namespace"
          value={selected}
          onChange={(e) => filter(e.target.value)}
        >
          <option value="">All namespaces</option>
          {namespaces.map((n) => (
            <option key={n}>{n}</option>
          ))}
        </select>
        <span className="pf-summary">
          {active.length} active · {rows.length} total
        </span>
        {active.length > 0 && (
          <button
            className="ap-btn ap-btn--sm"
            disabled={pending}
            onClick={() => {
              setConfirm(true);
              edit('');
            }}
          >
            Stop all
          </button>
        )}
        <button
          type="button"
          className="ap-btn ap-btn--primary ap-btn--sm"
          disabled={pending}
          onClick={() => configure()}
        >
          <PlusIcon />
          New forward
        </button>
      </div>
      {confirm && (
        <div className="pf-confirm ap-card">
          Stop all {active.length} active forwards in this cluster, across all
          namespaces?
          <button
            className="ap-btn ap-btn--sm"
            onClick={() => setConfirm(false)}
            disabled={pending}
          >
            Cancel
          </button>
          <button
            className="ap-btn ap-btn--sm"
            disabled={pending}
            onClick={() =>
              void run(async () => {
                const results = await Promise.allSettled(
                  active.map((row) => changeForward(row, 'stop')),
                );
                if (results.some((r) => r.status === 'rejected'))
                  throw Error(
                    'Some forwards could not be stopped. Check the active rows and retry.',
                  );
              })
            }
          >
            Stop all forwards
          </button>
        </div>
      )}
      {(editing === 'new' || current) && (
        <form
          className="pf-form ap-card"
          onSubmit={(e) => {
            e.preventDefault();
            void submit();
          }}
        >
          {current ? (
            <strong>
              {current.kind} · {current.namespace}/{current.name}:{current.port}
            </strong>
          ) : (
            <>
              <TargetPicker
                forwarding
                autoFocus
                role="destination"
                label="Destination"
                targets={choices}
                value={target}
                onChange={(ref, t) => {
                  pick(ref);
                  setRemote(t?.ports?.length ? String(t.ports[0]) : '');
                }}
              />
              <label>
                Remote port
                <input
                  className="ap-input"
                  type="number"
                  min={1}
                  max={65535}
                  required
                  value={remote}
                  onChange={(e) => setRemote(e.target.value)}
                />
              </label>
            </>
          )}
          <label>
            Local port
            <input
              className="ap-input"
              type="number"
              min={1}
              max={65535}
              placeholder="Auto"
              value={local}
              onChange={(e) => setLocal(e.target.value)}
            />
          </label>
          <button
            type="button"
            className="ap-btn"
            disabled={pending}
            onClick={() => edit('')}
          >
            Cancel
          </button>
          <button
            className="ap-btn ap-btn--primary"
            disabled={pending || (!current && !target)}
          >
            {current?.active ? 'Restart' : 'Start'}
          </button>
        </form>
      )}
      {(failure || error || (editing === 'new' && targetsError)) && (
        <div role="alert" className="net-banner net-banner--danger">
          {failure || error || targetsError}
        </div>
      )}
      {!visible.length ? (
        <div className="pf-empty">
          <strong>
            {!loaded
              ? 'Loading forwards…'
              : rows.length
                ? 'No matching forwards'
                : 'No port forwards'}
          </strong>
          {loaded && !rows.length && (
            <span>
              Choose New forward or select Forward on a pod or Service port.
            </span>
          )}
        </div>
      ) : (
        <div className="pf-table ap-card">
          <table>
            <thead>
              <tr>
                <th>Destination</th>
                <th>Namespace</th>
                <th>Local address</th>
                <th>Target port</th>
                <th>Status</th>
                <th aria-label="Actions" />
              </tr>
            </thead>
            <tbody>
              {visible.map((row) => {
                const address = localAddress(row.localPort);
                const busy = pending || row.busy;
                const secure = [443, 8443].includes(row.port);
                return (
                  <tr key={row.id}>
                    <td>
                      <details>
                        <summary title="Forward details">
                          <strong>{row.name}</strong>
                        </summary>
                        <dl>
                          <dt>Cluster</dt>
                          <dd>{row.cluster}</dd>
                          <dt>Created</dt>
                          <dd>{new Date(row.createdAt).toLocaleString()}</dd>
                          {row.podName && (
                            <>
                              <dt>{row.active ? 'Pod' : 'Last pod'}</dt>
                              <dd>
                                {row.podName}:{row.remotePort}
                              </dd>
                            </>
                          )}
                        </dl>
                      </details>
                      <small>
                        {row.kind}
                        {row.kind === 'Service' && row.active && row.podName
                          ? ' · ' + row.podName
                          : ''}
                      </small>
                    </td>
                    <td>{row.namespace}</td>
                    <td>
                      <div className="pf-address">
                        {row.active ? (
                          <>
                            <button
                              title={
                                'Open ' +
                                (secure ? 'HTTPS' : 'HTTP') +
                                ' in browser'
                              }
                              onClick={() => openForward(row.localPort, secure)}
                            >
                              {address}
                              <ExternalLinkIcon />
                            </button>
                            <ClipboardCopy text={address} alwaysShow />
                          </>
                        ) : row.localPort ? (
                          address
                        ) : (
                          'Auto'
                        )}
                      </div>
                    </td>
                    <td>
                      <span className="pf-ports">
                        {row.port}
                        {row.remotePort !== row.port && !!row.remotePort && (
                          <>
                            <ArrowRightIcon />
                            {row.remotePort}
                          </>
                        )}
                      </span>
                    </td>
                    <td>
                      <span className="pf-state" data-active={row.active}>
                        {row.busy
                          ? 'Updating…'
                          : row.active
                            ? 'Active'
                            : 'Stopped'}
                      </span>
                    </td>
                    <td>
                      <div className="pf-actions">
                        {row.active && (
                          <button
                            title="Restart"
                            aria-label={'Restart ' + row.name}
                            className="ap-icon-btn"
                            disabled={busy}
                            onClick={() =>
                              void run(() => changeForward(row, 'start'))
                            }
                          >
                            <ReloadIcon />
                          </button>
                        )}
                        <button
                          title={row.active ? 'Stop' : 'Start'}
                          aria-label={
                            (row.active ? 'Stop ' : 'Start ') + row.name
                          }
                          className="ap-icon-btn"
                          disabled={busy}
                          onClick={() =>
                            void run(() =>
                              changeForward(row, row.active ? 'stop' : 'start'),
                            )
                          }
                        >
                          {row.active ? <StopIcon /> : <PlayIcon />}
                        </button>
                        <button
                          className="ap-icon-btn"
                          title="Change local port"
                          aria-label={'Change local port for ' + row.name}
                          disabled={busy}
                          onClick={() => configure(row)}
                        >
                          <Pencil1Icon />
                        </button>
                        <button
                          className="ap-icon-btn"
                          title="Remove forward"
                          aria-label={'Remove ' + row.name}
                          disabled={busy}
                          onClick={() =>
                            void run(() => changeForward(row, 'remove'))
                          }
                        >
                          <TrashIcon />
                        </button>
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
export default PortForwards;
