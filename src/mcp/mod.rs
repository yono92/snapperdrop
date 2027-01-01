//! Local MCP adapter. Only the desktop owns captures and grants a single request.
mod bridge;
mod endpoint;
mod server;
#[cfg(test)]
mod tests;

pub(crate) use bridge::{listen, Request};
pub(crate) use server::run;
use std::time::Duration;

pub(crate) const LIMIT_BYTES: usize = 8 * 1024 * 1024;
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tool {
    Region,
    Window,
    Screen,
    Latest,
    Group,
    Video,
}

impl Tool {
    const ALL: [Self; 6] = [
        Self::Region,
        Self::Window,
        Self::Screen,
        Self::Latest,
        Self::Group,
        Self::Video,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Region => "capture_region",
            Self::Window => "capture_window",
            Self::Screen => "capture_screen",
            Self::Latest => "get_latest_capture",
            Self::Group => "get_capture_group",
            Self::Video => "request_video_review",
        }
    }

    pub(crate) fn recent(self) -> bool {
        matches!(self, Self::Latest | Self::Group)
    }

    pub(crate) fn allowed(self, p: &crate::preferences::Preferences) -> bool {
        p.mcp_enabled && (self!=Self::Video||p.mcp_video) && (!self.recent() || p.mcp_recent) && (self != Self::Group || p.mcp_groups)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    Offline,
    Busy,
    Denied,
    Cancelled,
    Unavailable,
    Expired,
    TooLarge,
}

pub(crate) type Images = Vec<Vec<u8>>;
pub(crate) type Reply = Result<Images, Failure>;

impl Failure {
    const ALL: [Self; 7] = [
        Self::Offline,
        Self::Busy,
        Self::Denied,
        Self::Cancelled,
        Self::Unavailable,
        Self::Expired,
        Self::TooLarge,
    ];

    fn message(self) -> &'static str {
        match self {
            Self::Offline => "Open SnapperDrop on this desktop and enable Settings > AI integration (MCP). Check that the configured executable matches the running app.",
            Self::Busy => "SnapperDrop is busy. Let the user finish the current action.",
            Self::Denied => "This tool is disabled in SnapperDrop. No media was shared.",
            Self::Cancelled => "Sharing was cancelled. Do not retry without a new user request.",
            Self::Unavailable => "No media available for sharing. Ask the user to check SnapperDrop.",
            Self::Expired => "This request expired. No media was shared.",
            Self::TooLarge => "The media exceeds the 8 MiB limit. Ask for a smaller selection.",
        }
    }
}
