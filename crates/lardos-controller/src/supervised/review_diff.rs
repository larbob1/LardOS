//! Render a review-only replacement patch from a controller-pinned file.
//! This module never applies a patch, runs Git or writes to the real project.
const INVALID: &str = "Candidate cannot be represented as a bounded unified patch";

fn line_count(text: &str) -> usize {
    if text.is_empty() { 0 } else { text.split_terminator('\n').count() }
}

fn write_lines(output: &mut String, marker: char, source: &str) {
    for line in source.split_terminator('\n') {
        output.push(marker);
        output.push_str(line);
        output.push('\n');
    }
    if !source.is_empty() && !source.ends_with('\n') {
        output.push_str("\\ No newline at end of file\n");
    }
}

/// Patch is read-only review evidence, never permission to modify the source.
/// Full-file hunks keep provenance understandable even for tiny edit requests.
pub(super) fn replacement(path: &str, original: &str, proposed: &str) -> Result<String, String> {
    if path.is_empty() || path.len() > 240
        || path.starts_with('.') || path.contains(['\n','\r','\0'])
        || path.split('/').any(|part| part.is_empty() || part.starts_with('.')
            || !part.bytes().all(|byte|
                byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.')))
        || original.len() > 65536 || proposed.len() > 4096
        || original == proposed {
        return Err(INVALID.into());
    }
    let before = line_count(original);
    let after = line_count(proposed);
    let mut patch = format!(
        "diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -{},{} +{},{} @@\n",
        if before > 0 { 1 } else { 0 }, before,
        if after > 0 { 1 } else { 0 }, after,
    );
    write_lines(&mut patch, '-', original);
    write_lines(&mut patch, '+', proposed);
    if patch.len() > 150_000 { return Err(INVALID.into()); }
    Ok(patch)
}
