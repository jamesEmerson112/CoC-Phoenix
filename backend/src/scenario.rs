//! Compiles a Markdown story file into a branch graph, following `docs/design/03-scenario-format.md`.
//!
//! APIs:
//! - `compile`: story text to a `Graph` with its diagnostics
//! - `mermaid`: a `Graph` to Mermaid flowchart text
//! - `slug`: a heading or a name to its id
//! - `Graph`, `Node`, `Exit`, `Roll`, `RollResult`, `SanityCheck`: the compiled story
//! - `Stage`, `Sense`, `SenseLine`, `SENSES`: a part of the story and what it is like to the
//!   five senses
//! - `TimedEvent`: a node the table should go to when the game clock reaches a time
//! - `Prop`, `PropKind`: a character, location, item, music, ambience or sound named by the
//!   story
//! - `Scene`: the music, the ambience and the location that set the scene for one node
//! - `Clue`, `CluePlaces`: something the players can find out, and everywhere the story names it
//! - `Diagnostic`, `Severity`: one error or warning with its line number

use crate::clock::{parse_span, parse_when, time_text};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Description: The result words a roll's result line may start with.
const RESULT_WORDS: [&str; 6] = ["pass", "fail", "critical", "extreme", "hard", "fumble"];

/// Description: The five senses in the order the Keeper's screen lists them.
pub const SENSES: [Sense; 5] = [
    Sense::Sight,
    Sense::Hearing,
    Sense::Smell,
    Sense::Touch,
    Sense::Taste,
];

/// Description: The words a sense line may start with, each with the sense it means. The word
/// Sound is left out because it starts a sound effect line.
const SENSE_WORDS: [(&str, Sense); 8] = [
    ("sight", Sense::Sight),
    ("see", Sense::Sight),
    ("hearing", Sense::Hearing),
    ("hear", Sense::Hearing),
    ("smell", Sense::Smell),
    ("touch", Sense::Touch),
    ("feel", Sense::Touch),
    ("taste", Sense::Taste),
];

/// Description: The compiled story, which is rebuilt from the source text and never edited.
/// Fields:
/// - `title`: the text of the title line, or an empty string.
/// - `synopsis`: the prose between the title and the first node.
/// - `start_node_id`: the id of the first node, or `None` when the file has no nodes.
/// - `stages`: every stage in file order. A story may have none.
/// - `nodes`: every node in file order.
/// - `props`: props named before the first node, which belong to the whole story.
/// - `timed_events`: the events that wait for a time on the game clock, in file order.
/// - `clues`: clues named before the first node and outside any stage.
/// - `diagnostics`: errors and warnings in line order.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Graph {
    pub title: String,
    pub synopsis: String,
    pub start_node_id: Option<String>,
    pub stages: Vec<Stage>,
    pub nodes: Vec<Node>,
    pub props: Vec<Prop>,
    pub timed_events: Vec<TimedEvent>,
    pub clues: Vec<Clue>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Description: One part of the story, from a `# Stage` heading to the next one. It groups the
/// nodes under it and says what the place is like.
/// Fields:
/// - `id`: the slug of the heading.
/// - `title`: the heading text.
/// - `line`: the line number of the heading.
/// - `notes`: the prose between the heading and the stage's first node, kept as written.
/// - `senses`: what the investigators see, hear, smell, touch and taste all through the stage.
/// - `props`: characters, locations, items, music, ambience and sounds that belong to the
///   whole stage.
/// - `clues`: clues that belong to the whole stage.
/// - `node_ids`: the nodes under the stage, in file order.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Stage {
    pub id: String,
    pub title: String,
    pub line: usize,
    pub notes: String,
    pub senses: Vec<SenseLine>,
    pub props: Vec<Prop>,
    pub clues: Vec<Clue>,
    pub node_ids: Vec<String>,
}

/// Description: One situation in the story, from a `## ` heading to the next one.
/// Fields:
/// - `id`: the slug of the heading.
/// - `title`: the heading text.
/// - `line`: the line number of the heading.
/// - `stage_id`: the stage the node is under, or `None` for a node before the first stage.
/// - `read_aloud`: blocks of text written to be read to the players. A bare `>` line inside
///   a block starts a new paragraph, kept as a blank line in the text.
/// - `keeper_notes`: every other line of the node, kept as written.
/// - `exits`: actions that lead to another node.
/// - `rolls`: rolls whose results may lead to other nodes.
/// - `sanity_checks`: Sanity checks that happen in this node.
/// - `senses`: what the investigators sense in this node only, on top of its stage.
/// - `props`: characters, locations, items, music, ambience and sounds this node names.
/// - `clues`: clues this node names.
/// - `is_ending`: true when nothing leads out of the node.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub id: String,
    pub title: String,
    pub line: usize,
    pub stage_id: Option<String>,
    pub read_aloud: Vec<String>,
    pub keeper_notes: String,
    pub exits: Vec<Exit>,
    pub rolls: Vec<Roll>,
    pub sanity_checks: Vec<SanityCheck>,
    pub senses: Vec<SenseLine>,
    pub props: Vec<Prop>,
    pub clues: Vec<Clue>,
    pub is_ending: bool,
}

/// Description: One of the five senses.
/// Variants:
/// - `Sight`, `Hearing`, `Smell`, `Touch`, `Taste`: the five senses.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Sense {
    Sight,
    Hearing,
    Smell,
    Touch,
    Taste,
}

/// Description: One thing the investigators sense, for the Keeper to describe.
/// Fields:
/// - `sense`: which sense it is.
/// - `text`: the description, as written after the colon.
/// - `line`: the line number.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SenseLine {
    pub sense: Sense,
    pub text: String,
    pub line: usize,
}

/// Description: An action the investigators can take and the node it leads to.
/// Fields:
/// - `label`: the link text.
/// - `target`: the id of the node it leads to.
/// - `remark`: the Keeper's text after the link and its time cost, or an empty string.
/// - `cost_minutes`: the game time the action takes, or `None` when the line names none.
/// - `line`: the line number.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Exit {
    pub label: String,
    pub target: String,
    pub remark: String,
    pub cost_minutes: Option<u32>,
    pub line: usize,
}

/// Description: Something that happens when the game clock reaches a time, wherever the table is
/// in the story.
/// Fields:
/// - `key`: an id made from the day, the time and the target. It stays the same when the story
///   is imported again, so the server can remember which events are done.
/// - `day`: the day number, which is 1 when the line names none.
/// - `minute`: the minutes since midnight.
/// - `time`: the same time as text, such as `18:00`.
/// - `label`: the link text.
/// - `target`: the id of the node the event leads to.
/// - `remark`: the Keeper's text after the link, or an empty string.
/// - `line`: the line number.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TimedEvent {
    pub key: String,
    pub day: u32,
    pub minute: u32,
    pub time: String,
    pub label: String,
    pub target: String,
    pub remark: String,
    pub line: usize,
}

/// Description: A roll and what each result leads to.
/// Fields:
/// - `subject`: the skill or characteristic name.
/// - `difficulty`: `regular`, `hard` or `extreme`.
/// - `remark`: the Keeper's text after the subject, or an empty string.
/// - `results`: the result lines under the roll.
/// - `line`: the line number.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Roll {
    pub subject: String,
    pub difficulty: String,
    pub remark: String,
    pub results: Vec<RollResult>,
    pub line: usize,
}

/// Description: One result line of a roll.
/// Fields:
/// - `level`: the result word, in lower case.
/// - `text`: the link text, or the plain text when there is no link.
/// - `target`: the node the result leads to, or `None` when the story stays in this node.
/// - `line`: the line number.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RollResult {
    pub level: String,
    pub text: String,
    pub target: Option<String>,
    pub line: usize,
}

/// Description: A Sanity check with the loss on a pass and on a fail.
/// Fields:
/// - `pass`: the amount lost on a successful roll, a number or a dice expression.
/// - `fail`: the amount lost on a failed roll.
/// - `line`: the line number.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SanityCheck {
    pub pass: String,
    pub fail: String,
    pub line: usize,
}

/// Description: The six kinds of thing a story can name so that the table gets a slot for it.
/// Variants:
/// - `Character`, `Location`, `Item`: picture slots.
/// - `Music`, `Ambience`, `Sound`: sound slots.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum PropKind {
    Character,
    Location,
    Item,
    Music,
    Ambience,
    Sound,
}

/// Description: A character, location, item, piece of music, ambience or sound effect named by
/// the story.
/// Fields:
/// - `kind`: which of the six kinds it is.
/// - `name`: the bold text of the line.
/// - `slug`: the id made from the name.
/// - `remark`: the Keeper's text after the name, with any web address removed.
/// - `url`: the first web address on the line, or `None`.
/// - `line`: the line number.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Prop {
    pub kind: PropKind,
    pub name: String,
    pub slug: String,
    pub remark: String,
    pub url: Option<String>,
    pub line: usize,
}

