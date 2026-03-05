-- Likes table: one like per user per content item (enforced at DB level)
CREATE TABLE likes (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id VARCHAR(255) NOT NULL,
    content_type VARCHAR(50) NOT NULL,
    content_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(user_id, content_type, content_id)
);

-- Index for efficient queries by content item (for counts, batch counts)
CREATE INDEX idx_likes_content ON likes(content_type, content_id);

-- Index for efficient queries by user (for user's likes, pagination)
CREATE INDEX idx_likes_user ON likes(user_id, created_at DESC);

-- Index for time-windowed leaderboard queries (content_type, created_at for filtering)
CREATE INDEX idx_likes_leaderboard ON likes(content_type, created_at DESC, content_id);
