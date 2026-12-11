import { useEffect, useState } from 'react'
import { describeError, desktop } from '../api/desktop'
import { useI18n } from '../i18n'
import type { ProxyCommands } from '../types/contracts'
import { Dialog } from './Dialog'

export function ProxyCommandsDialog({ serverId, close }: { serverId: string; close: () => void }) {
  const { locale, t } = useI18n()
  const [commands, setCommands] = useState<ProxyCommands | null>(null)
  const [message, setMessage] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    let live = true
    void desktop.commands(serverId).then(value => { if (live) setCommands(value) }, err => {
      if (live) setError(describeError(err, t.proxyCommands.generateFailedFallback, locale))
    })
    return () => { live = false }
  }, [serverId, locale, t.proxyCommands.generateFailedFallback])
  async function copy(text: string) {
    setError(null); setMessage(null)
    try { await desktop.copy(text); setMessage(t.proxyCommands.copiedNotice) }
    catch { setError(t.proxyCommands.copyFailedError) }
  }
  return <Dialog title={t.proxyCommands.title} close={close}>
    <p className="muted">{t.proxyCommands.description}</p>
    {!commands && !error && <p>{t.proxyCommands.generating}</p>}
    {commands && ([[t.proxyCommands.enable, commands.enable], [t.proxyCommands.check, commands.check], [t.proxyCommands.clear, commands.clear]] as const).map(([label, command]) =>
      <section className="command-block" key={label}><div className="panel-heading"><h3>{label}</h3>
        <button className="secondary" onClick={() => void copy(command)} aria-label={t.proxyCommands.copyAria(label)}>{t.common.copy}</button>
      </div><pre>{command}</pre></section>)}
    {message && <p role="status" className="notice">{message}</p>}
    {error && <p role="alert" className="notice error">{error}</p>}
  </Dialog>
}
