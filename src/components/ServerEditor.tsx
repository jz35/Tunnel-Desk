import { useState } from 'react'
import type { FormEvent } from 'react'
import { describeError, desktop } from '../api/desktop'
import type { CredentialUpdate, ProxyConfig, Server, ServerDraft } from '../types/contracts'
import { validateDraft } from '../utils/validation'
import { Dialog } from './Dialog'

type Props = { server?: Server; defaults: ProxyConfig; active: boolean; close: () => void
  save: (draft: ServerDraft, update: CredentialUpdate) => Promise<void> }
function initialDraft(server: Server | undefined, proxy: ProxyConfig): ServerDraft {
  if (server) {
    const { name, host, sshPort, username, authMethod, keyPath, remotePort, autoReconnect } = server
    return { name, host, sshPort, username, authMethod, keyPath, remotePort, autoReconnect, proxy: server.proxy }
  }
  return { name: '', host: '', sshPort: 22, username: '', authMethod: 'privateKey',
    keyPath: null, proxy, remotePort: 17892, autoReconnect: true }
}

export function ServerEditor({ server, defaults, active, close, save }: Props) {
  const [draft, set] = useState(() => initialDraft(server, defaults))
  const [method, setMethod] = useState<'keep' | 'replace' | 'forget'>('keep')
  const [secret, setSecret] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const change = <K extends keyof ServerDraft>(key: K, value: ServerDraft[K]) => set(old => ({ ...old, [key]: value }))
  const setProxy = (patch: Partial<ProxyConfig>) => set(old => ({ ...old, proxy: { ...old.proxy, ...patch } }))
  async function submit(event: FormEvent) {
    event.preventDefault()
    setError(null)
    let input: ServerDraft
    try { input = validateDraft(draft) } catch (err) { setError((err as Error).message); return }
    if (method === 'replace' && !secret) { setError('请输入要保存的凭据。'); return }
    const update: CredentialUpdate = method === 'replace' ? { kind: 'replace', secret } : { kind: method }
    setBusy(true)
    setSecret('')
    try { await save(input, update) } catch (err) { setError(describeError(err, '保存失败，请检查输入。')) }
    finally { setBusy(false) }
  }
  async function chooseKey() {
    try {
      const path = await desktop.chooseKey()
      if (typeof path === 'string') change('keyPath', path)
    } catch { setError('无法打开文件选择器。你也可以直接填写私钥路径。') }
  }
  return <Dialog title={server ? '编辑服务器' : '添加服务器'} close={close} busy={busy}>
    <form onSubmit={submit}>
      <label>服务器名称<input autoFocus required value={draft.name} onChange={e => change('name', e.target.value)} disabled={busy} /></label>
      <fieldset disabled={busy || active}>
        <legend className="sr-only">连接配置</legend>
        <div className="fields address-fields">
          <label>SSH 地址<input required value={draft.host} onChange={e => change('host', e.target.value)} placeholder="主机名或 IP" /></label>
          <label>SSH 端口<input required type="number" min="1" max="65535" value={draft.sshPort || ''} onChange={e => change('sshPort', e.target.valueAsNumber)} /></label>
        </div>
        <div className="fields">
          <label>用户名<input required value={draft.username} onChange={e => change('username', e.target.value)} /></label>
          <label>认证方式<select value={draft.authMethod} onChange={e => {
            change('authMethod', e.target.value === 'password' ? 'password' : 'privateKey')
            change('keyPath', null); setSecret(''); setMethod('keep')
          }}><option value="privateKey">SSH 私钥</option><option value="password">密码</option></select></label>
        </div>
        {draft.authMethod === 'privateKey' && <label>私钥路径
          <span className="input-row"><input value={draft.keyPath ?? ''} onChange={e => change('keyPath', e.target.value)} />
            <button className="secondary" type="button" onClick={() => void chooseKey()}>选择</button></span>
        </label>}
        <div className="fields">
          <label>本机代理地址<input required value={draft.proxy.loopbackHost} onChange={e => setProxy({ loopbackHost: e.target.value })} /></label>
          <label>本机代理端口<input required type="number" min="1" max="65535" value={draft.proxy.port || ''} onChange={e => setProxy({ port: e.target.valueAsNumber })} /></label>
          <label>代理协议<select value={draft.proxy.protocol} onChange={e => setProxy({ protocol: e.target.value === 'socks5' ? 'socks5' : 'http' })}><option value="http">HTTP</option><option value="socks5">SOCKS5</option></select></label>
          <label>远端监听端口<input required type="number" min="1024" max="65535" value={draft.remotePort || ''} onChange={e => change('remotePort', e.target.valueAsNumber)} /></label>
        </div>
        <label className="checkbox"><input type="checkbox" checked={draft.autoReconnect} onChange={e => change('autoReconnect', e.target.checked)} /> 自动重连</label>
        <label>凭据<select value={method} onChange={e => {
          setMethod(e.target.value as typeof method); setSecret('')
        }}>
          <option value="keep">{server?.hasSavedCredential ? '保留已保存凭据' : '不保存凭据'}</option>
          <option value="replace">{server?.hasSavedCredential ? '替换已保存凭据' : '保存到系统凭据库'}</option>
          {server?.hasSavedCredential && <option value="forget">移除已保存凭据</option>}
        </select></label>
        {method === 'replace' && <label>{draft.authMethod === 'password' ? 'SSH 密码' : '私钥口令'}
          <input type="password" autoComplete="off" required value={secret} onChange={e => setSecret(e.target.value)} /></label>}
      </fieldset>
      {active && <p className="muted">连接期间仅可修改名称。</p>}
      {error && <p className="notice error" role="alert">{error}</p>}
      <footer className="dialog-actions"><button className="secondary" type="button" onClick={close} disabled={busy}>取消</button><button className="primary" disabled={busy}>{busy ? '正在保存…' : '保存服务器'}</button></footer>
    </form>
  </Dialog>
}
