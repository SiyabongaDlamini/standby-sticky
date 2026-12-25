//! Smart auto-lists (1. -> 2. -> 3., dash/bullet lists) and interactive checkboxes (☐ / ☑)
//! operating on UTF-16 offsets so AppKit `NSRange` maps 1:1 even with Unicode glyphs.

pub const UNCHECKED: char = '☐';
pub const CHECKED: char = '☑';

/// Converts a UTF-16 code-unit offset to a UTF-8 byte index in `s`, clamped safely to char boundaries.
pub fn utf16_to_byte(s: &str, utf16_offset: usize) -> usize {
    let mut u16_pos = 0usize;
    for (byte_idx, ch) in s.char_indices() {
        if u16_pos >= utf16_offset {
            return byte_idx;
        }
        u16_pos += ch.len_utf16();
    }
    s.len()
}

/// Converts a UTF-8 byte index in `s` to a UTF-16 code-unit offset.
pub fn byte_to_utf16(s: &str, byte_idx: usize) -> usize {
    s[..byte_idx.min(s.len())].encode_utf16().count()
}

fn line_bounds_at_byte(s: &str, byte_idx: usize) -> (usize, usize) {
    let idx = byte_idx.min(s.len());
    let start = s[..idx].rfind('\n').map(|p| p + 1).unwrap_or(0);
    let end = s[idx..].find('\n').map(|p| idx + p).unwrap_or(s.len());
    (start, end)
}

#[derive(Debug, PartialEq, Eq)]
enum ListKind<'a> {
    Checkbox {
        indent: &'a str,
        prefix_len: usize,
    },
    Numbered {
        indent: &'a str,
        num: usize,
        delim: char,
        prefix_len: usize,
    },
    Bullet {
        indent: &'a str,
        bullet: &'a str,
        prefix_len: usize,
    },
}

fn parse_list_prefix(line: &str) -> Option<ListKind<'_>> {
    let indent_len = line.len() - line.trim_start_matches([' ', '\t']).len();
    let indent = &line[..indent_len];
    let rest = &line[indent_len..];

    // 1. Checkbox: "☐ " or "☑ "
    for sym in [UNCHECKED, CHECKED] {
        if let Some(after) = rest.strip_prefix(sym) {
            if after.starts_with(' ') || after.is_empty() {
                let sp = if after.starts_with(' ') { 1 } else { 0 };
                return Some(ListKind::Checkbox {
                    indent,
                    prefix_len: indent_len + sym.len_utf8() + sp,
                });
            }
        }
    }

    // 2. Markdown checkbox: "[ ] " or "[x] " or "[] "
    for pat in ["[ ] ", "[x] ", "[X] ", "[] "] {
        if rest.starts_with(pat) {
            return Some(ListKind::Checkbox {
                indent,
                prefix_len: indent_len + pat.len(),
            });
        }
    }

    // 3. Numbered list: "1. " or "1) "
    let digits_len = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits_len > 0 && digits_len <= 5 {
        let after_digits = &rest[digits_len..];
        let mut chars = after_digits.chars();
        if let (Some(delim @ ('.' | ')')), Some(' ')) = (chars.next(), chars.next()) {
            if let Ok(num) = rest[..digits_len].parse::<usize>() {
                return Some(ListKind::Numbered {
                    indent,
                    num,
                    delim,
                    prefix_len: indent_len + digits_len + 2,
                });
            }
        }
    }

    // 4. Bullet / dash list: "- ", "• ", "* "
    for bullet in ["- ", "• ", "* "] {
        if rest.starts_with(bullet) {
            return Some(ListKind::Bullet {
                indent,
                bullet: bullet.trim_end(),
                prefix_len: indent_len + bullet.len(),
            });
        }
    }

    None
}

/// Result of pressing Enter inside a list:
/// `(utf16_replace_start, utf16_replace_len, replacement_text)` so AppKit can apply it cleanly with Undo support.
pub fn smart_enter_edit(
    text: &str,
    sel_start_u16: usize,
    sel_len_u16: usize,
) -> Option<(usize, usize, String)> {
    if sel_len_u16 > 0 {
        return None;
    }
    let cursor_byte = utf16_to_byte(text, sel_start_u16);
    let (line_start, line_end) = line_bounds_at_byte(text, cursor_byte);
    let line = &text[line_start..line_end];

    let kind = parse_list_prefix(line)?;
    let prefix_end_byte = line_start
        + match kind {
            ListKind::Checkbox { prefix_len, .. }
            | ListKind::Numbered { prefix_len, .. }
            | ListKind::Bullet { prefix_len, .. } => prefix_len,
        };

    // Only trigger auto-list when cursor is at or after the prefix
    if cursor_byte < prefix_end_byte {
        return None;
    }

    let content_after_prefix = line[(prefix_end_byte - line_start)..].trim();
    if content_after_prefix.is_empty() && cursor_byte == line_end {
        // Pressing Enter on an empty list line exits the list cleanly by removing the prefix
        let rep_start = byte_to_utf16(text, line_start);
        let rep_len = byte_to_utf16(text, line_end) - rep_start;
        return Some((rep_start, rep_len, String::new()));
    }

    let next_prefix = match kind {
        ListKind::Checkbox { indent, .. } => format!("\n{indent}{UNCHECKED} "),
        ListKind::Numbered {
            indent, num, delim, ..
        } => format!("\n{indent}{}{delim} ", num + 1),
        ListKind::Bullet { indent, bullet, .. } => format!("\n{indent}{bullet} "),
    };

    Some((sel_start_u16, 0, next_prefix))
}

