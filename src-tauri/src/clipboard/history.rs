//! What was copied, newest first. It lives in memory only: nothing here touches
//! the disk.

use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};

pub const MOST_ITEMS: usize = 20;
/// Longer text is not worth keeping a copy of.
pub const LARGEST_TEXT: usize = 200_000;
/// All the compressed images together; older ones make way.
const IMAGE_BUDGET: usize = 40 * 1024 * 1024;

#[derive(Clone)]
pub enum Content {
    Text(String),
    Image {
        /// The whole picture, compressed.
        png: Vec<u8>,
        /// A small version for the list, also PNG.
        thumbnail: Vec<u8>,
        width: u32,
        height: u32,
    },
}

impl Content {
    /// Memory taken by the picture data; text is bounded by its own limit.
    fn image_bytes(&self) -> usize {
        match self {
            Content::Text(_) => 0,
            Content::Image { png, thumbnail, .. } => png.len() + thumbnail.len(),
        }
    }
}

pub struct Item {
    pub id: u64,
    /// Tells repeats apart without comparing whole pictures.
    key: u64,
    pub content: Content,
}

/// A value that is equal for equal copies.
pub fn key_of(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Blank text and text over the limit are not kept.
pub fn is_worth_keeping(text: &str) -> bool {
    text.len() <= LARGEST_TEXT && !text.trim().is_empty()
}

#[derive(Default)]
pub struct History {
    items: VecDeque<Item>,
    next_id: u64,
}

impl History {
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.items.iter()
    }

    pub fn get(&self, id: u64) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    /// Moves an item with this key to the front. False if there is none.
    pub fn promote(&mut self, key: u64) -> bool {
        let Some(at) = self.items.iter().position(|item| item.key == key) else {
            return false;
        };
        if let Some(item) = self.items.remove(at) {
            self.items.push_front(item);
        }
        true
    }

    /// Puts a copy at the front; a repeat only moves. Returns whether the list
    /// changed.
    pub fn add(&mut self, key: u64, content: Content) -> bool {
        match &content {
            Content::Text(text) if !is_worth_keeping(text) => return false,
            _ if content.image_bytes() > IMAGE_BUDGET => return false,
            _ => {}
        }
        if self.promote(key) {
            return true;
        }
        self.next_id += 1;
        self.items.push_front(Item {
            id: self.next_id,
            key,
            content,
        });
        self.items.truncate(MOST_ITEMS);
        self.fit_budget();
        true
    }

    /// Drops the oldest images until they fit. Text is left alone.
    fn fit_budget(&mut self) {
        let mut used: usize = self.items.iter().map(|i| i.content.image_bytes()).sum();
        while used > IMAGE_BUDGET {
            let Some(oldest) = self.items.iter().rposition(|i| i.content.image_bytes() > 0) else {
                return;
            };
            if let Some(item) = self.items.remove(oldest) {
                used -= item.content.image_bytes();
            }
        }
    }

    pub fn remove(&mut self, id: u64) {
        self.items.retain(|item| item.id != id);
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add_text(history: &mut History, text: &str) -> bool {
        history.add(key_of(text), Content::Text(text.into()))
    }

    fn image(bytes: usize) -> Content {
        Content::Image {
            png: vec![0; bytes],
            thumbnail: vec![],
            width: 1,
            height: 1,
        }
    }

    fn texts(history: &History) -> Vec<String> {
        history
            .items()
            .map(|item| match &item.content {
                Content::Text(text) => text.clone(),
                Content::Image { png, .. } => format!("image {}", png.len() / (1024 * 1024)),
            })
            .collect()
    }

    #[test]
    fn newest_comes_first_and_repeats_only_move() {
        let mut history = History::default();
        for text in ["a", "b", "c", "a"] {
            add_text(&mut history, text);
        }
        assert_eq!(texts(&history), ["a", "c", "b"]);
    }

    #[test]
    fn keeps_only_the_latest_twenty() {
        let mut history = History::default();
        for number in 0..25 {
            add_text(&mut history, &number.to_string());
        }
        let kept = texts(&history);
        assert_eq!(kept.len(), MOST_ITEMS);
        assert_eq!((kept[0].as_str(), kept[19].as_str()), ("24", "5"));
    }

    #[test]
    fn skips_blank_and_enormous_text() {
        let mut history = History::default();
        assert!(!add_text(&mut history, "  \r\n\t"));
        assert!(!add_text(&mut history, &"x".repeat(LARGEST_TEXT + 1)));
        assert!(add_text(&mut history, &"x".repeat(LARGEST_TEXT)));
        assert_eq!(history.items().count(), 1);
    }

    #[test]
    fn old_images_make_way_but_text_stays() {
        const MB: usize = 1024 * 1024;
        let mut history = History::default();
        add_text(&mut history, "oldest text");
        history.add(1, image(15 * MB));
        history.add(2, image(16 * MB));
        history.add(3, image(17 * MB));
        assert_eq!(texts(&history), ["image 17", "image 16", "oldest text"]);
        // One that could never fit is refused rather than emptying the list.
        assert!(!history.add(4, image(IMAGE_BUDGET + 1)));
        assert_eq!(history.items().count(), 3);
    }

    #[test]
    fn items_can_be_removed_or_all_cleared() {
        let mut history = History::default();
        add_text(&mut history, "keep");
        add_text(&mut history, "drop");
        let id = history.items().next().unwrap().id;
        history.remove(id);
        assert_eq!(texts(&history), ["keep"]);
        assert!(history.get(id).is_none());
        // Ids are never reused, so an old one cannot name a new item.
        add_text(&mut history, "later");
        assert!(history.get(id).is_none());
        history.clear();
        assert_eq!(history.items().count(), 0);
    }
}
