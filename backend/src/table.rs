//! Pure rules for the play table: join codes, the Keeper's key, grading a roll, what goes to one
//! phone only, the names of handouts, and the report of what a campaign is still missing.
//!
//! APIs:
//! - `make_join_code`: a new six-character campaign code
//! - `tidy_join_code`: what a player typed, made comparable with a stored code
//! - `random_key`: a key for the Keeper's screen when none is configured
//! - `grade`: a percentile roll against a value and a difficulty
//! - `Difficulty`, `Level`, `Grade`: the inputs and result of grading
//! - `clamp_stat`: a changed hit point, Sanity, Luck or magic point value kept in range
//! - `private_item`: a shown item marked as meant for one phone only
//! - `private_show_line`: the feed line for an item sent to one phone, or cleared from it
//! - `handout_title`: the name an item sent to the phones has in the clue file
//! - `gaps_report`: the plain-text list of what a campaign is still missing
//! - `SlotState`: one picture or sound slot as the report sees it

use crate::scenario::{Graph, Severity};
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt::Write;

/// Description: The characters a join code is made from. Look-alike characters such as 0 and
/// O, and 1 and I, are left out so a code can be read aloud.
const JOIN_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Description: The number of characters in a join code.
const JOIN_CODE_LENGTH: usize = 6;

/// Description: How hard a roll is.
/// Variants:
/// - `Regular`: the roll must be at or under the value.
/// - `Hard`: the roll must be at or under half the value.
/// - `Extreme`: the roll must be at or under a fifth of the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    #[default]
    Regular,
    Hard,
    Extreme,
}

/// Description: Where a roll lands on the ladder of results, from worst to best.
/// Variants:
/// - `Fumble`, `Failure`: the roll is over the value.
/// - `Regular`, `Hard`, `Extreme`: the roll is at or under the value, its half or its fifth.
/// - `Critical`: the roll is exactly 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Fumble,
    Failure,
    Regular,
    Hard,
    Extreme,
    Critical,
}

/// Description: The result of grading one roll.
/// Fields:
/// - `level`: where the roll landed.
/// - `passed`: true when the level meets the difficulty.
/// - `target`: the number the roll had to be at or under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Grade {
    pub level: Level,
    pub passed: bool,
    pub target: i32,
}

/// Description: One picture or sound slot, as the gaps report sees it.
/// Fields:
/// - `kind`: character, location, item, music, ambience or sound.
/// - `slug`: the slot's id within its kind.
/// - `name`: the name the story gave it.
/// - `filled`: true when a picture has its file, or a sound has its link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotState {
    pub kind: String,
    pub slug: String,
    pub name: String,
    pub filled: bool,
}

/// Description: Makes a new campaign join code.
/// Inputs:
/// - `rng`: the random source.
/// Outputs: six characters from the join alphabet.
pub fn make_join_code<R: Rng>(rng: &mut R) -> String {
    (0..JOIN_CODE_LENGTH)
        .map(|_| JOIN_ALPHABET[rng.gen_range(0..JOIN_ALPHABET.len())] as char)
        .collect()
}

