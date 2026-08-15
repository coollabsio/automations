UPDATE developer_review_history
SET status = 'resolved',
    resolved_at = COALESCE(
        (SELECT MAX(occurred_at) FROM post_timeline WHERE post_timeline.thread_id = developer_review_history.thread_id AND (kind = 'status:solved' OR description LIKE '%to Solved.%')),
        (SELECT updated_at FROM support_posts WHERE support_posts.thread_id = developer_review_history.thread_id),
        unixepoch()
    )
WHERE resolved_at IS NULL
  AND EXISTS (SELECT 1 FROM support_posts WHERE support_posts.thread_id = developer_review_history.thread_id AND support_posts.status = 'Solved');

DELETE FROM developer_review_requests WHERE thread_id IN (SELECT thread_id FROM support_posts WHERE status = 'Solved');
DELETE FROM developer_review_alerts WHERE thread_id IN (SELECT thread_id FROM support_posts WHERE status = 'Solved');
