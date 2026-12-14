import { useEffect, useState } from 'react'
import { describeError, desktop } from '../api/desktop'
import { useI18n } from '../i18n'
import type { ProxyCommands } from '../types/contracts'
import { Dialog } from './Dialog'

export type CommandTab = 'bash' | 'fish' | 'tools' | 'ide'

export function ProxyCommandsDialog({ serverId, initialTab = 'bash', close }:
  { serverId: string; initialTab?: CommandTab; close: () => void }) {
  const { locale, t } = useI18n()
  const [commands, setCommands] = useState<ProxyCommands | null>(null)
  const [tab, setTab] = useState<CommandTab>(initialTab)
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
  const blocks = !commands ? [] : tab === 'bash'
    ? [[t.proxyCommands.enable, commands.enable], [t.proxyCommands.check, commands.check], [t.proxyCommands.clear, commands.clear]] as const
    : tab === 'fish'
      ? [[t.proxyCommands.enable, commands.fishEnable], [t.proxyCommands.check, commands.check], [t.proxyCommands.clear, commands.fishClear]] as const
      : tab === 'tools'
        ? [
            [t.proxyCommands.gitCommand, commands.gitCommand],
            [t.proxyCommands.pipCommand, commands.pipCommand],
            [t.proxyCommands.dockerHint, commands.dockerHint],
            [t.proxyCommands.huggingfaceHint, commands.huggingfaceHint],
          ] as const
        : [
            [t.proxyCommands.sshEnvEnable, commands.sshEnvEnable],
            [t.proxyCommands.sshdPermitEnvCommand, commands.sshdPermitEnvCommand],
            [t.proxyCommands.sshEnvClear, commands.sshEnvClear],
          ] as const
  return <Dialog title={t.proxyCommands.title} close={close}>
    <p className="muted">{t.proxyCommands.description}</p>
    {commands && <>
      <div className="segmented-tabs" role="tablist" aria-label={t.proxyCommands.title}>
        {([
          ['bash', t.proxyCommands.tabBash],
          ['fish', t.proxyCommands.tabFish],
          ['tools', t.proxyCommands.tabTools],
          ['ide', t.proxyCommands.tabIde],
        ] as const).map(([key, label]) => (
          <button
            key={key}
            type="button"
            role="tab"
            aria-selected={tab === key}
            className={'segmented-tab' + (tab === key ? ' is-active' : '')}
            onClick={() => setTab(key)}
          >
            {label}
          </button>
        ))}
      </div>
      <p className="field-hint mono">{tab === 'ide' ? t.proxyCommands.ideHint : t.proxyCommands.noProxyNote(commands.noProxy)}</p>
    </>}
    {!commands && !error && <p>{t.proxyCommands.generating}</p>}
    {blocks.map(([label, command]) =>
      <section className="command-block" key={label}><div className="panel-heading"><h3>{label}</h3>
        <button className="secondary" onClick={() => void copy(command)} aria-label={t.proxyCommands.copyAria(label)}>{t.common.copy}</button>
      </div><pre>{command}</pre></section>)}
    {message && <p role="status" className="notice">{message}</p>}
    {error && <p role="alert" className="notice error">{error}</p>}
  </Dialog>
}
