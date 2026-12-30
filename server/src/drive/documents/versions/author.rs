use std::collections::HashMap;

use crate::drive::activity::GUEST_EDITOR;
use crate::drive::people::PersonSummary;

use super::history::split_ids;

#[derive(Clone, Copy)]
pub struct VersionAuthor<'a> {
    pub user_id: &'a str,
    pub via_key: Option<&'a str>,
    is_guest: bool,
}

impl<'a> VersionAuthor<'a> {
    pub fn person(user_id: &'a str) -> Self {
        Self { user_id, via_key: None, is_guest: false }
    }

    pub fn key(user_id: &'a str, key_name: &'a str) -> Self {
        Self { user_id, via_key: Some(key_name), is_guest: false }
    }

    pub fn guest(owner_id: &'a str) -> Self {
        Self { user_id: owner_id, via_key: None, is_guest: true }
    }

    pub fn editor_id(&self) -> &'a str {
        if self.is_guest { GUEST_EDITOR } else { self.user_id }
    }

    pub fn may_extend(&self, editor_ids: &Option<String>) -> bool {
        let only_guests = editor_ids.as_deref() == Some(GUEST_EDITOR);
        only_guests == self.is_guest
    }
}

pub struct Credits {
    pub author: Option<PersonSummary>,
    pub editors: Vec<PersonSummary>,
}

fn find_person(people: &HashMap<String, PersonSummary>, id: &str) -> Option<PersonSummary> {
    if id == GUEST_EDITOR {
        return Some(PersonSummary { id: GUEST_EDITOR.to_string(), name: "Anonymous".to_string(), avatar_url: None });
    }
    people.get(id).cloned()
}

pub fn credits(people: &HashMap<String, PersonSummary>, user_id: &str, editor_ids: &Option<String>) -> Credits {
    let mut editor_list = split_ids(editor_ids);
    if editor_list.is_empty() {
        editor_list.push(user_id.to_string());
    }
    let includes = |id: &str| editor_list.iter().any(|editor_id| editor_id == id);
    let author_id = if includes(GUEST_EDITOR) && !includes(user_id) { GUEST_EDITOR } else { user_id };
    Credits {
        author: find_person(people, author_id),
        editors: editor_list.iter().filter_map(|editor_id| find_person(people, editor_id)).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guest_saves_are_credited_to_nobody_and_kept_apart() {
        let owner = PersonSummary { id: "alice".to_string(), name: "Alice".to_string(), avatar_url: None };
        let people = HashMap::from([("alice".to_string(), owner)]);
        let by_guest = credits(&people, "alice", &Some("guest".to_string()));
        assert_eq!(by_guest.author.unwrap().name, "Anonymous");
        assert_eq!(credits(&people, "alice", &None).author.unwrap().name, "Alice");
        assert_eq!(credits(&people, "alice", &Some("alice,guest".to_string())).editors.len(), 2);

        assert!(VersionAuthor::guest("alice").may_extend(&Some("guest".to_string())));
        assert!(!VersionAuthor::guest("alice").may_extend(&Some("alice".to_string())));
        assert!(!VersionAuthor::person("alice").may_extend(&Some("guest".to_string())));
    }
}