/// Auto-converts `"[] "` or `"[ ] "` typed at the start of a line into a live `"☐ "` checkbox.
pub fn auto_convert_checkbox_edit(
    text: &str,
    cursor_u16: usize,
) -> Option<(usize, usize, String)> {
    let cursor_byte = utf16_to_byte(text, cursor_u16);
    let (line_start, _) = line_bounds_at_byte(text, cursor_byte);
    let before_cursor = &text[line_start..cursor_byte];
    let trimmed = before_cursor.trim_start_matches([' ', '\t']);
    let indent_len = before_cursor.len() - trimmed.len();

    let sym = match trimmed {
        "[] " | "[ ] " => UNCHECKED,
        "[x] " | "[X] " => CHECKED,
        _ => return None,
    };

    let rep_start = byte_to_utf16(text, line_start + indent_len);
    let rep_len = cursor_u16 - rep_start;
    Some((rep_start, rep_len, format!("{sym} ")))
}

/// If the user clicked directly on (or immediately beside) a `☐` or `☑` glyph, returns the
/// `(utf16_start, utf16_len, flipped_glyph)` edit to toggle it!
pub fn toggle_checkbox_at_click(
    text: &str,
    click_u16: usize,
) -> Option<(usize, usize, String)> {
    // Check character at click_u16, or 1 UTF-16 unit before (when clicking right half of box)
    let mut candidates = Vec::with_capacity(2);
    candidates.push(click_u16);
    if click_u16 > 0 {
        candidates.push(click_u16 - 1);
    }

    for pos_u16 in candidates {
        let byte_idx = utf16_to_byte(text, pos_u16);
        if let Some(ch) = text[byte_idx..].chars().next() {
            if ch == UNCHECKED || ch == CHECKED {
                let flipped = if ch == UNCHECKED { CHECKED } else { UNCHECKED };
                let exact_u16 = byte_to_utf16(text, byte_idx);
                return Some((exact_u16, ch.len_utf16(), flipped.to_string()));
            }
        }
    }
    None
}

/// Toggles `☐ ` checkboxes on every line touched by the current selection (or active line).
/// Converts `- ` / `• ` / `* ` bullets into `☐ `; removes `☐ `/`☑ ` if every line is already a checkbox.
/// Returns `(replace_start_u16, replace_len_u16, replacement_text, new_cursor_u16)`.
pub fn toggle_checklist_on_selection(
    text: &str,
    sel_start_u16: usize,
    sel_len_u16: usize,
) -> (usize, usize, String, usize) {
    let start_byte = utf16_to_byte(text, sel_start_u16);
    let end_byte = utf16_to_byte(text, sel_start_u16 + sel_len_u16);

    let (block_start, _) = line_bounds_at_byte(text, start_byte);
    let (_, block_end) = line_bounds_at_byte(text, end_byte);

    let block = &text[block_start..block_end];
    let lines: Vec<&str> = block.split('\n').collect();

    let all_checked_type = lines.iter().all(|l| {
        let t = l.trim_start_matches([' ', '\t']);
        t.starts_with(UNCHECKED) || t.starts_with(CHECKED)
    });

    let transformed: Vec<String> = lines
        .iter()
        .map(|l| {
            let indent_len = l.len() - l.trim_start_matches([' ', '\t']).len();
            let indent = &l[..indent_len];
            let rest = &l[indent_len..];

            if all_checked_type {
                // Strip checkbox prefix
                let stripped = rest
                    .strip_prefix(UNCHECKED)
                    .or_else(|| rest.strip_prefix(CHECKED))
                    .unwrap_or(rest);
                let stripped = stripped.strip_prefix(' ').unwrap_or(stripped);
                format!("{indent}{stripped}")
            } else if rest.starts_with(UNCHECKED) || rest.starts_with(CHECKED) {
                (*l).to_string()
            } else if let Some(after) = rest
                .strip_prefix("- ")
                .or_else(|| rest.strip_prefix("• "))
                .or_else(|| rest.strip_prefix("* "))
            {
                format!("{indent}{UNCHECKED} {after}")
            } else {
                format!("{indent}{UNCHECKED} {rest}")
            }
        })
        .collect();

    let replacement = transformed.join("\n");
    let rep_start_u16 = byte_to_utf16(text, block_start);
    let rep_len_u16 = byte_to_utf16(text, block_end) - rep_start_u16;
    let new_cursor_u16 = rep_start_u16 + replacement.encode_utf16().count();
    (rep_start_u16, rep_len_u16, replacement, new_cursor_u16)
}

