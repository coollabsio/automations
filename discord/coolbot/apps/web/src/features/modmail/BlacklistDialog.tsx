import { useState } from 'react'

type Props = {
  busy: boolean
  onCancel: () => void
  onSubmit: (userId: string, reason: string) => void
}

export function BlacklistDialog({ busy, onCancel, onSubmit }: Props) {
  const [userId, setUserId] = useState('')
  const [reason, setReason] = useState('')
  const valid = /^\d{17,20}$/.test(userId.trim())
  return <div className="dialog-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) onCancel() }}><form className="confirm-dialog" role="dialog" aria-modal="true" aria-labelledby="blacklist-dialog-title" onSubmit={(event) => { event.preventDefault(); if (valid) onSubmit(userId.trim(), reason.trim()) }}><div className="confirm-dialog-content"><h2 id="blacklist-dialog-title">Blacklist modmail user</h2><p>Prevent a Discord user from creating or continuing modmail tickets.</p><label className="dialog-field"><span>Discord user ID</span><input value={userId} inputMode="numeric" autoFocus placeholder="589480400850780170" onChange={(event) => setUserId(event.target.value)} /></label><label className="dialog-field"><span>Internal reason <small>Optional</small></span><textarea value={reason} rows={3} placeholder="Why this user is being blocked" onChange={(event) => setReason(event.target.value)} /></label></div><footer className="confirm-dialog-actions"><button className="button" type="button" disabled={busy} onClick={onCancel}>Cancel</button><button className="button danger-button" type="submit" disabled={busy || !valid}>{busy ? 'Blacklisting…' : 'Blacklist user'}</button></footer></form></div>
}
