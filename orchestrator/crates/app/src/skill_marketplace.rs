//! The skills catalogue a person browses to add a skill to their own Kombi (`listSkillMarketplace`,
//! `getSkillMarketplaceItem`).
//!
//! The catalogue is **read only and held in memory**. The composition root reads it once, from the
//! deployment's `marketplace.skills` entries (a folder of each skill in the Agent Skills format), checks
//! every skill with the rules of a form's skill, and hands the result to the application. The application
//! does no I/O for it, so a read is a lookup. A deployment with no `marketplace.skills` has none: both
//! procedures then answer `skill_marketplace_off`.
//!
//! Any signed-in person may read; the catalogue is the same for everyone and holds nothing of a person.

use std::collections::BTreeMap;

use orch_core::CloudAgentSkill;

/// The most items a page of the list holds.
pub const MAX_SKILL_MARKETPLACE_PAGE: usize = 100;
/// The items of a page when the call names no limit.
pub const DEFAULT_SKILL_MARKETPLACE_PAGE: usize = 50;

/// One line of the list: what a person reads before they open a skill. The body is `getSkillMarketplaceItem`'s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillMarketplaceItem {
    /// The id a call names: the catalogue's own, 1 to 64 of `a-z`, `0-9` and `-`.
    pub id: String,
    /// The skill's name.
    pub name: String,
    /// When to use the skill.
    pub description: String,
    /// The bytes the skill weighs in a form (its description, text and files), so the app can warn of a
    /// size before it adds the skill.
    pub size: usize,
}

/// One page of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillMarketplacePage {
    /// The items of the page, in the order of their ids.
    pub items: Vec<SkillMarketplaceItem>,
    /// How many skills match the query, whatever the page.
    pub total: usize,
    /// Where the next page starts; absent on the last page.
    pub next_offset: Option<usize>,
}

/// Why a catalogue could not be made.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SkillMarketplaceError {
    /// Two entries have the same id.
    #[error("the skills catalogue names the id `{0}` twice")]
    DuplicateId(String),
}

/// The skills catalogue: skills by id.
#[derive(Clone, Default)]
pub struct SkillMarketplace {
    skills: BTreeMap<String, CloudAgentSkill>,
}

impl std::fmt::Debug for SkillMarketplace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SkillMarketplace")
            .field("skills", &self.skills.len())
            .finish()
    }
}

impl SkillMarketplace {
    /// The catalogue of `entries`, each an id and its skill. The caller has checked each skill.
    ///
    /// # Errors
    /// [`SkillMarketplaceError::DuplicateId`] for an id given twice.
    pub fn new(
        entries: impl IntoIterator<Item = (String, CloudAgentSkill)>,
    ) -> Result<Self, SkillMarketplaceError> {
        let mut skills = BTreeMap::new();
        for (id, skill) in entries {
            if skills.contains_key(&id) {
                return Err(SkillMarketplaceError::DuplicateId(id));
            }
            skills.insert(id, skill);
        }
        Ok(SkillMarketplace { skills })
    }

    /// How many skills the catalogue holds.
    pub fn len(&self) -> usize {
        self.skills.len()
    }

    /// Whether the catalogue holds none.
    pub fn is_empty(&self) -> bool {
        self.skills.is_empty()
    }

    /// The skills whose id, name or description holds `query` (a blank query: all), in the order of their
    /// ids, `limit` of them from `offset`. `limit` is clamped to `1..=`[`MAX_SKILL_MARKETPLACE_PAGE`]
    /// (default [`DEFAULT_SKILL_MARKETPLACE_PAGE`]). The match ignores case.
    pub fn list(
        &self,
        query: Option<&str>,
        limit: Option<usize>,
        offset: usize,
    ) -> SkillMarketplacePage {
        let needle = query
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(str::to_lowercase);
        let matching: Vec<(&String, &CloudAgentSkill)> = self
            .skills
            .iter()
            .filter(|(id, skill)| {
                needle.as_deref().is_none_or(|n| {
                    id.to_lowercase().contains(n)
                        || skill.name.to_lowercase().contains(n)
                        || skill.description.to_lowercase().contains(n)
                })
            })
            .collect();
        let total = matching.len();
        let limit = limit
            .unwrap_or(DEFAULT_SKILL_MARKETPLACE_PAGE)
            .clamp(1, MAX_SKILL_MARKETPLACE_PAGE);
        let items: Vec<SkillMarketplaceItem> = matching
            .into_iter()
            .skip(offset)
            .take(limit)
            .map(|(id, skill)| SkillMarketplaceItem {
                id: id.clone(),
                name: skill.name.clone(),
                description: skill.description.clone(),
                size: skill.size_bytes(),
            })
            .collect();
        let next = offset.saturating_add(items.len());
        SkillMarketplacePage {
            next_offset: (next < total).then_some(next),
            items,
            total,
        }
    }

    /// The skill of `id`, as a Kombi holds it.
    pub fn get(&self, id: &str) -> Option<&CloudAgentSkill> {
        self.skills.get(id)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn skill(name: &str, description: &str) -> CloudAgentSkill {
        CloudAgentSkill {
            name: name.to_owned(),
            description: description.to_owned(),
            text: "Body.".to_owned(),
            files: BTreeMap::new(),
        }
    }

    fn catalogue() -> SkillMarketplace {
        SkillMarketplace::new([
            ("b".to_owned(), skill("b", "Second")),
            ("a".to_owned(), skill("a", "First one")),
        ])
        .unwrap()
    }

    #[test]
    fn an_id_given_twice_is_refused() {
        let twice = SkillMarketplace::new([
            ("a".to_owned(), skill("a", "x")),
            ("a".to_owned(), skill("a", "y")),
        ]);
        assert_eq!(
            twice.unwrap_err(),
            SkillMarketplaceError::DuplicateId("a".into())
        );
    }

    #[test]
    fn a_page_past_the_end_is_empty_and_the_limit_is_clamped() {
        let c = catalogue();
        let past = c.list(None, None, 5);
        assert!(past.items.is_empty() && past.next_offset.is_none() && past.total == 2);
        assert_eq!(c.list(None, Some(0), 0).items.len(), 1);
        assert_eq!(c.list(None, Some(10_000), 0).items.len(), 2);
    }

    #[test]
    fn the_size_is_what_a_form_counts() {
        let c = catalogue();
        assert_eq!(
            c.list(Some("first"), None, 0).items[0].size,
            "First one".len() + "Body.".len()
        );
    }
}