/// Description: Tidies a join code a player typed.
/// Inputs:
/// - `typed`: the text as typed, in any case, with or without spaces and hyphens.
/// Outputs: the letters and digits in upper case.
pub fn tidy_join_code(typed: &str) -> String {
    typed
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Description: Makes a key for the Keeper's screen.
/// Inputs: none.
/// Outputs: twelve random characters from the join alphabet.
pub fn random_key() -> String {
    let mut rng = rand::thread_rng();
    (0..12)
        .map(|_| JOIN_ALPHABET[rng.gen_range(0..JOIN_ALPHABET.len())] as char)
        .collect()
}

/// Description: Grades a percentile roll, following `docs/context/11-dice-and-skill-rolls.md`.
/// Inputs:
/// - `rolled`: the number on the dice, from 1 to 100.
/// - `value`: the skill or characteristic value.
/// - `difficulty`: how hard the roll is.
/// Outputs: the level, whether it meets the difficulty, and the target number.
/// Constraints: a fumble is 100, and also 96 to 99 when the target is under 50.
pub fn grade(rolled: i32, value: i32, difficulty: Difficulty) -> Grade {
    let (half, fifth) = (value / 2, value / 5);
    let (target, needed) = match difficulty {
        Difficulty::Regular => (value, Level::Regular),
        Difficulty::Hard => (half, Level::Hard),
        Difficulty::Extreme => (fifth, Level::Extreme),
    };
    let fumble_from = if target < 50 { 96 } else { 100 };

    let level = if rolled == 1 {
        Level::Critical
    } else if rolled >= fumble_from {
        Level::Fumble
    } else if rolled <= fifth {
        Level::Extreme
    } else if rolled <= half {
        Level::Hard
    } else if rolled <= value {
        Level::Regular
    } else {
        Level::Failure
    };

    Grade {
        level,
        passed: level >= needed,
        target,
    }
}

/// Description: Applies a change to one of the four numbers that move during play.
/// Inputs:
/// - `current`: the value now.
/// - `delta`: the change, negative for a loss.
/// - `max`: the highest value allowed.
/// Outputs: the new value, never under 0 and never over `max`.
pub fn clamp_stat(current: i32, delta: i32, max: i32) -> i32 {
    (current + delta).clamp(0, max.max(0))
}

/// Description: Writes the list of what a campaign still needs before it can be run: pictures
/// without a file, sounds without a link, stages with a sense not written, nodes without
/// read-aloud text or Keeper notes, and the story's warnings.
/// Inputs:
/// - `graph`: the compiled story, or `None` when the campaign has no story.
/// - `pictures`: the picture slots.
/// - `sounds`: the music, ambience and sound slots.
/// Outputs: the report as plain text, one gap on each line under a heading for its kind.
pub fn gaps_report(graph: Option<&Graph>, pictures: &[SlotState], sounds: &[SlotState]) -> String {
    let mut out = String::new();
    let Some(graph) = graph else {
        return "This campaign has no story yet. Import a story file first.\n".to_string();
    };
    let _ = writeln!(out, "GAPS: {}", graph.title);

    let empty_pictures: Vec<&SlotState> = pictures.iter().filter(|s| !s.filled).collect();
    let empty_sounds: Vec<&SlotState> = sounds.iter().filter(|s| !s.filled).collect();
    slot_section(&mut out, "Pictures without a file", &empty_pictures, pictures.len());
    slot_section(&mut out, "Sounds without a link", &empty_sounds, sounds.len());

    let senseless: Vec<String> = graph
        .stages
        .iter()
        .filter(|stage| !stage.missing_senses().is_empty())
        .map(|stage| {
            let words: Vec<&str> = stage.missing_senses().iter().map(|sense| sense.word()).collect();
            format!("{}  {}: no {}", stage.id, stage.title, words.join(", no "))
        })
        .collect();
    let silent: Vec<String> = graph
        .nodes
        .iter()
        .filter(|n| n.read_aloud.is_empty())
        .map(|n| format!("{}  {}", n.id, n.title))
        .collect();
    let bare: Vec<String> = graph
        .nodes
        .iter()
        .filter(|n| n.keeper_notes.trim().is_empty())
        .map(|n| format!("{}  {}", n.id, n.title))
        .collect();
    let warnings: Vec<String> = graph
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Warning)
        .map(|d| format!("line {}: {}", d.line, d.message))
        .collect();
    line_section(&mut out, "Stages with a sense not written", &senseless);
    line_section(&mut out, "Nodes without read-aloud text", &silent);
    line_section(&mut out, "Nodes without Keeper notes", &bare);
    line_section(&mut out, "Story warnings", &warnings);

    let total = empty_pictures.len()
        + empty_sounds.len()
        + senseless.len()
        + silent.len()
        + bare.len()
        + warnings.len();
    if total == 0 {
        out.push_str("\nNothing is missing.\n");
    }
    out
}

/// Description: Adds one section of unfilled slots to the gaps report.
/// Inputs:
/// - `out`: the report so far.
/// - `heading`: the section's heading.
/// - `empty`: the slots that are not filled.
/// - `total`: the number of slots of this sort, filled or not.
/// Outputs: none. A section with nothing in it is left out.
fn slot_section(out: &mut String, heading: &str, empty: &[&SlotState], total: usize) {
    if empty.is_empty() {
        return;
    }
    let _ = writeln!(out, "\n{heading} ({} of {total}):", empty.len());
    for slot in empty {
        let _ = writeln!(out, "- {}/{}  {}", slot.kind, slot.slug, slot.name);
    }
}