/// Description: What sets the scene for one node.
/// Fields:
/// - `music`: the piece of music to play, or `None` when the story names none for the node.
/// - `ambience`: the ambience to play under it, or `None`.
/// - `location`: the location whose picture the players see, or `None`.
#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Scene<'a> {
    pub music: Option<&'a Prop>,
    pub ambience: Option<&'a Prop>,
    pub location: Option<&'a Prop>,
}

/// Description: Something the players can find out, named by one line of the story. It is not an
/// exit and leads nowhere.
/// Fields:
/// - `name`: the bold text of the line.
/// - `slug`: the id made from the name.
/// - `remark`: the text after the name, for the Keeper only.
/// - `line`: the line number.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Clue {
    pub name: String,
    pub slug: String,
    pub remark: String,
    pub line: usize,
}

/// Description: One clue with everywhere the story names it.
/// Fields:
/// - `name`, `slug`: the clue's name as first written, and its id.
/// - `remark`: the first remark the story gives it.
/// - `node_ids`: the nodes that name it.
/// - `stage_ids`: the stages that name it between their heading and their first node.
#[derive(Debug, Clone, PartialEq)]
pub struct CluePlaces {
    pub name: String,
    pub slug: String,
    pub remark: String,
    pub node_ids: Vec<String>,
    pub stage_ids: Vec<String>,
}

/// Description: Whether a diagnostic stops the story from being used.
/// Variants:
/// - `Error`: the story cannot be imported.
/// - `Warning`: the story can be imported, and the Keeper should look.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

/// Description: One problem found in the story file.
/// Fields:
/// - `severity`: error or warning.
/// - `line`: the line number, or 0 when the problem is about the whole file.
/// - `message`: what is wrong, in plain words.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub severity: Severity,
    pub line: usize,
    pub message: String,
}

/// Description: The parser's working state while it walks the lines of one file.
/// Fields:
/// - `graph`: the graph being built.
/// - `have_title`: true once the title line has been read.
/// - `synopsis`: the prose lines before the first node.
/// - `in_node`: true while lines belong to the last node in `graph.nodes`.
/// - `in_stage_head`: true while lines belong to the last stage in `graph.stages`, which is
///   from its heading to its first node.
/// - `in_fence`: true inside a fenced code block.
/// - `roll_open`: true while indented lines are results of the last roll.
/// - `quote_open`: true while `>` lines continue the last read-aloud block.
/// - `links`: every node link seen, with its line, for the missing-target check.
struct Parser {
    graph: Graph,
    have_title: bool,
    synopsis: Vec<String>,
    in_node: bool,
    in_stage_head: bool,
    in_fence: bool,
    roll_open: bool,
    quote_open: bool,
    links: Vec<(String, usize)>,
}

impl Sense {
    /// Description: Gives the sense's name in lower case.
    /// Inputs: none.
    /// Outputs: `sight`, `hearing`, `smell`, `touch` or `taste`.
    pub fn word(self) -> &'static str {
        match self {
            Sense::Sight => "sight",
            Sense::Hearing => "hearing",
            Sense::Smell => "smell",
            Sense::Touch => "touch",
            Sense::Taste => "taste",
        }
    }
}

impl Stage {
    /// Description: Lists the senses the stage says nothing about.
    /// Inputs: none.
    /// Outputs: the missing senses, in the order of `SENSES`.
    pub fn missing_senses(&self) -> Vec<Sense> {
        SENSES
            .iter()
            .copied()
            .filter(|sense| !self.senses.iter().any(|line| line.sense == *sense))
            .collect()
    }
}

impl Graph {
    /// Description: Tells whether the story has an error that stops it from being imported.
    /// Inputs: none.
    /// Outputs: true when at least one diagnostic is an error.
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
    }

    /// Description: Finds a node by its id.
    /// Inputs:
    /// - `id`: the node id to look for.
    /// Outputs: the node, or `None` when no node has that id.
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// Description: Finds a stage by its id.
    /// Inputs:
    /// - `id`: the stage id to look for.
    /// Outputs: the stage, or `None` when no stage has that id.
    pub fn stage(&self, id: &str) -> Option<&Stage> {
        self.stages.iter().find(|s| s.id == id)
    }

    /// Description: Chooses the music, the ambience and the location that set the scene for a
    /// node. Each is the first one the node names itself, or else the first one its stage names.
    /// Inputs:
    /// - `node_id`: the node's id.
    /// Outputs: the three choices, each `None` when neither the node nor its stage names one.
    /// All three are `None` when no node has that id.
    /// Constraints: a prop that belongs to the whole story is not chosen.
    pub fn scene(&self, node_id: &str) -> Scene<'_> {
        let Some(node) = self.node(node_id) else {
            return Scene::default();
        };
        let stage = node.stage_id.as_deref().and_then(|id| self.stage(id));
        let stage_props = stage.map(|s| s.props.as_slice()).unwrap_or_default();
        let first = |kind: PropKind| node.props.iter().chain(stage_props).find(|p| p.kind == kind);
        Scene {
            music: first(PropKind::Music),
            ambience: first(PropKind::Ambience),
            location: first(PropKind::Location),
        }
    }

    /// Description: Lists every prop the story names, from the story itself, from each stage
    /// and from each node.
    /// Inputs: none.
    /// Outputs: pairs of the node id, or `None` for a story-wide prop, and the prop. A stage's
    /// prop is listed once for each node under the stage, because it is there in all of them.
    pub fn all_props(&self) -> Vec<(Option<&str>, &Prop)> {
        let mut found: Vec<(Option<&str>, &Prop)> = self.props.iter().map(|p| (None, p)).collect();
        for stage in &self.stages {
            for prop in &stage.props {
                if stage.node_ids.is_empty() {
                    found.push((None, prop));
                }
                for node_id in &stage.node_ids {
                    found.push((Some(node_id.as_str()), prop));
                }
            }
        }
        for node in &self.nodes {
            for prop in &node.props {
                found.push((Some(node.id.as_str()), prop));
            }
        }
        found
    }

    /// Description: Gathers the story's clue lines into one entry for each clue. The same name on
    /// two lines is the same clue.
    /// Inputs: none.
    /// Outputs: the clues in the order the file first names them.
    pub fn clue_places(&self) -> Vec<CluePlaces> {
        let mut lines: Vec<(&Clue, Option<&String>, Option<&String>)> =
            self.clues.iter().map(|clue| (clue, None, None)).collect();
        for stage in &self.stages {
            lines.extend(stage.clues.iter().map(|clue| (clue, None, Some(&stage.id))));
        }
        for node in &self.nodes {
            lines.extend(node.clues.iter().map(|clue| (clue, Some(&node.id), None)));
        }
        lines.sort_by_key(|(clue, _, _)| clue.line);

        let mut found: Vec<CluePlaces> = Vec::new();
        for (clue, node_id, stage_id) in lines {
            let known = found.iter().position(|place| place.slug == clue.slug);
            let at = known.unwrap_or(found.len());
            if known.is_none() {
                found.push(CluePlaces {
                    name: clue.name.clone(),
                    slug: clue.slug.clone(),
                    remark: String::new(),
                    node_ids: Vec::new(),
                    stage_ids: Vec::new(),
                });
            }
            let place = &mut found[at];
            if place.remark.is_empty() {
                place.remark = clue.remark.clone();
            }
            if let Some(id) = node_id.filter(|id| !place.node_ids.contains(id)) {
                place.node_ids.push(id.clone());
            }
            if let Some(id) = stage_id.filter(|id| !place.stage_ids.contains(id)) {
                place.stage_ids.push(id.clone());
            }
        }
        found
    }
}

/// Description: Compiles a story file into a graph and checks it.
/// Inputs:
/// - `source`: the whole text of the file, with either kind of line ending.
/// Outputs: the graph. Its `diagnostics` hold every error and warning in line order.
pub fn compile(source: &str) -> Graph {
    let mut parser = Parser {
        graph: Graph::default(),
        have_title: false,
        synopsis: Vec::new(),
        in_node: false,
        in_stage_head: false,
        in_fence: false,
        roll_open: false,
        quote_open: false,
        links: Vec::new(),
    };

    for (index, raw) in source.split('\n').enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        parser.read_line(line, index + 1);
    }

    parser.finish()
}

