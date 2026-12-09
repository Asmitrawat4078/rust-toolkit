// Recover useful user-authored content as inert, bounded Markdown text.
use crate::{compact, linked, md};
use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};
use std::fmt::Write as _;

pub struct Section {
    pub heading: String,
    pub prose: Vec<String>,
    pub commands: Vec<String>,
}

pub struct Doc {
    pub purpose: Option<String>,
    pub title: Option<String>,
    pub headings: Vec<String>,
    pub excerpts: Vec<Section>,
}

fn kind(s: &str) -> u8 {
    let s = s.to_lowercase();
    let s = s.trim_start_matches(|c: char| !c.is_alphanumeric());
    let roots = [
        "quick start",
        "quickstart",
        "getting started",
        "setup",
        "project setup",
        "sample usage",
        "running",
        "getting up and running",
        "installation",
        "install",
        "requirements",
        "prerequisites",
        "usage",
        "how to use",
        "examples",
        "supported platforms",
        "compatibility",
        "project status",
        "status",
        "快速开始",
        "使用",
        "安装",
        "部署",
    ];
    if roots.iter().any(|v| s.starts_with(v)) {
        return 1;
    }
    if [
        "overview",
        "introduction",
        "about",
        "project overview",
        "项目简介",
        "简介",
    ]
    .iter()
    .any(|v| s.starts_with(v))
    {
        return 2;
    }
    if [
        "support",
        "license",
        "copyright",
        "live demo",
        "changelog",
        "release notes",
        "credits",
        "sponsors",
        "contributors",
        "contents",
    ]
    .iter()
    .any(|v| s.starts_with(v))
    {
        return 3;
    }
    0
}
fn credible(s: &str) -> bool {
    let l = s.to_lowercase();
    weight(s) >= 5
        && !l.contains("://")
        && ![
            "copyright",
            "made with",
            "per generated",
            "join ",
            "you can view",
            "see the ",
            "see our ",
            "for details",
            "why ",
            "click ",
            "available on ",
            "all rights reserved",
            "was created to solve that problem",
            "release notes",
        ]
        .iter()
        .any(|bad| {
            l.starts_with(bad) || l.contains(bad) && *bad == "was created to solve that problem"
        })
        && example_command(s).is_none()
}
fn weight(s: &str) -> usize {
    if s.chars().any(|x| ('\u{3400}'..='\u{9fff}').contains(&x)) {
        s.chars().count() / 3
    } else {
        s.split_whitespace().count()
    }
}

