type ConfigurationRowProps = {
  label: string
  description: string
  value: string
  badge?: boolean
}

export function ConfigurationRow({ label, description, value, badge = false }: ConfigurationRowProps) {
  return <div className="configuration-row"><div><strong>{label}</strong><span>{description}</span></div>{badge ? <span className="status solved">{value}</span> : <code>{value}</code>}</div>
}