/// Description: Draws a compiled graph as a Mermaid flowchart.
/// Inputs:
/// - `graph`: a graph from `compile`.
/// Outputs: the flowchart text, with node declarations first and arrows after a blank line.
/// Constraints: every link target must exist, so pass only a graph without errors.
pub fn mermaid(graph: &Graph) -> String {
    let start = graph.start_node_id.as_deref().unwrap_or("");
    let mut declarations: Vec<String> = Vec::new();
    let mut arrows: Vec<String> = Vec::new();

    for node in &graph.nodes {
        let mut label = quoted(&node.title);
        for check in &node.sanity_checks {
            label.push_str(&format!("<br>Sanity {}/{}", check.pass, check.fail));
        }

        if node.id == start || node.is_ending {
            declarations.push(format!("    {}([\"{}\"])", diagram_id(&node.id), label));
        } else {
            declarations.push(format!("    {}[\"{}\"]", diagram_id(&node.id), label));
        }

        for (position, roll) in node.rolls.iter().enumerate() {
            if roll.results.iter().any(|r| r.target.is_some()) {
                declarations.push(format!(
                    "    {}_r{}{{\"{}\"}}",
                    diagram_id(&node.id),
                    position + 1,
                    quoted(&roll.subject)
                ));
            }
        }
    }

    for node in &graph.nodes {
        let from = diagram_id(&node.id);
        let mut items: Vec<(usize, Vec<String>)> = Vec::new();

        for exit in &node.exits {
            let arrow = format!(
                "    {} -->|\"{}\"| {}",
                from,
                quoted(&exit.label),
                diagram_id(&exit.target)
            );
            items.push((exit.line, vec![arrow]));
        }

        for (position, roll) in node.rolls.iter().enumerate() {
            if !roll.results.iter().any(|r| r.target.is_some()) {
                continue;
            }
            let diamond = format!("{}_r{}", from, position + 1);
            let mut lines = vec![format!("    {} --> {}", from, diamond)];
            for result in &roll.results {
                if let Some(target) = &result.target {
                    lines.push(format!(
                        "    {} -->|\"{}\"| {}",
                        diamond,
                        result.level,
                        diagram_id(target)
                    ));
                }
            }
            items.push((roll.line, lines));
        }

        items.sort_by_key(|item| item.0);
        for (_, lines) in items {
            arrows.extend(lines);
        }
    }

    format!(
        "flowchart TD\n{}\n\n{}",
        declarations.join("\n"),
        arrows.join("\n")
    )
}

/// Description: Makes an id from a heading or a name.
/// Inputs:
/// - `heading`: the text after the heading marker, or a prop's name.
/// Outputs: the text in lower case, with only letters, digits and hyphens, and a hyphen for
/// each space. The result is empty when the text has no letter or digit.
pub fn slug(heading: &str) -> String {
    let text = strip_closing_hashes(heading).to_lowercase();
    let kept: String = text
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
        .collect();
    kept.replace(' ', "-")
}

impl Parser {
    /// Description: Classifies one line and adds what it means to the graph.
    /// Inputs:
    /// - `line`: the line without its line ending.
    /// - `number`: the line number, counted from 1.
    /// Outputs: none.
    fn read_line(&mut self, line: &str, number: usize) {
        if line.starts_with("```") {
            self.in_fence = !self.in_fence;
            self.roll_open = false;
            return;
        }
        if self.in_fence {
            return;
        }
        if line.trim().is_empty() {
            self.roll_open = false;
            self.quote_open = false;
            return;
        }

        if self.roll_open {
            if let Some(body) = result_line_body(line) {
                self.read_result(body, number);
                return;
            }
        }
        self.roll_open = false;

        if line.starts_with(' ') || line.starts_with('\t') {
            if self.in_node {
                self.add_note(line, number);
            } else if self.in_stage_head {
                self.add_stage_note(line, number);
            }
            return;
        }

        if let Some(rest) = line.strip_prefix("# ") {
            if !self.have_title {
                self.have_title = true;
                self.graph.title = strip_closing_hashes(rest).to_string();
            } else if starts_with_word(rest.trim_start(), "stage") {
                self.read_stage_heading(rest, number);
            } else {
                self.error(
                    number,
                    "A second title line. One file is one story. A stage starts with a line like: # Stage 1: The Yard",
                );
            }
            return;
        }

        if let Some(rest) = line.strip_prefix("## ") {
            self.read_heading(rest, number);
            return;
        }

        let is_item = line.starts_with("- ") || line.starts_with("* ");

        if self.in_stage_head {
            self.read_stage_line(line, is_item, number);
            return;
        }

        if !self.in_node {
            if is_item && self.graph.nodes.is_empty() {
                if self.read_timed(&line[2..], number) {
                    return;
                }
                if let Some(kind) = prop_kind(&line[2..]) {
                    if let Some(prop) = self.read_prop(kind, &line[2..], number) {
                        self.graph.props.push(prop);
                    }
                    return;
                }
                if let Some(clue) = self.read_clue(&line[2..], number) {
                    self.graph.clues.push(clue);
                    return;
                }
            }
            if self.have_title && self.graph.nodes.is_empty() {
                self.synopsis.push(line.trim().to_string());
            }
            return;
        }

        if let Some(rest) = line.strip_prefix('>') {
            let text = rest.trim().to_string();
            let continues = self.quote_open;
            let node = self.node();
            if !continues {
                node.read_aloud.push(text);
                self.quote_open = true;
            } else if let Some(last) = node.read_aloud.last_mut() {
                if text.is_empty() {
                    last.push_str("\n\n");
                } else {
                    if !last.is_empty() && !last.ends_with('\n') {
                        last.push(' ');
                    }
                    last.push_str(&text);
                }
            }
            return;
        }
        self.quote_open = false;

        if is_item {
            self.read_item(&line[2..], line, number);
        } else {
            self.add_note(line, number);
        }
    }

    /// Description: Runs the whole-file checks and hands the graph over.
    /// Inputs: none.
    /// Outputs: the finished graph with sorted diagnostics.
    fn finish(mut self) -> Graph {
        self.graph.synopsis = self.synopsis.join(" ");

        if self.graph.nodes.is_empty() {
            self.error(0, "The file has no nodes. A node starts with a line like: ## The Call");
        }

        let mut first_line: BTreeMap<String, usize> = BTreeMap::new();
        let mut duplicates: Vec<(usize, String, usize)> = Vec::new();
        for node in &self.graph.nodes {
            match first_line.get(&node.id) {
                Some(first) => duplicates.push((node.line, node.id.clone(), *first)),
                None => {
                    first_line.insert(node.id.clone(), node.line);
                }
            }
        }
        for (line, id, first) in duplicates {
            self.error(
                line,
                &format!("Two nodes have the id {id}. The first is at line {first}."),
            );
        }

        let mut stage_notes: Vec<(usize, String, bool)> = Vec::new();
        let mut seen_stages: BTreeSet<&str> = BTreeSet::new();
        for stage in &self.graph.stages {
            if !seen_stages.insert(stage.id.as_str()) {
                stage_notes.push((stage.line, format!("Two stages have the id {}.", stage.id), true));
            } else if stage.node_ids.is_empty() {
                let message = format!("The stage {} has no nodes under it.", stage.title);
                stage_notes.push((stage.line, message, false));
            }
        }
        for (line, message, is_error) in stage_notes {
            if is_error {
                self.error(line, &message);
            } else {
                self.warning(line, &message);
            }
        }

        let missing: Vec<(String, usize)> = self
            .links
            .iter()
            .filter(|(target, _)| !first_line.contains_key(target))
            .cloned()
            .collect();
        for (target, line) in missing {
            self.error(line, &format!("A link to a node that does not exist: #{target}"));
        }

        let mut roll_notes: Vec<(usize, bool)> = Vec::new();
        for node in &self.graph.nodes {
            for roll in &node.rolls {
                if roll.results.is_empty() {
                    roll_notes.push((roll.line, true));
                    continue;
                }
                let linked = roll.results.iter().any(|r| r.target.is_some());
                let has_pass = roll.results.iter().any(|r| r.level == "pass");
                let has_fail = roll.results.iter().any(|r| r.level == "fail");
                if linked && has_pass != has_fail {
                    roll_notes.push((roll.line, false));
                }
            }
        }
        for (line, is_error) in roll_notes {
            if is_error {
                self.error(line, "A roll with no result lines under it.");
            } else {
                self.warning(line, "A roll has one of pass and fail but not the other.");
            }
        }

        let edges = edges_of(&self.graph);
        let reached = reachable(&self.graph, &edges);
        let mut unreachable: Vec<(usize, String)> = Vec::new();
        for node in &mut self.graph.nodes {
            node.is_ending = edges.get(&node.id).map(|e| e.is_empty()).unwrap_or(true);
            if !reached.contains(&node.id) {
                unreachable.push((node.line, node.id.clone()));
            }
        }
        for (line, id) in unreachable {
            self.warning(line, &format!("The node {id} cannot be reached from the start."));
        }

        self.graph.start_node_id = self.graph.nodes.first().map(|n| n.id.clone());
        self.graph.diagnostics.sort_by_key(|d| d.line);
        self.graph
    }

    /// Description: Opens a new stage from a `# Stage` heading. The nodes that follow belong
    /// to it until the next stage heading.
    /// Inputs:
    /// - `rest`: the text after the heading marker, starting with the word Stage.
    /// - `number`: the line number.
    /// Outputs: none.
    fn read_stage_heading(&mut self, rest: &str, number: usize) {
        self.graph.stages.push(Stage {
            id: slug(rest),
            title: strip_closing_hashes(rest).to_string(),
            line: number,
            ..Stage::default()
        });
        self.in_node = false;
        self.in_stage_head = true;
        self.quote_open = false;
    }

