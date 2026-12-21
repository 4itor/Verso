//! What the Continue reading card on Home shows: the item under the author
//! and the two rows of two above the progress bar. Settings → Library →
//! Home edits a [`HomeCard`]; Home and its settings preview draw it. The
//! names are language-neutral: screens word them (see
//! `screens::format::home_item_label`).
use crate::page_layout::BarItem;
use serde::{Deserialize, Serialize};

/// One slot's content. An item this build doesn't know (one a newer build
/// added, read after a rollback) empties its slot alone: a bad name must
/// never reset the rest of the card, let alone fail all of Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HomeItem {
    Series,
    Synopsis,
    ChapterTitle,
    ChapterPagesLeft,
    PagesLeft,
    PageInChapter,
    PageTotal,
    BookPage,
    TimeLeftChapter,
    TimeLeftBook,
}
impl HomeItem {
    /// Every item, in the order a slot picker lists them.
    pub const ALL: [HomeItem; 10] = [
        HomeItem::Series,
        HomeItem::Synopsis,
        HomeItem::ChapterTitle,
        HomeItem::ChapterPagesLeft,
        HomeItem::PagesLeft,
        HomeItem::PageInChapter,
        HomeItem::PageTotal,
        HomeItem::BookPage,
        HomeItem::TimeLeftChapter,
        HomeItem::TimeLeftBook,
    ];

    /// Whether the item may fill a row slot: a synopsis needs the whole
    /// width between the author and the rows, so it is under-author only.
    pub fn in_row(self) -> bool {
        self != Self::Synopsis
    }

    /// The reader bar item worded the same way, where one exists: Series and
    /// Synopsis are Home's own (see `reader::bars::BarData::home_text`).
    pub fn bar_item(self) -> Option<BarItem> {
        Some(match self {
            Self::Series | Self::Synopsis => return None,
            Self::ChapterTitle => BarItem::ChapterTitle,
            Self::ChapterPagesLeft => BarItem::ChapterPagesLeft,
            Self::PagesLeft => BarItem::PagesLeft,
            Self::PageInChapter => BarItem::PageInChapter,
            Self::PageTotal => BarItem::PageTotal,
            Self::BookPage => BarItem::BookPage,
            Self::TimeLeftChapter => BarItem::TimeLeftChapter,
            Self::TimeLeftBook => BarItem::TimeLeftBook,
        })
    }
}

/// The card's slots: the item under the author, and two rows top to bottom,
/// each `[left, right]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct HomeCard {
    pub under_author: Option<HomeItem>,
    pub rows: [[Option<HomeItem>; 2]; 2],
}
impl Default for HomeCard {
    fn default() -> Self {
        Self { under_author: None, rows: [[None, None], [Some(HomeItem::ChapterTitle), Some(HomeItem::TimeLeftBook)]] }
    }
}
/// Read through the value so a shape this build doesn't understand (a
/// hand-edited file, a newer build's format read after a rollback) reads as
/// the default card instead of failing all of Settings. Inside an object,
/// missing slots keep their defaults and unknown item names read as empty.
impl<'de> Deserialize<'de> for HomeCard {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(d)?;
        let Some(fields) = value.as_object() else { return Ok(Self::default()) };
        let mut card = Self::default();
        if let Some(under) = fields.get("under_author") {
            card.under_author = item(under);
        }
        if let Some(rows) = fields.get("rows").and_then(serde_json::Value::as_array) {
            // A saved `rows` defines them wholly: entries it leaves out are
            // empty, not the default's.
            card.rows = [[None; 2]; 2];
            for (r, row) in rows.iter().take(2).enumerate() {
                let Some(row) = row.as_array() else { continue };
                for (c, name) in row.iter().take(2).enumerate() {
                    card.rows[r][c] = item(name).filter(|i| i.in_row());
                }
            }
        }
        Ok(card)
    }
}

/// One saved slot name as an item, or nothing when this build doesn't know it.
fn item(value: &serde_json::Value) -> Option<HomeItem> {
    HomeItem::deserialize(value).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Settings;

    #[test]
    fn the_default_card_keeps_its_rows() {
        let card = HomeCard::default();
        assert_eq!(card.under_author, None);
        assert_eq!(card.rows, [[None, None], [Some(HomeItem::ChapterTitle), Some(HomeItem::TimeLeftBook)]]);
    }

    #[test]
    fn a_missing_card_reads_as_the_default_and_an_unknown_item_empties_its_slot_only() {
        // A file from before the card existed, and one with no rows.
        let old: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(old.home_card, HomeCard::default());
        let partial: Settings = serde_json::from_str(r#"{"home_card":{"under_author":"series"}}"#).unwrap();
        assert_eq!(partial.home_card.under_author, Some(HomeItem::Series));
        assert_eq!(partial.home_card.rows, HomeCard::default().rows, "a missing rows keeps the default");
        // An item from a newer build empties its slot and keeps the others.
        let newer: Settings = serde_json::from_str(
            r#"{"home_card":{"under_author":"from_later","rows":[["pages_left","book_page"],["from_later","time_left_chapter"]]}}"#,
        )
        .unwrap();
        assert_eq!(newer.home_card.under_author, None);
        assert_eq!(
            newer.home_card.rows,
            [[Some(HomeItem::PagesLeft), Some(HomeItem::BookPage)], [None, Some(HomeItem::TimeLeftChapter)]]
        );
        // Synopsis fills the whole width, so a saved one in a row reads as empty.
        let synopsis: Settings =
            serde_json::from_str(r#"{"home_card":{"rows":[["synopsis",null],[null,null]]}}"#).unwrap();
        assert_eq!(synopsis.home_card.rows[0][0], None);
        // A shape this build doesn't understand is the default card, never an error.
        for bad in ["null", "7", "\"card\"", "[1,2]", r#"{"rows":"x"}"#] {
            let parsed: Settings = serde_json::from_str(&format!(r#"{{"home_card":{bad}}}"#)).unwrap();
            assert_eq!(parsed.home_card, HomeCard::default(), "{bad}");
        }
        // Rows are padded and truncated, never refused.
        let short: Settings = serde_json::from_str(r#"{"home_card":{"rows":[["series"]]}}"#).unwrap();
        assert_eq!(short.home_card.rows, [[Some(HomeItem::Series), None], [None, None]]);
    }

    #[test]
    fn the_card_round_trips_with_readable_names() {
        let card = HomeCard {
            under_author: Some(HomeItem::Synopsis),
            rows: [[Some(HomeItem::Series), None], [Some(HomeItem::TimeLeftBook), Some(HomeItem::BookPage)]],
        };
        let json = serde_json::to_string(&card).unwrap();
        assert!(json.contains(r#""under_author":"synopsis""#) && json.contains(r#""time_left_book""#), "{json}");
        assert_eq!(serde_json::from_str::<HomeCard>(&json).unwrap(), card);
    }
}
