import type { ConnectionSnapshot, Server } from '../types/contracts'
import { isActive, stateLabel } from '../utils/format'

type Props = {
  servers: Server[]; connections: Record<string, ConnectionSnapshot>; selected?: string
  select: (id: string) => void; add: () => void; settings: () => void
}
export function ServerSidebar({ servers, connections, selected, select, add, settings }: Props) {
  return <aside className="sidebar">
    <div className="brand"><span className="brand-mark" aria-hidden="true">⇌</span><span>TunnelDesk</span></div>
    <div className="sidebar-label"><h2>服务器</h2><span>{servers.length}</span></div>
    <nav className="server-list" aria-label="服务器列表">
      {servers.map(server => {
        const snapshot = connections[server.id]
        return <button className="server-item" key={server.id} aria-current={selected === server.id ? 'true' : undefined}
          onClick={() => select(server.id)} title={snapshot ? stateLabel[snapshot.state] : undefined}>
          <span className={'dot ' + (snapshot?.state === 'connected' ? 'green' : isActive(snapshot) ? 'amber' : '')} />
          <span><strong>{server.name}</strong><small>{server.host}</small></span>
        </button>
      })}
    </nav>
    <button className="secondary add-button" onClick={add}>＋ 添加服务器</button>
    <button className="text-button sidebar-settings" onClick={settings}>偏好设置</button>
  </aside>
}