    /// Description: Reads one line between a stage heading and the stage's first node.
    /// Inputs:
    /// - `line`: the whole line.
    /// - `is_item`: true when the line is a top-level list item.
    /// - `number`: the line number.
    /// Outputs: none. A sense line, a prop line or a clue line is kept as such, and any other
    /// line becomes part of the stage's notes.
    fn read_stage_line(&mut self, line: &str, is_item: bool, number: usize) {
        if !is_item {
            let text = line.strip_prefix('>').map(str::trim).unwrap_or(line);
            self.add_stage_note(text, number);
            return;
        }
        let body = &line[2..];
        if self.read_timed(body, number) {
            return;
        }
        if let Some((sense, text)) = sense_line(body) {
            if !text.is_empty() {
                let sensed = SenseLine { sense, text: text.to_string(), line: number };
                self.stage().senses.push(sensed);
            }
            return;
        }
        if let Some(kind) = prop_kind(body) {
            if let Some(prop) = self.read_prop(kind, body, number) {
                self.stage().props.push(prop);
            }
            return;
        }
        if let Some(clue) = self.read_clue(body, number) {
            self.stage().clues.push(clue);
            return;
        }
        self.add_stage_note(line, number);
    }

    /// Description: Opens a new node from a `## ` heading, under the last stage if there is one.
    /// Inputs:
    /// - `rest`: the text after the heading marker.
    /// - `number`: the line number.
    /// Outputs: none. A heading with an empty id is recorded as an error and opens no node.
    fn read_heading(&mut self, rest: &str, number: usize) {
        self.in_stage_head = false;
        let id = slug(rest);
        if id.is_empty() {
            self.error(number, "This heading gives an empty id. Use letters or digits in it.");
            self.in_node = false;
            return;
        }
        let stage_id = self.graph.stages.last_mut().map(|stage| {
            stage.node_ids.push(id.clone());
            stage.id.clone()
        });
        self.graph.nodes.push(Node {
            id,
            title: strip_closing_hashes(rest).to_string(),
            line: number,
            stage_id,
            ..Node::default()
        });
        self.in_node = true;
        self.quote_open = false;
    }

    /// Description: Reads a top-level list item inside a node.
    /// Inputs:
    /// - `body`: the item's text after the list marker.
    /// - `line`: the whole line, kept when the item is an ordinary note.
    /// - `number`: the line number.
    /// Outputs: none.
    fn read_item(&mut self, body: &str, line: &str, number: usize) {
        if starts_with_word(body, "roll") {
            self.read_roll(body, number);
            return;
        }
        if starts_with_word(body, "sanity") {
            self.read_sanity(body, number);
            return;
        }
        if let Some((sense, text)) = sense_line(body) {
            if !text.is_empty() {
                let sensed = SenseLine { sense, text: text.to_string(), line: number };
                self.node().senses.push(sensed);
            }
            return;
        }
        if let Some(kind) = prop_kind(body) {
            if let Some(prop) = self.read_prop(kind, body, number) {
                self.node().props.push(prop);
            }
            return;
        }
        if let Some(clue) = self.read_clue(body, number) {
            self.node().clues.push(clue);
            return;
        }

        if self.read_timed(body, number) {
            return;
        }

        let links = node_links(body);
        if links.len() >= 2 {
            self.error(number, "Two node links in one list item. An exit leads to one place.");
            return;
        }
        if let Some(link) = links.first() {
            let (cost_minutes, remark) = time_cost(body[link.end..].trim());
            let exit = Exit {
                label: link.label.clone(),
                target: link.target.clone(),
                remark: remark.to_string(),
                cost_minutes,
                line: number,
            };
            self.links.push((link.target.clone(), number));
            self.node().exits.push(exit);
            return;
        }

        self.add_note(line, number);
    }

    /// Description: Reads a timed event line, which is the word At, a bold time and one link to a
    /// node. The event counts from anywhere in the story, wherever the line is written.
    /// Inputs:
    /// - `body`: the item's text after the list marker.
    /// - `number`: the line number.
    /// Outputs: true when the line is a timed event. A line that starts the same way but has no
    /// readable time or no link is left to the other rules, with a warning when it looks like a
    /// timed event that was mistyped.
    fn read_timed(&mut self, body: &str, number: usize) -> bool {
        if !starts_with_word(body, "at") || !body[2..].trim_start().starts_with("**") {
            return false;
        }
        let Some((text, _)) = bold(body) else {
            return false;
        };
        let links = node_links(body);
        let Some((day, minute)) = parse_when(&text) else {
            if links.len() == 1 && looks_like_time(&text) {
                self.warning(
                    number,
                    "This time was not read, so the line is not a timed event. Write it like: At **18:00** or At **day 2, 18:00**",
                );
            }
            return false;
        };
        if links.is_empty() {
            self.warning(number, "This line has a time but no link to a node, so it is not a timed event.");
        }
        let [link] = links.as_slice() else {
            return false;
        };

        let time = time_text(i64::from(minute));
        let key = format!("{day}/{time}/{}", link.target);
        self.links.push((link.target.clone(), number));
        if self.graph.timed_events.iter().any(|event| event.key == key) {
            self.warning(number, "The same timed event is written twice. The first one is used.");
            return true;
        }
        self.graph.timed_events.push(TimedEvent {
            key,
            day,
            minute,
            time,
            label: link.label.clone(),
            target: link.target.clone(),
            remark: body[link.end..].trim().to_string(),
            line: number,
        });
        true
    }

    /// Description: Reads a roll line and opens it for result lines.
    /// Inputs:
    /// - `body`: the item's text, starting with the word Roll.
    /// - `number`: the line number.
    /// Outputs: none.
    fn read_roll(&mut self, body: &str, number: usize) {
        let Some((subject, end)) = bold(body) else {
            self.error(number, "A roll needs its skill in bold, like: Roll **Persuade**");
            return;
        };
        let after = body[end..].trim();
        let mut difficulty = "regular".to_string();
        let mut remark = after.to_string();

        if let Some(inner) = after.strip_prefix('(') {
            let Some(close) = inner.find(')') else {
                self.error(number, "The difficulty bracket is not closed.");
                return;
            };
            let word = inner[..close].to_lowercase();
            if word != "hard" && word != "extreme" {
                self.error(number, "The difficulty in brackets must be hard or extreme.");
                return;
            }
            difficulty = word;
            remark = inner[close + 1..].trim().to_string();
        }

        self.node().rolls.push(Roll {
            subject,
            difficulty,
            remark,
            results: Vec::new(),
            line: number,
        });
        self.roll_open = true;
    }

    /// Description: Reads one indented result line under the open roll.
    /// Inputs:
    /// - `body`: the line's text after its list marker.
    /// - `number`: the line number.
    /// Outputs: none.
    fn read_result(&mut self, body: &str, number: usize) {
        let word_end = body
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(body.len());
        let word = body[..word_end].to_lowercase();
        let has_colon = body[word_end..].starts_with(':');
        if !has_colon || !RESULT_WORDS.contains(&word.as_str()) {
            self.error(
                number,
                "A result line starts with pass, fail, critical, extreme, hard or fumble and a colon.",
            );
            return;
        }
        let rest = body[word_end + 1..].trim();

        let Some(roll) = self.node().rolls.last() else {
            return;
        };
        if roll.results.iter().any(|r| r.level == word) {
            self.error(number, "The same result word twice in one roll.");
            return;
        }

        let links = node_links(rest);
        if links.len() > 1 {
            self.error(number, "Two node links in one result line.");
            return;
        }
        let result = match links.first() {
            Some(link) => {
                self.links.push((link.target.clone(), number));
                RollResult {
                    level: word,
                    text: link.label.clone(),
                    target: Some(link.target.clone()),
                    line: number,
                }
            }
            None => RollResult {
                level: word,
                text: rest.to_string(),
                target: None,
                line: number,
            },
        };
        if let Some(roll) = self.node().rolls.last_mut() {
            roll.results.push(result);
        }
    }

    /// Description: Reads a Sanity check line.
    /// Inputs:
    /// - `body`: the item's text, starting with the word Sanity.
    /// - `number`: the line number.
    /// Outputs: none.
    fn read_sanity(&mut self, body: &str, number: usize) {
        let amounts = body.split_whitespace().nth(1).unwrap_or("");
        let halves: Vec<&str> = amounts.split('/').collect();
        if halves.len() != 2 || !halves.iter().all(|h| amount_ok(h)) {
            self.error(number, "A Sanity line needs two amounts, like: Sanity 1/1D4");
            return;
        }
        self.node().sanity_checks.push(SanityCheck {
            pass: halves[0].to_string(),
            fail: halves[1].to_string(),
            line: number,
        });
    }