/// Returns `(utf16_start, utf16_len)` ranges for the text portion of every completed `☑ ` line
/// so AppKit can style completed items with a crisp subtle strikethrough + dimmed ink.
pub fn checked_item_text_ranges_utf16(text: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut byte_offset = 0usize;

    for line in text.split('\n') {
        let indent_len = line.len() - line.trim_start_matches([' ', '\t']).len();
        let rest = &line[indent_len..];
        if let Some(after) = rest.strip_prefix(CHECKED) {
            let after_space = if after.starts_with(' ') {
                &after[1..]
            } else {
                after
            };
            if !after_space.trim().is_empty() {
                let text_start_byte =
                    byte_offset + indent_len + CHECKED.len_utf8() + usize::from(after.starts_with(' '));
                let text_end_byte = byte_offset + line.len();
                let u16_start = byte_to_utf16(text, text_start_byte);
                let u16_end = byte_to_utf16(text, text_end_byte);
                if u16_end > u16_start {
                    ranges.push((u16_start, u16_end - u16_start));
                }
            }
        }
        byte_offset += line.len() + 1;
    }

    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply_edit(s: &str, start_u16: usize, len_u16: usize, rep: &str) -> String {
        let b0 = utf16_to_byte(s, start_u16);
        let b1 = utf16_to_byte(s, start_u16 + len_u16);
        format!("{}{rep}{}", &s[..b0], &s[b1..])
    }

    #[test]
    fn numbered_list_auto_increments_and_exits_on_empty() {
        let s = "1. First item";
        let (st, ln, rep) = smart_enter_edit(s, s.encode_utf16().count(), 0).unwrap();
        assert_eq!(rep, "\n2. ");
        let s2 = apply_edit(s, st, ln, &rep);
        assert_eq!(s2, "1. First item\n2. ");

        // Pressing enter on empty "2. " clears the empty prefix
        let (st2, ln2, rep2) = smart_enter_edit(&s2, s2.encode_utf16().count(), 0).unwrap();
        assert_eq!(rep2, "");
        assert_eq!(apply_edit(&s2, st2, ln2, &rep2), "1. First item\n");
    }

    #[test]
    fn dash_and_checkbox_lists_auto_continue() {
        let dash = "- Buy milk";
        let (_, _, rep) = smart_enter_edit(dash, dash.encode_utf16().count(), 0).unwrap();
        assert_eq!(rep, "\n- ");

        let cb = "☑ Done task";
        let (_, _, rep_cb) = smart_enter_edit(cb, cb.encode_utf16().count(), 0).unwrap();
        assert_eq!(rep_cb, "\n☐ ");
    }

    #[test]
    fn bracket_shorthand_converts_to_checkbox_and_toggles_on_click() {
        let raw = "[] Call Alex";
        let (st, ln, rep) = auto_convert_checkbox_edit(raw, 3).unwrap();
        let converted = apply_edit(raw, st, ln, &rep);
        assert_eq!(converted, "☐ Call Alex");

        let (cst, cln, crep) = toggle_checkbox_at_click(&converted, 0).unwrap();
        let ticked = apply_edit(&converted, cst, cln, &crep);
        assert_eq!(ticked, "☑ Call Alex");

        let ranges = checked_item_text_ranges_utf16(&ticked);
        assert_eq!(ranges.len(), 1);
        assert_eq!(ranges[0], (2, "Call Alex".len()));

        let (ust, uln, urep) = toggle_checkbox_at_click(&ticked, 1).unwrap();
        let unticked = apply_edit(&ticked, ust, uln, &urep);
        assert_eq!(unticked, "☐ Call Alex");
    }

    #[test]
    fn toggle_checklist_wraps_and_unwraps_lines() {
        let s = "- Milk\n- Eggs";
        let (st, ln, rep, _) = toggle_checklist_on_selection(s, 0, s.encode_utf16().count());
        let boxed = apply_edit(s, st, ln, &rep);
        assert_eq!(boxed, "☐ Milk\n☐ Eggs");

        let (st2, ln2, rep2, _) =
            toggle_checklist_on_selection(&boxed, 0, boxed.encode_utf16().count());
        let plain = apply_edit(&boxed, st2, ln2, &rep2);
        assert_eq!(plain, "Milk\nEggs");
    }
}
