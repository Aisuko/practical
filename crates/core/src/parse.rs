/// Contents of the last `\boxed{...}` in `text`, with nested braces kept.
///
/// The doubled form `\boxed{{x}}`, which some models copy from prompts, yields `x`.
pub fn boxed(text: &str) -> Option<&str> {
    const OPEN: &str = "\\boxed{";
    let rest = &text[text.rfind(OPEN)? + OPEN.len()..];
    let mut depth = 0usize;
    for (i, c) in rest.char_indices() {
        match c {
            '{' => depth += 1,
            '}' if depth == 0 => {
                let inner = rest[..i].trim();
                let single = inner.strip_prefix('{').and_then(|s| s.strip_suffix('}'));
                return Some(single.unwrap_or(inner).trim());
            }
            '}' => depth -= 1,
            _ => {}
        }
    }
    None
}