    /// Description: Reads a character, location, item, music, ambience or sound line.
    /// Inputs:
    /// - `kind`: the kind the line's first word named.
    /// - `body`: the item's text after the list marker.
    /// - `number`: the line number.
    /// Outputs: the prop, or `None` after recording an error for a line with no bold name.
    fn read_prop(&mut self, kind: PropKind, body: &str, number: usize) -> Option<Prop> {
        let Some((name, end)) = bold(body) else {
            self.error(
                number,
                "This line needs its name in bold, like: Character **Mr. Okafor**",
            );
            return None;
        };
        let id = slug(&name);
        if id.is_empty() {
            self.error(number, "This name gives an empty id. Use letters or digits in it.");
            return None;
        }

        let mut url = None;
        let mut words: Vec<&str> = Vec::new();
        for word in body[end..].split_whitespace() {
            let is_address = word.starts_with("http://") || word.starts_with("https://");
            if is_address && url.is_none() {
                url = Some(word.to_string());
            } else {
                words.push(word);
            }
        }

        Some(Prop {
            kind,
            name,
            slug: id,
            remark: words.join(" "),
            url,
            line: number,
        })
    }

    /// Description: Reads a clue line, which is the word Clue, a name in bold and a remark.
    /// Inputs:
    /// - `body`: the item's text after the list marker.
    /// - `number`: the line number.
    /// Outputs: the clue, or `None` when the item is not a clue line.
    /// Constraints: an item that starts with the word Clue and has no usable bold name straight
    /// after it is left to be an ordinary line, with a warning. A story written before clue lines
    /// existed may hold such an item, and it must stay valid.
    fn read_clue(&mut self, body: &str, number: usize) -> Option<Clue> {
        if !starts_with_word(body, "clue") {
            return None;
        }
        let rest = body["clue".len()..].trim_start();
        let named = bold(rest)
            .filter(|_| rest.starts_with("**"))
            .map(|(name, end)| (slug(&name), name, end))
            .filter(|(id, _, _)| !id.is_empty());
        let Some((id, name, end)) = named else {
            self.warning(
                number,
                "This line was not read as a clue. A clue needs its name in bold, like: Clue **The Torn Ticket**",
            );
            return None;
        };
        Some(Clue {
            name,
            slug: id,
            remark: rest[end..].trim().to_string(),
            line: number,
        })
    }

    /// Description: Keeps a line as Keeper notes and remembers any node links in it.
    /// Inputs:
    /// - `line`: the line as written.
    /// - `number`: the line number.
    /// Outputs: none.
    fn add_note(&mut self, line: &str, number: usize) {
        for link in node_links(line) {
            self.links.push((link.target, number));
        }
        let node = self.node();
        if !node.keeper_notes.is_empty() {
            node.keeper_notes.push('\n');
        }
        node.keeper_notes.push_str(line);
    }

    /// Description: Keeps a line as a stage's notes and remembers any node links in it.
    /// Inputs:
    /// - `line`: the line as written.
    /// - `number`: the line number.
    /// Outputs: none.
    fn add_stage_note(&mut self, line: &str, number: usize) {
        for link in node_links(line) {
            self.links.push((link.target, number));
        }
        let stage = self.stage();
        if !stage.notes.is_empty() {
            stage.notes.push('\n');
        }
        stage.notes.push_str(line);
    }

    /// Description: Gives the node that lines are being added to.
    /// Inputs: none.
    /// Outputs: the last node in the graph.
    /// Constraints: call only while `in_node` is true, which means a node exists.
    fn node(&mut self) -> &mut Node {
        self.graph
            .nodes
            .last_mut()
            .expect("in_node is true only after a node was pushed")
    }

    /// Description: Gives the stage that lines are being added to.
    /// Inputs: none.
    /// Outputs: the last stage in the graph.
    /// Constraints: call only while `in_stage_head` is true, which means a stage exists.
    fn stage(&mut self) -> &mut Stage {
        self.graph
            .stages
            .last_mut()
            .expect("in_stage_head is true only after a stage was pushed")
    }

    /// Description: Records an error.
    /// Inputs:
    /// - `line`: the line number, or 0 for the whole file.
    /// - `message`: what is wrong.
    /// Outputs: none.
    fn error(&mut self, line: usize, message: &str) {
        self.graph.diagnostics.push(Diagnostic {
            severity: Severity::Error,
            line,
            message: message.to_string(),
        });
    }

    /// Description: Records a warning.
    /// Inputs:
    /// - `line`: the line number.
    /// - `message`: what the Keeper should look at.
    /// Outputs: none.
    fn warning(&mut self, line: usize, message: &str) {
        self.graph.diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            line,
            message: message.to_string(),
        });
    }
}

/// Description: A link to a node found in a piece of text.
/// Fields:
/// - `label`: the link text.
/// - `target`: the node id, without the leading `#`.
/// - `end`: the byte position just after the link.
struct NodeLink {
    label: String,
    target: String,
    end: usize,
}

/// Description: Finds every Markdown link whose target starts with `#`.
/// Inputs:
/// - `text`: the text to search.
/// Outputs: the links in the order they appear.
fn node_links(text: &str) -> Vec<NodeLink> {
    let mut found = Vec::new();
    let mut from = 0;

    while let Some(open) = text[from..].find('[') {
        let open = from + open;
        let Some(close) = text[open..].find("](") else {
            break;
        };
        let close = open + close;
        let target_start = close + 2;
        let Some(paren) = text[target_start..].find(')') else {
            break;
        };
        let target_end = target_start + paren;
        let label = &text[open + 1..close];
        let target = &text[target_start..target_end];

        let is_node_link = !label.contains('[')
            && target.starts_with('#')
            && !target.contains(char::is_whitespace);
        if is_node_link {
            found.push(NodeLink {
                label: label.to_string(),
                target: target[1..].to_string(),
                end: target_end + 1,
            });
            from = target_end + 1;
        } else {
            from = open + 1;
        }
    }

    found
}

/// Description: Takes the time cost from the start of the text after an action's link.
/// Inputs:
/// - `after`: the trimmed text after the link.
/// Outputs: the cost in minutes and the rest of the text. The cost is `None`, and the text is
/// whole, when it does not start with a length of time in round brackets.
fn time_cost(after: &str) -> (Option<u32>, &str) {
    let inside = after.strip_prefix('(').and_then(|rest| rest.split_once(')'));
    match inside.and_then(|(span, rest)| Some((parse_span(span)?, rest))) {
        Some((minutes, rest)) => (Some(minutes), rest.trim()),
        None => (None, after),
    }
}

/// Description: Tells whether bold text was probably meant as a time.
/// Inputs:
/// - `text`: bold text that `parse_when` did not read.
/// Outputs: true for text such as `25:00`, `6pm` or `day two, 18:00`.
fn looks_like_time(text: &str) -> bool {
    let text = text.to_lowercase();
    let has_colon = text
        .as_bytes()
        .windows(3)
        .any(|w| w[0].is_ascii_digit() && w[1] == b':' && w[2].is_ascii_digit());
    let half_day = text.starts_with(|c: char| c.is_ascii_digit())
        && ["am", "pm", "a.m.", "p.m."].iter().any(|end| text.ends_with(end));
    has_colon || half_day
}

/// Description: Finds the first bold span in a piece of text.
/// Inputs:
/// - `text`: the text to search.
/// Outputs: the bold text and the byte position just after its closing marker, or `None`.
fn bold(text: &str) -> Option<(String, usize)> {
    let open = text.find("**")?;
    let inner_start = open + 2;
    let close = text[inner_start..].find("**")?;
    let inner = text[inner_start..inner_start + close].trim();
    if inner.is_empty() {
        return None;
    }
    Some((inner.to_string(), inner_start + close + 2))
}

/// Description: Tells which prop kind a list item names with its first word.
/// Inputs:
/// - `body`: the item's text after the list marker.
/// Outputs: the kind, or `None` when the first word is not one of the prop words.
fn prop_kind(body: &str) -> Option<PropKind> {
    let words = [
        ("character", PropKind::Character),
        ("location", PropKind::Location),
        ("item", PropKind::Item),
        ("music", PropKind::Music),
        ("ambience", PropKind::Ambience),
        ("sound", PropKind::Sound),
        ("sfx", PropKind::Sound),
    ];
    words
        .iter()
        .find(|(word, _)| starts_with_word(body, word))
        .map(|(_, kind)| *kind)
}

/// Description: Recognises a sense line, which is a sense word, a colon and a description.
/// Inputs:
/// - `body`: the item's text after the list marker.
/// Outputs: the sense and the trimmed text after the colon, or `None` when the item does not
/// start with a sense word and a colon. The text is empty when nothing follows the colon.
fn sense_line(body: &str) -> Option<(Sense, &str)> {
    SENSE_WORDS.iter().find_map(|(word, sense)| {
        if !starts_with_word(body, word) {
            return None;
        }
        let text = body[word.len()..].strip_prefix(':')?;
        Some((*sense, text.trim()))
    })
}

