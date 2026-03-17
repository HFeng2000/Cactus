use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessibilityNode {
    pub role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ref_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nth: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<AccessibilityNode>,
}

impl AccessibilityNode {
    pub fn new(role: String) -> Self {
        Self {
            role,
            name: None,
            ref_id: None,
            nth: None,
            value: None,
            placeholder: None,
            options: None,
            level: None,
            states: Vec::new(),
            children: Vec::new(),
        }
    }
    
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
    
    pub fn with_ref(mut self, ref_id: impl Into<String>) -> Self {
        self.ref_id = Some(ref_id.into());
        self
    }
    
    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }
    
    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }
    
    pub fn with_states(mut self, states: Vec<String>) -> Self {
        self.states = states;
        self
    }
    
    pub fn add_child(mut self, child: AccessibilityNode) -> Self {
        self.children.push(child);
        self
    }
}

pub struct AccessibilityTreeConverter;

impl AccessibilityTreeConverter {
    pub fn to_yaml(node: &AccessibilityNode, indent: usize) -> String {
        let indent_str = "  ".repeat(indent);
        let mut lines = Vec::new();
        
        lines.push(format!("{}- role: {}", indent_str, node.role));
        
        if let Some(name) = &node.name {
            let sanitized = Self::sanitize_string(name);
            if Self::needs_quotes(&sanitized) {
                lines.push(format!("{}  name: \"{}\"", indent_str, Self::escape_quotes(&sanitized)));
            } else {
                lines.push(format!("{}  name: {}", indent_str, sanitized));
            }
        }
        
        if let Some(ref_id) = &node.ref_id {
            lines.push(format!("{}  ref: {}", indent_str, ref_id));
        }
        
        if let Some(nth) = node.nth {
            if nth > 0 {
                lines.push(format!("{}  nth: {}", indent_str, nth));
            }
        }
        
        if let Some(value) = &node.value {
            if !value.is_empty() {
                let truncated: String = value.chars().take(100).collect();
                let sanitized = Self::sanitize_string(&truncated);
                if Self::needs_quotes(&sanitized) {
                    lines.push(format!("{}  value: \"{}\"", indent_str, Self::escape_quotes(&sanitized)));
                } else {
                    lines.push(format!("{}  value: {}", indent_str, sanitized));
                }
            }
        }
        
        if let Some(placeholder) = &node.placeholder {
            if !placeholder.is_empty() {
                lines.push(format!("{}  placeholder: {}", indent_str, placeholder));
            }
        }
        
        if let Some(options) = &node.options {
            if !options.is_empty() {
                let truncated: String = options.chars().take(300).collect();
                let sanitized = Self::sanitize_string(&truncated);
                if Self::needs_quotes(&sanitized) {
                    lines.push(format!("{}  options: \"{}\"", indent_str, Self::escape_quotes(&sanitized)));
                } else {
                    lines.push(format!("{}  options: [{}]", indent_str, sanitized));
                }
            }
        }
        
        if let Some(level) = node.level {
            lines.push(format!("{}  level: {}", indent_str, level));
        }
        
        if !node.states.is_empty() {
            lines.push(format!("{}  states: [{}]", indent_str, node.states.join(", ")));
        }
        
        if !node.children.is_empty() {
            lines.push(format!("{}  children:", indent_str));
            for child in &node.children {
                lines.push(Self::to_yaml(child, indent + 2));
            }
        }
        
        lines.join("\n")
    }
    
    fn sanitize_string(s: &str) -> String {
        s.replace('\n', " ").trim().to_string()
    }
    
    fn needs_quotes(s: &str) -> bool {
        s.contains(':') || s.contains('"') || s.contains('[') || s.contains(']')
    }
    
    fn escape_quotes(s: &str) -> String {
        s.replace('"', "\\\"")
    }
}

#[derive(Debug, Clone)]
pub struct SnapshotDiff {
    pub old_lines: Vec<String>,
    pub new_lines: Vec<String>,
    pub hunks: Vec<DiffHunk>,
}

#[derive(Debug, Clone)]
pub struct DiffHunk {
    pub old_start: usize,
    pub old_count: usize,
    pub new_start: usize,
    pub new_count: usize,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone)]
pub enum DiffLine {
    Context(String),
    Removed(String),
    Added(String),
}

pub struct SnapshotDiffer {
    context_lines: usize,
}

