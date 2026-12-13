import { useI18n } from '../i18n'
import type { ConnectionSnapshot, Server } from '../types/contracts'
import { getStateLabel, isActive } from '../utils/format'
import { BrandLogo, MoonIcon, PlusIcon, SettingsIcon, SunIcon } from './Icons'

type Props = {
  servers: Server[]
  connections: Record<string, ConnectionSnapshot>
  selected?: string
  theme: 'light' | 'dark'
  toggleTheme: () => void
  select: (id: string) => void
  add: () => void
  importConfig: () => void
  settings: () => void
}

export function ServerSidebar({ servers, connections, selected, theme, toggleTheme, select, add, importConfig, settings }: Props) {
  const { locale, toggleLocale, t } = useI18n()
  const connectedCount = servers.filter(s => connections[s.id]?.state === 'connected').length
  return (
    <aside className="sidebar">
      <div className="brand">
        <span className="brand-mark"><BrandLogo size={17} /></span>
        <span className="brand-text">
          <span className="brand-name">TunnelDesk</span>
          <span className="brand-version">v0.2</span>
        </span>
      </div>
      <div className="sidebar-label">
        <h2>{t.sidebar.servers}</h2>
        <span className="sidebar-count" title={connectedCount > 0 ? t.sidebar.connectedCount(connectedCount) : undefined}>
          {connectedCount > 0 ? `${connectedCount}/${servers.length}` : servers.length}
        </span>
      </div>
      <nav className="server-list" aria-label={t.sidebar.serverListAria}>
        {servers.map(server => {
          const snapshot = connections[server.id]
          return (
            <button
              className="server-item"
              key={server.id}
              aria-current={selected === server.id ? 'true' : undefined}
              onClick={() => select(server.id)}
              title={snapshot ? getStateLabel(snapshot.state, locale) : undefined}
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
          {t.sidebar.addServer}
        </button>
        <button className="text-button import-button" onClick={importConfig}>
          {t.sidebar.importSshConfig}
        </button>
        <div className="sidebar-utilities">
          <button className="text-button sidebar-settings" onClick={settings}>
            <SettingsIcon size={15} />
            {t.sidebar.settings}
          </button>
          <button
            className="text-button locale-toggle"
            type="button"
            onClick={toggleLocale}
            title={t.sidebar.switchLanguage}
            aria-label={t.sidebar.switchLanguage}
          >
            {t.sidebar.localeBadge}
          </button>
          <button
            className="text-button theme-toggle"
            type="button"
            onClick={toggleTheme}
            title={theme === 'dark' ? t.sidebar.switchToLight : t.sidebar.switchToDark}
            aria-label={theme === 'dark' ? t.sidebar.switchToLight : t.sidebar.switchToDark}
          >
            {theme === 'dark' ? <SunIcon size={15} /> : <MoonIcon size={15} />}
          </button>
        </div>
      </div>
    </aside>
  )
}