/// Description: Tests whether text starts with a whole word, without regard to case.
/// Inputs:
/// - `text`: the text to test.
/// - `word`: the word, in lower case.
/// Outputs: true when the text starts with the word and the next character is not a letter
/// or a digit.
fn starts_with_word(text: &str, word: &str) -> bool {
    let Some(head) = text.get(..word.len()) else {
        return false;
    };
    if !head.eq_ignore_ascii_case(word) {
        return false;
    }
    !text[word.len()..]
        .chars()
        .next()
        .map(|c| c.is_alphanumeric() || c == '_')
        .unwrap_or(false)
}

/// Description: Recognises an indented result line of a roll.
/// Inputs:
/// - `line`: the whole line.
/// Outputs: the text after the list marker when the line is indented by two or more spaces
/// and holds a list item, or `None`.
fn result_line_body(line: &str) -> Option<&str> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() < 2 {
        return None;
    }
    trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
}

/// Description: Checks one Sanity amount.
/// Inputs:
/// - `text`: a whole number, or a dice expression such as `1D4` or `2D6+1`.
/// Outputs: true when the amount is well formed and any dice have at least one die and one
/// side.
fn amount_ok(text: &str) -> bool {
    let is_number = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit());
    if is_number(text) {
        return true;
    }

    let (dice, bonus) = match text.find(['+', '-']) {
        Some(at) => (&text[..at], Some(&text[at + 1..])),
        None => (text, None),
    };
    if let Some(bonus) = bonus {
        if !is_number(bonus) {
            return false;
        }
    }

    let Some(d) = dice.find(['d', 'D']) else {
        return false;
    };
    let (count, size) = (&dice[..d], &dice[d + 1..]);
    if !is_number(count) || !is_number(size) {
        return false;
    }
    let at_least_one = |t: &str| t.parse::<u32>().map(|n| n >= 1).unwrap_or(false);
    at_least_one(count) && at_least_one(size)
}

/// Description: Removes closing `#` characters and surrounding spaces from a heading.
/// Inputs:
/// - `heading`: the text after the heading marker.
/// Outputs: the trimmed heading text.
fn strip_closing_hashes(heading: &str) -> &str {
    heading.trim().trim_end_matches('#').trim()
}

/// Description: Lists where each node leads, through its exits and its linked roll results.
/// Inputs:
/// - `graph`: the graph after every line has been read.
/// Outputs: for each node id, the ids it leads to.
fn edges_of(graph: &Graph) -> BTreeMap<String, Vec<String>> {
    let mut edges: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for node in &graph.nodes {
        let out = edges.entry(node.id.clone()).or_default();
        for exit in &node.exits {
            out.push(exit.target.clone());
        }
        for roll in &node.rolls {
            for result in &roll.results {
                if let Some(target) = &result.target {
                    out.push(target.clone());
                }
            }
        }
    }
    edges
}

/// Description: Finds every node that can be reached from the first node or from a timed event.
/// Inputs:
/// - `graph`: the graph after every line has been read.
/// - `edges`: where each node leads.
/// Outputs: the ids of the reachable nodes, including the first node and every timed event's node.
fn reachable(graph: &Graph, edges: &BTreeMap<String, Vec<String>>) -> BTreeSet<String> {
    let mut reached = BTreeSet::new();
    let mut stack: Vec<String> = graph.nodes.first().map(|n| n.id.clone()).into_iter().collect();
    stack.extend(graph.timed_events.iter().map(|event| event.target.clone()));

    while let Some(current) = stack.pop() {
        let Some(out) = edges.get(&current) else {
            continue;
        };
        if reached.insert(current) {
            stack.extend(out.iter().cloned());
        }
    }

    reached
}

/// Description: Makes the name a node has inside the diagram.
/// Inputs:
/// - `id`: the node id.
/// Outputs: the id with a prefix and with hyphens turned into underscores.
fn diagram_id(id: &str) -> String {
    format!("n_{}", id.replace('-', "_"))
}

