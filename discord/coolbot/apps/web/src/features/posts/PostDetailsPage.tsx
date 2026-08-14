import { ArrowLeft, CheckCircle, CodeSquare, InfoCircle, MessageText, Sparkles } from 'reicon-react'
import { DiscordIcon } from '../../components/icons/DiscordIcon'
import { posts, type SupportPost } from './posts'

type PostDetailsPageProps = { postId: string; onNavigate: (path: string) => void }

export function PostDetailsPage({ postId, onNavigate }: PostDetailsPageProps) {
  const post = posts.find((item) => item.id === postId)
  if (!post) return <NotFound onNavigate={onNavigate} />

  return <><header className="post-detail-header"><div className="post-detail-heading"><button className="icon-button" type="button" aria-label="Back to posts" onClick={() => onNavigate('/posts')}><ArrowLeft size={15} /></button><h1 className="page-title">{post.title}</h1></div><a className="button post-discord-link" href={post.url} target="_blank" rel="noreferrer"><DiscordIcon size={15} />Open in Discord</a></header><section className="stats-summary post-detail-stats"><DetailStat label="Current status"><span className={`status ${currentStatus(post).tone}`}>{currentStatus(post).label}</span></DetailStat><DetailStat label="Owner"><div className="owner"><img className="owner-avatar" src={post.avatarUrl} alt="" />{post.owner}</div></DetailStat><DetailStat label="Messages" value={String(post.messageCount)} /><DetailStat label="Last activity" value={post.updatedAt} /><DetailStat label="Automatic close" value={post.status === 'Solved' ? 'Scheduled in 1 hour' : 'Not scheduled'} /><DetailStat label="Created" value={post.createdAt} /></section><div className="post-detail-layout"><div className="post-detail-main"><section className="detail-panel"><header><div>Workflow timeline</div></header><div className="timeline">{timelineFor(post).map((event) => { const Icon = event.icon; return <div className="timeline-event" key={event.title}><div className={`timeline-icon ${event.tone}`}><Icon size={14} /></div><div><div className="timeline-title"><strong>{event.title}</strong><span>{event.time}</span></div><p>{event.description}</p></div></div> })}</div></section><section className="detail-panel"><header><div>Automation state</div></header><div className="detail-rows"><DetailRow label="Incomplete-post workflow" value={post.tags.includes('waiting-for-reply') ? 'Waiting for reply' : 'Inactive'} tone={post.tags.includes('waiting-for-reply') ? 'open' : ''} /><DetailRow label="Developer review" value={post.status === 'Developer review' ? 'Review requested' : 'Not requested'} tone={post.status === 'Developer review' ? 'review' : ''} /><DetailRow label="Solved suggestion" value={post.status === 'Solved' ? 'Accepted' : 'Available'} tone="solved" /><DetailRow label="Recovery tracking" value="Active" tone="solved" /></div></section></div><aside className="post-detail-side"><section className="detail-panel"><header><div>Actions</div></header><div className="detail-actions"><button className="button" type="button"><CheckCircle size={15} />Mark solved</button><button className="button" type="button"><Sparkles size={15} weight="Filled" />Suggest solved</button><button className="button" type="button"><MessageText size={15} />Request details</button><button className="button" type="button"><CodeSquare size={15} />Developer review</button></div></section><section className="detail-panel"><header><div>Tags</div></header><div className="post-tags">{post.tags.map((tag) => <span className="metadata-badge" key={tag}>{tag}</span>)}</div></section><section className="detail-panel"><header><div>Post information</div></header><dl className="post-metadata"><div><dt>Post ID</dt><dd>{post.id}</dd></div><div><dt>Forum</dt><dd><span className="discord-channel"># {post.forum}</span></dd></div><div><dt>Product</dt><dd>{post.product}</dd></div></dl></section></aside></div></>
}

function currentStatus(post: SupportPost) {
  if (post.tags.includes('waiting-for-reply')) return { label: 'Waiting for reply', tone: 'open' }
  if (post.status === 'Developer review') return { label: 'Developer review', tone: 'review' }
  if (post.status === 'Solved') return { label: 'Solved', tone: 'solved' }
  return { label: 'Open', tone: 'open' }
}

function DetailStat({ label, value, children }: { label: string; value?: string; children?: React.ReactNode }) {
  return <div><span>{label}</span>{children ?? <strong>{value}</strong>}</div>
}

function DetailRow({ label, value, tone }: { label: string; value: string; tone: string }) {
  return <div><span>{label}</span><span className={`status ${tone}`}>{value}</span></div>
}

function timelineFor(post: SupportPost) {
  const events = [
    { title: 'Support post created', description: `${post.owner} created the post in #${post.forum}.`, time: post.createdAt, icon: MessageText, tone: 'information' },
    { title: 'Post initialized', description: 'Coolbot applied the initial support tags and started workflow tracking.', time: 'A few seconds later', icon: Sparkles, tone: 'information' },
  ]
  if (post.tags.includes('waiting-for-reply')) events.push({ title: 'Information requested', description: 'A moderator requested additional information from the post owner.', time: 'Today at 12:06 PM', icon: InfoCircle, tone: 'waiting' })
  if (post.status === 'Developer review') events.push({ title: 'Developer review requested', description: 'The post was escalated to the configured product developer role.', time: '18 minutes ago', icon: CodeSquare, tone: 'review' })
  if (post.status === 'Solved') events.push({ title: 'Post marked as solved', description: 'Solved tags were applied and automatic closure was scheduled.', time: post.updatedAt, icon: CheckCircle, tone: 'solved' })
  return events
}

function NotFound({ onNavigate }: { onNavigate: (path: string) => void }) {
  return <div className="empty-state"><h1 className="page-title">Post not found</h1><p className="page-description">This support post is not available in the dashboard.</p><button className="button" type="button" onClick={() => onNavigate('/posts')}><ArrowLeft size={15} />Back to posts</button></div>
}
