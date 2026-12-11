import { useI18n } from '../i18n'
import type { Activity } from '../state/store'
import type { Diagnostic } from '../types/contracts'
import { describeProbe, getStateLabel, timeLabel } from '../utils/format'
import { ActivityIcon } from './Icons'

export function ActivityLog({ activity, diagnostics, clear }: { activity: Activity[]; diagnostics: Diagnostic[]; clear: () => void }) {
  const { locale, t } = useI18n()
  const hasEntries = activity.length > 0 || diagnostics.some(item => item.result)
  return (
    <section className="panel activity">
      <div className="panel-heading">
        <h2 className="panel-title"><ActivityIcon size={15} />{t.activity.title}</h2>
        <button className="text-button" onClick={clear} disabled={!hasEntries}>{t.activity.clear}</button>
      </div>
      {!hasEntries ? (
        <div className="activity-empty">
          <span>{t.activity.empty}</span>
        </div>
      ) : (
        <ul className="activity-list">
          {diagnostics.filter(item => item.result).map(item => (
            <li key={item.runId}>
              <span className="activity-marker">{t.activity.diagnosticMarker}</span>
              <span>{describeProbe(item.result!, locale)} · {item.target}</span>
            </li>
          ))}
          {activity.map(item => (
            <li key={item.seq}>
              <time>{timeLabel(item.at, locale)}</time>
              <span>{getStateLabel(item.snapshot.state, locale)}{item.snapshot.attemptId > 1 ? t.activity.attemptSuffix(item.snapshot.attemptId) : ''}</span>
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}
