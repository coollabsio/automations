import { ArrowRight, Refresh } from 'reicon-react'
import { attentionItems, recentActivity } from './overviewData'

type OverviewPageProps = { onNavigate: (path: string) => void }

export function OverviewPage({ onNavigate }: OverviewPageProps) {
  return <><header className="page-header"><div><h1 className="page-title">Support overview</h1><p className="page-description">Community support workload and recent post activity</p></div><button className="button" type="button"><Refresh size={15} />Refresh</button></header><section className="attention-list"><div className="overview-section-heading"><div>Needs attention</div><a href="/posts" onClick={(event) => { event.preventDefault(); onNavigate('/posts') }}>View all posts<ArrowRight size={14} /></a></div>{attentionItems.map((item) => <a className="attention-row" key={item.title} href={item.path} onClick={(event) => { event.preventDefault(); onNavigate(item.path) }}><div className="attention-title"><strong>{item.title}</strong><span>{item.detail}</span></div><span className="owner"><img className="owner-avatar" src={item.avatarUrl} alt="" />{item.owner}</span><span className="product"><span className="product-dot" style={{ background: productColor(item.product) }} />{item.product}</span><span className={`status ${item.tone}`}>{item.reason}</span><span className="attention-wait">{item.waiting}</span><ArrowRight size={14} /></a>)}</section><section className="overview-activity"><div className="overview-section-heading"><div>Recent support activity</div><a href="/posts" onClick={(event) => { event.preventDefault(); onNavigate('/posts') }}>View all posts<ArrowRight size={14} /></a></div><div className="table-shell"><table className="posts-table"><thead><tr><th>Event</th><th>Product</th><th>State</th><th>Occurred</th><th>Actions</th></tr></thead><tbody>{recentActivity.map((item) => <tr key={`${item.event}-${item.time}`}><td><div className="post-title">{item.event}</div></td><td><span className="product"><span className="product-dot" style={{ background: productColor(item.product) }} />{item.product}</span></td><td><span className={`status ${item.tone}`}>{item.status}</span></td><td>{item.time}</td><td><a className="table-action" href={item.path} aria-label="Open related support activity" title="Open activity" onClick={(event) => { event.preventDefault(); onNavigate(item.path) }}><ArrowRight size={14} /></a></td></tr>)}</tbody></table><div className="table-footer"><span>Showing 4 of 4</span></div></div></section></>
}

function productColor(product: string) {
  if (product === 'Shoutrrr') return '#38bdf8'
  if (product === 'Jean') return '#f97316'
  return '#6b16ed'
}
