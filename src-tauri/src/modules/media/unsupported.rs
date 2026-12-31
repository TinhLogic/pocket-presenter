use super::Reading;
use crate::types::MediaAction;

#[derive(Default)]
pub(super) struct Player;

impl Player {
    pub async fn read(&mut self) -> Reading {
        Reading::default()
    }

    pub async fn act(&mut self, _action: MediaAction) {}

    pub async fn load_artwork(&mut self) -> Option<Vec<u8>> {
        None
    }
}
