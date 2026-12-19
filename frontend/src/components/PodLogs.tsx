import LogViewer from './logs/LogViewer';

interface PodLogsProps {
  cluster: string;
  namespace: string;
  name: string;
  containers?: any[];
  initContainers?: any[];
  initialContainer?: string;
  active?: boolean;
}

const PodLogs = ({ cluster, namespace, name, containers, initContainers, initialContainer, active }: PodLogsProps) => (
  <LogViewer
    cluster={cluster}
    namespace={namespace}
    name={name}
    kind="pod"
    initialContainer={initialContainer}
    active={active}
    containers={[
      ...(containers || []).map((c: any) => ({ name: c.name, init: false })),
      ...(initContainers || []).map((c: any) => ({ name: c.name, init: true })),
    ]}
  />
);

export default PodLogs;
