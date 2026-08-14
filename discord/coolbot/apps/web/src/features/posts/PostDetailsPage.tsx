import { ArrowLeft, CheckCircle, Clock, CodeSquare, InfoCircle, MessageText, Sparkles } from 'reicon-react'
import { DiscordIcon } from '../../components/icons/DiscordIcon'
import { posts, type SupportPost } from './posts'

type PostDetailsPageProps = { postId: string; onNavigate: (path: string) => void }

export function PostDetailsPage({ postId, onNavigate }: PostDetailsPageProps) {
  const post = posts.find((item) => item.id === postId)
  if (!post) return <NotFound onNavigate={onNavigate} />

  return <><header className="post-detail-header"><button className="icon-button" type="button" aria-label="Back to posts" onClick={() => onNavigate('/posts')}><ArrowLeft size={15} /></button><div><div className="post-detail-eyebrow"><span className="product"><span className="product-dot" style={{ background: post.productColor }} />{post.product}</span><span className={`status ${statusClass(post.status)}`}>{post.status}</span></div><h1 className="page-title">{post.title}</h1><p className="page-description">#{post.forum} · Created {post.createdAt}</p></div><a className="button post-discord-link" href={post.url} target="_blank" rel="noreferrer"><DiscordIcon size={15} />Open in Discord</a></header><section className="post-detail-stats"><DetailStat label="Owner"><div className="owner"><img className="owner-avatar" src={post.avatarUrl} alt="" />{post.owner}</div></DetailStat><DetailStat label="Messages" value={String(post.messageCount)} /><DetailStat label="Last activity" value={post.updatedAt} /><DetailStat label="Automatic close" value={post.status === 'Solved' ? 'Scheduled in 1 hour' : 'Not scheduled'} /></section><div className="post-detail-layout"><div className="post-detail-main"><section className="detail-panel"><header><div><Clock size={16} />Workflow timeline</div></header><div className="timeline">{timelineFor(post).map((event) => { const Icon = event.icon; return <div className="timeline-event" key={event.title}><div className={`timeline-icon ${event.tone}`}><Icon size={14} /></div><div><strong>{event.title}</strong><p>{event.description}</p><span>{event.time}</span></div></div> })}</div></section><section className="detail-panel"><header><div><InfoCircle size={16} />Automation state</div></header><div className="detail-rows"><DetailRow label="Incomplete-post workflow" value={post.tags.includes('waiting-for-reply') ? 'Waiting for reply' : 'Inactive'} tone={post.tags.includes('waiting-for-reply') ? 'open' : ''} /><DetailRow label="Developer review" value={post.status === 'Developer review' ? 'Review requested' : 'Not requested'} tone={post.status === 'Developer review' ? 'review' : ''} /><DetailRow label="Solved suggestion" value={post.status === 'Solved' ? 'Accepted' : 'Available'} tone={post.status === 'Solved' ? 'solved' : ''} /><DetailRow label="Recovery tracking" value="Active" tone="solved" /></div></section></div><aside className="post-detail-side"><section className="detail-panel"><header><div><Sparkles size={16} weight="Filled" />Actions</div></header><div className="detail-actions"><button className="button" type="button"><CheckCircle size={15} />Mark solved</button><button className="button" type="button"><MessageText size={15} />Request details</button><button className="button" type="button"><CodeSquare size={15} />Developer review</button></div></section><section className="detail-panel"><header><div>Tags</div></header><div className="post-tags">{post.tags.map((tag) => <span className="metadata-badge" key={tag}>{tag}</span>)}</div></section><section className="detail-panel"><header><div>Post information</div></header><dl className="post-metadata"><div><dt>Post ID</dt><dd>{post.id}</dd></div><div><dt>Forum</dt><dd>#{post.forum}</dd></div><div><dt>Product</dt><dd>{post.product}</dd></div></dl></section></aside></div></>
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

function statusClass(status: SupportPost['status']) {
  if (status === 'Solved') return 'solved'
  if (status === 'Developer review') return 'review'
  return 'open'
}

function NotFound({ onNavigate }: { onNavigate: (path: string) => void }) {
  return <div className="empty-state"><h1 className="page-title">Post not found</h1><p className="page-description">This support post is not available in the dashboard.</p><button className="button" type="button" onClick={() => onNavigate('/posts')}><ArrowLeft size={15} />Back to posts</button></div>
}
