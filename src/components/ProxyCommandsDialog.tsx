import { useEffect, useState } from 'react'
import { describeError, desktop } from '../api/desktop'
import type { ProxyCommands } from '../types/contracts'
import { Dialog } from './Dialog'

export function ProxyCommandsDialog({ serverId, close }: { serverId: string; close: () => void }) {
  const [commands, setCommands] = useState<ProxyCommands | null>(null)
  const [message, setMessage] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    let live = true
    void desktop.commands(serverId).then(value => { if (live) setCommands(value) }, err => {
      if (live) setError(describeError(err, '无法生成代理命令。'))
    })
    return () => { live = false }
  }, [serverId])
  async function copy(text: string) {
    setError(null); setMessage(null)
    try { await desktop.copy(text); setMessage('已复制到剪贴板。') }
    catch { setError('无法写入剪贴板，请选中命令手动复制。') }
  }
  return <Dialog title="远端代理命令" close={close}>
    <p className="muted">在远端 Bash 或 Zsh 中执行，仅作用于当前终端及其子进程。清理不会恢复先前的自定义值。</p>
    {!commands && !error && <p>正在生成…</p>}
    {commands && ([['启用代理', commands.enable], ['检查代理', commands.check], ['清理变量', commands.clear]] as const).map(([label, command]) =>
      <section className="command-block" key={label}><div className="panel-heading"><h3>{label}</h3>
        <button className="secondary" onClick={() => void copy(command)} aria-label={'复制' + label}>复制</button>
      </div><pre>{command}</pre></section>)}
    {message && <p role="status" className="notice">{message}</p>}
    {error && <p role="alert" className="notice error">{error}</p>}
  </Dialog>
}