/// Description: Makes text safe inside a quoted Mermaid label.
/// Inputs:
/// - `text`: the label text.
/// Outputs: the text with each double quote written as Mermaid's entity for it.
fn quoted(text: &str) -> String {
    text.replace('"', "#quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("../content/example_story.md");

    /// Description: Collects the messages of every error in a graph.
    /// Inputs:
    /// - `graph`: a compiled graph.
    /// Outputs: the error messages in line order.
    fn errors(graph: &Graph) -> Vec<&str> {
        graph
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .map(|d| d.message.as_str())
            .collect()
    }

    #[test]
    fn the_example_story_compiles_clean() {
        let graph = compile(EXAMPLE);
        assert_eq!(graph.diagnostics, Vec::new());
        assert_eq!(graph.title, "The Night Shift at Harrow Self-Storage");
        assert_eq!(graph.start_node_id.as_deref(), Some("the-call"));
        assert_eq!(graph.nodes.len(), 9);
        let endings: Vec<&str> = graph
            .nodes
            .iter()
            .filter(|n| n.is_ending)
            .map(|n| n.id.as_str())
            .collect();
        assert_eq!(endings, ["the-ledger", "the-tenant-returns", "caught-on-camera"]);
    }

    #[test]
    fn the_second_example_story_compiles_with_its_one_known_warning() {
        let graph = compile(include_str!("../content/example_story_carrow_rock.md"));
        assert_eq!(errors(&graph), Vec::<&str>::new());
        let warnings: Vec<&str> = graph.diagnostics.iter().map(|d| d.message.as_str()).collect();
        assert_eq!(warnings, ["The node high-water cannot be reached from the start."]);
        assert_eq!(graph.nodes.len(), 9);
        assert_eq!(graph.node("the-cottage").map(|n| n.read_aloud.len()), Some(2));
        assert_eq!(graph.all_props().len(), 16);
    }

    #[test]
    fn a_file_with_windows_line_endings_compiles_the_same() {
        let unix = EXAMPLE.replace("\r\n", "\n");
        let windows = unix.replace('\n', "\r\n");
        assert_eq!(compile(&windows), compile(&unix));
    }

    #[test]
    fn the_example_story_draws_the_diagram_in_the_spec() {
        let diagram = mermaid(&compile(EXAMPLE));
        let expected = "\
flowchart TD
    n_the_call([\"The Call\"])
    n_the_front_gate[\"The Front Gate\"]
    n_the_night_guard[\"The Night Guard\"]
    n_the_night_guard_r1{\"Persuade\"}
    n_the_back_fence[\"The Back Fence\"]
    n_the_back_fence_r1{\"Climb\"}
    n_row_c[\"Row C\"]
    n_unit_14[\"Unit 14<br>Sanity 1/1D4\"]
    n_the_ledger([\"The Ledger\"])
    n_the_tenant_returns([\"The Tenant Returns\"])
    n_caught_on_camera([\"Caught on Camera\"])

    n_the_call -->|\"Drive out to the yard\"| n_the_front_gate
    n_the_front_gate -->|\"Speak to the night guard\"| n_the_night_guard
    n_the_front_gate -->|\"Go round to the back fence\"| n_the_back_fence
    n_the_night_guard --> n_the_night_guard_r1
    n_the_night_guard_r1 -->|\"pass\"| n_row_c
    n_the_night_guard_r1 -->|\"fail\"| n_the_back_fence
    n_the_back_fence --> n_the_back_fence_r1
    n_the_back_fence_r1 -->|\"pass\"| n_row_c
    n_the_back_fence_r1 -->|\"fail\"| n_caught_on_camera
    n_row_c -->|\"Open unit 14\"| n_unit_14
    n_unit_14 -->|\"Take the ledger and leave\"| n_the_ledger
    n_unit_14 -->|\"Wait for the tenant\"| n_the_tenant_returns";
        assert_eq!(diagram, expected);
    }

    #[test]
    fn the_example_story_names_its_props() {
        let graph = compile(EXAMPLE);
        let props = graph.all_props();
        let count = |kind: PropKind| props.iter().filter(|(_, p)| p.kind == kind).count();
        assert!(count(PropKind::Character) >= 2);
        assert!(count(PropKind::Location) >= 2);
        assert!(count(PropKind::Item) >= 1);
        assert!(count(PropKind::Music) >= 1);
        assert!(count(PropKind::Sound) >= 1);
    }

    const STAGED: &str = "\
# The Mill

## Arrival

- [Go in](#the-floor)

# Stage 1: The Mill Floor

Cold and wide. The looms have not run for a year.

- Sight: Grey light through a broken roof.
- Hear: Water dripping somewhere below.
- Smell: Machine oil and wet wool.
- Taste:
- Item **Shuttle** A wooden shuttle with a name cut in it.

## The Floor

- Touch nothing until the lamp is lit.
- Feel: Grit under every step.
- [Go down](#the-cellar)

## The Office

# Stage 2: Under the Mill

- Touch: The walls sweat.
- Sound **Drip**

## The Cellar
";

    #[test]
    fn the_example_story_has_three_stages_with_every_sense_written() {
        let graph = compile(EXAMPLE);
        assert_eq!(graph.stages.len(), 3);
        for stage in &graph.stages {
            assert_eq!(stage.missing_senses(), Vec::new(), "{}", stage.title);
            assert!(!stage.node_ids.is_empty(), "{}", stage.title);
        }
        assert_eq!(graph.node("the-call").and_then(|n| n.stage_id.as_deref()), None);
    }

    #[test]
    fn each_node_belongs_to_the_stage_above_it() {
        let graph = compile(STAGED);
        assert!(!graph.has_errors(), "{:?}", graph.diagnostics);
        let stage_of = |id: &str| graph.node(id).and_then(|n| n.stage_id.clone());
        assert_eq!(stage_of("arrival"), None);
        assert_eq!(stage_of("the-floor").as_deref(), Some("stage-1-the-mill-floor"));
        assert_eq!(stage_of("the-office").as_deref(), Some("stage-1-the-mill-floor"));
        assert_eq!(stage_of("the-cellar").as_deref(), Some("stage-2-under-the-mill"));
        assert_eq!(graph.stages[0].node_ids, ["the-floor", "the-office"]);
        assert_eq!(graph.stages[1].title, "Stage 2: Under the Mill");
        assert_eq!(graph.title, "The Mill");
    }

    #[test]
    fn a_stage_keeps_its_own_notes_senses_and_props() {
        let graph = compile(STAGED);
        let first = &graph.stages[0];
        assert_eq!(first.notes, "Cold and wide. The looms have not run for a year.");
        let senses: Vec<(Sense, &str)> = first.senses.iter().map(|s| (s.sense, s.text.as_str())).collect();
        assert_eq!(
            senses,
            [
                (Sense::Sight, "Grey light through a broken roof."),
                (Sense::Hearing, "Water dripping somewhere below."),
                (Sense::Smell, "Machine oil and wet wool."),
            ]
        );
        assert_eq!(first.missing_senses(), [Sense::Touch, Sense::Taste]);
        assert_eq!(first.props[0].name, "Shuttle");

        let second = graph.stage("stage-2-under-the-mill").expect("the second stage");
        assert_eq!(second.senses.len(), 1);
        assert_eq!(second.senses[0].sense, Sense::Touch);
        assert_eq!(second.props[0].kind, PropKind::Sound);
        assert_eq!(second.props[0].name, "Drip");
    }

    #[test]
    fn a_node_can_add_a_sense_of_its_own() {
        let graph = compile(STAGED);
        let floor = graph.node("the-floor").expect("the floor");
        assert_eq!(floor.senses.len(), 1);
        assert_eq!(floor.senses[0].sense, Sense::Touch);
        assert_eq!(floor.senses[0].text, "Grit under every step.");
        assert_eq!(floor.keeper_notes, "- Touch nothing until the lamp is lit.");
    }

    #[test]
    fn a_stage_prop_is_listed_for_every_node_under_the_stage() {
        let graph = compile(STAGED);
        let props = graph.all_props();
        let nodes_of = |name: &str| -> Vec<Option<&str>> {
            props.iter().filter(|(_, p)| p.name == name).map(|(node, _)| *node).collect()
        };
        assert_eq!(nodes_of("Shuttle"), [Some("the-floor"), Some("the-office")]);
        assert_eq!(nodes_of("Drip"), [Some("the-cellar")]);
    }

    #[test]
    fn stage_problems_are_reported() {
        let empty = compile("# T\n\n# Stage 1\n\n- Smell: Dust.\n\n# Stage 2\n\n## A\n");
        assert!(!empty.has_errors());
        assert_eq!(empty.diagnostics[0].message, "The stage Stage 1 has no nodes under it.");

        let twice = compile("# T\n\n# Stage 1\n\n## A\n\n# Stage 1\n\n## B\n");
        assert_eq!(errors(&twice), ["Two stages have the id stage-1."]);

        let second_title = compile("# T\n\n# Another Story\n\n## A\n");
        assert_eq!(errors(&second_title).len(), 1);
    }

    #[test]
    fn a_bare_quote_line_starts_a_new_paragraph_in_the_same_block() {
        let graph = compile("# T\n\n## A\n\n> One\n> two.\n>\n> Three.\n\n> Four.\n");
        assert_eq!(graph.nodes[0].read_aloud, ["One two.\n\nThree.", "Four."]);
    }

    #[test]
    fn a_story_without_stages_has_none() {
        let graph = compile("# T\n\n## A\n\n- Smell: Salt.\n");
        assert_eq!(graph.stages, Vec::new());
        assert_eq!(graph.nodes[0].stage_id, None);
        assert_eq!(graph.nodes[0].senses[0].text, "Salt.");
    }

    #[test]
    fn a_prop_line_keeps_its_name_remark_and_address() {
        let graph = compile("# T\n\n## A\n\n- Music **Low Drone** https://example.org/x for the yard\n");
        let prop = &graph.nodes[0].props[0];
        assert_eq!(prop.kind, PropKind::Music);
        assert_eq!(prop.name, "Low Drone");
        assert_eq!(prop.slug, "low-drone");
        assert_eq!(prop.url.as_deref(), Some("https://example.org/x"));
        assert_eq!(prop.remark, "for the yard");
    }

    #[test]
    fn an_ambience_line_is_a_prop_of_its_own_kind() {
        let graph = compile(
            "# T\n\n## A\n\n- Ambience **Harbour Rain** steady https://example.org/rain under the talk\n- Music **Harbour Rain**\n- Ambience is thin here.\n",
        );
        assert_eq!(errors(&graph).len(), 1);
        let props = &graph.nodes[0].props;
        assert_eq!(props.len(), 2);
        assert_eq!(props[0].kind, PropKind::Ambience);
        assert_eq!(props[0].name, "Harbour Rain");
        assert_eq!(props[0].slug, "harbour-rain");
        assert_eq!(props[0].url.as_deref(), Some("https://example.org/rain"));
        assert_eq!(props[0].remark, "steady under the talk");
        assert_eq!(props[1].kind, PropKind::Music);
        assert_eq!(serde_json::to_value(props[0].kind).expect("a kind"), "ambience");
    }

    const SCENES: &str = "\
# The Quay

- Music **Whole Story Theme**

## Before

# Stage 1: The Quay

- Music **Slow Tide**
- Ambience **Gulls**
- Location **The Quay**

## The Steps

## The Boathouse

- Sound **Oar Knock**
- Ambience **Dripping**
- Ambience **Creaking**
- Location **The Boathouse**

# Stage 2: The Lane

- Location **The Lane**

## The Gate
";

    /// Description: Names the three choices of a node's scene.
    /// Inputs:
    /// - `graph`: a compiled graph.
    /// - `node_id`: the node's id.
    /// Outputs: the names of the music, the ambience and the location.
    fn scene_names<'a>(graph: &'a Graph, node_id: &str) -> [Option<&'a str>; 3] {
        let scene = graph.scene(node_id);
        [scene.music, scene.ambience, scene.location].map(|prop| prop.map(|p| p.name.as_str()))
    }

    #[test]
    fn a_scene_takes_the_nodes_own_lines_before_its_stages() {
        let graph = compile(SCENES);
        assert!(!graph.has_errors(), "{:?}", graph.diagnostics);
        assert_eq!(scene_names(&graph, "the-steps"), [Some("Slow Tide"), Some("Gulls"), Some("The Quay")]);
        assert_eq!(
            scene_names(&graph, "the-boathouse"),
            [Some("Slow Tide"), Some("Dripping"), Some("The Boathouse")]
        );
    }

    #[test]
    fn a_scene_leaves_out_what_neither_the_node_nor_its_stage_names() {
        let graph = compile(SCENES);
        assert_eq!(scene_names(&graph, "the-gate"), [None, None, Some("The Lane")]);
        assert_eq!(scene_names(&graph, "before"), [None, None, None]);
        assert_eq!(graph.scene("nowhere"), Scene::default());
    }

    #[test]
    fn a_prop_line_without_a_bold_name_is_an_error() {
        let graph = compile("# T\n\n## A\n\n- Character Mr. Okafor\n");
        assert_eq!(errors(&graph).len(), 1);
    }

    #[test]
    fn a_clue_line_keeps_its_name_and_remark_wherever_it_sits() {
        let graph = compile(
            "# T\n\n- Clue **The Empty Berth** Nobody says whose.\n\n# Stage 1: The Pier\n\n- Clue **Wet Rope**\n\n## A\n\n- Clue **The Torn Ticket** Dated *tomorrow*.\n- [Go on](#b)\n\n## B\n",
        );
        assert_eq!(graph.diagnostics, Vec::new());
        assert_eq!(graph.clues[0].name, "The Empty Berth");
        assert_eq!(graph.stages[0].clues[0].remark, "");
        let clue = &graph.nodes[0].clues[0];
        assert_eq!((clue.slug.as_str(), clue.line), ("the-torn-ticket", 11));
        assert_eq!(clue.remark, "Dated *tomorrow*.");
        assert_eq!(graph.nodes[0].exits.len(), 1);
        assert_eq!(graph.nodes[0].keeper_notes, "");
        assert_eq!(graph.synopsis, "");
        assert!(!mermaid(&graph).contains("Ticket"));
    }

    #[test]
    fn a_clue_named_in_two_places_is_one_clue() {
        let graph = compile(
            "# T\n\n# Stage 1: S\n\n- Clue **Salt**\n\n## A\n\n- Clue **Ash**\n- Clue **Salt** On the sill.\n- [Go](#b)\n\n## B\n\n- Clue **Salt** Again.\n",
        );
        let places = graph.clue_places();
        assert_eq!(places.len(), 2);
        assert_eq!((places[0].name.as_str(), places[0].remark.as_str()), ("Salt", "On the sill."));
        assert_eq!(places[0].node_ids, ["a", "b"]);
        assert_eq!(places[0].stage_ids, ["stage-1-s"]);
        assert_eq!(places[1].node_ids, ["a"]);
    }

    #[test]
    fn a_clue_line_without_a_bold_name_stays_what_it_was() {
        let graph = compile(
            "# T\n\n## A\n\n- Clue: the **ticket** is torn\n- Clue **!**\n- Clues are few\n- Clue [Go on](#b)\n\n## B\n",
        );
        assert!(!graph.has_errors());
        assert_eq!(graph.diagnostics.len(), 3);
        assert_eq!(graph.nodes[0].clues, Vec::new());
        assert_eq!(graph.nodes[0].exits.len(), 1);
        assert_eq!(graph.nodes[0].keeper_notes.lines().count(), 3);
    }

    #[test]
    fn a_fenced_block_is_skipped() {
        let graph = compile("# T\n\n## A\n\n```\n## Not A Node\n- [x](#nowhere)\n```\n");
        assert_eq!(graph.nodes.len(), 1);
        assert!(!graph.has_errors());
    }

    #[test]
    fn windows_line_endings_are_accepted() {
        let graph = compile("# T\r\n\r\n## A\r\n\r\n- [Go](#b)\r\n\r\n## B\r\n");
        assert!(!graph.has_errors());
        assert_eq!(graph.nodes[0].exits[0].target, "b");
        assert_eq!(graph.nodes[1].title, "B");
    }

    #[test]
    fn a_link_to_a_missing_node_is_an_error_with_its_line() {
        let graph = compile("# T\n\n## A\n\n- [Go](#nowhere)\n");
        assert!(graph.has_errors());
        assert_eq!(graph.diagnostics[0].line, 5);
    }

    #[test]
    fn two_nodes_with_one_id_are_an_error() {
        let graph = compile("# T\n\n## A\n\n## a\n");
        assert_eq!(errors(&graph).len(), 1);
    }

    #[test]
    fn a_roll_needs_result_lines_and_a_known_difficulty() {
        let no_results = compile("# T\n\n## A\n\n- Roll **Climb**\n");
        assert_eq!(errors(&no_results).len(), 1);
        let bad_difficulty = compile("# T\n\n## A\n\n- Roll **Climb** (easy)\n  - pass: fine\n");
        assert!(bad_difficulty.has_errors());
    }

    #[test]
    fn a_roll_result_without_a_link_stays_in_the_node() {
        let graph = compile("# T\n\n## A\n\n- Roll **Spot Hidden** (hard)\n  - pass: Scratches.\n");
        let roll = &graph.nodes[0].rolls[0];
        assert_eq!(roll.difficulty, "hard");
        assert_eq!(roll.results[0].target, None);
        assert!(graph.nodes[0].is_ending);
        assert_eq!(graph.diagnostics, Vec::new());
    }

    #[test]
    fn an_unreachable_node_and_a_one_sided_roll_are_warnings() {
        let source = "# T\n\n## A\n\n- Roll **Climb**\n  - pass: [Up](#b)\n\n## B\n\n## C\n";
        let graph = compile(source);
        assert!(!graph.has_errors());
        assert_eq!(graph.diagnostics.len(), 2);
    }

    #[test]
    fn a_timed_event_is_read_from_the_story_a_stage_and_a_node() {
        let source = "# T\n\n- At **18:00** [The tide comes in](#c) From anywhere.\n\n## A\n\n\
                      - at **Day 2, 6:30** [The boat returns](#b)\n\n# Stage 1\n\n\
                      - At **23:15** [The lamp goes out](#c)\n\n## B\n\n## C\n";
        let graph = compile(source);
        assert_eq!(graph.diagnostics, Vec::new());
        let found: Vec<(&str, u32, u32, &str)> = graph
            .timed_events
            .iter()
            .map(|e| (e.key.as_str(), e.day, e.minute, e.label.as_str()))
            .collect();
        assert_eq!(
            found,
            [
                ("1/18:00/c", 1, 1080, "The tide comes in"),
                ("2/06:30/b", 2, 390, "The boat returns"),
                ("1/23:15/c", 1, 1395, "The lamp goes out"),
            ]
        );
        assert_eq!(graph.timed_events[0].remark, "From anywhere.");
        assert!(graph.nodes[0].exits.is_empty());
        assert!(graph.nodes[0].is_ending);
    }

    #[test]
    fn what_a_timed_node_leads_to_can_be_reached_too() {
        let graph = compile("# T\n\n- At **18:00** [Flood](#b)\n\n## A\n\n## B\n\n- [On](#c)\n\n## C\n\n## D\n");
        let messages: Vec<&str> = graph.diagnostics.iter().map(|d| d.message.as_str()).collect();
        assert_eq!(messages, ["The node d cannot be reached from the start."]);
    }

    #[test]
    fn a_timed_event_to_a_missing_node_is_an_error() {
        let graph = compile("# T\n\n- At **18:00** [Flood](#nowhere)\n\n## A\n");
        assert_eq!(errors(&graph).len(), 1);
        assert_eq!(graph.diagnostics[0].line, 3);
    }

    #[test]
    fn lines_that_only_resemble_a_timed_event_keep_their_old_meaning() {
        let source = "# T\n\n## A\n\n- At night the guard sleeps.\n- At **the gate** [knock](#b)\n\
                      - At last [leave](#b)\n- At **6pm** [wait](#b)\n- At **18:00** the tide turns.\n\n## B\n";
        let graph = compile(source);
        assert!(!graph.has_errors());
        assert_eq!(graph.timed_events, Vec::new());
        assert_eq!(graph.nodes[0].exits.len(), 3);
        assert_eq!(graph.nodes[0].keeper_notes, "- At night the guard sleeps.\n- At **18:00** the tide turns.");
        let lines: Vec<usize> = graph.diagnostics.iter().map(|d| d.line).collect();
        assert_eq!(lines, [8, 9]);
    }

    #[test]
    fn the_same_timed_event_twice_is_kept_once() {
        let line = "- At **18:00** [Flood](#a)\n";
        let graph = compile(&format!("# T\n\n{line}{line}\n## A\n"));
        assert_eq!(graph.timed_events.len(), 1);
        assert_eq!(graph.diagnostics.len(), 1);
    }

    #[test]
    fn an_action_can_cost_time() {
        let source = "# T\n\n## A\n\n- [Climb](#b) (30 min) It is steep.\n- [Walk](#b) (1 h 30 min)\n\
                      - [Run](#b) (only if chased)\n- [Wait](#b)\n\n## B\n";
        let graph = compile(source);
        assert_eq!(graph.diagnostics, Vec::new());
        let found: Vec<(Option<u32>, &str)> = graph.nodes[0]
            .exits
            .iter()
            .map(|e| (e.cost_minutes, e.remark.as_str()))
            .collect();
        assert_eq!(found, [(Some(30), "It is steep."), (Some(90), ""), (None, "(only if chased)"), (None, "")]);
    }

    #[test]
    fn sanity_amounts_are_checked() {
        assert!(amount_ok("0"));
        assert!(amount_ok("1D4"));
        assert!(amount_ok("2d6+1"));
        assert!(!amount_ok("D4"));
        assert!(!amount_ok("0D4"));
        assert!(!amount_ok("1D4+"));
        let graph = compile("# T\n\n## A\n\n- Sanity 1\n");
        assert!(graph.has_errors());
    }

    #[test]
    fn slugs_follow_the_heading_rule() {
        assert_eq!(slug("The Night Guard"), "the-night-guard");
        assert_eq!(slug("Unit 14 ##"), "unit-14");
        assert_eq!(slug("Mr. Okafor"), "mr-okafor");
        assert_eq!(slug("!!!"), "");
    }
}
