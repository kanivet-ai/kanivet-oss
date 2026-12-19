import LogViewer from './logs/LogViewer';

interface PodLogsProps {
  cluster: string;
  namespace: string;
  name: string;
  containers?: any[];
  initContainers?: any[];
  initialContainer?: string;
  initialPrevious?: boolean;
  active?: boolean;
}

const PodLogs = ({ cluster, namespace, name, containers, initContainers, initialContainer, initialPrevious, active }: PodLogsProps) => (
  <LogViewer
    cluster={cluster}
    namespace={namespace}
    name={name}
    kind="pod"
    initialContainer={initialContainer}
    initialPrevious={initialPrevious}
    active={active}
    containers={[
      ...(containers || []).map((c: any) => ({ name: c.name, init: false })),
      ...(initContainers || []).map((c: any) => ({ name: c.name, init: true })),
    ]}
  />
);

export default PodLogs;
