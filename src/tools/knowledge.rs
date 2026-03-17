use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Knowledge {
    pub id: String,
    pub source: String,
    pub tool_name: String,
    pub key_facts: Vec<String>,
    pub entities: Vec<String>,
    pub summary: String,
    pub importance: f32,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

pub struct KnowledgeExtractor {
    stop_words: HashSet<String>,
}

impl KnowledgeExtractor {
    pub fn new() -> Self {
        let mut stop_words = HashSet::new();
        let common_stop_words = vec![
            "the", "a", "an", "is", "are", "was", "were", "be", "been", "being",
            "have", "has", "had", "do", "does", "did", "will", "would", "could",
            "should", "may", "might", "must", "shall", "can", "need", "dare",
            "ought", "used", "to", "of", "in", "for", "on", "with", "at", "by",
            "from", "as", "into", "through", "during", "before", "after",
            "above", "below", "between", "under", "again", "further", "then",
            "once", "here", "there", "when", "where", "why", "how", "all", "each",
            "few", "more", "most", "other", "some", "such", "no", "nor", "not",
            "only", "own", "same", "so", "than", "too", "very", "just", "and",
            "but", "if", "or", "because", "until", "while", "although", "though",
            "的", "了", "是", "在", "有", "和", "与", "或", "但", "如果", "因为",
            "所以", "这", "那", "个", "些", "上", "下", "中", "来", "去", "到",
        ];
        
        for word in common_stop_words {
            stop_words.insert(word.to_string());
        }
        
        Self { stop_words }
    }
    
    pub fn extract_knowledge(&self, tool_name: &str, result: &str) -> Option<Knowledge> {
        if result.is_empty() || result.len() < 10 {
            return None;
        }
        
        let key_facts = self.extract_key_facts(result);
        let entities = self.extract_entities(result);
        let summary = self.generate_summary(result);
        let importance = self.calculate_importance(tool_name, &key_facts, &entities);
        
        if importance < 0.3 {
            return None;
        }
        
        Some(Knowledge {
            id: uuid::Uuid::new_v4().to_string(),
            source: "tool_execution".to_string(),
            tool_name: tool_name.to_string(),
            key_facts,
            entities,
            summary,
            importance,
            created_at: chrono::Utc::now(),
        })
    }
    
    fn extract_key_facts(&self, text: &str) -> Vec<String> {
        let mut facts = Vec::new();
        
        let sentences: Vec<&str> = text.split(|c| c == '.' || c == '!' || c == '?' || c == '。' || c == '！' || c == '？')
            .map(|s| s.trim())
            .filter(|s| s.len() > 10 && s.len() < 200)
            .collect();
        
        for sentence in sentences.iter().take(5) {
            if self.is_important_sentence(sentence) {
                facts.push(sentence.to_string());
            }
        }
        
        facts
    }
    
    fn extract_entities(&self, text: &str) -> Vec<String> {
        let mut entities = Vec::new();
        
        let words: Vec<&str> = text.split_whitespace()
            .chain(text.split(|c: char| !c.is_alphanumeric() && !c.is_whitespace()))
            .filter(|w| w.len() > 2)
            .collect();
        
        let mut word_count: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        
        for word in words {
            let word_lower = word.to_lowercase();
            if !self.stop_words.contains(&word_lower) && word.chars().any(|c| c.is_alphabetic()) {
                *word_count.entry(word.to_string()).or_insert(0) += 1;
            }
        }
        
        let mut sorted_words: Vec<_> = word_count.iter().collect();
        sorted_words.sort_by(|a, b| b.1.cmp(a.1));
        
        for (word, count) in sorted_words.into_iter().take(10) {
            if *count >= 2 {
                entities.push(word.clone());
            }
        }
        
        entities
    }
    
    fn generate_summary(&self, text: &str) -> String {
        let words: Vec<&str> = text.split_whitespace().collect();
        
        if words.len() <= 50 {
            return text.to_string();
        }
        
        let first_sentence = text.split(|c| c == '.' || c == '。')
            .next()
            .unwrap_or("")
            .trim();
        
        if first_sentence.len() > 200 {
            format!("{}...", &first_sentence[..200])
        } else {
            first_sentence.to_string()
        }
    }
    
    fn is_important_sentence(&self, sentence: &str) -> bool {
        let important_keywords = vec![
            "important", "key", "critical", "essential", "main", "primary",
            "重要", "关键", "核心", "主要", "必须", "注意",
            "result", "output", "found", "discovered", "created", "updated",
            "结果", "输出", "发现", "创建", "更新", "成功",
        ];
        
        let sentence_lower = sentence.to_lowercase();
        important_keywords.iter().any(|keyword| sentence_lower.contains(keyword))
    }
    
    fn calculate_importance(&self, tool_name: &str, key_facts: &[String], entities: &[String]) -> f32 {
        let mut score = 0.0;
        
        let knowledge_tools = vec![
            "web_search", "web_fetch", "web_scrape", "web_api",
            "file_read", "file_search", "code_search",
        ];
        
        if knowledge_tools.iter().any(|t| tool_name.contains(t)) {
            score += 0.3;
        }
        
        score += (key_facts.len() as f32 * 0.1).min(0.3);
        score += (entities.len() as f32 * 0.05).min(0.2);
        
        if key_facts.iter().any(|f| f.len() > 50) {
            score += 0.1;
        }
        
        score.min(1.0)
    }
}

impl Default for KnowledgeExtractor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_extract_knowledge() {
        let extractor = KnowledgeExtractor::new();
        let result = "This is an important finding. The key result shows that Rust is a systems programming language. The main conclusion is that performance is critical.";
        
        let knowledge = extractor.extract_knowledge("web_search", result);
        
        assert!(knowledge.is_some());
        let k = knowledge.unwrap();
        assert!(!k.key_facts.is_empty());
        assert!(k.importance > 0.0);
    }
    
    #[test]
    fn test_extract_entities() {
        let extractor = KnowledgeExtractor::new();
        let text = "Rust is a programming language. Rust is fast. Rust is safe.";
        
        let entities = extractor.extract_entities(text);
        
        assert!(entities.contains(&"Rust".to_string()));
    }
}
