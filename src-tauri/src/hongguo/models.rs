use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SeriesItem {
    pub series_id: String,
    pub title: String,
    pub episode_cnt: i64,
    pub cover: String,
    #[serde(rename = "abstract")]
    pub abstract_: String,
    pub category: Vec<String>,
    pub tags: Vec<String>,
    pub play_cnt: i64,
    pub score: String,
    pub copyright: String,
    pub vid: String,
    pub duration: i64,
    #[serde(default)]
    pub today: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Celebrity {
    pub nickname: String,
    pub role_name: String,
    pub avatar: String,
    pub intro: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeriesMeta {
    pub series_id: String,
    pub title: String,
    #[serde(rename = "abstract")]
    pub abstract_: String,
    pub copyright: String,
    pub episode_cnt: i64,
    pub status: String,
    pub play_cnt: i64,
    pub followed_cnt: i64,
    #[serde(default)]
    pub score: String,
    pub create_time: i64,
    pub cover: String,
    pub category: Vec<String>,
    pub tags: Vec<String>,
    pub celebrities: Vec<Celebrity>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Episode {
    pub index: i64,
    pub vid: String,
    pub title: String,
    pub duration: i64,
    pub cover: String,
    pub comment_count: i64,
    pub digged_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeriesDetail {
    pub meta: SeriesMeta,
    pub episodes: Vec<Episode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageResult<T> {
    pub items: Vec<T>,
    pub has_more: bool,
    pub next_offset: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilterOption {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilterGroup {
    pub row_type: String,
    pub row_name: String,
    pub selection_type: String,
    pub items: Vec<FilterOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankBoard {
    pub id: String,
    pub title: String,
    pub group: String,
    pub subtitle: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankItem {
    pub rank: i64,
    pub series: SeriesItem,
    pub primary_metric_text: String,
    pub score_text: String,
    pub favorite_text: String,
    pub like_text: String,
    pub status_tags: Vec<String>,
    pub tags: Vec<String>,
    pub reservation_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankPage {
    pub board_id: String,
    pub board_title: String,
    pub updated_text: String,
    pub page_num: i64,
    pub total_pages: i64,
    pub boards: Vec<RankBoard>,
    pub items: Vec<RankItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayInfo {
    pub vid: String,
    pub url: String,
    pub definition: String,
    pub size: i64,
    pub codec: String,
    pub encrypt: bool,
    pub spade_a: String,
    pub content_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QualityOption {
    pub label: String,
    pub quality: String,
    pub codec: String,
    pub pixels: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CommentUser {
    pub id: String,
    pub name: String,
    pub avatar_url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReviewItem {
    pub id: String,
    pub text: String,
    pub author: CommentUser,
    pub created_at: i64,
    pub score: i64,
    pub score_suffix: String,
    pub like_count: i64,
    pub reply_count: i64,
    pub images: Vec<String>,
    #[serde(default)]
    pub liked: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReviewSummaryPoint {
    pub dimension: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReviewPage {
    pub items: Vec<ReviewItem>,
    pub cursor: String,
    pub has_more: bool,
    pub total: i64,
    pub drama_score: Option<f64>,
    pub score_count: i64,
    pub ai_summary: String,
    pub ai_summary_items: Vec<ReviewSummaryPoint>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReplyItem {
    pub id: String,
    pub comment_id: String,
    pub reply_to_user_id: String,
    pub reply_to_name: String,
    pub text: String,
    pub author: CommentUser,
    pub created_at: i64,
    pub like_count: i64,
    pub images: Vec<String>,
    #[serde(default)]
    pub liked: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReplyPage {
    pub items: Vec<ReplyItem>,
    pub cursor: String,
    pub has_more: bool,
    pub total: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DanmakuItem {
    pub id: String,
    pub text: String,
    pub offset_ms: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DanmakuPage {
    pub items: Vec<DanmakuItem>,
    pub next_offset_ms: i64,
    pub has_more: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SeasonItem {
    pub series_id: String,
    pub title: String,
    pub cover: String,
    pub episode_cnt: i64,
    pub season_index: i64,
    pub status: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecommendFeed {
    pub title: String,
    pub session_id: String,
    pub items: Vec<SeriesItem>,
}