impl SnapshotDiffer {
    pub fn new(context_lines: usize) -> Self {
        Self { context_lines }
    }
    
    pub fn compute_diff(&self, old_snapshot: &str, new_snapshot: &str) -> SnapshotDiff {
        let old_lines: Vec<String> = old_snapshot.lines().map(|s| s.to_string()).collect();
        let new_lines: Vec<String> = new_snapshot.lines().map(|s| s.to_string()).collect();
        
        let hunks = self.compute_hunks(&old_lines, &new_lines);
        
        SnapshotDiff {
            old_lines,
            new_lines,
            hunks,
        }
    }
    
    fn compute_hunks(&self, old_lines: &[String], new_lines: &[String]) -> Vec<DiffHunk> {
        let mut hunks = Vec::new();
        
        let lcs = self.compute_lcs(old_lines, new_lines);
        
        let mut old_idx = 0;
        let mut new_idx = 0;
        let mut lcs_idx = 0;
        
        let mut current_hunk: Option<DiffHunkBuilder> = None;
        
        while old_idx < old_lines.len() || new_idx < new_lines.len() {
            if lcs_idx < lcs.len() {
                let lcs_line = &lcs[lcs_idx];
                
                while old_idx < old_lines.len() && &old_lines[old_idx] != lcs_line {
                    if let Some(ref mut hunk) = current_hunk {
                        hunk.add_removed(old_lines[old_idx].clone());
                    } else {
                        let mut hunk = DiffHunkBuilder::new(old_idx + 1, new_idx + 1);
                        hunk.add_removed(old_lines[old_idx].clone());
                        current_hunk = Some(hunk);
                    }
                    old_idx += 1;
                }
                
                while new_idx < new_lines.len() && &new_lines[new_idx] != lcs_line {
                    if let Some(ref mut hunk) = current_hunk {
                        hunk.add_added(new_lines[new_idx].clone());
                    } else {
                        let mut hunk = DiffHunkBuilder::new(old_idx + 1, new_idx + 1);
                        hunk.add_added(new_lines[new_idx].clone());
                        current_hunk = Some(hunk);
                    }
                    new_idx += 1;
                }
                
                if let Some(ref mut hunk) = current_hunk {
                    hunk.add_context(lcs_line.clone());
                    if hunk.context_count() > self.context_lines * 2 {
                        if let Some(completed) = hunk.maybe_complete(self.context_lines) {
                            hunks.push(completed);
                            current_hunk = None;
                        }
                    }
                }
                
                old_idx += 1;
                new_idx += 1;
                lcs_idx += 1;
            } else {
                while old_idx < old_lines.len() {
                    if let Some(ref mut hunk) = current_hunk {
                        hunk.add_removed(old_lines[old_idx].clone());
                    } else {
                        let mut hunk = DiffHunkBuilder::new(old_idx + 1, new_idx + 1);
                        hunk.add_removed(old_lines[old_idx].clone());
                        current_hunk = Some(hunk);
                    }
                    old_idx += 1;
                }
                while new_idx < new_lines.len() {
                    if let Some(ref mut hunk) = current_hunk {
                        hunk.add_added(new_lines[new_idx].clone());
                    } else {
                        let mut hunk = DiffHunkBuilder::new(old_idx + 1, new_idx + 1);
                        hunk.add_added(new_lines[new_idx].clone());
                        current_hunk = Some(hunk);
                    }
                    new_idx += 1;
                }
            }
        }
        
        if let Some(hunk) = current_hunk {
            hunks.push(hunk.build());
        }
        
        hunks
    }
    
    fn compute_lcs(&self, a: &[String], b: &[String]) -> Vec<String> {
        let m = a.len();
        let n = b.len();
        
        if m == 0 || n == 0 {
            return Vec::new();
        }
        
        let mut dp = vec![vec![0; n + 1]; m + 1];
        
        for i in 1..=m {
            for j in 1..=n {
                if a[i - 1] == b[j - 1] {
                    dp[i][j] = dp[i - 1][j - 1] + 1;
                } else {
                    dp[i][j] = dp[i - 1][j].max(dp[i][j - 1]);
                }
            }
        }
        
        let mut lcs = Vec::new();
        let mut i = m;
        let mut j = n;
        
        while i > 0 && j > 0 {
            if a[i - 1] == b[j - 1] {
                lcs.push(a[i - 1].clone());
                i -= 1;
                j -= 1;
            } else if dp[i - 1][j] > dp[i][j - 1] {
                i -= 1;
            } else {
                j -= 1;
            }
        }
        
        lcs.reverse();
        lcs
    }
    
