import { ArrowLeft } from 'reicon-react'
import { DiscordIcon } from '../../components/icons/DiscordIcon'
import { usePostDetail } from './usePosts'

type PostDetailsPageProps = { postId: string; onNavigate: (path: string) => void }

export function PostDetailsPage({ postId, onNavigate }: PostDetailsPageProps) {
  const detail = usePostDetail(postId)
  if (!detail) return <div className="empty-state"><h1 className="page-title">Loading post</h1><p className="page-description">Waiting for the indexed support-post details.</p><button className="button" type="button" onClick={() => onNavigate('/posts')}><ArrowLeft size={15} />Back to posts</button></div>
  const post = detail.post
  return <><header className="post-detail-header"><div className="post-detail-heading"><button className="icon-button" type="button" aria-label="Back to posts" onClick={() => onNavigate('/posts')}><ArrowLeft size={15} /></button><h1 className="page-title">{post.title}</h1></div><a className="button post-discord-link" href={post.discordUrl} target="_blank" rel="noreferrer"><DiscordIcon size={15} />Open in Discord</a></header><section className="stats-summary post-detail-stats"><DetailStat label="Owner"><div className="owner"><img loading="lazy" className="owner-avatar" src={post.avatarUrl ?? 'https://cdn.discordapp.com/embed/avatars/0.png'} alt="" />{post.owner}</div></DetailStat><DetailStat label="Current status" value={post.status} /><DetailStat label="Messages" value={String(post.messageCount)} /><DetailStat label="Last activity" value={formatTime(post.updatedAt)} /><DetailStat label="Thread state" value={post.archived ? post.locked ? 'Archived and locked' : 'Archived' : post.locked ? 'Locked' : 'Active'} /><DetailStat label="Created" value={formatTime(post.createdAt)} /></section><div className="post-detail-layout"><div className="post-detail-main"><section className="detail-panel"><header><div>Automation state</div></header><div className="detail-rows"><DetailRow label="Scheduled closure" value={deadline(detail.scheduledCloseAt)} tone={detail.scheduledCloseAt ? 'open' : ''} /><DetailRow label="Incomplete-post workflow" value={deadline(detail.incompleteCloseAt)} tone={detail.incompleteCloseAt ? 'open' : ''} /><DetailRow label="Post recovery" value={detail.recoveryCloseAt ? `${recoveryLabel(detail.recoveryReason)} · ${deadline(detail.recoveryCloseAt)}` : 'Inactive'} tone={detail.recoveryCloseAt ? 'review' : ''} /><DetailRow label="Developer review" value={detail.developerReviewPending ? 'Active' : 'Inactive'} tone={detail.developerReviewPending ? 'review' : ''} /><DetailRow label="Private details" value={detail.privateDetailsPending ? 'Awaiting submission' : 'Inactive'} tone={detail.privateDetailsPending ? 'open' : ''} /><DetailRow label="Solved suggestion" value={suggestionState(detail.solvedSuggestedAt)} tone={detail.solvedSuggestedAt ? 'open' : 'solved'} /></div></section></div><aside className="post-detail-side"><section className="detail-panel"><header><div>Post information</div></header><dl className="post-metadata"><div><dt>Post ID</dt><dd>{post.id}</dd></div><div><dt>Forum</dt><dd><span className="discord-channel"># {displayName(post.forum)}</span></dd></div><div><dt>Product</dt><dd>{displayName(post.product)}</dd></div></dl></section></aside></div></>
}

function DetailStat({ label, value, children }: { label: string; value?: string; children?: React.ReactNode }) { return <div><span>{label}</span>{children ?? <strong>{value}</strong>}</div> }
function DetailRow({ label, value, tone }: { label: string; value: string; tone: string }) { return <div><span>{label}</span><span className={`status ${tone}`}>{value}</span></div> }
function displayName(value: string) { return value.split(/[-_]/).map((part) => part.charAt(0).toUpperCase() + part.slice(1)).join(' ') }
function formatTime(timestamp: number) { return new Date(timestamp * 1_000).toLocaleString('en-US', { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }) }
function deadline(timestamp: number | null) { return timestamp ? formatTime(timestamp) : 'Inactive' }
function recoveryLabel(reason: string | null) { return reason === 'owner_left' ? 'Owner left' : 'Starter deleted' }
function suggestionState(timestamp: number | null) {
  if (!timestamp) return 'Eligible'
  const availableAt = timestamp + 15 * 60
  return availableAt > Date.now() / 1_000 ? `Cooldown until ${formatTime(availableAt)}` : 'Eligible'
}
