CREATE TABLE developer_review_requests (
    thread_id INTEGER PRIMARY KEY NOT NULL,
    target_user_id INTEGER NOT NULL,
    staff_user_id INTEGER NOT NULL,
    user_type TEXT NOT NULL,
    request_message_id INTEGER NOT NULL
);

CREATE TABLE developer_review_alerts (
    thread_id INTEGER PRIMARY KEY NOT NULL,
    alert_message_id INTEGER NOT NULL
);
