CREATE TABLE private_detail_requests (
    thread_id INTEGER PRIMARY KEY NOT NULL,
    target_user_id INTEGER NOT NULL,
    staff_user_id INTEGER NOT NULL,
    request_message_id INTEGER NOT NULL
);
