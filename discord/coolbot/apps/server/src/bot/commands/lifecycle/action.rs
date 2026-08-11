#[derive(Clone, Copy)]
pub enum Action {
    Lock,
    Close,
    LockAndClose,
}

impl Action {
    pub fn locks(self) -> bool {
        matches!(self, Self::Lock | Self::LockAndClose)
    }

    pub fn archives(self) -> bool {
        matches!(self, Self::Close | Self::LockAndClose)
    }

    pub fn marks_solved(self) -> bool {
        self.archives()
    }

    pub fn audit_message(self, user_mention: &str) -> String {
        match self {
            Self::Lock => format!("{user_mention} locked this post."),
            Self::Close => format!("{user_mention} closed this post."),
            Self::LockAndClose => format!("{user_mention} locked and closed this post."),
        }
    }

    pub fn success_message(self) -> &'static str {
        match self {
            Self::Lock => "The post has been successfully locked.",
            Self::Close => "The post has been successfully closed.",
            Self::LockAndClose => "The post has been successfully locked and closed.",
        }
    }

    pub fn already_complete_message(self) -> &'static str {
        match self {
            Self::Lock => "This post is already locked.",
            Self::Close => "This post is already closed.",
            Self::LockAndClose => "This post is already locked and closed.",
        }
    }
}
