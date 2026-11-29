//! Descriptions in Markdown, parsed with markdown-rs into the blocks the views draw. The text of a
//! block is written again as the little Markdown of Slint's `StyledText`, every character escaped.

use markdown::mdast::Node;
use slint::StyledText;

use crate::{MarkdownBlock, MarkdownKind};

/// Blocks of a description
pub fn blocks(source: &str) -> Vec<MarkdownBlock> {
    parse(source).blocks
}

/// The description with its check box at the index ticked or unticked, `None` for no such box
pub fn check(source: &str, index: usize) -> Option<String> {
    let offset = *parse(source).checks.get(index)?;
    // Any mark other than a cross, such as a tab, is an empty box
    let mark = if matches!(&source[offset..=offset], "x" | "X") {
        " "
    } else {
        "x"
    };
    let mut source = source.to_string();
    source.replace_range(offset..=offset, mark);
    Some(source)
}

#[derive(Default)]
struct Parsed {
    blocks: Vec<MarkdownBlock>,
    // Byte offset of the mark of each check box, between its brackets
    checks: Vec<usize>,
}

fn parse(source: &str) -> Parsed {
    let root = markdown::to_mdast(source, &markdown::ParseOptions::gfm())
        .expect("Markdown without MDX always parses");
    let mut parsed = Parsed::default();
    parsed.flow(
        source,
        root.children().expect("the root has children"),
        0,
        false,
    );
    parsed
}

impl Parsed {
    fn flow(&mut self, source: &str, nodes: &[Node], depth: i32, quote: bool) {
        for node in nodes {
            let block = |kind, text: String| MarkdownBlock {
                kind,
                text: styled(&text),
                depth,
                quote,
                check: -1,
                ..Default::default()
            };
            match node {
                Node::Paragraph(paragraph) => self
                    .blocks
                    .push(block(MarkdownKind::Paragraph, inline(&paragraph.children))),
                // Headings are strong, a little larger the higher they are, and an empty one stays
                // empty, as `****` would be a rule
                Node::Heading(heading) => {
                    let text = inline(&heading.children);
                    let text = if text.is_empty() {
                        text
                    } else {
                        format!("**{text}**")
                    };
                    self.blocks.push(MarkdownBlock {
                        level: heading.depth as i32,
                        ..block(MarkdownKind::Heading, text)
                    })
                }
                Node::List(list) => {
                    for (index, item) in list.children.iter().enumerate() {
                        let Node::ListItem(item) = item else {
                            unreachable!("lists only hold items")
                        };
                        // The first paragraph is the text of the item, the rest is nested in it
                        let (text, rest) = match item.children.split_first() {
                            Some((Node::Paragraph(paragraph), rest)) => {
                                (inline(&paragraph.children), rest)
                            }
                            _ => (String::new(), &item.children[..]),
                        };
                        let mut item_block = block(MarkdownKind::Item, text);
                        match item.checked {
                            Some(checked) => {
                                let start = item
                                    .position
                                    .as_ref()
                                    .expect("items have a position")
                                    .start
                                    .offset;
                                let bracket = source[start..]
                                    .find('[')
                                    .expect("check boxes have a bracket");
                                item_block.check = self.checks.len() as i32;
                                item_block.checked = checked;
                                self.checks.push(start + bracket + 1);
                            }
                            None if list.ordered => {
                                item_block.marker =
                                    format!("{}.", list.start.unwrap_or(1) as usize + index).into();
                            }
                            None => item_block.marker = "•".into(),
                        }
                        self.blocks.push(item_block);
                        self.flow(source, rest, depth + 1, quote);
                    }
                }
                // Each line as inline code, in the font of code
                Node::Code(code) => self.blocks.push(block(
                    MarkdownKind::Paragraph,
                    code.value
                        .lines()
                        .map(code_span)
                        .collect::<Vec<_>>()
                        .join("\n"),
                )),
                Node::Blockquote(blockquote) => {
                    self.flow(source, &blockquote.children, depth, true)
                }
                Node::ThematicBreak(_) => {
                    self.blocks.push(block(MarkdownKind::Rule, String::new()))
                }
                // A row per line, its cells side by side
                Node::Table(table) => {
                    for row in &table.children {
                        let cells: Vec<String> = row
                            .children()
                            .expect("table rows have cells")
                            .iter()
                            .map(|cell| inline(cell.children().expect("table cells have children")))
                            .collect();
                        self.blocks
                            .push(block(MarkdownKind::Paragraph, cells.join("  ·  ")));
                    }
                }
                Node::Definition(_) => {}
                node => match node.children() {
                    Some(children) => self.flow(source, children, depth, quote),
                    None => self
                        .blocks
                        .push(block(MarkdownKind::Paragraph, escape(&node.to_string()))),
                },
            }
        }
    }
}

