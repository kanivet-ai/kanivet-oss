import { ForwardButton } from './network/ForwardButton';
import React from 'react';
import './ServicePorts.css';

interface ServicePortsProps {
  ports: any[];
  serviceName: string;
  namespace: string;
  cluster: string;
}

const ServicePorts: React.FC<ServicePortsProps> = ({ ports, cluster, namespace, serviceName }) => {
  return (
    <div className="service-ports">
      {ports.map((port: any, idx: number) => {
        return (
          <div key={idx} className="service-port-row">
            <span className="port-name">{port.name || 'port'}</span>
            <span className="port-spec">
              <span className="port-number">{port.port}</span>
              {port.targetPort && port.targetPort !== port.port && (
                <span className="port-target">→{port.targetPort}</span>
              )}
              {port.nodePort && <span className="port-node">:{port.nodePort}</span>}
              <span className="port-proto">{port.protocol}</span>
            </span>
            <ForwardButton cluster={cluster} namespace={namespace} protocol={port.protocol} kind="Service" name={serviceName} port={port.port} />
          </div>
        );
      })}
    </div>
  );
};

export default ServicePorts;
