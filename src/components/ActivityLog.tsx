import type { Diagnostic } from '../types/contracts'
import type { Activity } from '../state/store'
import { describeProbe, stateLabel, timeLabel } from '../utils/format'

export function ActivityLog({ activity, diagnostics, clear }: { activity: Activity[]; diagnostics: Diagnostic[]; clear: () => void }) {
  return <section className="panel activity"><div className="panel-heading"><h2>最近活动</h2><button className="text-button" onClick={clear}>清空显示</button></div>
    {activity.length === 0 && diagnostics.length === 0 && <p className="muted">暂无活动。</p>}
    <ul className="activity-list">
      {diagnostics.filter(item => item.result).map(item => <li key={item.runId}><span className="activity-marker">诊断</span><span>{describeProbe(item.result!)} · {item.target}</span></li>)}
      {activity.map(item => <li key={item.seq}><time>{timeLabel(item.at)}</time><span>{stateLabel[item.snapshot.state]}{item.snapshot.attemptId > 1 ? ' · 第 ' + item.snapshot.attemptId + ' 次尝试' : ''}</span></li>)}
    </ul>
  </section>
}
