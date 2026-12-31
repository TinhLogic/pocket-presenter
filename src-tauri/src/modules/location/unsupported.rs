use super::Located;
use crate::i18n::Lang;

#[derive(Default)]
pub struct Locator;

impl Locator {
    pub async fn locate(&self, _lang: Lang) -> Located {
        Located::Unavailable
    }
}