/// Description: Adds one section of plain lines to the gaps report.
/// Inputs:
/// - `out`: the report so far.
/// - `heading`: the section's heading.
/// - `lines`: the lines to list.
/// Outputs: none. A section with nothing in it is left out.
fn line_section(out: &mut String, heading: &str, lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    let _ = writeln!(out, "\n{heading} ({}):", lines.len());
    for line in lines {
        let _ = writeln!(out, "- {line}");
    }
}

/// Description: Marks an item as meant for one investigator's phone only.
/// Inputs:
/// - `item`: the item as every phone would get it, or null for a clear.
/// Outputs: the same item with `private` set to true, or `None` for a clear.
pub fn private_item(item: &Value) -> Option<Value> {
    let mut fields = item.as_object()?.clone();
    fields.insert("private".to_string(), Value::Bool(true));
    Some(Value::Object(fields))
}

/// Description: Writes the feed line for an item sent to one phone, or cleared from it.
/// Inputs:
/// - `name`: the investigator whose phone it is.
/// - `item`: the item the phone now holds, or `None` after a clear.
/// Outputs: one sentence that names the investigator. It names a picture by its title, and it
/// does not repeat a text.
pub fn private_show_line(name: &str, item: Option<&Value>) -> String {
    let Some(item) = item else {
        return format!("The private item on {name}'s phone was cleared.");
    };
    let field = |key: &str| item.get(key).and_then(Value::as_str).unwrap_or("");
    match field("kind") {
        "picture" => format!("A picture was shown to {name} only: {}.", field("title")),
        _ => format!("A text was sent to {name} only."),
    }
}

