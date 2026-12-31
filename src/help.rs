//! Discoverable help topics for models and commands.
//!
//! Each supported model/command owns a colocated `help.rs` that exports a
//! [`TopicHelp`]. This module is the central registry used by `splice models`.

/// Topic grouping for `splice models` listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopicKind {
    /// Device/model topics.
    Model,
    /// Independent/controlled source topics.
    Source,
    /// Simulation/CLI/directive command topics.
    Command,
}

impl TopicKind {
    /// Stable display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Model => "Models",
            Self::Source => "Sources",
            Self::Command => "Commands",
        }
    }

    /// Listing order: models, then sources, then commands.
    pub const fn order(self) -> u8 {
        match self {
            Self::Model => 0,
            Self::Source => 1,
            Self::Command => 2,
        }
    }
}

/// One discoverable help topic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopicHelp {
    /// Canonical topic name shown in listings.
    pub name: &'static str,
    /// Grouping.
    pub kind: TopicKind,
    /// One-line summary.
    pub summary: &'static str,
    /// Accepted aliases (case-insensitive), excluding canonical name.
    pub aliases: &'static [&'static str],
    /// Human-readable help body.
    pub details: &'static str,
}

impl TopicHelp {
    /// Whether `query` matches canonical name or an alias (case-insensitive).
    pub fn matches(&self, query: &str) -> bool {
        self.name.eq_ignore_ascii_case(query)
            || self
                .aliases
                .iter()
                .any(|alias| alias.eq_ignore_ascii_case(query))
    }
}

/// All registered topics (models, then sources, then commands).
pub const TOPICS: &[TopicHelp] = &[
    crate::models::resistor::help::TOPIC,
    crate::models::capacitor::help::TOPIC,
    crate::models::inductor::help::TOPIC,
    crate::models::coupled_inductors::help::TOPIC,
    crate::models::diode::help::TOPIC,
    crate::models::bjt::bjt0::help::TOPIC,
    crate::models::bjt::bjt1::help::TOPIC,
    crate::models::jfet::help::TOPIC,
    crate::models::mosfet::mos0::help::TOPIC,
    crate::models::switch::help::TOPIC,
    crate::models::gain::help::TOPIC,
    crate::models::integrator::help::TOPIC,
    crate::models::summer::help::TOPIC,
    crate::models::vsource::help::TOPIC,
    crate::models::isource::help::TOPIC,
    crate::models::vsource_pulse::help::TOPIC,
    crate::models::vsource_sine::help::TOPIC,
    crate::models::vsource_step::help::TOPIC,
    crate::models::isource_pulse::help::TOPIC,
    crate::models::isource_sine::help::TOPIC,
    crate::models::isource_step::help::TOPIC,
    crate::models::controlled_sources::help::TOPIC_VCVS,
    crate::models::controlled_sources::help::TOPIC_VCCS,
    crate::models::controlled_sources::help::TOPIC_CCCS,
    crate::models::controlled_sources::help::TOPIC_CCVS,
    crate::sim::help::TOPIC_OP,
    crate::sim::help::TOPIC_DC,
    crate::sim::help::TOPIC_AC,
    crate::sim::help::TOPIC_TRAN,
    crate::sim::help::TOPIC_OPTIONS,
    crate::sim::help::TOPIC_TEMP,
    crate::sim::help::TOPIC_STEP,
    crate::sim::help::TOPIC_NOISE,
    crate::frontends::help::TOPIC_MODEL,
    crate::frontends::help::TOPIC_SUBCKT,
    crate::frontends::help::TOPIC_INCLUDE,
    crate::frontends::help::TOPIC_END,
    crate::cli_help::TOPIC_SERVE,
    crate::cli_help::TOPIC_MCP,
    crate::cli_help::TOPIC_MODELS,
];

fn append_topic_line(out: &mut String, topic: &TopicHelp) {
    out.push_str("  - ");
    out.push_str(topic.name);
    out.push_str(" - ");
    out.push_str(topic.summary);
    out.push('\n');
}

fn append_kind_section(out: &mut String, kind: TopicKind) {
    out.push('\n');
    out.push_str(kind.label());
    out.push_str(":\n");
    TOPICS
        .iter()
        .filter(|topic| topic.kind == kind)
        .for_each(|topic| append_topic_line(out, topic));
}

/// Render the grouped topic list.
pub fn render_topic_list() -> String {
    let mut out = String::from("Supported topics (use `splice models <name>`):\n");
    [TopicKind::Model, TopicKind::Source, TopicKind::Command]
        .into_iter()
        .for_each(|kind| append_kind_section(&mut out, kind));
    out
}

/// Find a topic by canonical name or alias (case-insensitive).
pub fn find_topic(query: &str) -> Option<&'static TopicHelp> {
    TOPICS.iter().find(|topic| topic.matches(query))
}

/// Render help for a named topic, or an unknown-topic error.
pub fn render_topic(query: &str) -> Result<String, String> {
    find_topic(query).map_or_else(
        || {
            let mut out = String::from("Unknown topic: ");
            out.push_str(query);
            out.push_str("\n\n");
            out.push_str(&render_topic_list());
            Err(out)
        },
        |topic| {
            let mut out = String::new();
            out.push_str(topic.name);
            out.push_str(" - ");
            out.push_str(topic.summary);
            out.push_str("\n\n");
            out.push_str(topic.details);
            if !topic.details.ends_with('\n') {
                out.push('\n');
            }
            if !topic.aliases.is_empty() {
                out.push_str("\nAliases: ");
                out.push_str(&topic.aliases.join(", "));
                out.push('\n');
            }
            Ok(out)
        },
    )
}
