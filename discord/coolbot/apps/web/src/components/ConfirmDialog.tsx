type Props = {
  title: string
  description: string
  confirmLabel: string
  busy?: boolean
  onCancel: () => void
  onConfirm: () => void
}

export function ConfirmDialog({ title, description, confirmLabel, busy, onCancel, onConfirm }: Props) {
  return <div className="dialog-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) onCancel() }}><section className="confirm-dialog" role="dialog" aria-modal="true" aria-labelledby="confirm-dialog-title"><div className="confirm-dialog-content"><h2 id="confirm-dialog-title">{title}</h2><p>{description}</p></div><footer className="confirm-dialog-actions"><button className="button" type="button" disabled={busy} onClick={onCancel}>Cancel</button><button className="button danger-button" type="button" disabled={busy} onClick={onConfirm}>{busy ? 'Working…' : confirmLabel}</button></footer></section></div>
}
