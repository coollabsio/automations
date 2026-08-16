ALTER TABLE modmail_tickets ADD COLUMN controls_message_id INTEGER;
ALTER TABLE modmail_tickets ADD COLUMN workflow_state TEXT NOT NULL DEFAULT 'unanswered';
