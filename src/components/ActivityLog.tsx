import type { Diagnostic } from '../types/contracts'
import type { Activity } from '../state/store'
import { describeProbe, stateLabel, timeLabel } from '../utils/format'
import { ActivityIcon } from './Icons'

export function ActivityLog({ activity, diagnostics, clear }: { activity: Activity[]; diagnostics: Diagnostic[]; clear: () => void }) {
  const hasEntries = activity.length > 0 || diagnostics.some(item => item.result)
  return (
    <section className="panel activity">
      <div className="panel-heading">
        <h2 className="panel-title"><ActivityIcon size={15} />最近活动</h2>
        <button className="text-button" onClick={clear} disabled={!hasEntries}>清空显示</button>
      </div>
      {!hasEntries ? (
        <div className="activity-empty">
          <span>暂无活动记录。连接服务器或运行代理诊断后，状态变更将显示在此处。</span>
        </div>
      ) : (
        <ul className="activity-list">
          {diagnostics.filter(item => item.result).map(item => (
            <li key={item.runId}>
              <span className="activity-marker">诊断</span>
              <span>{describeProbe(item.result!)} · {item.target}</span>
            </li>
          ))}
          {activity.map(item => (
            <li key={item.seq}>
              <time>{timeLabel(item.at)}</time>
              <span>{stateLabel[item.snapshot.state]}{item.snapshot.attemptId > 1 ? ' · 第 ' + item.snapshot.attemptId + ' 次尝试' : ''}</span>
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}