/// Inline nodes in the Markdown of `StyledText`
fn inline(nodes: &[Node]) -> String {
    nodes
        .iter()
        .map(|node| match node {
            Node::Text(text) => escape(&text.value),
            Node::Strong(strong) => format!("**{}**", inline(&strong.children)),
            Node::Emphasis(emphasis) => format!("*{}*", inline(&emphasis.children)),
            Node::Delete(delete) => format!("~~{}~~", inline(&delete.children)),
            Node::InlineCode(code) => code_span(&code.value),
            // Only links to the web and to email open, others are text
            Node::Link(link) if LINKS.iter().any(|scheme| link.url.starts_with(scheme)) => {
                format!("[{}](<{}>)", inline(&link.children), escape(&link.url))
            }
            Node::Image(image) => escape(&image.alt),
            Node::ImageReference(image) => escape(&image.alt),
            Node::Break(_) => "\n".to_string(),
            node => match node.children() {
                Some(children) => inline(children),
                None => escape(&node.to_string()),
            },
        })
        .collect()
}

/// Schemes of the links that open
const LINKS: [&str; 3] = ["https://", "http://", "mailto:"];

/// Slint's placeholder for interpolation, which it replaces even in escaped text
const PLACEHOLDER: char = '\u{e541}';

/// Every ASCII punctuation character escaped, so it stays text, without Slint's placeholder
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars().filter(|&character| character != PLACEHOLDER) {
        if character.is_ascii_punctuation() {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

/// Code between more backticks than it holds in a row, spaced off backticks at its ends
fn code_span(code: &str) -> String {
    if code.trim().is_empty() {
        return escape(code);
    }
    let longest = code
        .split(|character| character != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat(longest + 1);
    let space = if code.starts_with('`') || code.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{fence}{space}{code}{space}{fence}")
}

fn styled(markdown: &str) -> StyledText {
    StyledText::from_markdown(markdown).expect("escaped Markdown always parses")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_and_unticks_check_boxes() {
        let source = "Steps\n\n- [ ] one\n- [x] two\n  - [X] nested";
        assert_eq!(
            check(source, 0).unwrap(),
            "Steps\n\n- [x] one\n- [x] two\n  - [X] nested"
        );
        assert_eq!(
            check(source, 1).unwrap(),
            "Steps\n\n- [ ] one\n- [ ] two\n  - [X] nested"
        );
        assert_eq!(
            check(source, 2).unwrap(),
            "Steps\n\n- [ ] one\n- [x] two\n  - [ ] nested"
        );
        assert_eq!(check(source, 3), None);
    }

    #[test]
    fn nests_items() {
        let blocks = blocks("1. one\n2. two\n   - [ ] three\n\n> quoted");
        let shape: Vec<_> = blocks
            .iter()
            .map(|block| {
                (
                    block.kind,
                    block.depth,
                    block.marker.to_string(),
                    block.check,
                    block.quote,
                )
            })
            .collect();
        assert_eq!(
            shape,
            [
                (MarkdownKind::Item, 0, "1.".into(), -1, false),
                (MarkdownKind::Item, 0, "2.".into(), -1, false),
                (MarkdownKind::Item, 1, String::new(), 0, false),
                (MarkdownKind::Paragraph, 0, String::new(), -1, true),
            ]
        );
    }

    #[test]
    fn opens_only_web_and_email_links() {
        let text = |source| {
            let root = markdown::to_mdast(source, &markdown::ParseOptions::gfm()).unwrap();
            inline(root.children().unwrap()[0].children().unwrap())
        };
        assert_eq!(
            text("[a](https://a.b) [c](mailto:c@d.e)"),
            "[a](<https\\:\\/\\/a\\.b>) [c](<mailto\\:c\\@d\\.e>)"
        );
        assert_eq!(text("[a](file:///a) ![b](c.png)"), "a b");
    }

    #[test]
    fn keeps_punctuation_as_text() {
        for source in [
            "# <b>1.</b> *a* `b`` c` [d](https://e.f/(g)) ~~h~~",
            "- [ ] <font>\n\n---",
            "x  \ny",
            "#",
            "## ",
            "a \u{e541} b",
        ] {
            blocks(source);
        }
    }
}