    pub fn format_unified_diff(&self, diff: &SnapshotDiff, label: &str) -> String {
        let mut output = Vec::new();
        
        output.push(format!("Index: {}", label));
        output.push("===================================================================".to_string());
        output.push(format!("--- {}\tprevious", label));
        output.push(format!("+++ {}\tcurrent", label));
        
        for hunk in &diff.hunks {
            output.push(format!(
                "@@ -{},{} +{},{} @@",
                hunk.old_start, hunk.old_count,
                hunk.new_start, hunk.new_count
            ));
            
            for line in &hunk.lines {
                match line {
                    DiffLine::Context(s) => output.push(format!(" {}", s)),
                    DiffLine::Removed(s) => output.push(format!("-{}", s)),
                    DiffLine::Added(s) => output.push(format!("+{}", s)),
                }
            }
        }
        
        output.join("\n") + "\n"
    }
}

struct DiffHunkBuilder {
    old_start: usize,
    new_start: usize,
    old_count: usize,
    new_count: usize,
    lines: Vec<DiffLine>,
    context_count: usize,
}

impl DiffHunkBuilder {
    fn new(old_start: usize, new_start: usize) -> Self {
        Self {
            old_start,
            new_start,
            old_count: 0,
            new_count: 0,
            lines: Vec::new(),
            context_count: 0,
        }
    }
    
    fn add_context(&mut self, line: String) {
        self.lines.push(DiffLine::Context(line));
        self.old_count += 1;
        self.new_count += 1;
        self.context_count += 1;
    }
    
    fn add_removed(&mut self, line: String) {
        self.lines.push(DiffLine::Removed(line));
        self.old_count += 1;
        self.context_count = 0;
    }
    
    fn add_added(&mut self, line: String) {
        self.lines.push(DiffLine::Added(line));
        self.new_count += 1;
        self.context_count = 0;
    }
    
    fn context_count(&self) -> usize {
        self.context_count
    }
    
    fn maybe_complete(&mut self, context_lines: usize) -> Option<DiffHunk> {
        if self.lines.len() > context_lines * 2 {
            let trailing_context: Vec<_> = self.lines.iter().rev()
                .take(context_lines)
                .rev()
                .cloned()
                .collect();
            
            let remaining_count = self.lines.len() - context_lines;
            self.lines.truncate(remaining_count);
            
            let hunk = DiffHunk {
                old_start: self.old_start,
                old_count: self.old_count - context_lines,
                new_start: self.new_start,
                new_count: self.new_count - context_lines,
                lines: self.lines.clone(),
            };
            
            self.old_start += self.old_count;
            self.new_start += self.new_count;
            self.old_count = context_lines;
            self.new_count = context_lines;
            self.lines = trailing_context;
            self.context_count = context_lines;
            
            Some(hunk)
        } else {
            None
        }
    }
    
    fn build(self) -> DiffHunk {
        DiffHunk {
            old_start: self.old_start,
            old_count: self.old_count,
            new_start: self.new_start,
            new_count: self.new_count,
            lines: self.lines,
        }
    }
}

pub fn parse_accessibility_tree_from_js(js_result: &str) -> Result<AccessibilityNode, String> {
    serde_json::from_str(js_result)
        .map_err(|e| format!("Failed to parse accessibility tree: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_to_yaml() {
        let node = AccessibilityNode::new("button".to_string())
            .with_name("Submit")
            .with_ref("e1")
            .with_states(vec!["focusable".to_string(), "visible".to_string()]);
        
        let yaml = AccessibilityTreeConverter::to_yaml(&node, 0);
        assert!(yaml.contains("role: button"));
        assert!(yaml.contains("name: Submit"));
        assert!(yaml.contains("ref: e1"));
    }
    
    #[test]
    fn test_diff() {
        let differ = SnapshotDiffer::new(2);
        let old = "line1\nline2\nline3\nline4";
        let new = "line1\nline2\nmodified\nline4";
        
        let diff = differ.compute_diff(old, new);
        assert!(!diff.hunks.is_empty());
    }
}
