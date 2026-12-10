import type { ConnectionSnapshot, Server } from '../types/contracts'
import { isActive, stateLabel } from '../utils/format'
import { BrandLogo, MoonIcon, PlusIcon, SettingsIcon, SunIcon } from './Icons'

type Props = {
  servers: Server[]
  connections: Record<string, ConnectionSnapshot>
  selected?: string
  theme: 'light' | 'dark'
  toggleTheme: () => void
  select: (id: string) => void
  add: () => void
  settings: () => void
}

export function ServerSidebar({ servers, connections, selected, theme, toggleTheme, select, add, settings }: Props) {
  const connectedCount = servers.filter(s => connections[s.id]?.state === 'connected').length
  return (
    <aside className="sidebar">
      <div className="brand">
        <span className="brand-mark"><BrandLogo size={17} /></span>
        <span className="brand-text">
          <span className="brand-name">TunnelDesk</span>
          <span className="brand-version">v0.1</span>
        </span>
      </div>
      <div className="sidebar-label">
        <h2>服务器</h2>
        <span className="sidebar-count" title={connectedCount > 0 ? `已连接 ${connectedCount} 台` : undefined}>
          {connectedCount > 0 ? `${connectedCount}/${servers.length}` : servers.length}
        </span>
      </div>
      <nav className="server-list" aria-label="服务器列表">
        {servers.map(server => {
          const snapshot = connections[server.id]
          return (
            <button
              className="server-item"
              key={server.id}
              aria-current={selected === server.id ? 'true' : undefined}
              onClick={() => select(server.id)}
              title={snapshot ? stateLabel[snapshot.state] : undefined}
            >
              <span className={'dot ' + (snapshot?.state === 'connected' ? 'green' : isActive(snapshot) ? 'amber' : '')} />
              <span className="server-item-meta">
                <strong>{server.name}</strong>
                <small>{server.host}:{server.sshPort}</small>
              </span>
            </button>
          )
        })}
      </nav>
      <div className="sidebar-footer">
        <button className="secondary add-button" onClick={add}>
          <PlusIcon size={15} />
          添加服务器
        </button>
        <div className="sidebar-utilities">
          <button className="text-button sidebar-settings" onClick={settings}>
            <SettingsIcon size={15} />
            偏好设置
          </button>
          <button
            className="text-button theme-toggle"
            type="button"
            onClick={toggleTheme}
            title={theme === 'dark' ? '切换到浅色主题' : '切换到深色主题'}
            aria-label={theme === 'dark' ? '切换到浅色主题' : '切换到深色主题'}
          >
            {theme === 'dark' ? <SunIcon size={15} /> : <MoonIcon size={15} />}
          </button>
        </div>
      </div>
    </aside>
  )
}