pub fn extract(s: &str, hint: &str) -> Doc {
    let mut title = None;
    let mut active = None;
    let mut purpose_candidates = Vec::new();
    let mut headings = Vec::new();
    let mut excerpts: Vec<Section> = Vec::new();
    let mut heading = None;
    let mut block = false;
    let mut code = String::new();
    let mut inherited = (0u8, 0u8);
    let mut hidden = 0usize;
    let mut list_depth = 0usize;
    let mut text = String::new();
    let mut current_kind = 0;
    let mut overflow = false;
    for event in Parser::new(s).take(6500) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                heading = Some(level);
                text.clear();
            }
            Event::End(TagEnd::Heading(level)) => {
                heading = None;
                if let Some(h) = compact(&text, 110) {
                    if title.is_none() && level == HeadingLevel::H1 {
                        title = Some(h.clone());
                    }
                    if headings.len() < 12 {
                        headings.push(h.clone());
                    }
                    let own = kind(&h);
                    let depth = level as u8;
                    current_kind = if own > 0 {
                        inherited = (own, depth);
                        own
                    } else if inherited.1 < depth {
                        inherited.0
                    } else {
                        inherited = (0, 0);
                        0
                    };
                    active = if current_kind == 1 && excerpts.len() < 8 {
                        excerpts.push(Section {
                            heading: h,
                            prose: vec![],
                            commands: vec![],
                        });
                        Some(excerpts.len() - 1)
                    } else {
                        None
                    };
                }
                text.clear();
                overflow = false;
            }
            Event::Start(Tag::CodeBlock(_)) => {
                block = true;
                text.clear();
                code.clear();
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(i) = active {
                    let commands = &mut excerpts[i].commands;
                    commands.extend(
                        code.lines()
                            .filter_map(example_command)
                            .take(5usize.saturating_sub(commands.len())),
                    );
                }
                block = false;
                text.clear();
                overflow = false;
            }
            Event::Start(Tag::List(_)) => list_depth += 1,
            Event::End(TagEnd::List(_)) => list_depth = list_depth.saturating_sub(1),
            Event::Start(Tag::Image { .. }) => hidden += 1,
            Event::End(TagEnd::Image) => hidden = hidden.saturating_sub(1),
            Event::Text(v) if block && code.len() < 4000 => {
                if v.len() < 4000 {
                    code.push_str(&v);
                }
            }
            Event::Text(v) | Event::Code(v) if !block && hidden == 0 && !overflow => {
                if text.len() + v.len() < 2500 {
                    text.push_str(&v);
                } else {
                    overflow = true;
                }
            }
            Event::SoftBreak | Event::HardBreak if !block && !overflow => text.push(' '),
            Event::End(TagEnd::Paragraph | TagEnd::Item) if heading.is_none() => {
                if let Some(i) = active {
                    if let Some(c) = example_command(&text) {
                        let v = &mut excerpts[i].commands;
                        if v.len() < 5 && !v.contains(&c) {
                            v.push(c);
                        }
                    }
                }
                if let Some(p) = compact(&text, 430).filter(|s| weight(s) >= 4) {
                    if let Some(i) = active {
                        let v = &mut excerpts[i].prose;
                        if v.len() < 3 {
                            v.push(p.clone());
                        }
                    }
                    if matches!(current_kind, 0 | 2)
                        && list_depth == 0
                        && purpose_candidates.len() < 35
                        && !overflow
                        && credible(&p)
                    {
                        purpose_candidates.push((p, current_kind == 2));
                    }
                }
                text.clear();
                overflow = false;
            }
            _ => {}
        }
    }

    let title = title.unwrap_or_default();
    let tokens = |s: &str| {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|t| t.len() >= 3)
            .take(2)
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    let name = tokens(&title);
    let alt = tokens(hint);
    let purpose = purpose_candidates
        .into_iter()
        .enumerate()
        .max_by_key(|(i, (p, overview))| {
            let p = p.to_lowercase();
            // An early linked project name still counts because the parser preserves its label.
            let primary = !name.is_empty() && name.iter().all(|q| p.contains(q));
            let secondary = !alt.is_empty() && alt.iter().all(|q| p.contains(q));
            (3 * i64::from(primary) + 2 * i64::from(secondary) + 4 * i64::from(*overview)) * 25
                - (*i as i64 * 11)
        })
        .map(|(_, x)| x.0)
        .or_else(|| {
            let t = title.to_lowercase();
            (credible(&title)
                && [" written in ", " for ", " built with "]
                    .iter()
                    .any(|v| t.contains(v)))
            .then_some(title.clone())
        });
    Doc {
        purpose,
        title: (!title.is_empty()).then_some(title),
        headings,
        excerpts,
    }
}

fn example_command(input: &str) -> Option<String> {
    let v = input.trim().strip_prefix("$ ").unwrap_or(input.trim());
    if v.len() > 180
        || v.contains("://")
        || !v
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b" ./_-:".contains(&c))
    {
        return None;
    }
    let mut t = v.split_whitespace();
    let a = t.next()?;
    let b = t.next()?;
    if !match a {
        "cargo" => matches!(b, "build" | "test" | "run" | "add"),
        "npm" | "pnpm" | "yarn" | "bun" => matches!(b, "ci" | "install" | "run" | "test" | "start"),
        "go" => matches!(b, "build" | "test" | "run" | "get"),
        "python" | "python3" => b == "-m" || b.ends_with(".py"),
        "pip" | "pip3" => b == "install" && t.next() == Some("-r"),
        "mvn" | "./mvnw" | "mvnw.cmd" | "./gradlew" => matches!(
            b,
            "test" | "package" | "build" | "verify" | "spring-boot:run"
        ),
        "cd" => !b.starts_with('/') && !b.starts_with(".."),
        _ => false,
    } {
        return None;
    }
    compact(v, 180)
}

pub fn imported(out: &mut String, source: &str, excerpts: &[Section]) {
    if excerpts.is_empty() {
        return;
    }
    let _=writeln!(out,"## Maintainer guidance\n\nSelected passages from {}. The source remains authoritative for exact commands, links, and prerequisites.\n",linked(source));
    for s in excerpts {
        let _ = writeln!(out, "### {}\n", md(&s.heading));
        for p in &s.prose {
            let _ = writeln!(out, "{}\n", md(p));
        }
        if !s.commands.is_empty() {
            out.push_str(
                "Command excerpts as documented (not an independently verified sequence):\n\n",
            );
            for c in &s.commands {
                let _ = writeln!(out, "- `{c}`");
            }
            out.push('\n');
        } else if s.prose.is_empty() {
            out.push_str("See the source for the full section.\n\n");
        }
    }
}
