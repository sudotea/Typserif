use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::drawing::LivePage;
use crate::compile::handlers::{is_page_hash, page_hash, MAX_KNOWN_PAGES};

pub struct PageEntry {
    pub hash: String,
    pub svg: String,
}

pub type DrawnPages = HashMap<u128, Arc<PageEntry>>;

pub fn assemble(pages: Vec<LivePage>, mut drawn: DrawnPages) -> (Vec<Arc<PageEntry>>, DrawnPages) {
    let keys: Vec<u128> = pages.iter().map(|page| page.key).collect();
    for page in pages {
        if let Some(svg) = page.svg {
            drawn.insert(page.key, Arc::new(PageEntry { hash: page_hash(&svg), svg }));
        }
    }
    let entries = keys.iter().filter_map(|key| drawn.get(key).cloned()).collect();
    let current: HashSet<u128> = keys.into_iter().collect();
    drawn.retain(|key, _| current.contains(key));
    (entries, drawn)
}

pub fn same_pages(first: &[Arc<PageEntry>], second: &[Arc<PageEntry>]) -> bool {
    first.len() == second.len() && first.iter().zip(second).all(|(left, right)| left.hash == right.hash)
}

#[derive(Default)]
pub struct HeldPages {
    hashes: HashSet<String>,
}

pub struct PageDelivery<'a> {
    pub hashes: Vec<&'a str>,
    pub visible: HashMap<&'a str, &'a str>,
    pub owes_more: bool,
}

impl HeldPages {
    pub fn remember(&mut self, hashes: Vec<String>) {
        let room = MAX_KNOWN_PAGES.saturating_sub(self.hashes.len());
        self.hashes.extend(hashes.into_iter().filter(|hash| is_page_hash(hash)).take(room));
    }

    /// Pages the client lacks among those it can see. The other missing pages
    /// are owed: `missing` hands them out later, so typing near the top of a
    /// long document does not resend every reflowed page on each keystroke.
    pub fn deliver<'a>(&mut self, pages: &'a [Arc<PageEntry>], visible_pages: &[usize]) -> PageDelivery<'a> {
        let current: HashSet<&str> = pages.iter().map(|page| page.hash.as_str()).collect();
        self.hashes.retain(|hash| current.contains(hash.as_str()));
        let visible = self.missing(pages, |index| visible_pages.is_empty() || visible_pages.contains(&(index + 1)));
        let owes_more = self.owes(pages);
        PageDelivery { hashes: pages.iter().map(|page| page.hash.as_str()).collect(), visible, owes_more }
    }

    pub fn owes(&self, pages: &[Arc<PageEntry>]) -> bool {
        pages.iter().any(|page| !self.hashes.contains(&page.hash))
    }

    pub fn missing<'a>(&mut self, pages: &'a [Arc<PageEntry>], wanted: impl Fn(usize) -> bool) -> HashMap<&'a str, &'a str> {
        let mut found = HashMap::new();
        for (index, page) in pages.iter().enumerate() {
            if wanted(index) && !self.hashes.contains(&page.hash) {
                found.insert(page.hash.as_str(), page.svg.as_str());
            }
        }
        self.hashes.extend(found.keys().map(|hash| hash.to_string()));
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(key: u128, svg: Option<&str>) -> LivePage {
        LivePage { key, svg: svg.map(str::to_string) }
    }

    #[test]
    fn unchanged_pages_are_reused_and_removed_pages_are_forgotten() {
        let (_, drawn) = assemble(vec![page(1, Some("one")), page(2, Some("two"))], DrawnPages::new());
        let (entries, drawn) = assemble(vec![page(3, Some("three")), page(2, None), page(3, None)], drawn);
        let svgs: Vec<&str> = entries.iter().map(|entry| entry.svg.as_str()).collect();
        assert_eq!(svgs, vec!["three", "two", "three"]);
        assert!(!drawn.contains_key(&1));
    }

    fn entries(svgs: &[&str]) -> Vec<Arc<PageEntry>> {
        svgs.iter().map(|svg| Arc::new(PageEntry { hash: page_hash(svg), svg: svg.to_string() })).collect()
    }

    #[test]
    fn pages_out_of_view_are_owed_until_asked_for() {
        let mut held = HeldPages::default();
        let first = entries(&["one", "two", "three"]);
        let delivery = held.deliver(&first, &[1]);
        assert_eq!(delivery.visible.values().copied().collect::<Vec<_>>(), vec!["one"]);
        assert!(delivery.owes_more);
        let mut rest: Vec<&str> = held.missing(&first, |_| true).into_values().collect();
        rest.sort();
        assert_eq!(rest, vec!["three", "two"]);

        let second = entries(&["one", "two", "four"]);
        let delivery = held.deliver(&second, &[1]);
        assert!(delivery.visible.is_empty());
        assert!(delivery.owes_more);
        assert_eq!(held.missing(&second, |index| index == 2).into_values().collect::<Vec<_>>(), vec!["four"]);
        assert!(!held.deliver(&second, &[1]).owes_more);
    }
}