/// Description: Names an item sent to the phones, so that a player can recognise it later.
/// Inputs:
/// - `given`: the title the item was sent with, which may be blank.
/// - `node_title`: the title of the node the table was in, or `None` when there is none.
/// Outputs: the given title, or else the node's title, or else `From the Keeper`.
pub fn handout_title<'a>(given: &'a str, node_title: Option<&'a str>) -> &'a str {
    [given.trim(), node_title.unwrap_or("").trim()]
        .into_iter()
        .find(|title| !title.is_empty())
        .unwrap_or("From the Keeper")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_handout_is_named_by_its_title_then_by_the_node() {
        assert_eq!(handout_title(" A Letter ", Some("The Pier")), "A Letter");
        assert_eq!(handout_title("  ", Some("The Pier")), "The Pier");
        assert_eq!(handout_title("", None), "From the Keeper");
    }

    #[test]
    fn gaps_report_lists_what_is_missing_and_nothing_else() {
        let graph = crate::scenario::compile(
            "# Test Story\n\n## Start\n\n> You arrive.\n\nNotes here.\n\n- [Go on](#the-end)\n\n## The End\n\n- Location **Pier**\n",
        );
        let slot = |kind: &str, slug: &str, filled: bool| SlotState {
            kind: kind.to_string(),
            slug: slug.to_string(),
            name: slug.to_string(),
            filled,
        };
        let pictures = [slot("location", "pier", false), slot("item", "key", true)];
        let sounds = [slot("music", "theme", true)];

        let report = gaps_report(Some(&graph), &pictures, &sounds);

        assert!(report.starts_with("GAPS: Test Story\n"));
        assert!(report.contains("Pictures without a file (1 of 2):\n- location/pier  pier\n"));
        assert!(!report.contains("item/key"));
        assert!(!report.contains("Sounds without a link"));
        assert!(report.contains("Nodes without read-aloud text (1):\n- the-end  The End\n"));
        assert!(report.contains("Nodes without Keeper notes (1):\n- the-end  The End\n"));
        assert!(gaps_report(None, &[], &[]).contains("no story yet"));
    }

    #[test]
    fn gaps_report_lists_an_ambience_slot_without_a_link() {
        let graph = crate::scenario::compile("# Test Story\n\n## Start\n\n- Ambience **Rain**\n");
        let sounds = [SlotState {
            kind: "ambience".to_string(),
            slug: "rain".to_string(),
            name: "Rain".to_string(),
            filled: false,
        }];
        let report = gaps_report(Some(&graph), &[], &sounds);
        assert!(report.contains("Sounds without a link (1 of 1):\n- ambience/rain  Rain\n"));
    }

    #[test]
    fn gaps_report_names_the_senses_a_stage_lacks() {
        let graph = crate::scenario::compile(
            "# T\n\n# Stage 1: The Pier\n\n- Sight: Fog.\n- Hear: Gulls.\n- Touch: Wet rope.\n\n## A\n\n> You arrive.\n\nNotes.\n",
        );
        let report = gaps_report(Some(&graph), &[], &[]);
        assert!(report.contains(
            "Stages with a sense not written (1):\n- stage-1-the-pier  Stage 1: The Pier: no smell, no taste\n"
        ));
        assert!(!report.contains("Nothing is missing."));
    }
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn a_join_code_is_six_characters_without_look_alikes() {
        let mut rng = StdRng::seed_from_u64(7);
        for _ in 0..200 {
            let code = make_join_code(&mut rng);
            assert_eq!(code.len(), 6);
            assert!(!code.contains(['0', 'O', '1', 'I']));
        }
    }

    #[test]
    fn a_typed_code_is_tidied() {
        assert_eq!(tidy_join_code(" k7w-q3m "), "K7WQ3M");
    }

    #[test]
    fn grading_follows_the_ladder() {
        assert_eq!(grade(1, 5, Difficulty::Regular).level, Level::Critical);
        assert_eq!(grade(14, 70, Difficulty::Regular).level, Level::Extreme);
        assert_eq!(grade(35, 70, Difficulty::Regular).level, Level::Hard);
        assert_eq!(grade(70, 70, Difficulty::Regular).level, Level::Regular);
        assert_eq!(grade(71, 70, Difficulty::Regular).level, Level::Failure);
        assert_eq!(grade(100, 70, Difficulty::Regular).level, Level::Fumble);
    }

    #[test]
    fn a_hard_roll_needs_half() {
        let missed = grade(38, 70, Difficulty::Hard);
        assert_eq!(missed.target, 35);
        assert_eq!(missed.level, Level::Regular);
        assert!(!missed.passed);
        assert!(grade(35, 70, Difficulty::Hard).passed);
    }

    #[test]
    fn a_fumble_starts_at_96_when_the_target_is_under_50() {
        assert_eq!(grade(96, 49, Difficulty::Regular).level, Level::Fumble);
        assert_eq!(grade(96, 50, Difficulty::Regular).level, Level::Failure);
        assert_eq!(grade(96, 70, Difficulty::Hard).level, Level::Fumble);
    }

    #[test]
    fn a_private_item_keeps_its_shape_and_is_marked() {
        let picture = json!({ "kind": "picture", "pictureId": "p1", "title": "Row C", "slotKind": "location" });
        assert_eq!(
            private_item(&picture),
            Some(json!({ "kind": "picture", "pictureId": "p1", "title": "Row C", "slotKind": "location", "private": true }))
        );
        assert!(picture.get("private").is_none());
    }

    #[test]
    fn a_private_clear_leaves_nothing() {
        assert_eq!(private_item(&Value::Null), None);
    }

    #[test]
    fn a_private_feed_line_names_the_investigator() {
        let picture = private_item(&json!({ "kind": "picture", "title": "Row C" }));
        let text = private_item(&json!({ "kind": "text", "title": "", "text": "The lamp goes out." }));
        assert_eq!(
            private_show_line("Mara Quill", picture.as_ref()),
            "A picture was shown to Mara Quill only: Row C."
        );
        assert_eq!(private_show_line("Mara Quill", text.as_ref()), "A text was sent to Mara Quill only.");
        assert_eq!(
            private_show_line("Mara Quill", None),
            "The private item on Mara Quill's phone was cleared."
        );
    }

    #[test]
    fn a_stat_stays_in_range() {
        assert_eq!(clamp_stat(5, -6, 11), 0);
        assert_eq!(clamp_stat(10, 6, 11), 11);
        assert_eq!(clamp_stat(55, -3, 99), 52);
    }
}
